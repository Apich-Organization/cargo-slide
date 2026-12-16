//! Root GPUI view and runtime for the Slide Editor.
//!
//! Owns the headless [`SlideEditorApp`] state machine, bridges GPUI input
//! entities to the editor buffers, dispatches all [`Message`] actions, and
//! composes the toolbar, sidebar, mode views, inspector, modals, and overlays.

use crate::app::ActiveModal;
use crate::app::ColorPickerEdit;
use crate::app::EditorMode;
use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::app::handle_global_drag_event;
use crate::model::background::BackgroundColorField;
use crate::model::background::BackgroundEdit;
use crate::types::GlobalEvent;
use crate::types::Key;
use crate::types::Modifiers;
use crate::types::NamedKey;
use crate::types::Point;
use crate::types::Size;
use crate::types::Task;
use crate::types::WindowId;
use crate::ui::color_picker::render_color_picker;
use crate::ui::modals::ModalInputs;
use crate::ui::modals::modal_input_keys;
use crate::ui::modals::modal_textarea_keys;
use crate::ui::modals::render_modal;
use crate::ui::modals::render_search_bar;
use crate::ui::theme::AppTheme;
use crate::ui::theme::sync_component_theme;
use crate::ui::toolbar::ToolbarProps;
use crate::ui::toolbar::render_formatting_bar;
use crate::ui::toolbar::render_toolbar;
use crate::ui::typst_highlighter::typst_highlighter_factory;
use crate::ui::widgets::Dispatcher;
use crate::ui::wysiwyg::complex_modal::ComplexModalState;
use gpui::AnyElement;
use gpui::App;
use gpui::AppContext as _;
use gpui::Bounds;
use gpui::Context;
use gpui::Entity;
use gpui::FocusHandle;
use gpui::InteractiveElement as _;
use gpui::IntoElement;
use gpui::KeyDownEvent;
use gpui::MouseButton;
use gpui::ParentElement as _;
use gpui::Render;
use gpui::ScrollHandle;
use gpui::Styled;
use gpui::Subscription;
use gpui::Window;
use gpui::WindowBounds;
use gpui::WindowOptions;
use gpui::div;
use gpui::prelude::FluentBuilder as _;
use gpui::px;
use gpui::size;
use gpui_component::Icon;
use gpui_component::Root;
use gpui_component::Sizable as _;
use gpui_component::TitleBar;
use gpui_component::input::EditorState;
use gpui_component::input::InputEvent;
use gpui_component::input::InputState;
use gpui_component::input::TextareaState;
use gpui_kit_assets::IconName;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;
use std::time::Instant;

/// Interactive GPUI view owning one editor window's state.
pub struct EditorView {
    pub app: SlideEditorApp,
    pub window_id: WindowId,
    pub focus_handle: FocusHandle,
    pub source_editor: Entity<EditorState>,
    pub focus_editor: Entity<EditorState>,
    pub in_place_editor: Entity<TextareaState>,
    pub active_block_editor: Entity<TextareaState>,
    pub sidebar_search: Entity<InputState>,
    pub inputs: HashMap<String, Entity<InputState>>,
    pub textareas: HashMap<String, Entity<TextareaState>>,
    pub subscriptions: Vec<Subscription>,
    pub sidebar_scroll: ScrollHandle,
    pub preview_scroll: ScrollHandle,
    pub pending_close: bool,
    pub pending_focus: Option<String>,
    pub pending_scroll: Option<(String, f32)>,
    pub last_theme: AppTheme,
    pub last_title: String,
    pub last_modal_key: String,
    pub toast: Option<(String, Instant)>,
    pub dragging: bool,
}

/// Open a new GPUI editor window and mount it inside a gpui-component `Root`.
pub fn open_editor_window(
    cx: &mut App,
    initial_file: Option<PathBuf>,
    dark_mode: bool,
) {
    let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
    let opening = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(980.0), px(660.0))),
            ..TitleBar::window_options()
        },
        move |window, cx| {
            let view = cx.new(|cx| EditorView::new(window, cx, initial_file.clone(), dark_mode));
            let close_view = view.downgrade();
            window.on_window_should_close(cx, move |_window, cx| {
                let _ = close_view.update(cx, |view, cx| {
                    view.handle_message(Message::RequestCloseWindow, cx);
                });
                false
            });
            cx.new(|cx| Root::new(view, window, cx))
        },
    );
    cx.spawn(async move |_| {
        let _ = opening.await;
    })
    .detach();
}

impl EditorView {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        initial_file: Option<PathBuf>,
        dark_mode: bool,
    ) -> Self {
        let window_id = WindowId::unique();
        let mut app = SlideEditorApp::new(initial_file, dark_mode);
        app.window_id = Some(window_id);
        let theme = app.theme;
        let source_text = app.source_content.text();
        let focus_text = app.focus_slide_content.text();
        let in_place_text = app.in_place_content.text();
        let active_block_text = app.active_block_content.text();
        let sidebar_query = app.sidebar_search_query.clone();

        let source_editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("typst")
                .default_value(source_text);
            state.set_highlighter_factory(typst_highlighter_factory(theme.is_dark()), cx);
            state
        });
        let focus_editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("typst")
                .default_value(focus_text);
            state.set_highlighter_factory(typst_highlighter_factory(theme.is_dark()), cx);
            state
        });
        let in_place_editor =
            cx.new(|cx| TextareaState::new(window, cx).default_value(in_place_text));
        let active_block_editor =
            cx.new(|cx| TextareaState::new(window, cx).default_value(active_block_text));
        let sidebar_search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search slides…")
                .default_value(sidebar_query)
        });

        let mut view = Self {
            app,
            window_id,
            focus_handle: cx.focus_handle(),
            source_editor: source_editor.clone(),
            focus_editor: focus_editor.clone(),
            in_place_editor: in_place_editor.clone(),
            active_block_editor: active_block_editor.clone(),
            sidebar_search: sidebar_search.clone(),
            inputs: HashMap::new(),
            textareas: HashMap::new(),
            subscriptions: Vec::new(),
            sidebar_scroll: ScrollHandle::new(),
            preview_scroll: ScrollHandle::new(),
            pending_close: false,
            pending_focus: None,
            pending_scroll: None,
            last_theme: theme,
            last_title: String::new(),
            last_modal_key: String::new(),
            toast: None,
            dragging: false,
        };

        // Subscribe core editors.
        view.subscriptions.push(cx.subscribe(
            &source_editor,
            |this, entity, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = entity.read(cx).value().to_string();
                    this.handle_message(
                        Message::SourceEditorAction(crate::ui::text::TextAction::ReplaceAll(text)),
                        cx,
                    );
                }
            },
        ));
        view.subscriptions.push(cx.subscribe(
            &focus_editor,
            |this, entity, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = entity.read(cx).value().to_string();
                    this.handle_message(
                        Message::FocusSlideEditorAction(crate::ui::text::TextAction::ReplaceAll(
                            text,
                        )),
                        cx,
                    );
                }
            },
        ));
        view.subscriptions.push(cx.subscribe(
            &in_place_editor,
            |this, entity, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = entity.read(cx).value().to_string();
                    this.handle_message(
                        Message::InPlaceEditorAction(crate::ui::text::TextAction::ReplaceAll(text)),
                        cx,
                    );
                }
            },
        ));
        view.subscriptions.push(cx.subscribe(
            &active_block_editor,
            |this, entity, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = entity.read(cx).value().to_string();
                    this.handle_message(
                        Message::ActiveBlockAction(crate::ui::text::TextAction::ReplaceAll(text)),
                        cx,
                    );
                }
            },
        ));
        view.subscriptions.push(cx.subscribe(
            &sidebar_search,
            |this, entity, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = entity.read(cx).value().to_string();
                    this.handle_message(Message::SidebarSearchChanged(text), cx);
                }
            },
        ));
        // Track caret line in Focus / Source editors so moving onto a math line
        // updates the live formula preview card.
        view.subscriptions
            .push(cx.observe(&focus_editor, |this, entity, cx| {
                if this.app.mode == EditorMode::FocusMode {
                    let (line, text) = {
                        let state = entity.read(cx);
                        (
                            state.cursor_position().line as usize,
                            state.value().to_string(),
                        )
                    };
                    this.app.update_hover_formula_from_text(&text, line);
                    cx.notify();
                }
            }));
        view.subscriptions
            .push(cx.observe(&source_editor, |this, entity, cx| {
                if this.app.mode == EditorMode::SourceMode {
                    let (line, text) = {
                        let state = entity.read(cx);
                        (
                            state.cursor_position().line as usize,
                            state.value().to_string(),
                        )
                    };
                    this.app.update_hover_formula_from_text(&text, line);
                    cx.notify();
                }
            }));

        sync_component_theme(theme, cx);
        cx.focus_self(window);
        view
    }

    /// Dispatch a message to the state machine and execute returned tasks.
    pub fn handle_message(
        &mut self,
        msg: Message,
        cx: &mut Context<Self>,
    ) {
        // Escape / backdrop close should dismiss the color picker first.
        let msg = if matches!(msg, Message::CloseModal) && self.app.color_picker.is_some() {
            Message::ColorPicker(ColorPickerEdit::Cancel)
        } else {
            msg
        };
        // UI-only actions that need GPUI / native dialog context.
        if matches!(msg, Message::ImportImage) {
            self.import_image(cx);
            return;
        }
        if matches!(msg, Message::BackgroundBrowseImage) {
            self.browse_background_image(cx);
            return;
        }
        if let Message::NewWindow(path) = &msg {
            let path = path.clone();
            let dark = self.app.theme.is_dark();
            cx.defer(move |cx| open_editor_window(cx, path, dark));
            cx.notify();
            return;
        }
        let is_save = matches!(msg, Message::SaveDocument);
        let is_hover_formula = matches!(&msg, Message::HoverFormula(_));
        let was_background_modal =
            matches!(&self.app.active_modal, Some(ActiveModal::Background(_)));
        let is_background_apply = matches!(&msg, Message::BackgroundApply);
        let is_background_remove = matches!(
            &msg,
            Message::BackgroundRemove | Message::ClearSlideBackground
        );
        let previous_formula = self.app.active_hover_formula.clone();
        let task = self.app.update(msg);
        if is_save && !self.app.doc.is_dirty {
            self.show_toast("Saved");
        }
        if was_background_modal && is_background_apply && self.app.active_modal.is_none() {
            self.show_toast("Background applied");
        } else if is_background_remove {
            self.show_toast("Background removed");
        }
        if is_hover_formula && self.app.active_hover_formula == previous_formula {
            // Mouse moves over non-formula lines should not trigger re-renders.
            return;
        }
        self.process_task(task, cx);
        cx.notify();
    }

    fn show_toast(
        &mut self,
        text: &str,
    ) {
        self.toast = Some((text.to_string(), Instant::now()));
    }

    /// Open a native image picker, copy the chosen file into the project's
    /// `assets/` directory, and insert an `#image(...)` block.
    fn import_image(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let picked = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "svg", "gif", "webp"])
            .set_title("Import image into slide")
            .pick_file();
        let Some(source) = picked else {
            return;
        };
        match self.copy_image_into_assets(&source) {
            | Ok(relative) => {
                let snippet = format!("#image(\"{relative}\", width: 80%)\n");
                self.handle_message(Message::InsertDynamicSnippet(snippet), cx);
                self.show_toast("Image imported into assets/");
            },
            | Err(err) => {
                self.show_toast(&format!("Image import failed: {err}"));
            },
        }
        cx.notify();
    }

    fn copy_image_into_assets(
        &mut self,
        source: &std::path::Path,
    ) -> std::io::Result<String> {
        let base = self
            .app
            .doc
            .assets_dir
            .clone()
            .filter(|p| p.is_dir())
            .or_else(|| {
                self.app
                    .doc
                    .file_path
                    .as_ref()
                    .and_then(|p| p.parent())
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(std::path::Path::to_path_buf)
            })
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let assets_dir = base.join("assets");
        std::fs::create_dir_all(&assets_dir)?;
        let stem = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("image")
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect::<String>();
        let ext = source
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("png")
            .to_ascii_lowercase();
        let bytes = std::fs::read(source)?;
        let mut candidate = assets_dir.join(format!("{stem}.{ext}"));
        let mut counter = 1u32;
        while candidate.exists() {
            let existing = std::fs::read(&candidate).unwrap_or_default();
            if existing == bytes {
                break;
            }
            candidate = assets_dir.join(format!("{stem}-{counter}.{ext}"));
            counter += 1;
        }
        if !candidate.exists() {
            std::fs::write(&candidate, &bytes)?;
        }
        if self.app.doc.assets_dir.is_none() {
            self.app.doc.assets_dir = Some(base);
        }
        let file_name = candidate
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("image.png");
        Ok(format!("assets/{file_name}"))
    }

    /// Open a native image picker for the Background Studio modal, copy the
    /// chosen image into `assets/`, and set the relative path in the modal.
    fn browse_background_image(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let picked = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "svg", "gif", "webp"])
            .set_title("Choose background image")
            .pick_file();
        let Some(source) = picked else {
            return;
        };
        match self.copy_image_into_assets(&source) {
            | Ok(relative) => {
                self.handle_message(
                    Message::Background(BackgroundEdit::SetImagePath(relative)),
                    cx,
                );
            },
            | Err(err) => {
                self.show_toast(&format!("Image import failed: {err}"));
                cx.notify();
            },
        }
    }

    fn process_task(
        &mut self,
        task: Task<Message>,
        cx: &mut Context<Self>,
    ) {
        match task {
            | Task::None => {},
            | Task::Batch(tasks) => {
                for task in tasks {
                    self.process_task(task, cx);
                }
            },
            | Task::Message(msg) => self.handle_message(msg, cx),
            | Task::Background(job) => {
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let msg = job();
                    let _ = tx.send(msg);
                });
                let weak = cx.entity().downgrade();
                cx.spawn(async move |_weak, cx| {
                    loop {
                        match rx.try_recv() {
                            | Ok(msg) => {
                                let _ = weak.update(cx, |view, cx| {
                                    view.handle_message(msg, cx);
                                });
                                break;
                            },
                            | Err(mpsc::TryRecvError::Empty) => {
                                cx.background_executor()
                                    .timer(Duration::from_millis(20))
                                    .await;
                            },
                            | Err(mpsc::TryRecvError::Disconnected) => break,
                        }
                    }
                })
                .detach();
            },
            | Task::CloseWindow(id) => {
                if id == self.window_id {
                    self.pending_close = true;
                }
            },
            | Task::Exit => {
                cx.quit();
            },
            | Task::Focus(id) => {
                self.pending_focus = Some(id);
            },
            | Task::ScrollTo { id, y } => {
                self.pending_scroll = Some((id, y));
            },
        }
    }

    fn ensure_input(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(state) = self.inputs.get(key) {
            return state.clone();
        }
        let state = cx.new(|cx| InputState::new(window, cx));
        let key_owned = key.to_string();
        let sub = cx.subscribe(&state, move |this, entity, ev: &InputEvent, cx| {
            let key = key_owned.clone();
            match ev {
                | InputEvent::Change => {
                    let value = entity.read(cx).value().to_string();
                    this.on_input_changed(&key, value, cx);
                },
                | InputEvent::PressEnter { .. } => {
                    this.on_input_enter(&key, cx);
                },
                | _ => {},
            }
        });
        self.subscriptions.push(sub);
        self.inputs.insert(key.to_string(), state.clone());
        state
    }

    fn ensure_textarea(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        if let Some(state) = self.textareas.get(key) {
            return state.clone();
        }
        let state = cx.new(|cx| TextareaState::new(window, cx));
        let key_owned = key.to_string();
        let sub = cx.subscribe(&state, move |this, entity, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let key = key_owned.clone();
                let value = entity.read(cx).value().to_string();
                this.on_textarea_changed(&key, value, cx);
            }
        });
        self.subscriptions.push(sub);
        self.textareas.insert(key.to_string(), state.clone());
        state
    }

    fn ensure_modal_inputs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(modal) = self.app.active_modal.clone() {
            let tag = modal_tag(&modal);
            if tag != self.last_modal_key {
                self.last_modal_key = tag;
                // Clear search / palette fields when the modal opens.
                if let ActiveModal::CommandPalette { query, .. } = &modal {
                    if let Some(state) = self.inputs.get("palette_query") {
                        let q = query.clone();
                        state.update(cx, |s, cx| s.set_value(q, window, cx));
                    }
                }
            }
            for key in modal_input_keys(&modal) {
                self.ensure_input(&key, window, cx);
            }
            for key in modal_textarea_keys(&modal) {
                self.ensure_textarea(&key, window, cx);
            }
        }
        if self.app.color_picker.is_some() {
            self.ensure_input("cp_hex", window, cx);
            self.ensure_input("cp_alpha", window, cx);
        }
    }

    fn ensure_search_inputs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.app.search_state.is_visible {
            self.ensure_input("search_query", window, cx);
            self.ensure_input("replace_query", window, cx);
        }
    }

    fn sync_inputs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Core editors
        let source_expected = self.app.source_content.text();
        self.source_editor.update(cx, |state, cx| {
            if state.value().as_ref() != source_expected {
                state.set_value(source_expected, window, cx);
            }
        });
        let focus_expected = self.app.focus_slide_content.text();
        self.focus_editor.update(cx, |state, cx| {
            if state.value().as_ref() != focus_expected {
                state.set_value(focus_expected, window, cx);
            }
        });
        let in_place_expected = self.app.in_place_content.text();
        self.in_place_editor.update(cx, |state, cx| {
            if state.value().as_ref() != in_place_expected {
                state.set_value(in_place_expected, window, cx);
            }
        });
        let active_block_expected = self.app.active_block_content.text();
        self.active_block_editor.update(cx, |state, cx| {
            if state.value().as_ref() != active_block_expected {
                state.set_value(active_block_expected, window, cx);
            }
        });
        let sidebar_expected = self.app.sidebar_search_query.clone();
        self.sidebar_search.update(cx, |state, cx| {
            if state.value().as_ref() != sidebar_expected {
                state.set_value(sidebar_expected, window, cx);
            }
        });

        // Search & replace inputs
        let search_expected = self.app.search_state.search_query.clone();
        if let Some(state) = self.inputs.get("search_query").cloned() {
            let current = state.read(cx).value().to_string();
            if current != search_expected {
                state.update(cx, |s, cx| s.set_value(search_expected, window, cx));
            }
        }
        let replace_expected = self.app.search_state.replace_query.clone();
        if let Some(state) = self.inputs.get("replace_query").cloned() {
            let current = state.read(cx).value().to_string();
            if current != replace_expected {
                state.update(cx, |s, cx| s.set_value(replace_expected, window, cx));
            }
        }

        // Modal inputs
        let input_keys: Vec<String> = self.inputs.keys().cloned().collect();
        for key in input_keys {
            if let Some(expected_f32) = self.expected_modal_input_f32(&key) {
                if let Some(state) = self.inputs.get(&key).cloned() {
                    let current = state.read(cx).value().to_string();
                    let matches = current
                        .trim()
                        .parse::<f32>()
                        .map(|v| (v - expected_f32).abs() < 0.001)
                        .unwrap_or(false);
                    if !matches {
                        let text = format!("{expected_f32}");
                        state.update(cx, |s, cx| s.set_value(text, window, cx));
                    }
                }
                continue;
            }
            let Some(expected) = self.expected_modal_input(&key) else {
                continue;
            };
            if let Some(state) = self.inputs.get(&key).cloned() {
                let current = state.read(cx).value().to_string();
                if current != expected {
                    state.update(cx, |s, cx| s.set_value(expected, window, cx));
                }
            }
        }

        let textarea_keys: Vec<String> = self.textareas.keys().cloned().collect();
        for key in textarea_keys {
            let Some(expected) = self.expected_modal_textarea(&key) else {
                continue;
            };
            if let Some(state) = self.textareas.get(&key).cloned() {
                let current = state.read(cx).value().to_string();
                if current != expected {
                    state.update(cx, |s, cx| s.set_value(expected, window, cx));
                }
            }
        }
    }

    fn expected_modal_input(
        &self,
        key: &str,
    ) -> Option<String> {
        if key == "cp_hex" {
            return self.app.color_picker.as_ref().map(|p| p.color.hex.clone());
        }
        let app = &self.app;
        match app.active_modal.as_ref()? {
            | ActiveModal::Export => {
                match key {
                    | "export_path" => Some(app.export_path.clone()),
                    | "export_custom_range" => Some(app.export_custom_range.clone()),
                    | "export_passphrase" => Some(app.export_passphrase.clone()),
                    | "export_custom_mnemonic" => Some(app.export_custom_mnemonic.clone()),
                    | "export_piv_pin" => Some(app.export_piv_pin.clone()),
                    | _ => None,
                }
            },
            | ActiveModal::Open => {
                match key {
                    | "open_path" => Some(app.open_path.clone()),
                    | _ => None,
                }
            },
            | ActiveModal::FontSelector { search_query, .. } => {
                match key {
                    | "font_search" => Some(search_query.clone()),
                    | _ => None,
                }
            },
            | ActiveModal::HeaderFooter {
                header_left,
                header_right,
                footer_left,
                footer_right_custom,
                ..
            } => {
                match key {
                    | "header_left" => Some(header_left.clone()),
                    | "header_right" => Some(header_right.clone()),
                    | "footer_left" => Some(footer_left.clone()),
                    | "footer_right_custom" => Some(footer_right_custom.clone()),
                    | _ => None,
                }
            },
            | ActiveModal::CommandPalette { query, .. } => {
                match key {
                    | "palette_query" => Some(query.clone()),
                    | _ => None,
                }
            },
            | ActiveModal::ComplexElement(modal) => expected_complex_input(&modal.state, key),
            | ActiveModal::Background(state) => expected_background_input(&state.spec, key),
            | _ => None,
        }
    }

    fn expected_modal_input_f32(
        &self,
        key: &str,
    ) -> Option<f32> {
        if key == "cp_alpha" {
            return self
                .app
                .color_picker
                .as_ref()
                .map(|p| f32::from(p.color.alpha));
        }
        match self.app.active_modal.as_ref()? {
            | ActiveModal::ComplexElement(modal) => {
                let ComplexModalState::Chart { items, .. } = &modal.state else {
                    return None;
                };
                let idx = key.strip_prefix("chart_item_value_")?;
                let idx: usize = idx.parse().ok()?;
                items.get(idx).map(|(_, v)| *v)
            },
            | ActiveModal::Background(state) => expected_background_input_f32(&state.spec, key),
            | _ => None,
        }
    }

    fn expected_modal_textarea(
        &self,
        key: &str,
    ) -> Option<String> {
        let ActiveModal::ComplexElement(modal) = self.app.active_modal.as_ref()? else {
            return None;
        };
        expected_complex_textarea(&modal.state, key)
    }

    fn on_input_changed(
        &mut self,
        key: &str,
        value: String,
        cx: &mut Context<Self>,
    ) {
        if key == "cp_hex" {
            self.handle_message(Message::ColorPicker(ColorPickerEdit::SetHex(value)), cx);
            return;
        }
        if key == "cp_alpha" {
            if let Ok(v) = value.trim().parse::<f32>() {
                self.handle_message(
                    Message::ColorPicker(ColorPickerEdit::SetAlpha(
                        v.round().clamp(0.0, 100.0) as u8
                    )),
                    cx,
                );
            }
            return;
        }
        if let Some(msg) = background_input_message(key, &value) {
            self.handle_message(msg, cx);
            return;
        }
        let msg = if let Some(rest) = key.strip_prefix("tbl_header_") {
            rest.parse::<usize>().ok().map(|col| {
                Message::ModalTableUpdateHeaderCell {
                    col,
                    val: value.clone(),
                }
            })
        } else if let Some(rest) = key.strip_prefix("tbl_") {
            rest.split_once('_').and_then(|(r, c)| {
                Some(Message::ModalTableUpdateCell {
                    row: r.parse().ok()?,
                    col: c.parse().ok()?,
                    val: value.clone(),
                })
            })
        } else if let Some(rest) = key.strip_prefix("chart_item_label_") {
            rest.parse::<usize>().ok().map(|idx| {
                Message::ModalChartUpdateItemLabel {
                    idx,
                    label: value.clone(),
                }
            })
        } else if let Some(rest) = key.strip_prefix("chart_item_value_") {
            rest.parse::<usize>().ok().and_then(|idx| {
                value
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .map(|val| Message::ModalChartUpdateItemValue { idx, val })
            })
        } else if let Some(rest) = key.strip_prefix("title_extra_key_") {
            rest.parse::<usize>()
                .ok()
                .map(|idx| Message::ModalTitleSlideUpdateExtraKey(idx, value.clone()))
        } else if let Some(rest) = key.strip_prefix("title_extra_val_") {
            rest.parse::<usize>()
                .ok()
                .map(|idx| Message::ModalTitleSlideUpdateExtraVal(idx, value.clone()))
        } else {
            match key {
                | "export_path" => Some(Message::ExportPathChanged(value)),
                | "export_custom_range" => Some(Message::ExportCustomRangeChanged(value)),
                | "export_passphrase" => Some(Message::ExportPassphraseChanged(value)),
                | "export_custom_mnemonic" => Some(Message::ExportCustomMnemonicChanged(value)),
                | "export_piv_pin" => Some(Message::ExportPivPinChanged(value)),
                | "open_path" => Some(Message::OpenPathChanged(value)),
                | "font_search" => Some(Message::FontSearchQueryChanged(value)),
                | "header_left" => Some(Message::HeaderLeftChanged(value)),
                | "header_right" => Some(Message::HeaderRightChanged(value)),
                | "footer_left" => Some(Message::FooterLeftChanged(value)),
                | "footer_right_custom" => Some(Message::FooterRightCustomChanged(value)),
                | "palette_query" => Some(Message::CommandPaletteQueryChanged(value)),
                | "tbl_colspec" => Some(Message::ModalTableUpdateColSpec(value)),
                | "chart_title" => Some(Message::ModalChartUpdateTitle(value)),
                | "chart_unit" => Some(Message::ModalChartUpdateUnit(value)),
                | "chart_prefix" => Some(Message::ModalChartUpdatePrefix(value)),
                | "chart_source" => Some(Message::ModalChartUpdateSource(value)),
                | "chart_sql" => Some(Message::ModalChartUpdateSql(value)),
                | "chart_dsl" => Some(Message::ModalChartUpdateDsl(value)),
                | "chart_format" => Some(Message::ModalChartUpdateFormat(value)),
                | "callout_title" => Some(Message::ModalCalloutUpdateTitle(value)),
                | "callout_stroke" => Some(Message::ModalCalloutUpdateStrokeColor(value)),
                | "box_fill" => Some(Message::ModalBoxSetFill(value)),
                | "box_stroke" => Some(Message::ModalBoxSetStroke(value)),
                | "box_radius" => Some(Message::ModalBoxSetRadius(value)),
                | "box_inset" => Some(Message::ModalBoxSetInset(value)),
                | "box_width" => Some(Message::ModalBoxSetWidth(value)),
                | "link_url" => Some(Message::ModalLinkUpdateUrl(value)),
                | "link_label" => Some(Message::ModalLinkUpdateLabel(value)),
                | "title_title" => Some(Message::ModalTitleSlideUpdateTitle(value)),
                | "title_subtitle" => Some(Message::ModalTitleSlideUpdateSubtitle(value)),
                | "title_author" => Some(Message::ModalTitleSlideUpdateAuthor(value)),
                | "title_date" => Some(Message::ModalTitleSlideUpdateDate(value)),
                | "title_version" => Some(Message::ModalTitleSlideUpdateVersion(value)),
                | "title_institution" => Some(Message::ModalTitleSlideUpdateInstitution(value)),
                | "badge_label" => Some(Message::ModalBadgeUpdateLabel(value)),
                | "badge_fill" => Some(Message::ModalBadgeSetFill(value)),
                | "badge_text_color" => Some(Message::ModalBadgeSetTextColor(value)),
                | "video_source" => Some(Message::ModalVideoUpdateSource(value)),
                | "video_caption" => Some(Message::ModalVideoUpdateCaption(value)),
                | "video_duration" => Some(Message::ModalVideoUpdateDuration(value)),
                | "video_width" => Some(Message::ModalVideoSetWidth(value)),
                | "audio_source" => Some(Message::ModalAudioUpdateSource(value)),
                | "audio_title" => Some(Message::ModalAudioUpdateTitle(value)),
                | "audio_artist" => Some(Message::ModalAudioUpdateArtist(value)),
                | "audio_width" => Some(Message::ModalAudioSetWidth(value)),
                | "search_query" => Some(Message::SearchQueryChanged(value)),
                | "replace_query" => Some(Message::ReplaceQueryChanged(value)),
                | _ => None,
            }
        };
        if let Some(msg) = msg {
            self.handle_message(msg, cx);
        }
    }

    fn on_input_enter(
        &mut self,
        key: &str,
        cx: &mut Context<Self>,
    ) {
        let msg = match key {
            | "palette_query" => Some(Message::CommandPaletteExecute),
            | "search_query" => Some(Message::FindNextMatch),
            | "open_path" => Some(Message::ExecuteOpen),
            | "export_path" => Some(Message::ExecuteExport),
            | _ => None,
        };
        if let Some(msg) = msg {
            self.handle_message(msg, cx);
        }
    }

    fn on_textarea_changed(
        &mut self,
        key: &str,
        value: String,
        cx: &mut Context<Self>,
    ) {
        let action = crate::ui::text::TextAction::ReplaceAll(value);
        let msg = if let Some(rest) = key.strip_prefix("grid_col_") {
            rest.parse::<usize>()
                .ok()
                .map(|idx| Message::ModalGridEditorAction { idx, action })
        } else {
            match key {
                | "callout_body" => Some(Message::ModalCalloutEditorAction(action)),
                | "box_content" => Some(Message::ModalBoxEditorAction(action)),
                | "title_body" => Some(Message::ModalTitleSlideEditorAction(action)),
                | _ => None,
            }
        };
        if let Some(msg) = msg {
            self.handle_message(msg, cx);
        }
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = if let Some(ch) = single_char_key(&keystroke.key) {
            Key::Character(ch)
        } else {
            match keystroke.key.to_ascii_lowercase().as_str() {
                | "escape" => Key::Named(NamedKey::Escape),
                | "enter" => Key::Named(NamedKey::Enter),
                | "tab" => Key::Named(NamedKey::Tab),
                | "space" => Key::Named(NamedKey::Space),
                | "up" => Key::Named(NamedKey::ArrowUp),
                | "down" => Key::Named(NamedKey::ArrowDown),
                | "left" => Key::Named(NamedKey::ArrowLeft),
                | "right" => Key::Named(NamedKey::ArrowRight),
                | "home" => Key::Named(NamedKey::Home),
                | "end" => Key::Named(NamedKey::End),
                | "f1" => Key::Named(NamedKey::F1),
                | "f5" => Key::Named(NamedKey::F5),
                | "f11" => Key::Named(NamedKey::F11),
                | "backspace" => Key::Named(NamedKey::Backspace),
                | "delete" => Key::Named(NamedKey::Delete),
                | other => Key::Character(other.to_string()),
            }
        };
        let modifiers = Modifiers {
            control: keystroke.modifiers.control,
            shift: keystroke.modifiers.shift,
            alt: keystroke.modifiers.alt,
            command: keystroke.modifiers.platform,
        };
        // Command palette navigation while palette is open.
        if let Some(ActiveModal::CommandPalette {
            ref mut selected_idx,
            ref query,
        }) = self.app.active_modal
        {
            match &key {
                | Key::Named(NamedKey::ArrowDown) => {
                    *selected_idx += 1;
                    cx.notify();
                    return;
                },
                | Key::Named(NamedKey::ArrowUp) => {
                    *selected_idx = selected_idx.saturating_sub(1);
                    cx.notify();
                    return;
                },
                | Key::Named(NamedKey::Enter) => {
                    let _ = query;
                    self.handle_message(Message::CommandPaletteExecute, cx);
                    return;
                },
                | _ => {},
            }
        }
        // Search bar Enter shortcut.
        if self.app.search_state.is_visible && matches!(key, Key::Named(NamedKey::Enter)) {
            self.handle_message(Message::FindNextMatch, cx);
            return;
        }
        let global = GlobalEvent::KeyPressed { key, modifiers };
        if let Some(msg) = handle_global_drag_event(global, (), self.window_id) {
            self.handle_message(msg, cx);
        }
    }

    fn apply_pending_scroll(&mut self) {
        if let Some((id, _y)) = self.pending_scroll.take() {
            if id == "sidebar_scrollable" {
                self.sidebar_scroll
                    .scroll_to_item(self.app.active_slide.min(200));
            } else if id == "live_preview_scrollable" {
                self.preview_scroll
                    .scroll_to_top_of_item(self.app.active_slide.min(200));
            }
        }
    }

    fn apply_pending_focus(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.pending_focus.take() else {
            return;
        };
        match id.as_str() {
            | "source_mode_editor" => {
                self.source_editor
                    .update(cx, |state, cx| state.focus(window, cx));
            },
            | "focus_mode_editor" => {
                self.focus_editor
                    .update(cx, |state, cx| state.focus(window, cx));
            },
            | "active_block_editor" => {
                self.active_block_editor
                    .update(cx, |state, cx| state.focus(window, cx));
            },
            | "floating_search_input" => {
                if let Some(state) = self.inputs.get("search_query").cloned() {
                    state.update(cx, |state, cx| state.focus(window, cx));
                }
            },
            | _ => {},
        }
    }

    fn make_dispatcher(
        &self,
        cx: &mut Context<Self>,
    ) -> Dispatcher {
        let weak = cx.entity().downgrade();
        Dispatcher::new(move |msg, _window, cx| {
            let _ = weak.update(cx, |view, cx| {
                view.handle_message(msg, cx);
            });
        })
    }
}

fn single_char_key(key: &str) -> Option<String> {
    if key.chars().count() == 1 {
        Some(key.to_string())
    } else {
        None
    }
}

fn modal_tag(modal: &ActiveModal) -> String {
    match modal {
        | ActiveModal::Export => "export".to_string(),
        | ActiveModal::Open => "open".to_string(),
        | ActiveModal::ErrorDetails(_) => "error".to_string(),
        | ActiveModal::ComplexElement(modal) => {
            format!("complex:{}:{}", modal.block_id, modal.callee)
        },
        | ActiveModal::SlideTransition { slide_idx, .. } => format!("transition:{slide_idx}"),
        | ActiveModal::ElementTransition {
            slide_idx, block_idx, ..
        } => format!("element-transition:{slide_idx}:{block_idx}"),
        | ActiveModal::MoveBlockToSlide {
            from_slide_idx,
            block_idx,
            ..
        } => format!("move:{from_slide_idx}:{block_idx}"),
        | ActiveModal::SlideContextMenu { slide_idx, .. } => format!("ctx-slide:{slide_idx}"),
        | ActiveModal::BlockContextMenu {
            slide_idx, block_idx, ..
        } => format!("ctx-block:{slide_idx}:{block_idx}"),
        | ActiveModal::FontSelector { .. } => "font".to_string(),
        | ActiveModal::HeaderFooter { .. } => "hf".to_string(),
        | ActiveModal::TemplateLibrary => "templates".to_string(),
        | ActiveModal::PresentationHealth(..) => "health".to_string(),
        | ActiveModal::CommandPalette { .. } => "palette".to_string(),
        | ActiveModal::RecoveryDraft { .. } => "recovery".to_string(),
        | ActiveModal::Cheatsheet => "cheatsheet".to_string(),
        | ActiveModal::GeneratedMnemonic(_) => "mnemonic".to_string(),
        | ActiveModal::UnsavedChangesConfirm { .. } => "unsaved".to_string(),
        | ActiveModal::Background(_) => "background".to_string(),
    }
}

fn expected_background_input(
    spec: &crate::model::background::BackgroundSpec,
    key: &str,
) -> Option<String> {
    if key == "bg_image_path" {
        return Some(spec.image_path.clone());
    }
    let field = key.strip_prefix("bg_hex_")?;
    let field = match field {
        | "solid" => BackgroundColorField::Solid,
        | "start" => BackgroundColorField::GradientStart,
        | "mid" => BackgroundColorField::GradientMid,
        | "end" => BackgroundColorField::GradientEnd,
        | "stroke" => BackgroundColorField::Stroke,
        | _ => return None,
    };
    Some(spec.color(field).hex.clone())
}

fn expected_background_input_f32(
    spec: &crate::model::background::BackgroundSpec,
    key: &str,
) -> Option<f32> {
    match key {
        | "bg_angle" => Some(spec.angle_deg),
        | "bg_radial_x" => Some(f32::from(spec.radial_x)),
        | "bg_radial_y" => Some(f32::from(spec.radial_y)),
        | "bg_mid_pos" => Some(f32::from(spec.grad_mid_pos)),
        | "bg_inset" => Some(spec.inset_pt),
        | "bg_radius" => Some(spec.radius_pt),
        | "bg_stroke_w" => Some(spec.stroke_width_pt),
        | _ => {
            let field = key.strip_prefix("bg_alpha_")?;
            let field = match field {
                | "solid" => BackgroundColorField::Solid,
                | "start" => BackgroundColorField::GradientStart,
                | "mid" => BackgroundColorField::GradientMid,
                | "end" => BackgroundColorField::GradientEnd,
                | "stroke" => BackgroundColorField::Stroke,
                | _ => return None,
            };
            Some(f32::from(spec.color(field).alpha))
        },
    }
}

fn background_input_message(
    key: &str,
    value: &str,
) -> Option<Message> {
    let edit = match key {
        | "bg_image_path" => BackgroundEdit::SetImagePath(value.to_string()),
        | "bg_angle" => BackgroundEdit::SetAngle(value.trim().parse::<f32>().ok()?),
        | "bg_radial_x" => {
            BackgroundEdit::SetRadialX(
                value.trim().parse::<f32>().ok()?.round().clamp(0.0, 100.0) as u8
            )
        },
        | "bg_radial_y" => {
            BackgroundEdit::SetRadialY(
                value.trim().parse::<f32>().ok()?.round().clamp(0.0, 100.0) as u8
            )
        },
        | "bg_mid_pos" => {
            BackgroundEdit::SetMidPos(
                value.trim().parse::<f32>().ok()?.round().clamp(0.0, 100.0) as u8
            )
        },
        | "bg_inset" => BackgroundEdit::SetInset(value.trim().parse::<f32>().ok()?),
        | "bg_radius" => BackgroundEdit::SetRadius(value.trim().parse::<f32>().ok()?),
        | "bg_stroke_w" => BackgroundEdit::SetStrokeWidth(value.trim().parse::<f32>().ok()?),
        | _ => {
            if let Some(field) = key.strip_prefix("bg_hex_") {
                let field = match field {
                    | "solid" => BackgroundColorField::Solid,
                    | "start" => BackgroundColorField::GradientStart,
                    | "mid" => BackgroundColorField::GradientMid,
                    | "end" => BackgroundColorField::GradientEnd,
                    | "stroke" => BackgroundColorField::Stroke,
                    | _ => return None,
                };
                BackgroundEdit::SetHex(field, value.to_string())
            } else if let Some(field) = key.strip_prefix("bg_alpha_") {
                let field = match field {
                    | "solid" => BackgroundColorField::Solid,
                    | "start" => BackgroundColorField::GradientStart,
                    | "mid" => BackgroundColorField::GradientMid,
                    | "end" => BackgroundColorField::GradientEnd,
                    | "stroke" => BackgroundColorField::Stroke,
                    | _ => return None,
                };
                BackgroundEdit::SetAlpha(
                    field,
                    value.trim().parse::<f32>().ok()?.round().clamp(0.0, 100.0) as u8,
                )
            } else {
                return None;
            }
        },
    };
    Some(Message::Background(edit))
}

fn expected_complex_input(
    state: &ComplexModalState,
    key: &str,
) -> Option<String> {
    match state {
        | ComplexModalState::Table {
            col_spec,
            header_cells,
            rows,
            ..
        } => {
            if key == "tbl_colspec" {
                return Some(col_spec.clone());
            }
            if let Some(rest) = key.strip_prefix("tbl_header_") {
                let col: usize = rest.parse().ok()?;
                return header_cells.get(col).cloned();
            }
            if let Some(rest) = key.strip_prefix("tbl_") {
                let (r, c) = rest.split_once('_')?;
                let r: usize = r.parse().ok()?;
                let c: usize = c.parse().ok()?;
                return rows.get(r).and_then(|row| row.get(c)).cloned();
            }
            None
        },
        | ComplexModalState::Chart {
            title,
            source,
            sql,
            dsl,
            format,
            unit,
            prefix,
            height,
            items,
            ..
        } => {
            if let Some(rest) = key.strip_prefix("chart_item_label_") {
                let idx: usize = rest.parse().ok()?;
                return items.get(idx).map(|(l, _)| l.clone());
            }
            match key {
                | "chart_title" => Some(title.clone()),
                | "chart_source" => Some(source.clone()),
                | "chart_sql" => Some(sql.clone()),
                | "chart_dsl" => Some(dsl.clone()),
                | "chart_format" => Some(format.clone()),
                | "chart_unit" => Some(unit.clone()),
                | "chart_prefix" => Some(prefix.clone()),
                | "chart_height" => Some(height.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::Callout {
            title, stroke_color, ..
        } => {
            match key {
                | "callout_title" => Some(title.clone()),
                | "callout_stroke" => Some(stroke_color.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::BoxBlock {
            fill,
            stroke,
            radius,
            inset,
            width,
            ..
        } => {
            match key {
                | "box_fill" => Some(fill.clone()),
                | "box_stroke" => Some(stroke.clone()),
                | "box_radius" => Some(radius.clone()),
                | "box_inset" => Some(inset.clone()),
                | "box_width" => Some(width.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::Link { url, label } => {
            match key {
                | "link_url" => Some(url.clone()),
                | "link_label" => Some(label.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::TitleSlide {
            title,
            subtitle,
            author,
            date,
            version,
            institution,
            extra_args,
            ..
        } => {
            if let Some(rest) = key.strip_prefix("title_extra_key_") {
                let idx: usize = rest.parse().ok()?;
                return extra_args.get(idx).map(|(k, _)| k.clone());
            }
            if let Some(rest) = key.strip_prefix("title_extra_val_") {
                let idx: usize = rest.parse().ok()?;
                return extra_args.get(idx).map(|(_, v)| v.clone());
            }
            match key {
                | "title_title" => Some(title.clone()),
                | "title_subtitle" => Some(subtitle.clone()),
                | "title_author" => Some(author.clone()),
                | "title_date" => Some(date.clone()),
                | "title_version" => Some(version.clone()),
                | "title_institution" => Some(institution.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::Badge {
            label,
            fill,
            text_color,
        } => {
            match key {
                | "badge_label" => Some(label.clone()),
                | "badge_fill" => Some(fill.clone()),
                | "badge_text_color" => Some(text_color.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::Video {
            source,
            caption,
            duration,
            width,
            ..
        } => {
            match key {
                | "video_source" => Some(source.clone()),
                | "video_caption" => Some(caption.clone()),
                | "video_duration" => Some(duration.clone()),
                | "video_width" => Some(width.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::Audio {
            source,
            title,
            artist,
            width,
            ..
        } => {
            match key {
                | "audio_source" => Some(source.clone()),
                | "audio_title" => Some(title.clone()),
                | "audio_artist" => Some(artist.clone()),
                | "audio_width" => Some(width.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::Grid { .. } => None,
    }
}

fn expected_complex_textarea(
    state: &ComplexModalState,
    key: &str,
) -> Option<String> {
    match state {
        | ComplexModalState::Grid { columns, .. } => {
            let rest = key.strip_prefix("grid_col_")?;
            let idx: usize = rest.parse().ok()?;
            columns.get(idx).cloned()
        },
        | ComplexModalState::Callout { body, .. } => {
            match key {
                | "callout_body" => Some(body.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::BoxBlock { content, .. } => {
            match key {
                | "box_content" => Some(content.clone()),
                | _ => None,
            }
        },
        | ComplexModalState::TitleSlide { body, .. } => {
            match key {
                | "title_body" => Some(body.clone()),
                | _ => None,
            }
        },
        | _ => None,
    }
}

impl gpui::Focusable for EditorView {
    fn focus_handle(
        &self,
        _cx: &App,
    ) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for EditorView {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Sync window size into the state machine.
        let viewport = window.viewport_size();
        let vw: f32 = viewport.width.into();
        let vh: f32 = viewport.height.into();
        if (self.app.window_size.width - vw).abs() > 0.5
            || (self.app.window_size.height - vh).abs() > 0.5
        {
            self.app.window_size = Size::new(vw, vh);
        }

        // Sync theme.
        if self.app.theme != self.last_theme {
            self.last_theme = self.app.theme;
            sync_component_theme(self.app.theme, cx);
            let factory = typst_highlighter_factory(self.app.theme.is_dark());
            self.source_editor.update(cx, |state, cx| {
                state.set_highlighter_factory(factory.clone(), cx);
                state.set_highlighter("typst", cx);
            });
            let factory = typst_highlighter_factory(self.app.theme.is_dark());
            self.focus_editor.update(cx, |state, cx| {
                state.set_highlighter_factory(factory, cx);
                state.set_highlighter("typst", cx);
            });
        }

        // Window title.
        let title = format!(
            "{}{} - Slide Editor ({})",
            if self.app.doc.is_dirty {
                "* "
            } else {
                ""
            },
            self.app.doc.title,
            self.app.doc.format.label()
        );
        if title != self.last_title {
            self.last_title = title.clone();
            window.set_window_title(&title);
        }

        // Handle deferred close.
        if self.pending_close {
            self.pending_close = false;
            window.defer(cx, |window, _| {
                window.remove_window();
            });
        }

        // Prepare modal inputs and sync values.
        self.ensure_modal_inputs(window, cx);
        self.ensure_search_inputs(window, cx);
        self.sync_inputs(window, cx);
        self.apply_pending_scroll();
        self.apply_pending_focus(window, cx);

        let theme = self.app.theme;
        let dispatch = self.make_dispatcher(cx);
        let has_editable_source = self.app.doc.has_editable_source();
        let window_width = self.app.window_size.width;
        let show_inspector = self.app.inspector_visible
            && self.app.mode == EditorMode::LivePreview
            && has_editable_source
            && window_width >= 960.0;

        let toolbar = render_toolbar(
            ToolbarProps {
                theme,
                title: &self.app.doc.title,
                format: self.app.doc.format,
                is_dirty: self.app.doc.is_dirty,
                mode: self.app.mode,
                sidebar_visible: self.app.sidebar_visible,
                inspector_visible: self.app.inspector_visible,
                can_undo: !self.app.undo_stack.is_empty(),
                can_redo: !self.app.redo_stack.is_empty(),
                window_width,
                has_editable_source,
            },
            &dispatch,
        );

        let formatting_bar = if has_editable_source {
            Some(render_formatting_bar(
                theme,
                self.app.active_slide,
                window_width,
                &dispatch,
            ))
        } else {
            None
        };

        let available_width = (window_width
            - if self.app.sidebar_visible {
                258.0
            } else {
                0.0
            }
            - if show_inspector { 304.0 } else { 0.0 }
            - 32.0)
            .max(360.0);

        let main_view: AnyElement = match self.app.mode {
            | EditorMode::LivePreview => {
                crate::ui::views::live_preview::render_live_preview(
                    &self.app,
                    &dispatch,
                    &self.preview_scroll,
                    &self.in_place_editor,
                    &self.active_block_editor,
                    available_width,
                )
            },
            | EditorMode::FocusMode => {
                crate::ui::views::focus_mode::render_focus_mode(
                    &self.app,
                    &dispatch,
                    &self.focus_editor,
                )
            },
            | EditorMode::SourceMode => {
                crate::ui::views::source_mode::render_source_mode(
                    &self.app,
                    &dispatch,
                    &self.source_editor,
                )
            },
        };

        let mut center_row = div()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .flex()
            .flex_row();
        if self.app.sidebar_visible {
            center_row = center_row.child(crate::ui::sidebar::render_sidebar(
                &self.app,
                &self.sidebar_search,
                &self.sidebar_scroll,
                &dispatch,
            ));
        }
        center_row = center_row.child(main_view);
        if show_inspector {
            center_row =
                center_row.child(crate::ui::inspector::render_inspector(&self.app, &dispatch));
        }

        let statusbar = crate::ui::statusbar::render_statusbar(
            crate::ui::statusbar::StatusBarProps {
                theme,
                active_slide: self.app.active_slide,
                total_slides: self
                    .app
                    .doc
                    .total_slides()
                    .max(self.app.engine.slides.len())
                    .max(1),
                format: self.app.doc.format,
                mode: self.app.mode,
                status: &self.app.compilation_status,
                chars: self.app.cached_char_count,
                words: self.app.cached_word_count,
                zoom_percent: self.app.zoom_percent,
                speaking_wpm: self.app.speaking_wpm,
                window_width,
                is_dirty: self.app.doc.is_dirty,
            },
            &dispatch,
        );

        // Keyboard / mouse event handlers
        let weak_keys = cx.entity().downgrade();
        let weak_mouse = cx.entity().downgrade();
        let weak_up = cx.entity().downgrade();
        let root_id = self.focus_handle.clone();

        let dirty_dot = if self.app.doc.is_dirty {
            Some(
                div()
                    .w(px(6.0))
                    .h(px(6.0))
                    .rounded(px(999.0))
                    .bg(theme.warning()),
            )
        } else {
            None
        };
        let titlebar = TitleBar::new()
            .bg(theme.titlebar_bg())
            .border_color(theme.border_subtle())
            .text_color(theme.text_primary())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(20.0))
                            .h(px(20.0))
                            .rounded(px(6.0))
                            .bg(theme.accent())
                            .text_color(gpui::rgb(0xffffff))
                            .child(Icon::new(IconName::Presentation).with_size(px(12.0))),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text_secondary())
                            .child("Cargo Slide"),
                    )
                    .child(div().w(px(1.0)).h(px(13.0)).bg(theme.border_color()))
                    .child(
                        div()
                            .min_w(px(0.0))
                            .max_w(px(360.0))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.0))
                            .text_color(theme.text_primary())
                            .child(if self.app.doc.title.trim().is_empty() {
                                "Untitled".to_string()
                            } else {
                                self.app.doc.title.clone()
                            }),
                    )
                    .when_some(dirty_dot, |this, dot| this.child(dot))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(theme.accent_soft())
                            .text_size(px(9.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.accent())
                            .child(match self.app.doc.format {
                                | crate::document::DocumentFormat::Typst => "TYPST",
                                | crate::document::DocumentFormat::SlidePackage => "SLIDE",
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_muted())
                            .child(if self.app.doc.is_dirty {
                                "Unsaved changes"
                            } else {
                                "All changes saved"
                            }),
                    ),
            );

        let mut root = div()
            .id("editor-root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.bg_canvas())
            .text_color(theme.text_primary())
            .track_focus(&root_id)
            .on_key_down(move |event: &KeyDownEvent, _window, cx| {
                let _ = weak_keys.update(cx, |view, cx| {
                    view.handle_key_down(event, cx);
                });
            })
            .on_mouse_move(move |event, _window, cx| {
                let pos = Point::new(event.position.x.into(), event.position.y.into());
                let _ = weak_mouse.update(cx, |view, cx| {
                    if view.app.dragging_block.is_some() || view.app.dragging_spacing.is_some() {
                        view.handle_message(Message::GlobalCursorMoved(pos), cx);
                    }
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, _window, cx| {
                let _ = weak_up.update(cx, |view, cx| {
                    if view.app.dragging_block.is_some() || view.app.dragging_spacing.is_some() {
                        view.handle_message(Message::GlobalButtonReleased, cx);
                    }
                });
            })
            .child(titlebar)
            .child(toolbar);

        if let Some(fmt) = formatting_bar {
            root = root.child(fmt);
        }
        root = root.child(center_row).child(statusbar);

        // Search & replace overlay
        if self.app.search_state.is_visible {
            let modal_inputs = ModalInputs {
                inputs: &self.inputs,
                textareas: &self.textareas,
            };
            root = root.child(render_search_bar(&self.app, &modal_inputs, &dispatch));
        }

        // Toast
        if let Some((ref msg, ref at)) = self.toast {
            if at.elapsed().as_secs() < 3 {
                root = root.child(
                    div()
                        .absolute()
                        .bottom(px(42.0))
                        .left(px(0.0))
                        .right(px(0.0))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .rounded(px(999.0))
                                .bg(theme.bg_elevated())
                                .border_1()
                                .border_color(theme.border_active())
                                .px_4()
                                .py_1()
                                .text_size(px(11.5))
                                .text_color(theme.text_primary())
                                .child(msg.clone()),
                        ),
                );
            }
        }

        // Active modal overlay
        {
            let modal_inputs = ModalInputs {
                inputs: &self.inputs,
                textareas: &self.textareas,
            };
            if let Some(modal) = render_modal(&self.app, &modal_inputs, &dispatch) {
                root = root.child(modal);
            }
            if let Some(picker) = render_color_picker(&self.app, &modal_inputs, &dispatch) {
                root = root.child(picker);
            }
        }

        root
    }
}
