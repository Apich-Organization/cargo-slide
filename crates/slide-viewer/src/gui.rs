//! GPUI launcher dashboard for Slide Viewer.
//! Discover, preview, configure, and launch presentations with a polished
//! dark/light interface built on GPUI v0.3 and gpui-component v1.0.

#![allow(clippy::all, clippy::pedantic, clippy::nursery)]

use crate::SlideFileEntry;
use crate::installer::install_viewer_to_system;
use crate::installer::pick_presentation_file;
use crate::theme::ViewerTheme;
use gpui::AnyElement;
use gpui::App;
use gpui::AppContext as _;
use gpui::ClickEvent;
use gpui::Context;
use gpui::Div;
use gpui::ElementId;
use gpui::Entity;
use gpui::FocusHandle;
use gpui::Focusable as _;
use gpui::InteractiveElement as _;
use gpui::IntoElement;
use gpui::KeyDownEvent;
use gpui::MouseButton;
use gpui::ParentElement as _;
use gpui::Render;
use gpui::SharedString;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled;
use gpui::Subscription;
use gpui::Window;
use gpui::div;
use gpui::prelude::FluentBuilder as _;
use gpui::px;
use gpui::relative;
use gpui_component::Icon;
use gpui_component::Sizable as _;
use gpui_component::TitleBar;
use gpui_component::button::Button;
use gpui_component::button::ButtonVariants as _;
use gpui_component::checkbox::Checkbox;
use gpui_component::input::Input;
use gpui_component::input::InputEvent;
use gpui_component::input::InputState;
use gpui_kit_assets::IconName;
use slide_player::hud::HudTheme;
use std::path::PathBuf;
use std::time::Instant;

pub const AVAILABLE_ANIMATIONS: &[&str] = &[
    "fade",
    "zoom",
    "slide-left",
    "slide-right",
    "slide-up",
    "slide-down",
    "slide-fade",
    "wipe-left",
    "wipe-right",
    "wipe-diagonal",
    "iris",
    "glitch",
    "cube",
    "particles",
    "cut",
];

/// Presentation filter category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PresentationFilter {
    #[default]
    All,
    Packages,
    Typst,
    Favorites,
}

/// Presentation list sort order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PresentationSort {
    #[default]
    Name,
    SlideCount,
    FileSize,
}

/// Interactive GPUI launcher view.
pub struct ViewerLauncherView {
    pub presentations: Vec<SlideFileEntry>,
    pub selected_index: Option<usize>,
    pub search_query: String,
    pub filter: PresentationFilter,
    pub sort: PresentationSort,
    pub integrity_report: Option<(PathBuf, slide_core::package::PackageVerificationReport)>,
    pub theme: ViewerTheme,
    pub selected_animation: String,
    pub is_fullscreen: bool,
    pub hud_theme: HudTheme,
    pub toast_message: Option<(String, Instant)>,
    pub current_dir: PathBuf,
    pub is_custom_open_open: bool,
    pub custom_open_path: String,
    pub custom_open_animation: String,
    pub custom_open_fullscreen: bool,
    pub custom_open_hud_theme: HudTheme,
    pub is_help_modal_open: bool,
    pub search_input: Entity<InputState>,
    pub custom_path_input: Entity<InputState>,
    pub focus_handle: FocusHandle,
    pub pending_focus_custom: bool,
    pub last_theme: ViewerTheme,
    _subscriptions: Vec<Subscription>,
}

fn spawn_and_reap(cmd: &mut std::process::Command) -> std::io::Result<()> {
    let mut child = cmd.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn animation_index(current: &str) -> usize {
    AVAILABLE_ANIMATIONS
        .iter()
        .position(|a| *a == current)
        .unwrap_or(0)
}

impl ViewerLauncherView {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        default_animation: String,
        fullscreen: bool,
    ) -> Self {
        let presentations = crate::scan_local_presentations();
        let selected_index = if presentations.is_empty() {
            None
        } else {
            Some(0)
        };
        let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Search presentations by title, file, or path…")
        });
        let custom_path_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Path to .slide, .typ, project folder, or deck.json…")
        });

        let mut subscriptions = Vec::new();
        subscriptions.push(
            cx.subscribe(&search_input, |this, entity, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let q = entity.read(cx).value().to_string();
                    this.search_query = q;
                    let count = this.filtered_presentations().len();
                    this.selected_index = if count > 0 {
                        Some(this.selected_index.unwrap_or(0).min(count - 1))
                    } else {
                        None
                    };
                    cx.notify();
                }
            }),
        );
        subscriptions.push(cx.subscribe(
            &custom_path_input,
            |this, entity, ev: &InputEvent, cx| {
                match ev {
                    | InputEvent::Change => {
                        this.custom_open_path = entity.read(cx).value().to_string();
                    },
                    | InputEvent::PressEnter { .. } => {
                        this.execute_custom_open(this.custom_open_hud_theme, cx);
                    },
                    | _ => {},
                }
            },
        ));

        let view = Self {
            presentations,
            selected_index,
            search_query: String::new(),
            filter: PresentationFilter::All,
            sort: PresentationSort::Name,
            integrity_report: None,
            theme: ViewerTheme::Dark,
            selected_animation: default_animation.clone(),
            is_fullscreen: fullscreen,
            hud_theme: HudTheme::Dark,
            toast_message: None,
            current_dir,
            is_custom_open_open: false,
            custom_open_path: String::new(),
            custom_open_animation: default_animation,
            custom_open_fullscreen: fullscreen,
            custom_open_hud_theme: HudTheme::Dark,
            is_help_modal_open: false,
            search_input,
            custom_path_input,
            focus_handle: cx.focus_handle(),
            pending_focus_custom: false,
            last_theme: ViewerTheme::Dark,
            _subscriptions: subscriptions,
        };
        cx.focus_self(window);
        view
    }

    pub fn window_title(&self) -> &'static str {
        "Universal Presentation Launcher"
    }

    fn show_toast(
        &mut self,
        text: &str,
    ) {
        self.toast_message = Some((text.to_string(), Instant::now()));
    }

    pub fn filtered_presentations(&self) -> Vec<&SlideFileEntry> {
        let mut list: Vec<&SlideFileEntry> = self
            .presentations
            .iter()
            .filter(|p| {
                match self.filter {
                    | PresentationFilter::All => true,
                    | PresentationFilter::Packages => p.is_slide_pkg,
                    | PresentationFilter::Typst => !p.is_slide_pkg,
                    | PresentationFilter::Favorites => p.is_favorite,
                }
            })
            .filter(|p| {
                if self.search_query.trim().is_empty() {
                    true
                } else {
                    let q = self.search_query.trim().to_lowercase();
                    p.name.to_lowercase().contains(&q)
                        || p.title.to_lowercase().contains(&q)
                        || p.path.to_string_lossy().to_lowercase().contains(&q)
                }
            })
            .collect();

        match self.sort {
            | PresentationSort::Name => {
                list.sort_by(|a, b| {
                    b.is_favorite
                        .cmp(&a.is_favorite)
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            },
            | PresentationSort::SlideCount => {
                list.sort_by(|a, b| {
                    b.is_favorite
                        .cmp(&a.is_favorite)
                        .then_with(|| b.slides_count.cmp(&a.slides_count))
                });
            },
            | PresentationSort::FileSize => {
                list.sort_by(|a, b| {
                    let sz_a = std::fs::metadata(&a.path).map(|m| m.len()).unwrap_or(0);
                    let sz_b = std::fs::metadata(&b.path).map(|m| m.len()).unwrap_or(0);
                    b.is_favorite
                        .cmp(&a.is_favorite)
                        .then_with(|| sz_b.cmp(&sz_a))
                });
            },
        }

        list
    }

    pub fn launch_path_with_options(
        &mut self,
        path: PathBuf,
        hud_theme: HudTheme,
        animation: &str,
        fullscreen: bool,
    ) {
        let current_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("slide-viewer"));
        let mut cmd = std::process::Command::new(current_exe);
        cmd.arg(&path);
        cmd.arg("--animation").arg(animation);
        if fullscreen {
            cmd.arg("--fullscreen");
        }
        if hud_theme.is_light() {
            cmd.arg("--light");
        }
        match spawn_and_reap(&mut cmd) {
            | Ok(()) => {
                let theme_str = if hud_theme.is_light() {
                    "Light"
                } else {
                    "Dark"
                };
                self.show_toast(&format!(
                    "Launched in {} HUD: {}",
                    theme_str,
                    path.file_name().unwrap_or_default().to_string_lossy()
                ));
            },
            | Err(e) => {
                self.show_toast(&format!("Failed to launch presentation: {e}"));
            },
        }
    }

    pub fn launch_demo_with_theme(
        &mut self,
        hud_theme: HudTheme,
    ) {
        let current_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("slide-viewer"));
        let mut cmd = std::process::Command::new(current_exe);
        cmd.arg("--demo");
        cmd.arg("--animation").arg(&self.selected_animation);
        if self.is_fullscreen {
            cmd.arg("--fullscreen");
        }
        if hud_theme.is_light() {
            cmd.arg("--light");
        }
        match spawn_and_reap(&mut cmd) {
            | Ok(()) => {
                let theme_str = if hud_theme.is_light() {
                    "Light"
                } else {
                    "Dark"
                };
                self.show_toast(&format!("Launched Geek Demo showcase ({theme_str} HUD)"));
            },
            | Err(e) => {
                self.show_toast(&format!("Failed to launch demo: {e}"));
            },
        }
    }

    fn play_selected(
        &mut self,
        hud: HudTheme,
    ) {
        if let Some(idx) = self.selected_index
            && let Some(entry) = self.filtered_presentations().get(idx).copied()
        {
            let path = entry.path.clone();
            let anim = self.selected_animation.clone();
            let fs = self.is_fullscreen;
            self.launch_path_with_options(path, hud, &anim, fs);
        }
    }

    fn open_custom_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_custom_open_open = true;
        if self.custom_open_path.is_empty()
            && let Some(idx) = self.selected_index
            && let Some(entry) = self.filtered_presentations().get(idx).copied()
        {
            self.custom_open_path = entry.path.to_string_lossy().to_string();
            let path = self.custom_open_path.clone();
            self.custom_path_input
                .update(cx, |state, cx| state.set_value(path, window, cx));
        }
        self.pending_focus_custom = true;
        cx.notify();
    }

    fn execute_custom_open(
        &mut self,
        hud: HudTheme,
        cx: &mut Context<Self>,
    ) {
        let raw_path = PathBuf::from(self.custom_open_path.trim());
        match slide_core::compiler::resolve_presentation_target(&raw_path) {
            | Ok(resolved) => {
                self.is_custom_open_open = false;
                let anim = self.custom_open_animation.clone();
                let fs = self.custom_open_fullscreen;
                self.launch_path_with_options(resolved, hud, &anim, fs);
            },
            | Err(e) => {
                self.show_toast(&format!("Cannot open path: {e}"));
            },
        }
        cx.notify();
    }

    fn execute_custom_open_in_editor(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let raw_path = PathBuf::from(self.custom_open_path.trim());
        let target = if raw_path.is_dir() {
            slide_core::compiler::resolve_presentation_target(&raw_path)
                .unwrap_or_else(|_| raw_path.clone())
        } else {
            raw_path
        };
        if target.exists() {
            self.is_custom_open_open = false;
            match launch_slide_editor(&target) {
                | Ok(()) => self.show_toast("Opened in Slide Editor"),
                | Err(e) => self.show_toast(&format!("Failed to open editor: {e}")),
            }
        } else {
            self.show_toast("Specified presentation path does not exist");
        }
        cx.notify();
    }

    fn refresh(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.presentations = crate::scan_local_presentations();
        if let Some(idx) = self.selected_index
            && idx >= self.presentations.len()
        {
            self.selected_index = if self.presentations.is_empty() {
                None
            } else {
                Some(0)
            };
        }
        self.show_toast("Refreshed local presentations");
        cx.notify();
    }

    fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Do not hijack typing inside focused text inputs.
        let search_focused = window
            .focused(cx)
            .map(|h| h == self.search_input.read(cx).focus_handle(cx))
            .unwrap_or(false);
        let custom_focused = window
            .focused(cx)
            .map(|h| h == self.custom_path_input.read(cx).focus_handle(cx))
            .unwrap_or(false);
        let key = event.keystroke.key.to_ascii_lowercase();
        if (search_focused || custom_focused) && key != "escape" && key != "enter" {
            return;
        }
        match key.as_str() {
            | "enter" | "space" => {
                if self.is_custom_open_open {
                    let hud = self.custom_open_hud_theme;
                    self.execute_custom_open(hud, cx);
                } else {
                    let hud = self.hud_theme;
                    self.play_selected(hud);
                }
            },
            | "down" => {
                let total = self.filtered_presentations().len();
                if total > 0 {
                    let next = match self.selected_index {
                        | Some(i) => (i + 1) % total,
                        | None => 0,
                    };
                    self.selected_index = Some(next);
                }
            },
            | "up" => {
                let total = self.filtered_presentations().len();
                if total > 0 {
                    let prev = match self.selected_index {
                        | Some(0) | None => total.saturating_sub(1),
                        | Some(i) => i - 1,
                    };
                    self.selected_index = Some(prev);
                }
            },
            | "home" => {
                if !self.filtered_presentations().is_empty() {
                    self.selected_index = Some(0);
                }
            },
            | "end" => {
                let total = self.filtered_presentations().len();
                if total > 0 {
                    self.selected_index = Some(total - 1);
                }
            },
            | "escape" => {
                if self.is_help_modal_open {
                    self.is_help_modal_open = false;
                } else if self.is_custom_open_open {
                    self.is_custom_open_open = false;
                } else {
                    self.toast_message = None;
                }
            },
            | "f5" | "r" => self.refresh(cx),
            | "o" => self.open_custom_modal(window, cx),
            | "d" => {
                let hud = self.hud_theme;
                self.launch_demo_with_theme(hud);
            },
            | "e" => {
                if let Some(idx) = self.selected_index
                    && let Some(entry) = self.filtered_presentations().get(idx).copied()
                {
                    let path = entry.path.clone();
                    match launch_slide_editor(&path) {
                        | Ok(()) => self.show_toast("Opened in Slide Editor"),
                        | Err(e) => self.show_toast(&format!("Failed to open editor: {e}")),
                    }
                }
            },
            | "i" => {
                match install_viewer_to_system() {
                    | Ok(msg) => self.show_toast(&format!("Installed: {msg}")),
                    | Err(e) => self.show_toast(&format!("Failed to install: {e}")),
                }
            },
            | "l" => self.theme = self.theme.toggle(),
            | "h" | "?" => self.is_help_modal_open = !self.is_help_modal_open,
            | "f11" | "f" => self.is_fullscreen = !self.is_fullscreen,
            | _ => {},
        }
        cx.notify();
    }
}

fn button_primary(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .label(label)
        .primary()
        .small()
        .on_click(on_click)
}

fn button_secondary(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .label(label)
        .secondary()
        .small()
        .on_click(on_click)
}

fn button_ghost(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .label(label)
        .ghost()
        .small()
        .on_click(on_click)
}

fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .label(label)
        .when(active, |b| b.primary())
        .when(!active, |b| b.ghost())
        .small()
        .on_click(on_click)
}

fn tag(
    label: impl Into<SharedString>,
    fg: gpui::Hsla,
    bg: gpui::Hsla,
) -> Div {
    div()
        .px_2()
        .py(px(1.0))
        .rounded(px(4.0))
        .bg(bg)
        .text_color(fg)
        .text_size(px(9.5))
        .child(label.into())
}

fn animation_label(id: &str) -> &'static str {
    match id {
        | "fade" => "Fade",
        | "zoom" => "Zoom",
        | "slide-left" => "Slide Left",
        | "slide-right" => "Slide Right",
        | "slide-up" => "Slide Up",
        | "slide-down" => "Slide Down",
        | "slide-fade" => "Slide Fade",
        | "wipe-left" => "Wipe Left",
        | "wipe-right" => "Wipe Right",
        | "wipe-diagonal" => "Wipe Diagonal",
        | "iris" => "Iris",
        | "glitch" => "Glitch",
        | "cube" => "Cube",
        | "particles" => "Particles",
        | "cut" => "Cut",
        | _ => "Fade",
    }
}

impl gpui::Focusable for ViewerLauncherView {
    fn focus_handle(
        &self,
        _cx: &App,
    ) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ViewerLauncherView {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.pending_focus_custom {
            self.pending_focus_custom = false;
            self.custom_path_input
                .update(cx, |state, cx| state.focus(window, cx));
        }
        let theme = self.theme;
        if self.last_theme != theme {
            self.last_theme = theme;
            crate::theme::sync_viewer_component_theme(theme, cx);
        }
        let filtered: Vec<SlideFileEntry> =
            self.filtered_presentations().into_iter().cloned().collect();
        let selected_entry = self
            .selected_index
            .and_then(|idx| filtered.get(idx).cloned());
        let window_width: f32 = window.viewport_size().width.into();
        let compact = window_width < 860.0;

        // Header
        let header_left = div()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .min_w(px(0.0))
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary())
                    .child("Presentations"),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_secondary())
                    .child("Pick a deck to inspect, configure playback, and launch it."),
            );

        let header_right = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(button_secondary("viewer-open-file", "Open file", {
                let weak = cx.entity().downgrade();
                move |_, _window, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if let Some(path) = pick_presentation_file() {
                            let hud = this.hud_theme;
                            let anim = this.selected_animation.clone();
                            let fs = this.is_fullscreen;
                            this.launch_path_with_options(path, hud, &anim, fs);
                        }
                        cx.notify();
                    });
                }
            }))
            .child(button_secondary("viewer-custom-open", "Custom path", {
                let weak = cx.entity().downgrade();
                move |_, window, cx| {
                    let _ = weak.update(cx, |this, cx| this.open_custom_modal(window, cx));
                }
            }))
            .child(button_primary("viewer-demo", "Run demo", {
                let weak = cx.entity().downgrade();
                move |_, _window, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        let hud = this.hud_theme;
                        this.launch_demo_with_theme(hud);
                        cx.notify();
                    });
                }
            }))
            .child(button_ghost("viewer-refresh", "Refresh", {
                let weak = cx.entity().downgrade();
                move |_, _window, cx| {
                    let _ = weak.update(cx, |this, cx| this.refresh(cx));
                }
            }))
            .child(button_ghost(
                "viewer-theme",
                if theme.is_dark() {
                    "Light theme"
                } else {
                    "Dark theme"
                },
                {
                    let weak = cx.entity().downgrade();
                    move |_, _window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.theme = this.theme.toggle();
                            cx.notify();
                        });
                    }
                },
            ))
            .child(button_ghost("viewer-help", "Shortcuts", {
                let weak = cx.entity().downgrade();
                move |_, _window, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.is_help_modal_open = !this.is_help_modal_open;
                        cx.notify();
                    });
                }
            }));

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
                            .text_color(gpui::rgb(0x06121f))
                            .child(Icon::new(IconName::Play).with_size(px(11.0))),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text_secondary())
                            .child("Cargo Slide"),
                    )
                    .child(div().w(px(1.0)).h(px(13.0)).bg(theme.border_color()))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.text_primary())
                            .child("Presentation Launcher"),
                    )
                    .child(tag(
                        concat!("v", env!("CARGO_PKG_VERSION")),
                        theme.accent(),
                        theme.accent_soft(),
                    )),
            );

        let header = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .px(px(18.0))
            .py(px(10.0))
            .bg(theme.bg_surface())
            .border_b_1()
            .border_color(theme.border_color())
            .child(header_left)
            .when(!compact, |this| this.child(header_right))
            .when(compact, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(button_primary("viewer-demo-compact", "Run demo", {
                            let weak = cx.entity().downgrade();
                            move |_, _window, cx| {
                                let _ = weak.update(cx, |this, cx| {
                                    let hud = this.hud_theme;
                                    this.launch_demo_with_theme(hud);
                                    cx.notify();
                                });
                            }
                        }))
                        .child(button_ghost(
                            "viewer-theme-compact",
                            if theme.is_dark() {
                                "☀"
                            } else {
                                "☾"
                            },
                            {
                                let weak = cx.entity().downgrade();
                                move |_, _window, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        this.theme = this.theme.toggle();
                                        cx.notify();
                                    });
                                }
                            },
                        )),
                )
            });

        // Library panel
        let search_box = div()
            .w_full()
            .child(Input::new(&self.search_input).small().w_full());

        let filter_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(chip(
                "filter-all",
                "All",
                self.filter == PresentationFilter::All,
                {
                    let weak = cx.entity().downgrade();
                    move |_, _window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.filter = PresentationFilter::All;
                            this.selected_index = Some(0);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(chip(
                "filter-packages",
                "Packages",
                self.filter == PresentationFilter::Packages,
                {
                    let weak = cx.entity().downgrade();
                    move |_, _window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.filter = PresentationFilter::Packages;
                            this.selected_index = Some(0);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(chip(
                "filter-typst",
                "Typst",
                self.filter == PresentationFilter::Typst,
                {
                    let weak = cx.entity().downgrade();
                    move |_, _window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.filter = PresentationFilter::Typst;
                            this.selected_index = Some(0);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(chip(
                "filter-favorites",
                "Favorites",
                self.filter == PresentationFilter::Favorites,
                {
                    let weak = cx.entity().downgrade();
                    move |_, _window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.filter = PresentationFilter::Favorites;
                            this.selected_index = Some(0);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(theme.text_muted())
                    .child("Sort"),
            )
            .child(chip(
                "sort-name",
                "Name",
                self.sort == PresentationSort::Name,
                {
                    let weak = cx.entity().downgrade();
                    move |_, _window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.sort = PresentationSort::Name;
                            cx.notify();
                        });
                    }
                },
            ))
            .child(chip(
                "sort-slides",
                "Slides",
                self.sort == PresentationSort::SlideCount,
                {
                    let weak = cx.entity().downgrade();
                    move |_, _window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.sort = PresentationSort::SlideCount;
                            cx.notify();
                        });
                    }
                },
            ))
            .child(chip(
                "sort-size",
                "Size",
                self.sort == PresentationSort::FileSize,
                {
                    let weak = cx.entity().downgrade();
                    move |_, _window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.sort = PresentationSort::FileSize;
                            cx.notify();
                        });
                    }
                },
            ));

        let mut cards = div()
            .id("viewer-library-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .pr_1();

        if filtered.is_empty() {
            cards = cards.child(
                div()
                    .w_full()
                    .rounded(px(14.0))
                    .bg(theme.bg_card())
                    .border_1()
                    .border_color(theme.border_color())
                    .p_6()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(theme.text_primary())
                            .child("No presentations found"),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text_secondary())
                            .child("Open any .slide package or Typst presentation, or launch the built-in showcase demo."),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(button_primary("empty-demo", "Run showcase demo", {
                                let weak = cx.entity().downgrade();
                                move |_, _window, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        let hud = this.hud_theme;
                                        this.launch_demo_with_theme(hud);
                                        cx.notify();
                                    });
                                }
                            }))
                            .child(button_secondary("empty-open", "Open file…", {
                                let weak = cx.entity().downgrade();
                                move |_, _window, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        if let Some(path) = pick_presentation_file() {
                                            let hud = this.hud_theme;
                                            let anim = this.selected_animation.clone();
                                            let fs = this.is_fullscreen;
                                            this.launch_path_with_options(path, hud, &anim, fs);
                                        }
                                        cx.notify();
                                    });
                                }
                            })),
                    ),
            );
        } else {
            for (idx, entry) in filtered.iter().enumerate() {
                let is_selected = self.selected_index == Some(idx);
                let path_fav = entry.path.clone();
                let path_dark = entry.path.clone();
                let path_light = entry.path.clone();
                let path_edit = entry.path.clone();
                let weak_select = cx.entity().downgrade();
                let weak_dark = cx.entity().downgrade();
                let weak_light = cx.entity().downgrade();
                let weak_edit = cx.entity().downgrade();
                let weak_fav = cx.entity().downgrade();

                let type_badge = if entry.is_slide_pkg {
                    tag(".slide", theme.accent(), theme.accent_soft())
                } else {
                    tag(
                        ".typ",
                        theme.accent_purple(),
                        if theme.is_dark() {
                            gpui::rgba(0xa78bfa26).into()
                        } else {
                            gpui::rgba(0x7c3aed1f).into()
                        },
                    )
                };

                let mut meta_row = div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(type_badge)
                    .child(tag(
                        if entry.slides_count == 0 {
                            "Typst source".to_string()
                        } else {
                            format!("{} slides", entry.slides_count)
                        },
                        theme.text_secondary(),
                        theme.bg_subtle(),
                    ))
                    .child(tag(
                        entry.size_str.clone(),
                        theme.text_secondary(),
                        theme.bg_subtle(),
                    ));
                if let Some(ref ratio) = entry.aspect_ratio {
                    meta_row = meta_row.child(tag(
                        ratio.clone(),
                        theme.text_secondary(),
                        theme.bg_subtle(),
                    ));
                }
                if entry.has_notes {
                    meta_row = meta_row.child(tag("Notes", theme.accent(), theme.bg_subtle()));
                }

                let card = div()
                    .id(("viewer-card", idx))
                    .w_full()
                    .rounded(px(12.0))
                    .bg(if is_selected {
                        theme.bg_card_active()
                    } else {
                        theme.bg_card()
                    })
                    .border_1()
                    .border_color(if is_selected {
                        theme.border_active()
                    } else {
                        theme.border_color()
                    })
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .cursor_pointer()
                    .hover(|s| s.border_color(theme.accent()))
                    .on_click(move |_, _window, cx| {
                        let _ = weak_select.update(cx, |this, cx| {
                            this.selected_index = Some(idx);
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap_2()
                            .child(
                                div()
                                    .id(("viewer-fav", idx))
                                    .px_1()
                                    .rounded(px(6.0))
                                    .text_size(px(14.0))
                                    .text_color(if entry.is_favorite {
                                        theme.warning()
                                    } else {
                                        theme.text_muted()
                                    })
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme.bg_subtle()))
                                    .on_click(move |_, _window, cx| {
                                        let path = path_fav.clone();
                                        let _ = weak_fav.update(cx, |this, cx| {
                                            let is_fav = crate::toggle_favorite_file(&path);
                                            for p in &mut this.presentations {
                                                if p.path == path {
                                                    p.is_favorite = is_fav;
                                                }
                                            }
                                            this.show_toast(if is_fav {
                                                "Added to favorites"
                                            } else {
                                                "Removed from favorites"
                                            });
                                            cx.notify();
                                        });
                                    })
                                    .child(if entry.is_favorite {
                                        "★"
                                    } else {
                                        "☆"
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .text_color(theme.text_primary())
                                            .child(entry.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(theme.text_muted())
                                            .child(entry.path.to_string_lossy().to_string()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(meta_row)
                            .child(div().flex_1())
                            .child(button_primary(
                                ("card-play-dark", idx),
                                "▶ Dark",
                                move |_, _window, cx| {
                                    let path = path_dark.clone();
                                    let _ = weak_dark.update(cx, |this, cx| {
                                        let anim = this.selected_animation.clone();
                                        let fs = this.is_fullscreen;
                                        this.launch_path_with_options(
                                            path,
                                            HudTheme::Dark,
                                            &anim,
                                            fs,
                                        );
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(button_secondary(
                                ("card-play-light", idx),
                                "▶ Light",
                                move |_, _window, cx| {
                                    let path = path_light.clone();
                                    let _ = weak_light.update(cx, |this, cx| {
                                        let anim = this.selected_animation.clone();
                                        let fs = this.is_fullscreen;
                                        this.launch_path_with_options(
                                            path,
                                            HudTheme::Light,
                                            &anim,
                                            fs,
                                        );
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(button_ghost(
                                ("card-edit", idx),
                                "Edit",
                                move |_, _window, cx| {
                                    let path = path_edit.clone();
                                    let _ = weak_edit.update(cx, |this, cx| {
                                        match launch_slide_editor(&path) {
                                            | Ok(()) => this.show_toast("Opened in Slide Editor"),
                                            | Err(e) => {
                                                this.show_toast(&format!(
                                                    "Failed to open editor: {e}"
                                                ));
                                            },
                                        }
                                        cx.notify();
                                    });
                                },
                            )),
                    );
                cards = cards.child(card);
            }
        }

        let library_panel = div()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text_secondary())
                            .child("PRESENTATION LIBRARY"),
                    )
                    .child(tag(
                        format!("{} items", filtered.len()),
                        theme.text_secondary(),
                        theme.bg_subtle(),
                    )),
            )
            .child(search_box)
            .child(filter_row)
            .child(cards);

        // Detail panel
        let detail_content: AnyElement = if let Some(entry) = selected_entry {
            let weak_dark = cx.entity().downgrade();
            let weak_light = cx.entity().downgrade();
            let weak_edit = cx.entity().downgrade();
            let weak_copy = cx.entity().downgrade();
            let weak_install = cx.entity().downgrade();
            let weak_verify = cx.entity().downgrade();
            let weak_anim_prev = cx.entity().downgrade();
            let weak_anim_next = cx.entity().downgrade();
            let weak_hud_dark = cx.entity().downgrade();
            let weak_hud_light = cx.entity().downgrade();
            let weak_fs = cx.entity().downgrade();

            let mut detail = div().flex().flex_col().gap_3().w_full().child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(15.0))
                            .text_color(theme.text_primary())
                            .child(entry.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_muted())
                            .child(entry.path.to_string_lossy().to_string()),
                    ),
            );

            let stat = |label: &'static str, value: String, color: gpui::Hsla| -> Div {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(theme.text_muted())
                            .child(label),
                    )
                    .child(div().text_size(px(13.0)).text_color(color).child(value))
            };

            detail = detail.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_5()
                    .child(stat(
                        "SLIDES",
                        if entry.slides_count == 0 {
                            "—".to_string()
                        } else {
                            entry.slides_count.to_string()
                        },
                        theme.accent(),
                    ))
                    .child(stat("SIZE", entry.size_str.clone(), theme.text_primary()))
                    .child(stat(
                        "FORMAT",
                        if entry.is_slide_pkg {
                            ".slide".to_string()
                        } else {
                            ".typ".to_string()
                        },
                        theme.text_primary(),
                    )),
            );

            let mut extra = div().flex().flex_col().gap_1().w_full();
            if let Some(ref auth) = entry.author {
                extra = extra.child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.text_secondary())
                        .child(format!("Author: {auth}")),
                );
            }
            extra = extra.child(
                div()
                    .text_size(px(11.0))
                    .text_color(if entry.has_notes {
                        theme.success()
                    } else {
                        theme.text_muted()
                    })
                    .child(if entry.has_notes {
                        "Includes presenter notes"
                    } else {
                        "No speaker notes"
                    }),
            );
            if let Some(ref ratio) = entry.aspect_ratio {
                extra = extra.child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.text_secondary())
                        .child(format!("Aspect ratio: {ratio}")),
                );
            }
            detail = detail.child(extra);

            if entry.is_slide_pkg {
                let verify_path = entry.path.clone();
                detail = detail.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(button_secondary(
                            "detail-verify",
                            "Verify package integrity",
                            move |_, _window, cx| {
                                let path = verify_path.clone();
                                let _ = weak_verify.update(cx, |this, cx| {
                                    match slide_core::package::verify_package_integrity(&path) {
                                        | Ok(report) => {
                                            this.show_toast(&format!(
                                                "Verified: {} slides, {} assets ({:.1} KB)",
                                                report.slide_count,
                                                report.asset_count,
                                                report.file_size as f64 / 1024.0
                                            ));
                                            this.integrity_report = Some((path, report));
                                        },
                                        | Err(e) => {
                                            this.show_toast(&format!(
                                                "Verification failed: {e}"
                                            ));
                                        },
                                    }
                                    cx.notify();
                                });
                            },
                        ))
                        .when(
                            self.integrity_report
                                .as_ref()
                                .is_some_and(|(p, _)| p == &entry.path),
                            |this| {
                                if let Some((_, rep)) = self.integrity_report.as_ref() {
                                    this.child(
                                        div()
                                            .rounded(px(8.0))
                                            .bg(theme.bg_subtle())
                                            .border_1()
                                            .border_color(theme.border_active())
                                            .p_2()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(theme.success())
                                                    .child("Package integrity verified"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .text_color(theme.text_secondary())
                                                    .child(format!(
                                                        "{} slides · {} embedded assets · valid LZMA2 TAR archive",
                                                        rep.slide_count, rep.asset_count
                                                    )),
                                            ),
                                    )
                                } else {
                                    this
                                }
                            },
                        ),
                );
            }

            detail = detail.child(div().w_full().h(px(1.0)).bg(theme.border_color()));

            detail = detail.child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_secondary())
                    .child("PLAYBACK & EDITOR"),
            );

            // Animation picker
            detail = detail.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.text_secondary())
                            .child("Animation"),
                    )
                    .child(div().flex_1())
                    .child(button_ghost("anim-prev", "◀", move |_, _window, cx| {
                        let _ = weak_anim_prev.update(cx, |this, cx| {
                            let idx = animation_index(&this.selected_animation);
                            let prev = if idx == 0 {
                                AVAILABLE_ANIMATIONS.len() - 1
                            } else {
                                idx - 1
                            };
                            this.selected_animation = AVAILABLE_ANIMATIONS[prev].to_string();
                            cx.notify();
                        });
                    }))
                    .child(tag(
                        animation_label(&self.selected_animation),
                        theme.accent(),
                        theme.accent_soft(),
                    ))
                    .child(button_ghost("anim-next", "▶", move |_, _window, cx| {
                        let _ = weak_anim_next.update(cx, |this, cx| {
                            let idx = animation_index(&this.selected_animation);
                            let next = (idx + 1) % AVAILABLE_ANIMATIONS.len();
                            this.selected_animation = AVAILABLE_ANIMATIONS[next].to_string();
                            cx.notify();
                        });
                    })),
            );

            // HUD theme
            detail = detail.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.text_secondary())
                            .child("Default HUD theme"),
                    )
                    .child(div().flex_1())
                    .child(chip(
                        "detail-hud-dark",
                        "Dark",
                        self.hud_theme == HudTheme::Dark,
                        move |_, _window, cx| {
                            let _ = weak_hud_dark.update(cx, |this, cx| {
                                this.hud_theme = HudTheme::Dark;
                                cx.notify();
                            });
                        },
                    ))
                    .child(chip(
                        "detail-hud-light",
                        "Light",
                        self.hud_theme == HudTheme::Light,
                        move |_, _window, cx| {
                            let _ = weak_hud_light.update(cx, |this, cx| {
                                this.hud_theme = HudTheme::Light;
                                cx.notify();
                            });
                        },
                    )),
            );

            // Fullscreen checkbox
            detail = detail.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        Checkbox::new("detail-fullscreen")
                            .checked(self.is_fullscreen)
                            .label("Start in fullscreen")
                            .on_click(move |next, _window, cx| {
                                let next = *next;
                                let _ = weak_fs.update(cx, |this, cx| {
                                    this.is_fullscreen = next;
                                    cx.notify();
                                });
                            }),
                    )
                    .text_size(px(11.0))
                    .text_color(theme.text_secondary()),
            );

            let dark_path = entry.path.clone();
            let light_path = entry.path.clone();
            let edit_path = entry.path.clone();
            let copy_path = entry.path.clone();

            detail = detail
                .child(button_primary(
                    "detail-start-dark",
                    "▶ Start in Dark HUD",
                    move |_, _window, cx| {
                        let path = dark_path.clone();
                        let _ = weak_dark.update(cx, |this, cx| {
                            let anim = this.selected_animation.clone();
                            let fs = this.is_fullscreen;
                            this.launch_path_with_options(path, HudTheme::Dark, &anim, fs);
                            cx.notify();
                        });
                    },
                ))
                .child(button_secondary(
                    "detail-start-light",
                    "▶ Start in Light HUD",
                    move |_, _window, cx| {
                        let path = light_path.clone();
                        let _ = weak_light.update(cx, |this, cx| {
                            let anim = this.selected_animation.clone();
                            let fs = this.is_fullscreen;
                            this.launch_path_with_options(path, HudTheme::Light, &anim, fs);
                            cx.notify();
                        });
                    },
                ))
                .child(button_secondary(
                    "detail-edit",
                    "Open in Slide Editor",
                    move |_, _window, cx| {
                        let path = edit_path.clone();
                        let _ = weak_edit.update(cx, |this, cx| {
                            match launch_slide_editor(&path) {
                                | Ok(()) => this.show_toast("Opened in Slide Editor"),
                                | Err(e) => this.show_toast(&format!("Failed to open editor: {e}")),
                            }
                            cx.notify();
                        });
                    },
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(button_ghost(
                            "detail-copy",
                            "Copy path",
                            move |_, _window, cx| {
                                let path = copy_path.clone();
                                let _ = weak_copy.update(cx, |this, cx| {
                                    this.show_toast(&format!("Path: {}", path.display()));
                                    cx.notify();
                                });
                            },
                        ))
                        .child(div().flex_1())
                        .child(button_ghost(
                            "detail-install",
                            "Install associations",
                            move |_, _window, cx| {
                                let _ = weak_install.update(cx, |this, cx| {
                                    match install_viewer_to_system() {
                                        | Ok(msg) => this.show_toast(&format!("Installed: {msg}")),
                                        | Err(e) => {
                                            this.show_toast(&format!("Install failed: {e}"));
                                        },
                                    }
                                    cx.notify();
                                });
                            },
                        )),
                );

            detail.into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(theme.text_primary())
                        .child("Select a presentation"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary())
                        .child("Pick a deck from the library to inspect details, configure playback, and launch it."),
                )
                .into_any_element()
        };

        let detail_panel = div()
            .id("viewer-detail-scroll")
            .w(px(if compact { 300.0 } else { 360.0 }))
            .min_h(px(0.0))
            .flex_shrink_0()
            .overflow_y_scroll()
            .p_4()
            .rounded(px(14.0))
            .bg(theme.bg_surface())
            .border_1()
            .border_color(theme.border_color())
            .child(detail_content);

        let main = div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_row()
            .gap_4()
            .p_4()
            .child(library_panel)
            .child(detail_panel);

        // Footer
        let shortcut = |key: &'static str, desc: &'static str| -> Div {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(tag(key, theme.text_primary(), theme.bg_subtle()))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_secondary())
                        .child(desc),
                )
        };

        let footer = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .px(px(18.0))
            .py(px(8.0))
            .bg(theme.bg_surface())
            .border_t_1()
            .border_color(theme.border_color())
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(theme.text_muted())
                    .child(format!("Directory: {}", self.current_dir.display())),
            )
            .when(!compact, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(shortcut("Enter", "Play"))
                        .child(shortcut("O", "Open"))
                        .child(shortcut("E", "Edit"))
                        .child(shortcut("D", "Demo"))
                        .child(shortcut("R", "Refresh"))
                        .child(shortcut("F", "Fullscreen"))
                        .child(shortcut("L", "Theme"))
                        .child(shortcut("H", "Help"))
                        .child(shortcut("Esc", "Close")),
                )
            });

        let mut root = div()
            .id("viewer-root")
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.bg_canvas())
            .text_color(theme.text_primary())
            .track_focus(&self.focus_handle)
            .on_key_down({
                let weak = cx.entity().downgrade();
                move |event: &KeyDownEvent, window, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.handle_key(event, window, cx);
                    });
                }
            })
            .child(titlebar)
            .child(header)
            .child(main)
            .child(footer);

        // Toast
        if let Some((ref msg, ref at)) = self.toast_message {
            if at.elapsed().as_secs() < 4 {
                let weak_dismiss = cx.entity().downgrade();
                root = root.child(
                    div()
                        .absolute()
                        .bottom(px(46.0))
                        .left(px(0.0))
                        .right(px(0.0))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .rounded(px(999.0))
                                .bg(theme.bg_surface())
                                .border_1()
                                .border_color(theme.border_active())
                                .px_4()
                                .py_2()
                                .shadow_lg()
                                .child(
                                    div()
                                        .max_w(px(520.0))
                                        .text_size(px(11.0))
                                        .text_color(theme.accent())
                                        .child(msg.clone()),
                                )
                                .child(button_ghost(
                                    "toast-dismiss",
                                    "✕",
                                    move |_, _window, cx| {
                                        let _ = weak_dismiss.update(cx, |this, cx| {
                                            this.toast_message = None;
                                            cx.notify();
                                        });
                                    },
                                )),
                        ),
                );
            }
        }

        // Help modal
        if self.is_help_modal_open {
            let weak_close = cx.entity().downgrade();
            let shortcut_row = |key: &'static str, desc: &'static str| -> Div {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(tag(key, theme.accent(), theme.accent_soft()))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text_primary())
                            .child(desc),
                    )
            };
            let dialog = div()
                .id("viewer-help-dialog")
                .w(px(540.0))
                .max_h(relative(0.86))
                .overflow_y_scroll()
                .rounded(px(16.0))
                .bg(theme.bg_card())
                .border_1()
                .border_color(theme.border_color())
                .p_5()
                .flex()
                .flex_col()
                .gap_2()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(15.0))
                                .text_color(theme.text_primary())
                                .child("Keyboard shortcuts"),
                        )
                        .child(button_ghost("help-close", "✕", move |_, _window, cx| {
                            let _ = weak_close.update(cx, |this, cx| {
                                this.is_help_modal_open = false;
                                cx.notify();
                            });
                        })),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child("PLAYBACK & ACTIONS"),
                )
                .child(shortcut_row(
                    "Enter / Space",
                    "Launch the selected presentation",
                ))
                .child(shortcut_row(
                    "O",
                    "Open the custom file or package launcher",
                ))
                .child(shortcut_row("E", "Open the selected file in Slide Editor"))
                .child(shortcut_row("D", "Launch the Geek Demo showcase"))
                .child(shortcut_row("F / F11", "Toggle fullscreen mode"))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child("LIBRARY NAVIGATION"),
                )
                .child(shortcut_row(
                    "↑ / ↓",
                    "Select previous or next presentation",
                ))
                .child(shortcut_row(
                    "Home / End",
                    "Jump to the first or last presentation",
                ))
                .child(shortcut_row("R / F5", "Rescan local presentations"))
                .child(shortcut_row("Esc", "Close dialogs or clear notifications"))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child("SYSTEM & APPEARANCE"),
                )
                .child(shortcut_row("L", "Toggle dark / light launcher theme"))
                .child(shortcut_row(
                    "I",
                    "Install desktop launcher and file associations",
                ))
                .child(shortcut_row("H / ?", "Toggle this shortcut reference"));

            let weak_backdrop = cx.entity().downgrade();
            root = root.child(
                div()
                    .id("viewer-help-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(theme.backdrop())
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                        let _ = weak_backdrop.update(cx, |this, cx| {
                            this.is_help_modal_open = false;
                            cx.notify();
                        });
                    })
                    .child(dialog),
            );
        }

        // Custom open modal
        if self.is_custom_open_open {
            let weak_close = cx.entity().downgrade();
            let weak_cancel = weak_close.clone();
            let weak_browse = cx.entity().downgrade();
            let weak_anim_prev = cx.entity().downgrade();
            let weak_anim_next = cx.entity().downgrade();
            let weak_hud_dark = cx.entity().downgrade();
            let weak_hud_light = cx.entity().downgrade();
            let weak_fs = cx.entity().downgrade();
            let weak_start_dark = cx.entity().downgrade();
            let weak_start_light = cx.entity().downgrade();
            let weak_edit = cx.entity().downgrade();

            let dialog = div()
                .id("viewer-custom-dialog")
                .w(px(660.0))
                .max_h(relative(0.86))
                .overflow_y_scroll()
                .rounded(px(16.0))
                .bg(theme.bg_card())
                .border_1()
                .border_color(theme.border_color())
                .p_5()
                .flex()
                .flex_col()
                .gap_3()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .text_color(theme.text_primary())
                                        .child("Open presentation by path"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(theme.text_secondary())
                                        .child("Launch any .slide, .typ, project folder, or deck.json with custom playback options."),
                                ),
                        )
                        .child(button_ghost("custom-close", "✕", move |_, _window, cx| {
                            let _ = weak_close.update(cx, |this, cx| {
                                this.is_custom_open_open = false;
                                cx.notify();
                            });
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .w_full()
                        .child(
                            div()
                                .flex_1()
                                .child(Input::new(&self.custom_path_input).small().w_full()),
                        )
                        .child(button_secondary("custom-browse", "Browse…", move |_, window, cx| {
                            if let Some(path) = pick_presentation_file() {
                                let text = path.to_string_lossy().to_string();
                                let _ = weak_browse.update(cx, |this, cx| {
                                    this.custom_open_path = text.clone();
                                    this.custom_path_input
                                        .update(cx, |state, cx| state.set_value(text, window, cx));
                                    cx.notify();
                                });
                            }
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme.text_secondary())
                                .child("HUD theme"),
                        )
                        .child(chip(
                            "custom-hud-dark",
                            "Dark",
                            self.custom_open_hud_theme == HudTheme::Dark,
                            move |_, _window, cx| {
                                let _ = weak_hud_dark.update(cx, |this, cx| {
                                    this.custom_open_hud_theme = HudTheme::Dark;
                                    cx.notify();
                                });
                            },
                        ))
                        .child(chip(
                            "custom-hud-light",
                            "Light",
                            self.custom_open_hud_theme == HudTheme::Light,
                            move |_, _window, cx| {
                                let _ = weak_hud_light.update(cx, |this, cx| {
                                    this.custom_open_hud_theme = HudTheme::Light;
                                    cx.notify();
                                });
                            },
                        ))
                        .child(div().flex_1())
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme.text_secondary())
                                .child("Animation"),
                        )
                        .child(button_ghost("custom-anim-prev", "◀", move |_, _window, cx| {
                            let _ = weak_anim_prev.update(cx, |this, cx| {
                                let idx = animation_index(&this.custom_open_animation);
                                let prev = if idx == 0 {
                                    AVAILABLE_ANIMATIONS.len() - 1
                                } else {
                                    idx - 1
                                };
                                this.custom_open_animation = AVAILABLE_ANIMATIONS[prev].to_string();
                                cx.notify();
                            });
                        }))
                        .child(tag(
                            animation_label(&self.custom_open_animation),
                            theme.accent(),
                            theme.accent_soft(),
                        ))
                        .child(button_ghost("custom-anim-next", "▶", move |_, _window, cx| {
                            let _ = weak_anim_next.update(cx, |this, cx| {
                                let idx = animation_index(&this.custom_open_animation);
                                let next = (idx + 1) % AVAILABLE_ANIMATIONS.len();
                                this.custom_open_animation = AVAILABLE_ANIMATIONS[next].to_string();
                                cx.notify();
                            });
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            Checkbox::new("custom-fullscreen")
                                .checked(self.custom_open_fullscreen)
                                .label("Start in fullscreen")
                                .on_click(move |next, _window, cx| {
                                    let next = *next;
                                    let _ = weak_fs.update(cx, |this, cx| {
                                        this.custom_open_fullscreen = next;
                                        cx.notify();
                                    });
                                }),
                        )
                        .text_size(px(11.0))
                        .text_color(theme.text_secondary()),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(button_primary(
                            "custom-start-dark",
                            "▶ Start in Dark HUD",
                            move |_, _window, cx| {
                                let _ = weak_start_dark.update(cx, |this, cx| {
                                    this.execute_custom_open(HudTheme::Dark, cx);
                                });
                            },
                        ))
                        .child(button_secondary(
                            "custom-start-light",
                            "▶ Start in Light HUD",
                            move |_, _window, cx| {
                                let _ = weak_start_light.update(cx, |this, cx| {
                                    this.execute_custom_open(HudTheme::Light, cx);
                                });
                            },
                        ))
                        .child(button_secondary(
                            "custom-open-editor",
                            "Open in Slide Editor",
                            move |_, _window, cx| {
                                let _ = weak_edit.update(cx, |this, cx| {
                                    this.execute_custom_open_in_editor(cx);
                                });
                            },
                        ))
                        .child(div().flex_1())
                        .child(button_ghost("custom-cancel", "Cancel", move |_, _window, cx| {
                            let _ = weak_cancel.update(cx, |this, cx| {
                                this.is_custom_open_open = false;
                                cx.notify();
                            });
                        })),
                );

            let weak_backdrop = cx.entity().downgrade();
            root = root.child(
                div()
                    .id("viewer-custom-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(theme.backdrop())
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                        let _ = weak_backdrop.update(cx, |this, cx| {
                            this.is_custom_open_open = false;
                            cx.notify();
                        });
                    })
                    .child(dialog),
            );
        }

        root
    }
}

/// Locate and launch slide-editor binary using a multi-tier fallback strategy.
pub fn launch_slide_editor(path: &std::path::Path) -> std::io::Result<()> {
    let exe_name = if cfg!(windows) {
        "slide-editor.exe"
    } else {
        "slide-editor"
    };

    // 1. Sibling binary to the current executable (e.g. target/debug/slide-editor)
    if let Ok(current_exe) = std::env::current_exe()
        && let Some(parent) = current_exe.parent()
    {
        let sibling = parent.join(exe_name);
        if sibling.is_file()
            && spawn_and_reap(&mut std::process::Command::new(&sibling).arg(path)).is_ok()
        {
            return Ok(());
        }
    }

    // 2. User local directories ~/.cargo/bin and ~/.local/bin
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let cargo_bin = home.join(format!(".cargo/bin/{exe_name}"));
        if cargo_bin.is_file()
            && spawn_and_reap(&mut std::process::Command::new(&cargo_bin).arg(path)).is_ok()
        {
            return Ok(());
        }
        let local_bin = home.join(format!(".local/bin/{exe_name}"));
        if local_bin.is_file()
            && spawn_and_reap(&mut std::process::Command::new(&local_bin).arg(path)).is_ok()
        {
            return Ok(());
        }
    }

    // 3. System PATH lookup
    if spawn_and_reap(&mut std::process::Command::new(exe_name).arg(path)).is_ok() {
        return Ok(());
    }

    // 4. Fallback to default system application association via open
    open::that(path).map_err(|e| std::io::Error::new(std::io::ErrorKind::NotFound, e.to_string()))
}
