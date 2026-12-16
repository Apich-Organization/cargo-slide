//! GPUI modal dialogs for the slide editor: export, open, errors, complex
//! element editors, transitions, context menus, font selector, search/replace,
//! header/footer, templates, presentation health, command palette, recovery,
//! cheatsheet, mnemonic, and unsaved-changes confirmation.
use gpui::InteractiveElement as _;
use gpui_component::Sizable as _;
use gpui_component::button::ButtonVariants as _;

use crate::app::ActiveModal;
use crate::app::ColorTarget;
use crate::app::ExportFormat;
use crate::app::ExportPageSelection;
use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::model::ast_engine::WysiwygBlock;
use crate::model::background::BackgroundColor;
use crate::model::background::BackgroundColorField;
use crate::model::background::BackgroundEdit;
use crate::model::background::BackgroundKind;
use crate::model::background::BackgroundModalState;
use crate::model::background::BackgroundScope;
use crate::model::background::BackgroundSpec;
use crate::model::background::parse_stroke_typst;
use crate::ui::theme::AppTheme;
use crate::ui::theme::RADIUS_MD;
use crate::ui::theme::RADIUS_SM;
use crate::ui::widgets::Dispatcher;
use crate::ui::widgets::badge;
use crate::ui::widgets::chip_button;
use crate::ui::widgets::danger_button;
use crate::ui::widgets::ghost_button;
use crate::ui::widgets::icon;
use crate::ui::widgets::modal_shell;
use crate::ui::widgets::primary_button;
use crate::ui::widgets::secondary_button;
use crate::ui::widgets::section_label;
use crate::ui::widgets::text_input;
use crate::ui::wysiwyg::complex_modal::ComplexElementModal;
use crate::ui::wysiwyg::complex_modal::ComplexModalState;
use crate::ui::wysiwyg::transition_modal::ELEMENT_EFFECTS;
use crate::ui::wysiwyg::transition_modal::TRANSITIONS;
use gpui::AnyElement;
use gpui::App;
use gpui::Entity;
use gpui::Hsla;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled;
use gpui::Window;
use gpui::div;
use gpui::linear_color_stop;
use gpui::linear_gradient;
use gpui::prelude::FluentBuilder as _;
use gpui::px;
use gpui::relative;
use gpui_component::checkbox::Checkbox;
use gpui_component::input::InputState;
use gpui_component::input::Textarea;
use gpui_component::input::TextareaState;
use gpui_kit_assets::IconName;
use std::collections::HashMap;

/// References to lazily-created modal input entities.
pub struct ModalInputs<'a> {
    pub inputs: &'a HashMap<String, Entity<InputState>>,
    pub textareas: &'a HashMap<String, Entity<TextareaState>>,
}

impl ModalInputs<'_> {
    fn input(
        &self,
        key: &str,
    ) -> Option<&Entity<InputState>> {
        self.inputs.get(key)
    }

    fn textarea(
        &self,
        key: &str,
    ) -> Option<&Entity<TextareaState>> {
        self.textareas.get(key)
    }
}

/// One command palette entry.
#[derive(Clone)]
pub struct CommandPaletteAction {
    pub icon: &'static str,
    pub title: &'static str,
    pub shortcut: &'static str,
    pub category: &'static str,
    pub message: Message,
}

/// Return all available actions registered in the Command Palette.
#[must_use]
pub fn get_palette_actions() -> Vec<CommandPaletteAction> {
    vec![
        CommandPaletteAction {
            icon: "▶",
            title: "Present Slides",
            shortcut: "F5",
            category: "Presentation",
            message: Message::PlayPresentation,
        },
        CommandPaletteAction {
            icon: "≡",
            title: "Generate Agenda / TOC Slide",
            shortcut: "",
            category: "Content",
            message: Message::GenerateAgendaSlide,
        },
        CommandPaletteAction {
            icon: "?",
            title: "Typst & Slide Cheatsheet",
            shortcut: "F1",
            category: "Help",
            message: Message::OpenCheatsheetModal,
        },
        CommandPaletteAction {
            icon: "◎",
            title: "Audit Deck Health & Pacing",
            shortcut: "Alt+H",
            category: "Diagnostics",
            message: Message::OpenPresentationHealthModal,
        },
        CommandPaletteAction {
            icon: "⇪",
            title: "Export Presentation…",
            shortcut: "Ctrl+E",
            category: "File",
            message: Message::OpenExportDialog,
        },
        CommandPaletteAction {
            icon: "◫",
            title: "Open / Import Presentation…",
            shortcut: "Ctrl+O",
            category: "File",
            message: Message::OpenDocumentDialog,
        },
        CommandPaletteAction {
            icon: "▣",
            title: "Import Image into Slide…",
            shortcut: "",
            category: "Insert",
            message: Message::ImportImage,
        },
        CommandPaletteAction {
            icon: "◐",
            title: "Edit Slide Background…",
            shortcut: "",
            category: "Format",
            message: Message::OpenBackgroundModal,
        },
        CommandPaletteAction {
            icon: "▢",
            title: "Wrap Selected Block with Background…",
            shortcut: "",
            category: "Format",
            message: Message::OpenElementBackgroundModal,
        },
        CommandPaletteAction {
            icon: "❐",
            title: "New Editor Window",
            shortcut: "Ctrl+Shift+N",
            category: "File",
            message: Message::NewWindow(None),
        },
        CommandPaletteAction {
            icon: "＋",
            title: "New Presentation",
            shortcut: "Ctrl+N",
            category: "File",
            message: Message::NewDocument,
        },
        CommandPaletteAction {
            icon: "⤓",
            title: "Save Presentation",
            shortcut: "Ctrl+S",
            category: "File",
            message: Message::SaveDocument,
        },
        CommandPaletteAction {
            icon: "⌕",
            title: "Search and Replace",
            shortcut: "Ctrl+F",
            category: "Edit",
            message: Message::OpenSearchModal,
        },
        CommandPaletteAction {
            icon: "☾",
            title: "Toggle Editor Dark / Light Theme",
            shortcut: "",
            category: "View",
            message: Message::ToggleTheme,
        },
        CommandPaletteAction {
            icon: "◑",
            title: "Set Presentation Theme: Light",
            shortcut: "",
            category: "Format",
            message: Message::SetDeckTheme("light".to_string()),
        },
        CommandPaletteAction {
            icon: "◐",
            title: "Set Presentation Theme: Dark",
            shortcut: "",
            category: "Format",
            message: Message::SetDeckTheme("dark".to_string()),
        },
        CommandPaletteAction {
            icon: "◧",
            title: "Toggle Outline Sidebar",
            shortcut: "Ctrl+B",
            category: "View",
            message: Message::ToggleSidebar,
        },
        CommandPaletteAction {
            icon: "⌖",
            title: "Reset Zoom to 100%",
            shortcut: "Ctrl+0",
            category: "View",
            message: Message::ResetZoom,
        },
        CommandPaletteAction {
            icon: "＋",
            title: "Zoom In",
            shortcut: "Ctrl+=",
            category: "View",
            message: Message::ZoomIn,
        },
        CommandPaletteAction {
            icon: "−",
            title: "Zoom Out",
            shortcut: "Ctrl+-",
            category: "View",
            message: Message::ZoomOut,
        },
        CommandPaletteAction {
            icon: "◷",
            title: "Cycle Speaking Pace (100 / 130 / 160 WPM)",
            shortcut: "",
            category: "Pacing",
            message: Message::CycleSpeakingPace,
        },
        CommandPaletteAction {
            icon: "＋",
            title: "Insert New Slide",
            shortcut: "",
            category: "Content",
            message: Message::InsertSlide,
        },
        CommandPaletteAction {
            icon: "⧉",
            title: "Duplicate Current Slide",
            shortcut: "Ctrl+D",
            category: "Content",
            message: Message::DuplicateActiveSlide,
        },
        CommandPaletteAction {
            icon: "✕",
            title: "Delete Current Slide",
            shortcut: "",
            category: "Content",
            message: Message::DeleteActiveSlide,
        },
        CommandPaletteAction {
            icon: "▦",
            title: "Open Template Library",
            shortcut: "",
            category: "Insert",
            message: Message::OpenTemplateLibraryModal,
        },
        CommandPaletteAction {
            icon: "Aa",
            title: "Font Selector",
            shortcut: "",
            category: "Format",
            message: Message::OpenFontModal,
        },
        CommandPaletteAction {
            icon: "⊞",
            title: "Configure Header & Footer",
            shortcut: "",
            category: "Format",
            message: Message::OpenHeaderFooterModal,
        },
    ]
}

fn field(
    theme: AppTheme,
    label: &str,
    inputs: &ModalInputs<'_>,
    key: &str,
    hint: Option<&str>,
) -> AnyElement {
    let mut col = div().flex().flex_col().gap_1().flex_1().min_w(px(0.0));
    col = col.child(section_label(label.to_string(), theme));
    if let Some(state) = inputs.input(key) {
        col = col.child(text_input(state));
    }
    if let Some(hint) = hint {
        col = col.child(
            div()
                .text_size(px(10.0))
                .text_color(theme.text_muted())
                .child(hint.to_string()),
        );
    }
    col.into_any_element()
}

fn textarea_field(
    theme: AppTheme,
    label: &str,
    inputs: &ModalInputs<'_>,
    key: &str,
    height: f32,
) -> AnyElement {
    let mut col = div().flex().flex_col().gap_1().flex_1().min_w(px(0.0));
    col = col.child(section_label(label.to_string(), theme));
    if let Some(state) = inputs.textarea(key) {
        col = col.child(Textarea::new(state).h(px(height)).w_full().bordered(true));
    }
    col.into_any_element()
}

fn toggle_checkbox(
    id: impl Into<gpui::ElementId>,
    label: &str,
    checked: bool,
    theme: AppTheme,
    dispatch: &Dispatcher,
    make_msg: impl Fn(bool) -> Message + 'static,
) -> AnyElement {
    let d = dispatch.clone();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            Checkbox::new(id)
                .checked(checked)
                .label(label.to_string())
                .on_click(move |next, window, cx| {
                    d.send(make_msg(*next), window, cx);
                }),
        )
        .text_size(px(11.5))
        .text_color(theme.text_secondary())
        .into_any_element()
}

fn actions_row(content: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap_2()
        .w_full()
        .pt_1()
        .child(content)
        .into_any_element()
}

/// Render the active modal, if any.
#[must_use]
pub fn render_modal(
    app: &SlideEditorApp,
    inputs: &ModalInputs<'_>,
    dispatch: &Dispatcher,
) -> Option<AnyElement> {
    let theme = app.theme;
    let modal = app.active_modal.as_ref()?;

    let content: AnyElement = match modal {
        | ActiveModal::Export => render_export_modal(app, inputs, dispatch),
        | ActiveModal::Open => render_open_modal(app, inputs, dispatch),
        | ActiveModal::ErrorDetails(diag) => render_error_modal(theme, diag, dispatch),
        | ActiveModal::ComplexElement(modal) => {
            render_complex_modal(theme, modal, inputs, dispatch)
        },
        | ActiveModal::SlideTransition {
            slide_idx,
            current_transition,
            ..
        } => {
            render_slide_transition_modal(
                theme,
                *slide_idx,
                current_transition.as_deref(),
                dispatch,
            )
        },
        | ActiveModal::ElementTransition {
            slide_idx,
            block_idx,
            order,
            effect,
            is_existing,
        } => {
            render_element_transition_modal(
                theme,
                *slide_idx,
                *block_idx,
                *order,
                effect,
                *is_existing,
                dispatch,
            )
        },
        | ActiveModal::MoveBlockToSlide {
            from_slide_idx,
            range,
            block_label,
            ..
        } => render_move_block_modal(app, *from_slide_idx, range.clone(), block_label, dispatch),
        | ActiveModal::SlideContextMenu { slide_idx, .. } => {
            render_slide_context_menu(app, *slide_idx, dispatch)
        },
        | ActiveModal::BlockContextMenu {
            slide_idx,
            block_idx,
            range,
            block_label,
            block_id,
            ..
        } => {
            render_block_context_menu(
                app,
                *slide_idx,
                *block_idx,
                range.clone(),
                block_label,
                block_id,
                dispatch,
            )
        },
        | ActiveModal::FontSelector {
            search_query,
            current_font,
            is_inline,
            selected_text,
        } => {
            render_font_selector_modal(
                theme,
                inputs,
                search_query,
                current_font,
                *is_inline,
                selected_text.as_deref(),
                dispatch,
            )
        },
        | ActiveModal::HeaderFooter {
            header_enabled,
            header_left,
            header_right,
            footer_enabled,
            footer_left,
            footer_right_mode,
            footer_right_custom,
        } => {
            render_header_footer_modal(
                theme,
                inputs,
                *header_enabled,
                header_left,
                header_right,
                *footer_enabled,
                footer_left,
                *footer_right_mode,
                footer_right_custom,
                dispatch,
            )
        },
        | ActiveModal::TemplateLibrary => render_template_library_modal(theme, dispatch),
        | ActiveModal::PresentationHealth(issues, pacing) => {
            render_health_modal(theme, issues, pacing, dispatch)
        },
        | ActiveModal::CommandPalette { query, selected_idx } => {
            render_command_palette_modal(theme, inputs, query, *selected_idx, dispatch)
        },
        | ActiveModal::RecoveryDraft { draft_content } => {
            render_recovery_modal(theme, draft_content, dispatch)
        },
        | ActiveModal::Cheatsheet => render_cheatsheet_modal(theme, dispatch),
        | ActiveModal::GeneratedMnemonic(mnemonic) => {
            render_mnemonic_modal(theme, mnemonic, dispatch)
        },
        | ActiveModal::UnsavedChangesConfirm { target_window_id } => {
            render_unsaved_modal(app, *target_window_id, dispatch)
        },
        | ActiveModal::Background(state) => render_background_modal(theme, state, inputs, dispatch),
    };

    Some(content)
}

fn render_export_modal(
    app: &SlideEditorApp,
    inputs: &ModalInputs<'_>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = app.theme;
    let formats = [
        (ExportFormat::Pdf, "PDF", "Vector document"),
        (ExportFormat::Png, "PNG", "Slide images"),
        (ExportFormat::Svg, "SVG", "Vector slides"),
        (ExportFormat::Html, "HTML", "Standalone web deck"),
        (ExportFormat::SlidePackage, "Slide", "Shareable package"),
    ];
    let mut format_row = div().flex().flex_row().flex_wrap().gap_1();
    for (fmt, label, _hint) in formats {
        format_row = format_row.child(chip_button(
            ("export-fmt", fmt as usize),
            label,
            app.export_format == fmt,
            dispatch,
            Message::SelectExportFormat(fmt),
        ));
    }

    let path_row = div()
        .flex()
        .flex_row()
        .items_end()
        .gap_2()
        .w_full()
        .child(field(
            theme,
            "OUTPUT PATH",
            inputs,
            "export_path",
            Some("Choose where the exported file or folder will be written."),
        ))
        .child(secondary_button(
            "export-browse",
            "Browse…",
            dispatch,
            Message::BrowseExportPath,
        ));

    let mut content = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(section_label("FORMAT", theme))
        .child(format_row)
        .child(path_row);

    if app.export_format == ExportFormat::Png {
        let mut scales = div().flex().flex_row().gap_1();
        for scale in [1.0_f32, 2.0, 3.0] {
            scales = scales.child(chip_button(
                ("png-scale", (scale * 10.0) as usize),
                format!("{}x", scale as u32),
                (app.export_png_scale - scale).abs() < 0.01,
                dispatch,
                Message::SelectPngScale(scale),
            ));
        }
        content = content.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(section_label("PNG RESOLUTION", theme))
                .child(scales),
        );
    }

    if matches!(
        app.export_format,
        ExportFormat::Png | ExportFormat::Svg | ExportFormat::Html
    ) {
        let mut pages = div().flex().flex_row().items_center().gap_1();
        pages = pages
            .child(chip_button(
                "export-pages-all",
                "All slides",
                app.export_page_selection == ExportPageSelection::All,
                dispatch,
                Message::SelectExportPageSelection(ExportPageSelection::All),
            ))
            .child(chip_button(
                "export-pages-current",
                "Current slide",
                app.export_page_selection == ExportPageSelection::Current,
                dispatch,
                Message::SelectExportPageSelection(ExportPageSelection::Current),
            ))
            .child(chip_button(
                "export-pages-custom",
                "Custom range",
                app.export_page_selection == ExportPageSelection::Custom,
                dispatch,
                Message::SelectExportPageSelection(ExportPageSelection::Custom),
            ));
        let mut page_box = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(section_label("PAGES", theme))
            .child(pages);
        if app.export_page_selection == ExportPageSelection::Custom {
            page_box = page_box.child(field(
                theme,
                "PAGE RANGE",
                inputs,
                "export_custom_range",
                Some("Examples: 1-3, 5 or 2,4,6"),
            ));
        }
        content = content.child(page_box);
    }

    if app.export_format == ExportFormat::SlidePackage {
        content = content.child(toggle_checkbox(
            "export-include-source",
            "Embed editable Typst source inside package",
            app.export_include_source,
            theme,
            dispatch,
            |_| Message::ToggleExportIncludeSource,
        ));
        content = content.child(toggle_checkbox(
            "export-encrypt",
            "Encrypt package with passphrase, mnemonic, or YubiKey PIV",
            app.export_encrypt,
            theme,
            dispatch,
            |_| Message::ToggleExportEncrypt,
        ));
        if app.export_encrypt {
            let auth_modes = [
                (slide_core::security::AuthMode::Passphrase, "Passphrase"),
                (
                    slide_core::security::AuthMode::Mnemonic,
                    "Recovery mnemonic",
                ),
                (slide_core::security::AuthMode::Piv, "YubiKey PIV"),
            ];
            let mut mode_row = div().flex().flex_row().flex_wrap().gap_1();
            for (mode, label) in auth_modes {
                mode_row = mode_row.child(chip_button(
                    ("export-auth", mode as usize),
                    label,
                    app.export_auth_mode == mode,
                    dispatch,
                    Message::SelectExportAuthMode(mode),
                ));
            }
            content = content
                .child(section_label("ENCRYPTION METHOD", theme))
                .child(mode_row);
            match app.export_auth_mode {
                | slide_core::security::AuthMode::Passphrase => {
                    content = content.child(field(
                        theme,
                        "PASSPHRASE",
                        inputs,
                        "export_passphrase",
                        Some("Minimum 8 characters. Keep this secret safe."),
                    ));
                },
                | slide_core::security::AuthMode::Mnemonic => {
                    let mut words = div().flex().flex_row().gap_1();
                    for count in [12_usize, 24] {
                        words = words.child(chip_button(
                            ("mnemonic-words", count),
                            format!("{count} words"),
                            app.export_mnemonic_words == count,
                            dispatch,
                            Message::SelectExportMnemonicWords(count),
                        ));
                    }
                    content = content
                        .child(section_label("MNEMONIC LENGTH", theme))
                        .child(words)
                        .child(field(
                            theme,
                            "CUSTOM MNEMONIC (OPTIONAL)",
                            inputs,
                            "export_custom_mnemonic",
                            Some("Leave empty to generate a fresh BIP-39 mnemonic."),
                        ));
                },
                | slide_core::security::AuthMode::Piv => {
                    content = content.child(field(
                        theme,
                        "YUBIKEY USER PIN",
                        inputs,
                        "export_piv_pin",
                        Some("6–8 digit PIV PIN. Leave empty to prompt on decrypt."),
                    ));
                },
            }
        }
    }

    if let Some(status) = app.export_status.as_deref() {
        content = content.child(
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .px_3()
                .py_2()
                .text_size(px(11.5))
                .text_color(if status.starts_with("Export failed") {
                    theme.danger()
                } else {
                    theme.success()
                })
                .child(status.to_string()),
        );
    }

    content = content.child(actions_row(
        div()
            .flex()
            .flex_row()
            .gap_2()
            .child(secondary_button(
                "export-cancel",
                "Cancel",
                dispatch,
                Message::CloseModal,
            ))
            .child(primary_button(
                "export-run",
                "Export",
                dispatch,
                Message::ExecuteExport,
            )),
    ));

    modal_shell(
        "modal-export",
        theme,
        620.0,
        "Export presentation",
        Some(format!(
            "Export “{}” to PDF, PNG, SVG, HTML, or an encrypted .slide package.",
            app.doc.title
        )),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn render_open_modal(
    app: &SlideEditorApp,
    inputs: &ModalInputs<'_>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = app.theme;
    let path_row = div()
        .flex()
        .flex_row()
        .items_end()
        .gap_2()
        .w_full()
        .child(field(
            theme,
            "PRESENTATION PATH",
            inputs,
            "open_path",
            Some("Enter a .typ, .slide, deck.json path, or a project folder."),
        ))
        .child(secondary_button(
            "open-browse",
            "Browse…",
            dispatch,
            Message::BrowseOpenPath,
        ));

    let mut content = div().flex().flex_col().gap_3().w_full().child(path_row);
    if let Some(err) = app.open_error.as_deref() {
        content = content.child(
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .px_3()
                .py_2()
                .text_size(px(11.5))
                .text_color(theme.danger())
                .child(err.to_string()),
        );
    }

    if !app.recent_files.is_empty() {
        let mut recent = div().flex().flex_col().gap_1().w_full();
        for (idx, file) in app.recent_files.iter().take(8).enumerate() {
            recent = recent.child(
                div()
                    .id(("recent-file", idx))
                    .w_full()
                    .rounded(px(6.0))
                    .px_2()
                    .py_2()
                    .bg(theme.bg_subtle())
                    .text_size(px(11.0))
                    .text_color(theme.text_secondary())
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.accent_soft()))
                    .on_click({
                        let d = dispatch.clone();
                        let file = file.clone();
                        move |_, window, cx| {
                            d.send(Message::OpenRecentFile(file.clone()), window, cx);
                        }
                    })
                    .child(file.clone()),
            );
        }
        content = content
            .child(section_label("RECENT FILES", theme))
            .child(recent);
    }

    content = content.child(actions_row(
        div()
            .flex()
            .flex_row()
            .gap_2()
            .child(secondary_button(
                "open-cancel",
                "Cancel",
                dispatch,
                Message::CloseModal,
            ))
            .child(primary_button(
                "open-run",
                "Open",
                dispatch,
                Message::ExecuteOpen,
            )),
    ));

    modal_shell(
        "modal-open",
        theme,
        580.0,
        "Open presentation",
        Some("Open a Typst source file, standalone .slide package, or deck.json.".to_string()),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn render_error_modal(
    theme: AppTheme,
    diag: &crate::compiler_bridge::CompilerDiagnostic,
    dispatch: &Dispatcher,
) -> AnyElement {
    let mut content = div().flex().flex_col().gap_3().w_full().child(
        div()
            .w_full()
            .rounded(px(RADIUS_SM))
            .bg(theme.bg_subtle())
            .border_l_2()
            .border_color(theme.danger())
            .px_3()
            .py_2()
            .text_size(px(12.5))
            .text_color(theme.danger())
            .child(diag.message.clone()),
    );
    if let Some(line) = diag.line {
        content = content.child(
            div()
                .text_size(px(11.0))
                .text_color(theme.text_secondary())
                .child(format!("Reported at line {line}")),
        );
    }
    if !diag.full_stderr.trim().is_empty() {
        content = content.child(
            div()
                .id("modal-stderr-scroll")
                .w_full()
                .max_h(px(260.0))
                .overflow_y_scroll()
                .rounded(px(RADIUS_SM))
                .bg(theme.code_bg())
                .p_3()
                .font_family("monospace")
                .text_size(px(10.5))
                .text_color(theme.text_secondary())
                .child(diag.full_stderr.clone()),
        );
    }
    let mut buttons = div().flex().flex_row().gap_2();
    if let Some(fix) = diag.quick_fix.clone() {
        buttons = buttons.child(primary_button(
            "error-quickfix",
            format!("Apply fix: {}", fix.label),
            dispatch,
            Message::ApplyQuickFix(fix),
        ));
    }
    buttons = buttons.child(secondary_button(
        "error-close",
        "Close",
        dispatch,
        Message::CloseModal,
    ));
    content = content.child(actions_row(buttons));

    modal_shell(
        "modal-error",
        theme,
        640.0,
        "Compilation error",
        Some("Fix the Typst source and the preview will refresh automatically.".to_string()),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn render_complex_modal(
    theme: AppTheme,
    modal: &ComplexElementModal,
    inputs: &ModalInputs<'_>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let content: AnyElement = match &modal.state {
        | ComplexModalState::Table {
            cols,
            col_spec,
            has_header,
            rows,
            ..
        } => {
            let mut body = div().flex().flex_col().gap_3().w_full();
            body = body.child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .gap_2()
                    .w_full()
                    .child(field(
                        theme,
                        "COLUMN SPECIFICATION",
                        inputs,
                        "tbl_colspec",
                        Some(&format!("Current: {col_spec} · {cols} columns")),
                    ))
                    .child(secondary_button(
                        "tbl-toggle-header",
                        if *has_header {
                            "Header on"
                        } else {
                            "Header off"
                        },
                        dispatch,
                        Message::ModalTableToggleHeader,
                    )),
            );

            if *has_header {
                let mut header_row = div().flex().flex_row().gap_2().w_full();
                for c in 0..*cols {
                    header_row = header_row.child(field(
                        theme,
                        &format!("HEADER {}", c + 1),
                        inputs,
                        &format!("tbl_header_{c}"),
                        None,
                    ));
                }
                body = body.child(header_row);
            }

            for (r_idx, row) in rows.iter().enumerate() {
                let mut row_el = div().flex().flex_row().items_end().gap_2().w_full();
                for c in 0..*cols {
                    let _ = row.get(c);
                    row_el = row_el.child(field(
                        theme,
                        &format!("R{} · C{}", r_idx + 1, c + 1),
                        inputs,
                        &format!("tbl_{r_idx}_{c}"),
                        None,
                    ));
                }
                row_el = row_el.child(ghost_button(
                    ("tbl-del-row", r_idx),
                    "✕",
                    dispatch,
                    Message::ModalTableDeleteRow(r_idx),
                ));
                body = body.child(row_el);
            }

            body = body.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .child(secondary_button(
                        "tbl-add-row",
                        "+ Row",
                        dispatch,
                        Message::ModalTableAddRow,
                    ))
                    .child(secondary_button(
                        "tbl-add-col",
                        "+ Column",
                        dispatch,
                        Message::ModalTableAddCol,
                    ))
                    .child(secondary_button(
                        "tbl-del-col",
                        "− Column",
                        dispatch,
                        Message::ModalTableDeleteCol(cols.saturating_sub(1)),
                    )),
            );
            body.into_any_element()
        },
        | ComplexModalState::Chart {
            title,
            chart_type,
            items,
            ..
        } => {
            let types = [
                ("bar", "Bar"),
                ("line", "Line"),
                ("area", "Area"),
                ("pie", "Pie"),
                ("donut", "Donut"),
                ("scatter", "Scatter"),
            ];
            let mut type_row = div().flex().flex_row().flex_wrap().gap_1();
            for (id, label) in types {
                type_row = type_row.child(chip_button(
                    format!("chart-type-{id}"),
                    label,
                    chart_type == id,
                    dispatch,
                    Message::ModalChartSetType(id.to_string()),
                ));
            }
            let mut body = div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(section_label("CHART TYPE", theme))
                .child(type_row)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "TITLE", inputs, "chart_title", None))
                        .child(field(theme, "UNIT", inputs, "chart_unit", None))
                        .child(field(theme, "PREFIX", inputs, "chart_prefix", None)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(
                            theme,
                            "DATA SOURCE",
                            inputs,
                            "chart_source",
                            Some("CSV, SQLite, or leave empty for inline data"),
                        ))
                        .child(field(theme, "SQL QUERY", inputs, "chart_sql", None))
                        .child(field(theme, "DSL FILTER", inputs, "chart_dsl", None)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "FORMAT", inputs, "chart_format", None))
                        .child(field(theme, "HEIGHT", inputs, "chart_height", None)),
                )
                .child(section_label("DATA POINTS", theme));

            for (i, (label, value)) in items.iter().enumerate() {
                let _ = (label, value);
                let mut row = div().flex().flex_row().items_end().gap_2().w_full();
                row = row
                    .child(field(
                        theme,
                        &format!("LABEL {}", i + 1),
                        inputs,
                        &format!("chart_item_label_{i}"),
                        None,
                    ))
                    .child(field(
                        theme,
                        &format!("VALUE {}", i + 1),
                        inputs,
                        &format!("chart_item_value_{i}"),
                        None,
                    ))
                    .child(ghost_button(
                        ("chart-del-item", i),
                        "✕",
                        dispatch,
                        Message::ModalChartDeleteItem(i),
                    ));
                body = body.child(row);
            }
            body = body.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .child(secondary_button(
                        "chart-add-item",
                        "+ Data point",
                        dispatch,
                        Message::ModalChartAddItem,
                    ))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_muted())
                            .child(format!("Chart title: {title}")),
                    ),
            );
            body.into_any_element()
        },
        | ComplexModalState::Grid { columns, .. } => {
            let mut body = div().flex().flex_col().gap_2().w_full();
            for idx in 0..columns.len() {
                let mut row = div().flex().flex_row().items_end().gap_2().w_full();
                row = row
                    .child(textarea_field(
                        theme,
                        &format!("COLUMN {}", idx + 1),
                        inputs,
                        &format!("grid_col_{idx}"),
                        96.0,
                    ))
                    .child(ghost_button(
                        ("grid-del-col", idx),
                        "✕",
                        dispatch,
                        Message::ModalGridDeleteCol(idx),
                    ));
                body = body.child(row);
            }
            body = body.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(secondary_button(
                        "grid-add-col",
                        "+ Add column",
                        dispatch,
                        Message::ModalGridAddCol,
                    ))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_muted())
                            .child("Each column supports full Typst markup."),
                    ),
            );
            body.into_any_element()
        },
        | ComplexModalState::Callout { title, body, .. } => {
            let kinds = [
                ("info", "Info"),
                ("tip", "Tip"),
                ("warning", "Warning"),
                ("quote", "Quote"),
                ("red", "Alert"),
            ];
            let mut kind_row = div().flex().flex_row().flex_wrap().gap_1();
            for (id, label) in kinds {
                kind_row = kind_row.child(ghost_button(
                    format!("callout-kind-{id}"),
                    label,
                    dispatch,
                    Message::ModalCalloutSetKind(id.to_string()),
                ));
            }
            let colors = [
                ("slide-colors.accent", "Indigo"),
                ("slide-colors.accent-cyan", "Cyan"),
                ("slide-colors.accent-orange", "Amber"),
                ("slide-colors.accent-purple", "Violet"),
                ("slide-colors.accent-red", "Red"),
                ("slide-colors.accent-green", "Green"),
            ];
            let mut color_row = div().flex().flex_row().flex_wrap().gap_1();
            for (value, label) in colors {
                color_row = color_row.child(ghost_button(
                    format!("callout-color-{value}"),
                    label,
                    dispatch,
                    Message::ModalCalloutSetStrokeColor(value.to_string()),
                ));
            }
            let _ = (title, body);
            div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(section_label("STYLE PRESET", theme))
                .child(kind_row)
                .child(section_label("ACCENT COLOR", theme))
                .child(color_row)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "TITLE", inputs, "callout_title", None))
                        .child({
                            let parsed = BackgroundColor::from_typst(
                                if let ComplexModalState::Callout { stroke_color, .. } =
                                    &modal.state
                                {
                                    stroke_color.as_str()
                                } else {
                                    ""
                                },
                            );
                            labeled_color_field(
                                theme,
                                "STROKE COLOR",
                                "callout_stroke",
                                "callout-stroke-pick",
                                parsed.as_ref(),
                                "#58a6ff",
                                dispatch,
                                ColorTarget::CalloutStroke,
                                "Callout border color",
                                parsed.is_some(),
                                inputs,
                            )
                        }),
                )
                .child(textarea_field(theme, "BODY", inputs, "callout_body", 170.0))
                .into_any_element()
        },
        | ComplexModalState::BoxBlock {
            content,
            fill,
            stroke,
            radius,
            inset,
            width,
        } => {
            let _ = (content, fill, stroke, radius, inset, width);
            let presets = [
                ("subtle", "Subtle"),
                ("blue", "Blue"),
                ("green", "Green"),
                ("amber", "Amber"),
                ("red", "Red"),
                ("outline", "Outline"),
            ];
            let mut preset_row = div().flex().flex_row().flex_wrap().gap_1();
            for (id, label) in presets {
                preset_row = preset_row.child(ghost_button(
                    format!("box-preset-{id}"),
                    label,
                    dispatch,
                    Message::ModalBoxApplyPreset(id),
                ));
            }
            div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(section_label("STYLE PRESETS", theme))
                .child(preset_row)
                .child(textarea_field(
                    theme,
                    "CONTENT",
                    inputs,
                    "box_content",
                    150.0,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child({
                            let (fill_raw, stroke_raw) =
                                if let ComplexModalState::BoxBlock { fill, stroke, .. } =
                                    &modal.state
                                {
                                    (fill.as_str(), stroke.as_str())
                                } else {
                                    ("", "")
                                };
                            let fill_color = BackgroundColor::from_typst(fill_raw);
                            let stroke_color = parse_stroke_typst(stroke_raw).1;
                            let mut row =
                                div().flex().flex_row().gap(px(4.0)).flex_1().min_w(px(0.0));
                            row = row.child(labeled_color_field(
                                theme,
                                "FILL",
                                "box_fill",
                                "box-fill-pick",
                                fill_color.as_ref(),
                                "#f8fafc",
                                dispatch,
                                ColorTarget::BoxFill,
                                "Box fill color",
                                fill_color.is_some(),
                                inputs,
                            ));
                            row = row.child(labeled_color_field(
                                theme,
                                "STROKE",
                                "box_stroke",
                                "box-stroke-pick",
                                stroke_color.as_ref(),
                                "#e2e8f0",
                                dispatch,
                                ColorTarget::BoxStroke,
                                "Box border color",
                                stroke_color.is_some(),
                                inputs,
                            ));
                            row
                        })
                        .child(field(theme, "RADIUS", inputs, "box_radius", None)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "INSET", inputs, "box_inset", None))
                        .child(field(theme, "WIDTH", inputs, "box_width", None)),
                )
                .into_any_element()
        },
        | ComplexModalState::Link { url, label } => {
            let _ = (url, label);
            div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "URL", inputs, "link_url", None))
                        .child(field(theme, "LABEL", inputs, "link_label", None)),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_muted())
                        .child("External links open in the system browser."),
                )
                .into_any_element()
        },
        | ComplexModalState::TitleSlide {
            title,
            subtitle,
            author,
            date,
            version,
            institution,
            extra_args,
            body,
        } => {
            let _ = (title, subtitle, author, date, version, institution, body);
            let mut body_el = div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "TITLE", inputs, "title_title", None))
                        .child(field(theme, "SUBTITLE", inputs, "title_subtitle", None)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "AUTHOR", inputs, "title_author", None))
                        .child(field(
                            theme,
                            "INSTITUTION",
                            inputs,
                            "title_institution",
                            None,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "DATE", inputs, "title_date", None))
                        .child(field(theme, "VERSION", inputs, "title_version", None)),
                )
                .child(section_label("ADDITIONAL ARGUMENTS", theme));
            for i in 0..extra_args.len() {
                let mut row = div().flex().flex_row().items_end().gap_2().w_full();
                row = row
                    .child(field(
                        theme,
                        &format!("KEY {}", i + 1),
                        inputs,
                        &format!("title_extra_key_{i}"),
                        None,
                    ))
                    .child(field(
                        theme,
                        &format!("VALUE {}", i + 1),
                        inputs,
                        &format!("title_extra_val_{i}"),
                        None,
                    ))
                    .child(ghost_button(
                        ("title-del-arg", i),
                        "✕",
                        dispatch,
                        Message::ModalTitleSlideRemoveExtraArg(i),
                    ));
                body_el = body_el.child(row);
            }
            body_el = body_el
                .child(secondary_button(
                    "title-add-arg",
                    "+ Argument",
                    dispatch,
                    Message::ModalTitleSlideAddExtraArg,
                ))
                .child(textarea_field(
                    theme,
                    "ADDITIONAL BODY",
                    inputs,
                    "title_body",
                    110.0,
                ));
            body_el.into_any_element()
        },
        | ComplexModalState::Badge {
            label,
            fill,
            text_color,
        } => {
            let _ = (label, fill, text_color);
            div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "LABEL", inputs, "badge_label", None))
                        .child({
                            let (fill_raw, text_raw) =
                                if let ComplexModalState::Badge { fill, text_color, .. } =
                                    &modal.state
                                {
                                    (fill.as_str(), text_color.as_str())
                                } else {
                                    ("", "")
                                };
                            let fill_color = BackgroundColor::from_typst(fill_raw);
                            let text_color = BackgroundColor::from_typst(text_raw);
                            let mut row =
                                div().flex().flex_row().gap(px(4.0)).flex_1().min_w(px(0.0));
                            row = row.child(labeled_color_field(
                                theme,
                                "FILL",
                                "badge_fill",
                                "badge-fill-pick",
                                fill_color.as_ref(),
                                "#1f6feb",
                                dispatch,
                                ColorTarget::BadgeFill,
                                "Badge fill color",
                                fill_color.is_some(),
                                inputs,
                            ));
                            row = row.child(labeled_color_field(
                                theme,
                                "TEXT COLOR",
                                "badge_text_color",
                                "badge-text-pick",
                                text_color.as_ref(),
                                "#ffffff",
                                dispatch,
                                ColorTarget::BadgeTextColor,
                                "Badge text color",
                                text_color.is_some(),
                                inputs,
                            ));
                            row
                        }),
                )
                .into_any_element()
        },
        | ComplexModalState::Video {
            source,
            caption,
            duration,
            quality,
            style,
            width,
        } => {
            let _ = (source, caption, duration, quality, style, width);
            let qualities = [("720p", "720p"), ("1080p", "1080p"), ("4k", "4K")];
            let mut q_row = div().flex().flex_row().gap_1();
            for (id, label) in qualities {
                q_row = q_row.child(ghost_button(
                    format!("video-quality-{id}"),
                    label,
                    dispatch,
                    Message::ModalVideoSetQuality(id.to_string()),
                ));
            }
            div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "SOURCE", inputs, "video_source", None))
                        .child(field(theme, "CAPTION", inputs, "video_caption", None)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "DURATION", inputs, "video_duration", None))
                        .child(field(theme, "WIDTH", inputs, "video_width", None)),
                )
                .child(section_label("QUALITY", theme))
                .child(q_row)
                .into_any_element()
        },
        | ComplexModalState::Audio {
            source,
            is_player,
            title,
            artist,
            autoplay,
            loop_playback,
            volume,
            width,
        } => {
            let _ = (source, title, artist, width);
            let mut content = div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "SOURCE", inputs, "audio_source", None))
                        .child(field(theme, "TITLE", inputs, "audio_title", None)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(field(theme, "ARTIST", inputs, "audio_artist", None))
                        .child(field(theme, "WIDTH", inputs, "audio_width", None)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(chip_button(
                            "audio-player",
                            "Player controls",
                            *is_player,
                            dispatch,
                            Message::ModalAudioSetIsPlayer(true),
                        ))
                        .child(chip_button(
                            "audio-inline",
                            "Inline",
                            !*is_player,
                            dispatch,
                            Message::ModalAudioSetIsPlayer(false),
                        ))
                        .child(chip_button(
                            "audio-autoplay",
                            "Autoplay",
                            *autoplay,
                            dispatch,
                            Message::ModalAudioToggleAutoplay,
                        ))
                        .child(chip_button(
                            "audio-loop",
                            "Loop",
                            *loop_playback,
                            dispatch,
                            Message::ModalAudioToggleLoop,
                        )),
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
                                .child(format!("Volume: {:.0}%", volume * 100.0)),
                        )
                        .child(ghost_button(
                            "audio-vol-down",
                            "−",
                            dispatch,
                            Message::ModalAudioSetVolume((volume - 0.1).clamp(0.0, 1.0)),
                        ))
                        .child(ghost_button(
                            "audio-vol-up",
                            "+",
                            dispatch,
                            Message::ModalAudioSetVolume((volume + 0.1).clamp(0.0, 1.0)),
                        )),
                );
            content = content.child(actions_row(div().flex().flex_row().gap_2().child(
                secondary_button(
                    "audio-mute",
                    "Mute",
                    dispatch,
                    Message::ModalAudioSetVolume(0.0),
                ),
            )));
            content.into_any_element()
        },
    };

    let callee = modal.callee.trim_start_matches('#');
    let title = match callee {
        | "table" => "Edit table",
        | "chart" | "chart-bar" | "chart-pie" | "chart-line" | "plot" => "Edit chart",
        | "grid" | "cols" | "columns" | "two-columns" => "Edit column grid",
        | "callout" | "note" | "tip" | "warning" | "info" | "alert" | "quote" => "Edit callout",
        | "box" | "block" | "rect" => "Edit box",
        | "link" => "Edit link",
        | "title-slide" => "Edit title slide",
        | "badge" => "Edit badge",
        | "video" => "Edit video",
        | "audio" | "audio-player" => "Edit audio",
        | _ => "Edit element",
    };

    let footer = actions_row(
        div()
            .flex()
            .flex_row()
            .gap_2()
            .child(secondary_button(
                "complex-cancel",
                "Cancel",
                dispatch,
                Message::CloseComplexModal,
            ))
            .child(primary_button(
                "complex-apply",
                "Apply changes",
                dispatch,
                Message::ApplyComplexModal,
            )),
    );

    modal_shell(
        "modal-complex",
        theme,
        720.0,
        title,
        Some(format!(
            "Slide {} · structured properties update the Typst source directly.",
            modal.slide_idx + 1
        )),
        dispatch,
        Message::CloseComplexModal,
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(content)
            .child(footer),
    )
}

fn render_slide_transition_modal(
    theme: AppTheme,
    slide_idx: usize,
    current: Option<&str>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let mut list = div().flex().flex_col().gap_2().w_full();
    list = list.child(
        div()
            .id("transition-none")
            .w_full()
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(if current.is_none() {
                theme.accent()
            } else {
                theme.border_subtle()
            })
            .bg(if current.is_none() {
                theme.accent_soft()
            } else {
                theme.bg_subtle()
            })
            .px_3()
            .py_2()
            .cursor_pointer()
            .on_click({
                let d = dispatch.clone();
                move |_, window, cx| {
                    d.send(Message::SelectTransition(None), window, cx);
                }
            })
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_primary())
                    .child("Inherit default transition"),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_muted())
                    .child("Use the presentation-level default for this slide."),
            ),
    );
    for item in TRANSITIONS {
        let selected = current == Some(item.id);
        list = list.child(
            div()
                .id(format!("transition-{}", item.id))
                .w_full()
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(if selected {
                    theme.accent()
                } else {
                    theme.border_subtle()
                })
                .bg(if selected {
                    theme.accent_soft()
                } else {
                    theme.bg_subtle()
                })
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .cursor_pointer()
                .hover(|s| s.border_color(theme.accent()))
                .on_click({
                    let d = dispatch.clone();
                    let id = item.id.to_string();
                    move |_, window, cx| {
                        d.send(Message::SelectTransition(Some(id.clone())), window, cx);
                    }
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(if selected {
                                    theme.accent()
                                } else {
                                    theme.text_primary()
                                })
                                .child(item.name),
                        )
                        .child(badge(item.badge, theme.text_muted(), theme.bg_elevated()))
                        .child(div().flex_1())
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme.text_muted())
                                .child(item.category),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_secondary())
                        .child(item.desc),
                ),
        );
    }

    let current_owned = current.map(str::to_string);
    let apply_this = {
        let d = dispatch.clone();
        let t = current_owned.clone();
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            d.send(
                Message::ApplySlideTransition {
                    slide_idx,
                    transition: t.clone(),
                    all_slides: false,
                },
                window,
                cx,
            );
        }
    };
    let apply_all = {
        let d = dispatch.clone();
        let t = current_owned;
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            d.send(
                Message::ApplySlideTransition {
                    slide_idx,
                    transition: t.clone(),
                    all_slides: true,
                },
                window,
                cx,
            );
        }
    };

    let footer = actions_row(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(secondary_button(
                "transition-cancel",
                "Cancel",
                dispatch,
                Message::CloseModal,
            ))
            .child(
                gpui_component::button::Button::new("transition-apply-all")
                    .label("Apply to all slides")
                    .secondary()
                    .small()
                    .on_click(apply_all),
            )
            .child(
                gpui_component::button::Button::new("transition-apply")
                    .label("Apply to this slide")
                    .primary()
                    .small()
                    .on_click(apply_this),
            ),
    );

    modal_shell(
        "modal-transition",
        theme,
        600.0,
        format!("Slide {} transition", slide_idx + 1),
        Some("Choose the animation played when entering this slide.".to_string()),
        dispatch,
        Message::CloseModal,
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(list)
            .child(footer),
    )
}

fn render_element_transition_modal(
    theme: AppTheme,
    slide_idx: usize,
    block_idx: usize,
    order: usize,
    effect: &str,
    is_existing: bool,
    dispatch: &Dispatcher,
) -> AnyElement {
    let order_row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_size(px(11.5))
                .text_color(theme.text_secondary())
                .child("Reveal step"),
        )
        .child(ghost_button(
            "elem-order-dec",
            "−",
            dispatch,
            Message::SetElementTransitionOrder(order.saturating_sub(1).max(1)),
        ))
        .child(badge(
            format!("Step {order}"),
            theme.accent(),
            theme.accent_soft(),
        ))
        .child(ghost_button(
            "elem-order-inc",
            "+",
            dispatch,
            Message::SetElementTransitionOrder(order + 1),
        ));

    let mut effects = div().flex().flex_col().gap_1().w_full();
    for &(id, name, desc) in ELEMENT_EFFECTS {
        let selected = effect == id;
        effects = effects.child(
            div()
                .id(format!("elem-effect-{id}"))
                .w_full()
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(if selected {
                    theme.accent()
                } else {
                    theme.border_subtle()
                })
                .bg(if selected {
                    theme.accent_soft()
                } else {
                    theme.bg_subtle()
                })
                .px_3()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .hover(|s| s.border_color(theme.accent()))
                .on_click({
                    let d = dispatch.clone();
                    let id = id.to_string();
                    move |_, window, cx| {
                        d.send(
                            Message::SelectElementTransitionEffect(id.clone()),
                            window,
                            cx,
                        );
                    }
                })
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(if selected {
                            theme.accent()
                        } else {
                            theme.text_primary()
                        })
                        .child(name),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child(desc),
                ),
        );
    }

    let mut footer_buttons =
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(secondary_button(
                "elem-cancel",
                "Cancel",
                dispatch,
                Message::CloseModal,
            ));
    if is_existing {
        footer_buttons = footer_buttons.child(danger_button(
            "elem-remove",
            "Remove animation",
            dispatch,
            Message::RemoveElementTransition,
        ));
    }
    footer_buttons = footer_buttons.child(primary_button(
        "elem-apply",
        "Apply animation",
        dispatch,
        Message::ApplyElementTransition,
    ));

    modal_shell(
        "modal-element-transition",
        theme,
        560.0,
        "Element step animation",
        Some(format!(
            "Slide {} · block {} · plays as step {order}.",
            slide_idx + 1,
            block_idx + 1
        )),
        dispatch,
        Message::CloseModal,
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(order_row)
            .child(
                div()
                    .text_size(px(10.5))
                    .font_family("monospace")
                    .text_color(theme.accent())
                    .child(format!("#step({order}, effect: \"{effect}\")[ ... ]")),
            )
            .child(effects)
            .child(actions_row(footer_buttons)),
    )
}

fn render_move_block_modal(
    app: &SlideEditorApp,
    from_slide_idx: usize,
    range: std::ops::Range<usize>,
    block_label: &str,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = app.theme;
    let total = app.doc.total_slides().max(1);
    let mut list = div().flex().flex_col().gap_1().w_full();
    for idx in 0..total {
        let title = app
            .slide_titles
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("Slide {}", idx + 1));
        let is_current = idx == from_slide_idx;
        list = list.child(
            div()
                .id(("move-target", idx))
                .w_full()
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(theme.border_subtle())
                .bg(theme.bg_subtle())
                .px_3()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .hover(|s| s.border_color(theme.accent()))
                .on_click({
                    let d = dispatch.clone();
                    let range = range.clone();
                    move |_, window, cx| {
                        d.send(
                            Message::MoveBlockToSlide {
                                from_slide_idx,
                                block_range: range.clone(),
                                to_slide_idx: idx,
                            },
                            window,
                            cx,
                        );
                    }
                })
                .child(badge(
                    format!("{}", idx + 1),
                    theme.text_muted(),
                    theme.bg_card(),
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(11.5))
                        .text_color(theme.text_primary())
                        .child(title),
                )
                .when(is_current, |this| {
                    this.child(badge("CURRENT", theme.accent(), theme.accent_soft()))
                }),
        );
    }

    modal_shell(
        "modal-move-block",
        theme,
        520.0,
        format!("Move “{block_label}” to slide"),
        Some(format!(
            "Source: slide {}. Pick a destination slide.",
            from_slide_idx + 1
        )),
        dispatch,
        Message::CloseModal,
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(list)
            .child(actions_row(secondary_button(
                "move-cancel",
                "Cancel",
                dispatch,
                Message::CloseModal,
            ))),
    )
}

fn popover_shell(
    theme: AppTheme,
    content: impl IntoElement,
    dispatch: &Dispatcher,
) -> AnyElement {
    let d = dispatch.clone();
    div()
        .id("context-menu-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
            d.send(Message::CloseModal, window, cx);
        })
        .child(
            div()
                .id("context-menu-popover")
                .absolute()
                .top(px(150.0))
                .right(px(16.0))
                .w(px(300.0))
                .max_h(relative(0.72))
                .overflow_y_scroll()
                .rounded(px(RADIUS_MD))
                .bg(theme.bg_elevated())
                .border_1()
                .border_color(theme.border_color())
                .shadow_lg()
                .p(px(6.0))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(content),
        )
        .into_any_element()
}

fn render_slide_context_menu(
    app: &SlideEditorApp,
    slide_idx: usize,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = app.theme;
    let total = app.doc.total_slides().max(1);
    let mut menu = div().flex().flex_col().gap(px(2.0)).w_full();
    menu = menu
        .child(
            div()
                .px_2()
                .py_1()
                .text_size(px(10.0))
                .text_color(theme.text_muted())
                .child(format!("SLIDE {}", slide_idx + 1)),
        )
        .child(ghost_button(
            "ctx-slide-select",
            "Go to slide",
            dispatch,
            Message::SelectSlide(slide_idx),
        ))
        .child(ghost_button(
            "ctx-slide-before",
            "Insert slide before",
            dispatch,
            Message::InsertSlideAt(slide_idx),
        ))
        .child(ghost_button(
            "ctx-slide-after",
            "Insert slide after",
            dispatch,
            Message::InsertSlideAt(slide_idx + 1),
        ))
        .child(ghost_button(
            "ctx-slide-dup",
            "Duplicate slide",
            dispatch,
            Message::DuplicateSlide(slide_idx),
        ))
        .child(ghost_button(
            "ctx-slide-up",
            "Move slide up",
            dispatch,
            Message::MoveSlide {
                from_idx: slide_idx,
                to_idx: slide_idx.saturating_sub(1),
            },
        ))
        .child(ghost_button(
            "ctx-slide-down",
            "Move slide down",
            dispatch,
            Message::MoveSlide {
                from_idx: slide_idx,
                to_idx: (slide_idx + 1).min(total.saturating_sub(1)),
            },
        ))
        .child(ghost_button(
            "ctx-slide-transition",
            "Transition…",
            dispatch,
            Message::OpenTransitionModal(slide_idx),
        ))
        .child(danger_button(
            "ctx-slide-delete",
            "Delete slide",
            dispatch,
            Message::DeleteSlide(slide_idx),
        ));
    popover_shell(theme, menu, dispatch)
}

fn render_block_context_menu(
    app: &SlideEditorApp,
    slide_idx: usize,
    block_idx: usize,
    range: std::ops::Range<usize>,
    block_label: &str,
    block_id: &str,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = app.theme;
    let block = app
        .engine
        .slides
        .get(slide_idx)
        .and_then(|s| s.blocks.get(block_idx));
    let raw = block.map(|b| b.raw().to_string()).unwrap_or_default();
    let is_func = matches!(block, Some(WysiwygBlock::FuncCall { .. }));
    let callee = match block {
        | Some(WysiwygBlock::FuncCall { callee, .. }) => callee.clone(),
        | _ => String::new(),
    };
    let mut menu = div().flex().flex_col().gap(px(2.0)).w_full();
    menu = menu
        .child(
            div()
                .px_2()
                .py_1()
                .text_size(px(10.0))
                .text_color(theme.text_muted())
                .child(format!("{block_label} · BLOCK {}", block_idx + 1)),
        )
        .child(ghost_button(
            "ctx-block-edit",
            "Edit in place",
            dispatch,
            Message::ActivateBlock {
                slide_idx,
                id: block_id.to_string(),
                range: range.clone(),
                raw: raw.clone(),
            },
        ))
        .when(is_func, |this| {
            this.child(ghost_button(
                "ctx-block-element",
                "Edit element…",
                dispatch,
                Message::OpenComplexModal {
                    slide_idx,
                    block_id: block_id.to_string(),
                    range: range.clone(),
                    raw: raw.clone(),
                    callee: callee.clone(),
                },
            ))
        })
        .child(ghost_button(
            "ctx-block-raw",
            "Toggle raw code",
            dispatch,
            Message::ToggleBlockRawCode(block_id.to_string()),
        ))
        .child(ghost_button(
            "ctx-block-up",
            "Move up",
            dispatch,
            Message::MoveBlockUp { slide_idx, block_idx },
        ))
        .child(ghost_button(
            "ctx-block-down",
            "Move down",
            dispatch,
            Message::MoveBlockDown { slide_idx, block_idx },
        ))
        .child(ghost_button(
            "ctx-block-spacing-more",
            "Increase spacing",
            dispatch,
            Message::AdjustBlockSpacing {
                slide_idx,
                block_idx,
                delta_pt: 4,
            },
        ))
        .child(ghost_button(
            "ctx-block-spacing-less",
            "Decrease spacing",
            dispatch,
            Message::AdjustBlockSpacing {
                slide_idx,
                block_idx,
                delta_pt: -4,
            },
        ))
        .child(ghost_button(
            "ctx-block-dup",
            "Duplicate block",
            dispatch,
            Message::DuplicateBlock(range.clone()),
        ))
        .child(ghost_button(
            "ctx-block-transition",
            "Step animation…",
            dispatch,
            Message::OpenElementTransitionModal { slide_idx, block_idx },
        ))
        .child(ghost_button(
            "ctx-block-move-slide",
            "Move to slide…",
            dispatch,
            Message::OpenMoveBlockModal {
                from_slide_idx: slide_idx,
                block_idx,
                range: range.clone(),
                block_label: block_label.to_string(),
            },
        ))
        .child(danger_button(
            "ctx-block-delete",
            "Delete block",
            dispatch,
            Message::DeleteBlockAtRange(range),
        ));
    popover_shell(theme, menu, dispatch)
}

fn render_font_selector_modal(
    theme: AppTheme,
    inputs: &ModalInputs<'_>,
    search_query: &str,
    current_font: &str,
    is_inline: bool,
    selected_text: Option<&str>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let subtitle = if is_inline {
        selected_text
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                format!(
                    "Wrap selected text “{}” with #font(\"...\")[...].",
                    truncate_chars(s, 32)
                )
            })
            .unwrap_or_else(|| {
                "Inserts inline #font(\"...\")[] into the current text block. Pick a font family."
                    .to_string()
            })
    } else {
        "Choose the presentation default font (#set text(font: ...)).".to_string()
    };

    let mut all_fonts: Vec<&slide_core::font::FontFamilyInfo> =
        slide_core::font::get_system_fonts().values().collect();
    all_fonts.sort_by(|a, b| a.name.cmp(&b.name));
    let q = search_query.trim().to_lowercase();
    let filtered: Vec<_> = all_fonts
        .into_iter()
        .filter(|f| q.is_empty() || f.name.to_lowercase().contains(&q))
        .collect();

    let mut list = div()
        .id("font-list-scroll")
        .w_full()
        .h(px(280.0))
        .overflow_y_scroll()
        .rounded(px(RADIUS_MD))
        .bg(theme.bg_subtle())
        .p_2()
        .flex()
        .flex_col()
        .gap_1();
    for font in filtered {
        let is_current = font.name.eq_ignore_ascii_case(current_font);
        let name = font.name.clone();
        let name_for_primary = name.clone();
        let name_for_alt = name.clone();
        let primary_msg = if is_inline {
            Message::ApplyInlineFont(name_for_primary)
        } else {
            Message::SelectFont(name_for_primary)
        };
        let alt_msg = if is_inline {
            Message::SelectFont(name_for_alt)
        } else {
            Message::ApplyInlineFont(name_for_alt)
        };
        let d = dispatch.clone();
        let d2 = dispatch.clone();
        let font_row_id = format!("font-row-{}", font.name);
        let font_name_id = format!("font-name-{}", font.name);
        list = list.child(
            div()
                .id(font_row_id)
                .w_full()
                .rounded(px(6.0))
                .border_1()
                .border_color(if is_current {
                    theme.accent()
                } else {
                    theme.border_subtle()
                })
                .bg(if is_current {
                    theme.accent_soft()
                } else {
                    theme.bg_card()
                })
                .px_2()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id(font_name_id)
                        .flex_1()
                        .text_size(px(12.0))
                        .text_color(if is_current {
                            theme.accent()
                        } else {
                            theme.text_primary()
                        })
                        .child(name)
                        .cursor_pointer()
                        .on_click(move |_, window, cx| {
                            d.send(primary_msg.clone(), window, cx);
                        }),
                )
                .child(
                    gpui_component::button::Button::new(("font-alt", name_for_alt_len(&font.name)))
                        .label(if is_inline {
                            "Set default"
                        } else {
                            "+ Inline"
                        })
                        .ghost()
                        .small()
                        .on_click(move |_, window, cx| {
                            d2.send(alt_msg.clone(), window, cx);
                        }),
                )
                .when(is_current, |this| {
                    this.child(badge("ACTIVE", gpui::rgb(0xffffff).into(), theme.accent()))
                }),
        );
    }

    let content = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(field(
            theme,
            "SEARCH FONTS",
            inputs,
            "font_search",
            Some("Search installed font families by name."),
        ))
        .child(list)
        .child(actions_row(secondary_button(
            "font-close",
            "Close",
            dispatch,
            Message::CloseModal,
        )));

    modal_shell(
        "modal-font",
        theme,
        540.0,
        if is_inline {
            "Apply font to text"
        } else {
            "Choose presentation font"
        },
        Some(subtitle),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn name_for_alt_len(name: &str) -> usize {
    name.len()
}

fn truncate_chars(
    text: &str,
    max: usize,
) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut s: String = text.chars().take(max.saturating_sub(3)).collect();
        s.push_str("...");
        s
    }
}

fn render_header_footer_modal(
    theme: AppTheme,
    inputs: &ModalInputs<'_>,
    header_enabled: bool,
    header_left: &str,
    header_right: &str,
    footer_enabled: bool,
    footer_left: &str,
    footer_right_mode: usize,
    footer_right_custom: &str,
    dispatch: &Dispatcher,
) -> AnyElement {
    let mut content = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(toggle_checkbox(
            "hf-header-enabled",
            "Show header on slides",
            header_enabled,
            theme,
            dispatch,
            Message::ToggleHeaderEnabled,
        ));

    if header_enabled {
        content = content.child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .w_full()
                .child(field(
                    theme,
                    "LEFT HEADER",
                    inputs,
                    "header_left",
                    Some("e.g. Presentation topic"),
                ))
                .child(field(
                    theme,
                    "RIGHT HEADER",
                    inputs,
                    "header_right",
                    Some("e.g. Chapter or date"),
                )),
        );
    }

    content = content.child(toggle_checkbox(
        "hf-footer-enabled",
        "Show footer on slides",
        footer_enabled,
        theme,
        dispatch,
        Message::ToggleFooterEnabled,
    ));

    if footer_enabled {
        let mut modes = div().flex().flex_row().gap_1();
        for (mode, label) in [(0usize, "Page number"), (1, "Custom text"), (2, "None")] {
            modes = modes.child(chip_button(
                ("hf-footer-mode", mode),
                label,
                footer_right_mode == mode,
                dispatch,
                Message::FooterRightModeChanged(mode),
            ));
        }
        content = content
            .child(field(
                theme,
                "LEFT FOOTER",
                inputs,
                "footer_left",
                Some("Leave blank for an empty footer."),
            ))
            .child(section_label("RIGHT FOOTER", theme))
            .child(modes);
        if footer_right_mode == 1 {
            content = content.child(field(
                theme,
                "CUSTOM RIGHT FOOTER",
                inputs,
                "footer_right_custom",
                None,
            ));
        }
    }

    let preview_left = if header_enabled && !header_left.is_empty() {
        header_left
    } else {
        "Header left"
    };
    let preview_right = if header_enabled && !header_right.is_empty() {
        header_right
    } else {
        "Header right"
    };
    let preview_footer_left = if footer_enabled && !footer_left.is_empty() {
        footer_left
    } else if footer_enabled {
        "Footer left"
    } else {
        ""
    };
    let preview_footer_right = if footer_enabled && footer_right_mode == 0 {
        "1 / 10"
    } else if footer_enabled && footer_right_mode == 1 {
        footer_right_custom
    } else {
        ""
    };

    let preview = div()
        .w_full()
        .rounded(px(RADIUS_SM))
        .bg(theme.bg_subtle())
        .border_1()
        .border_color(theme.border_subtle())
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .text_size(px(9.0))
                .text_color(theme.text_muted())
                .child(if header_enabled {
                    preview_left.to_string()
                } else {
                    "Header off".to_string()
                })
                .child(if header_enabled {
                    preview_right.to_string()
                } else {
                    String::new()
                }),
        )
        .child(
            div()
                .h(px(44.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .bg(theme.bg_card())
                .text_size(px(11.0))
                .text_color(theme.text_muted())
                .child("Slide content"),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .text_size(px(9.0))
                .text_color(theme.text_muted())
                .child(if footer_enabled {
                    preview_footer_left.to_string()
                } else {
                    "Footer off".to_string()
                })
                .child(preview_footer_right.to_string()),
        );

    content = content
        .child(section_label("LAYOUT PREVIEW", theme))
        .child(preview)
        .child(actions_row(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(secondary_button(
                    "hf-cancel",
                    "Cancel",
                    dispatch,
                    Message::CloseModal,
                ))
                .child(primary_button(
                    "hf-apply",
                    "Apply to document",
                    dispatch,
                    Message::ApplyHeaderFooterSettings,
                )),
        ));

    modal_shell(
        "modal-header-footer",
        theme,
        560.0,
        "Header & footer",
        Some("Customize the top header and bottom footer on every slide.".to_string()),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn render_template_library_modal(
    theme: AppTheme,
    dispatch: &Dispatcher,
) -> AnyElement {
    let templates = [
        (
            "Title Hero",
            "Hero title slide with subtitle, presenter name, and date.",
            "TITLE",
            0usize,
        ),
        (
            "Two-Column Comparison",
            "Side-by-side comparison cards for contrasting ideas.",
            "LAYOUT",
            1,
        ),
        (
            "Three Feature Pillars",
            "Three equal columns highlighting product pillars.",
            "LAYOUT",
            2,
        ),
        (
            "Code & Commentary",
            "Code block paired with explanatory bullets.",
            "CODE",
            3,
        ),
        (
            "KPI Metrics",
            "Three metric cards showing headline numbers.",
            "DATA",
            4,
        ),
        (
            "Quote Spotlight",
            "Centered quotation with attribution.",
            "TEXT",
            5,
        ),
        (
            "Roadmap Timeline",
            "Checklist-style phased roadmap.",
            "PLAN",
            6,
        ),
        (
            "Closing Q&A",
            "Thank-you slide with contact details.",
            "CLOSING",
            7,
        ),
    ];
    let mut grid = div().w_full().flex().flex_row().flex_wrap().gap_2();
    for (title, desc, tag, idx) in templates {
        grid = grid.child(
            div()
                .id(("template", idx))
                .w(px(244.0))
                .rounded(px(RADIUS_MD))
                .border_1()
                .border_color(theme.border_subtle())
                .bg(theme.bg_subtle())
                .p_3()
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
                                .text_size(px(12.0))
                                .text_color(theme.text_primary())
                                .child(title),
                        )
                        .child(badge(tag, theme.accent(), theme.accent_soft())),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .line_height(relative(1.4))
                        .text_color(theme.text_secondary())
                        .child(desc),
                )
                .child(secondary_button(
                    ("template-insert", idx),
                    "Insert slide",
                    dispatch,
                    Message::InsertTemplateSlide(idx),
                )),
        );
    }

    modal_shell(
        "modal-templates",
        theme,
        620.0,
        "Slide template library",
        Some("Insert a pre-designed slide layout into the current deck.".to_string()),
        dispatch,
        Message::CloseModal,
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(grid)
            .child(actions_row(secondary_button(
                "templates-close",
                "Close",
                dispatch,
                Message::CloseModal,
            ))),
    )
}

fn render_health_modal(
    theme: AppTheme,
    issues: &[slide_core::compiler::PresentationHealthIssue],
    pacing: &slide_core::pacing::DeckPacingReport,
    dispatch: &Dispatcher,
) -> AnyElement {
    let stats = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .w_full()
        .child(crate::ui::widgets::stat_pill(
            "ESTIMATED TALK TIME",
            format!("~{}", pacing.formatted_duration),
            theme,
        ))
        .child(crate::ui::widgets::stat_pill(
            "SLIDES",
            format!(
                "{} · avg {}s",
                pacing.total_slides, pacing.avg_seconds_per_slide
            ),
            theme,
        ))
        .child(crate::ui::widgets::stat_pill(
            "NOTES COVERAGE",
            format!("{}%", pacing.notes_coverage_percent),
            theme,
        ))
        .child(crate::ui::widgets::stat_pill(
            "RHYTHM SCORE",
            format!("{} / 100", pacing.rhythm_score),
            theme,
        ));

    let mut content = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(stats)
        .child(
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .px_3()
                .py_2()
                .text_size(px(11.0))
                .text_color(theme.text_secondary())
                .child(format!(
                    "Duration range: {} · {} optimal · {} dense · {} overloaded · {} brisk",
                    pacing.duration_range,
                    pacing.optimal_count,
                    pacing.dense_count,
                    pacing.overloaded_count,
                    pacing.brisk_count
                )),
        )
        .child(section_label(format!("ISSUES ({})", issues.len()), theme));

    if issues.is_empty() {
        content = content.child(
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .border_l_2()
                .border_color(theme.success())
                .px_3()
                .py_2()
                .text_size(px(11.5))
                .text_color(theme.success())
                .child("No structural or pacing issues found. Your deck looks healthy."),
        );
    } else {
        let mut issue_list = div().flex().flex_col().gap_2().w_full();
        for issue in issues.iter().take(20) {
            let color = match issue.severity {
                | slide_core::compiler::HealthSeverity::Error => theme.danger(),
                | slide_core::compiler::HealthSeverity::Warning => theme.warning(),
                | slide_core::compiler::HealthSeverity::Info => theme.accent_cyan(),
            };
            let label = match issue.severity {
                | slide_core::compiler::HealthSeverity::Error => "ERROR",
                | slide_core::compiler::HealthSeverity::Warning => "WARNING",
                | slide_core::compiler::HealthSeverity::Info => "INFO",
            };
            let mut card = div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .border_l_2()
                .border_color(color)
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(badge(label, color, theme.bg_card()))
                        .when_some(issue.slide_index, |this, idx| {
                            this.child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(theme.text_muted())
                                    .child(format!("Slide {}", idx + 1)),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_primary())
                        .child(issue.message.clone()),
                );
            if let Some(suggestion) = issue.suggestion.as_deref() {
                card = card.child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_secondary())
                        .child(suggestion.to_string()),
                );
            }
            issue_list = issue_list.child(card);
        }
        content = content.child(issue_list);
    }

    if !pacing.checkpoint_recommendations.is_empty() {
        content = content.child(
            div()
                .text_size(px(10.5))
                .text_color(theme.text_secondary())
                .child(format!(
                    "Suggested checkpoint slides: {}",
                    pacing
                        .checkpoint_recommendations
                        .iter()
                        .map(|i| (i + 1).to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
        );
    }

    content = content.child(actions_row(secondary_button(
        "health-close",
        "Close",
        dispatch,
        Message::CloseModal,
    )));

    modal_shell(
        "modal-health",
        theme,
        660.0,
        "Deck health & pacing",
        Some("Audit slide density, speaker notes, and talk-time pacing.".to_string()),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn render_command_palette_modal(
    theme: AppTheme,
    inputs: &ModalInputs<'_>,
    query: &str,
    selected_idx: usize,
    dispatch: &Dispatcher,
) -> AnyElement {
    let actions = get_palette_actions();
    let q = query.trim().to_lowercase();
    let filtered: Vec<(usize, &CommandPaletteAction)> = actions
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            q.is_empty()
                || a.title.to_lowercase().contains(&q)
                || a.category.to_lowercase().contains(&q)
                || a.shortcut.to_lowercase().contains(&q)
        })
        .collect();

    let mut list = div()
        .id("palette-list-scroll")
        .w_full()
        .max_h(px(360.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(2.0));
    for (filtered_idx, (orig_idx, action)) in filtered.iter().enumerate() {
        let selected = filtered_idx == selected_idx;
        let d = dispatch.clone();
        let idx_val = filtered_idx;
        list = list.child(
            div()
                .id(format!("palette-item-{orig_idx}"))
                .w_full()
                .rounded(px(6.0))
                .border_1()
                .border_color(if selected {
                    theme.accent()
                } else {
                    theme.border_subtle()
                })
                .bg(if selected {
                    theme.accent_soft()
                } else {
                    theme.bg_card()
                })
                .px_2()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .hover(|s| s.border_color(theme.accent()))
                .on_click(move |_, window, cx| {
                    d.send(Message::CommandPaletteSelectIndex(idx_val), window, cx);
                    d.send(Message::CommandPaletteExecute, window, cx);
                })
                .child(
                    div()
                        .w(px(22.0))
                        .text_size(px(12.0))
                        .text_color(theme.accent())
                        .child(action.icon),
                )
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.0))
                        .text_color(theme.text_primary())
                        .child(action.title),
                )
                .child(badge(
                    action.category,
                    theme.text_muted(),
                    theme.bg_subtle(),
                ))
                .when(!action.shortcut.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_muted())
                            .child(action.shortcut),
                    )
                }),
        );
    }
    if filtered.is_empty() {
        list = list.child(
            div()
                .py_6()
                .flex()
                .justify_center()
                .text_size(px(11.5))
                .text_color(theme.text_muted())
                .child("No matching commands."),
        );
    }

    let content = div()
        .flex()
        .flex_col()
        .gap_2()
        .w_full()
        .child(field(
            theme,
            "COMMAND",
            inputs,
            "palette_query",
            Some("Type a command, category, or shortcut."),
        ))
        .child(list)
        .child(actions_row(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child("↑↓ select · Enter run · Esc close"),
                )
                .child(secondary_button(
                    "palette-close",
                    "Close",
                    dispatch,
                    Message::CloseModal,
                ))
                .child(primary_button(
                    "palette-run",
                    "Run",
                    dispatch,
                    Message::CommandPaletteExecute,
                )),
        ));

    modal_shell(
        "modal-palette",
        theme,
        600.0,
        "Command palette",
        Some("Run any editor command without leaving the keyboard.".to_string()),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn render_recovery_modal(
    theme: AppTheme,
    draft: &str,
    dispatch: &Dispatcher,
) -> AnyElement {
    let preview = draft.chars().take(1200).collect::<String>();
    let content = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme.text_secondary())
                .child(
                    "An unsaved recovery draft was found for this file. Restore it or discard it.",
                ),
        )
        .child(
            div()
                .id("modal-stderr-scroll")
                .w_full()
                .max_h(px(260.0))
                .overflow_y_scroll()
                .rounded(px(RADIUS_SM))
                .bg(theme.code_bg())
                .p_3()
                .font_family("monospace")
                .text_size(px(10.5))
                .text_color(theme.text_secondary())
                .child(preview),
        )
        .child(actions_row(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(danger_button(
                    "recovery-discard",
                    "Discard draft",
                    dispatch,
                    Message::DiscardRecoveryDraft,
                ))
                .child(primary_button(
                    "recovery-restore",
                    "Restore draft",
                    dispatch,
                    Message::RestoreRecoveryDraft(draft.to_string()),
                )),
        ));

    modal_shell(
        "modal-recovery",
        theme,
        620.0,
        "Recover unsaved draft",
        Some("Recovery draft detected".to_string()),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn render_cheatsheet_modal(
    theme: AppTheme,
    dispatch: &Dispatcher,
) -> AnyElement {
    let sections: [(&str, &[(&str, &str)]); 4] = [
        (
            "FILE",
            &[
                ("Ctrl+N", "New presentation"),
                ("Ctrl+O", "Open presentation"),
                ("Ctrl+S", "Save"),
                ("Ctrl+E", "Export"),
                ("Ctrl+W", "Close window"),
                ("Ctrl+Shift+N", "New window"),
            ],
        ),
        (
            "EDIT",
            &[
                ("Ctrl+Z", "Undo"),
                ("Ctrl+Y / Ctrl+Shift+Z", "Redo"),
                ("Ctrl+F", "Find and replace"),
                ("Ctrl+K / Ctrl+P", "Command palette"),
                ("Ctrl+D", "Duplicate slide"),
                ("Esc", "Close modal or cancel"),
            ],
        ),
        (
            "VIEW",
            &[
                ("Ctrl+B", "Toggle sidebar"),
                ("Ctrl+= / Ctrl+-", "Zoom in / out"),
                ("Ctrl+0", "Reset zoom"),
                ("F1", "This cheatsheet"),
                ("Alt+H", "Deck health & pacing"),
            ],
        ),
        (
            "PRESENT & EDIT",
            &[
                ("F5", "Present slides"),
                ("Alt+↑ / Alt+↓", "Move active slide up / down"),
                ("Double-click block", "Select, then edit in place"),
                ("Click block chip", "Jump to source"),
                ("Drag ⋮⋮ handle", "Reorder blocks"),
            ],
        ),
    ];

    let mut grid = div().w_full().flex().flex_row().flex_wrap().gap_3();
    for (title, rows) in sections {
        let mut col = div()
            .w(px(280.0))
            .rounded(px(RADIUS_SM))
            .bg(theme.bg_subtle())
            .border_1()
            .border_color(theme.border_subtle())
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .child(section_label(title, theme));
        for (key, desc) in rows {
            col = col.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(badge(*key, theme.accent(), theme.bg_card()))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_secondary())
                            .child(*desc),
                    ),
            );
        }
        grid = grid.child(col);
    }

    modal_shell(
        "modal-cheatsheet",
        theme,
        640.0,
        "Keyboard shortcuts & Typst cheatsheet",
        Some("Quick reference for editing, navigation, and presenting.".to_string()),
        dispatch,
        Message::CloseModal,
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(grid)
            .child(actions_row(secondary_button(
                "cheatsheet-close",
                "Close",
                dispatch,
                Message::CloseModal,
            ))),
    )
}

fn render_mnemonic_modal(
    theme: AppTheme,
    mnemonic: &str,
    dispatch: &Dispatcher,
) -> AnyElement {
    let content = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.code_bg())
                .border_1()
                .border_color(theme.border_active())
                .p_3()
                .font_family("monospace")
                .text_size(px(12.0))
                .line_height(relative(1.6))
                .text_color(theme.accent())
                .child(mnemonic.to_string()),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme.warning())
                .child("Write these words down now. They are the only way to recover this encrypted presentation."),
        )
        .child(actions_row(primary_button(
            "mnemonic-close",
            "I have saved it",
            dispatch,
            Message::CloseModal,
        )));

    modal_shell(
        "modal-mnemonic",
        theme,
        540.0,
        "Recovery mnemonic",
        Some("Generated BIP-39 recovery phrase".to_string()),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn render_unsaved_modal(
    app: &SlideEditorApp,
    target: Option<crate::types::WindowId>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = app.theme;
    let content = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme.text_secondary())
                .child(format!(
                    "“{}” has unsaved changes. Save before closing?",
                    app.doc.title
                )),
        )
        .child(actions_row(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(secondary_button(
                    "unsaved-cancel",
                    "Cancel",
                    dispatch,
                    Message::CancelCloseWindow,
                ))
                .child(danger_button(
                    "unsaved-discard",
                    "Discard & close",
                    dispatch,
                    Message::ForceCloseWindow(target),
                ))
                .child(primary_button(
                    "unsaved-save",
                    "Save & close",
                    dispatch,
                    Message::SaveAndCloseWindow(target),
                )),
        ));

    modal_shell(
        "modal-unsaved",
        theme,
        480.0,
        "Unsaved changes",
        None,
        dispatch,
        Message::CancelCloseWindow,
        content,
    )
}

/// Render the floating Find & Replace bar (non-modal overlay at top-right).
#[must_use]
pub fn render_search_bar(
    app: &SlideEditorApp,
    inputs: &ModalInputs<'_>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = app.theme;
    let st = &app.search_state;
    let match_label = if st.match_count > 0 {
        format!("{} / {}", st.current_match_idx + 1, st.match_count)
    } else {
        "0 matches".to_string()
    };

    let content = div()
        .w(px(420.0))
        .rounded(px(RADIUS_MD))
        .bg(theme.bg_elevated())
        .border_1()
        .border_color(theme.border_active())
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .shadow_lg()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_primary())
                        .child("Find & replace"),
                )
                .child(ghost_button(
                    "search-close",
                    "✕",
                    dispatch,
                    Message::CloseSearchBar,
                )),
        )
        .child(field(theme, "FIND", inputs, "search_query", None))
        .child(field(theme, "REPLACE", inputs, "replace_query", None))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(chip_button(
                    "search-regex",
                    ".*",
                    st.is_regex,
                    dispatch,
                    Message::ToggleSearchRegex,
                ))
                .child(chip_button(
                    "search-case",
                    "Aa",
                    st.case_sensitive,
                    dispatch,
                    Message::ToggleSearchCaseSensitive,
                ))
                .child(chip_button(
                    "search-word",
                    "Word",
                    st.whole_word,
                    dispatch,
                    Message::ToggleSearchWholeWord,
                ))
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_muted())
                        .child(match_label),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_1()
                .child(secondary_button(
                    "search-prev",
                    "Previous",
                    dispatch,
                    Message::FindPrevMatch,
                ))
                .child(secondary_button(
                    "search-next",
                    "Next",
                    dispatch,
                    Message::FindNextMatch,
                ))
                .child(ghost_button(
                    "search-replace",
                    "Replace",
                    dispatch,
                    Message::ExecuteReplaceCurrent,
                ))
                .child(ghost_button(
                    "search-replace-all",
                    "Replace all",
                    dispatch,
                    Message::ExecuteReplaceAllMatches,
                )),
        )
        .when_some(st.status_message.clone(), |this, status| {
            this.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_secondary())
                    .child(status),
            )
        });

    div()
        .absolute()
        .top(px(62.0))
        .right(px(18.0))
        .child(content)
        .into_any_element()
}

fn modal_color_picker_button(
    theme: AppTheme,
    id: &'static str,
    current: Option<&BackgroundColor>,
    fallback_hex: &str,
    dispatch: &Dispatcher,
    target: ColorTarget,
    title: &str,
    has_existing: bool,
) -> AnyElement {
    let display = current
        .cloned()
        .unwrap_or_else(|| BackgroundColor::new(fallback_hex));
    let d = dispatch.clone();
    let title = title.to_string();
    let color = current
        .cloned()
        .unwrap_or_else(|| BackgroundColor::new(fallback_hex));
    div()
        .id(id)
        .w(px(26.0))
        .h(px(24.0))
        .flex_shrink_0()
        .rounded(px(6.0))
        .bg(bg_hsla(&display))
        .border_1()
        .border_color(theme.border_strong())
        .cursor_pointer()
        .hover(|s| s.border_color(theme.accent()))
        .on_click(move |_, window, cx| {
            d.send(
                Message::OpenColorPicker {
                    target: target.clone(),
                    title: title.clone(),
                    color: color.clone(),
                    has_existing,
                },
                window,
                cx,
            );
        })
        .into_any_element()
}

fn labeled_color_field(
    theme: AppTheme,
    label: &str,
    input_key: &str,
    picker_id: &'static str,
    current: Option<&BackgroundColor>,
    fallback_hex: &str,
    dispatch: &Dispatcher,
    target: ColorTarget,
    picker_title: &str,
    has_existing: bool,
    inputs: &ModalInputs<'_>,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_end()
        .gap(px(4.0))
        .flex_1()
        .min_w(px(0.0))
        .child(field(theme, label, inputs, input_key, None))
        .child(modal_color_picker_button(
            theme,
            picker_id,
            current,
            fallback_hex,
            dispatch,
            target,
            picker_title,
            has_existing,
        ))
        .into_any_element()
}

const BG_COLOR_PRESETS: &[(&str, &str)] = &[
    ("Slate", "#0f172a"),
    ("Navy", "#1e293b"),
    ("Indigo", "#4f46e5"),
    ("Ocean", "#0ea5e9"),
    ("Emerald", "#059669"),
    ("Amber", "#d97706"),
    ("Rose", "#e11d48"),
    ("Violet", "#7c3aed"),
    ("White", "#ffffff"),
    ("Paper", "#f8fafc"),
];

const BG_GRADIENT_PRESETS: &[(&str, &str, &str, f32)] = &[
    ("Sunset", "#f97316", "#db2777", 135.0),
    ("Ocean", "#0ea5e9", "#4f46e5", 135.0),
    ("Aurora", "#10b981", "#6366f1", 120.0),
    ("Midnight", "#0f172a", "#312e81", 160.0),
    ("Ember", "#7f1d1d", "#f59e0b", 90.0),
    ("Mint", "#a7f3d0", "#0ea5e9", 45.0),
];

fn bg_field_suffix(field: BackgroundColorField) -> &'static str {
    match field {
        | BackgroundColorField::Solid => "solid",
        | BackgroundColorField::GradientStart => "start",
        | BackgroundColorField::GradientMid => "mid",
        | BackgroundColorField::GradientEnd => "end",
        | BackgroundColorField::Stroke => "stroke",
    }
}

fn bg_hsla(color: &BackgroundColor) -> Hsla {
    let (r, g, b) = color.rgb();
    let a = ((f32::from(color.alpha.min(100)) / 100.0) * 255.0).round() as u32;
    gpui::rgba((u32::from(r) << 24) | (u32::from(g) << 16) | (u32::from(b) << 8) | (a & 0xff))
        .into()
}

fn bg_color_editor(
    theme: AppTheme,
    label: &str,
    field: BackgroundColorField,
    color: &BackgroundColor,
    inputs: &ModalInputs<'_>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let suffix = bg_field_suffix(field);
    let hex_key = format!("bg_hex_{suffix}");
    let alpha_key = format!("bg_alpha_{suffix}");
    let d_pick = dispatch.clone();
    let pick_target = ColorTarget::BackgroundField(field);
    let pick_color = color.clone();
    let pick_title = label.to_string();
    let mut row = div().flex().flex_row().items_center().gap(px(6.0)).child(
        div()
            .id(("bg-color-pick", field as usize))
            .w(px(26.0))
            .h(px(24.0))
            .flex_shrink_0()
            .rounded(px(6.0))
            .bg(bg_hsla(color))
            .border_1()
            .border_color(theme.border_strong())
            .cursor_pointer()
            .hover(|s| s.border_color(theme.accent()))
            .on_click(move |_, window, cx| {
                d_pick.send(
                    Message::OpenColorPicker {
                        target: pick_target.clone(),
                        title: pick_title.clone(),
                        color: pick_color.clone(),
                        has_existing: true,
                    },
                    window,
                    cx,
                );
            }),
    );
    if let Some(state) = inputs.input(&hex_key) {
        row = row.child(div().flex_1().min_w(px(0.0)).child(text_input(state)));
    }
    if let Some(state) = inputs.input(&alpha_key) {
        row = row.child(div().w(px(52.0)).child(text_input(state)));
    }
    row = row.child(
        div()
            .text_size(px(10.0))
            .text_color(theme.text_muted())
            .child("%"),
    );
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .flex_1()
        .min_w(px(0.0))
        .child(section_label(label.to_string(), theme))
        .child(row)
        .into_any_element()
}

fn bg_num_field(
    theme: AppTheme,
    label: &str,
    key: &str,
    unit: &str,
    inputs: &ModalInputs<'_>,
) -> AnyElement {
    let mut col = div().flex().flex_col().gap(px(4.0)).w(px(108.0));
    col = col.child(section_label(label.to_string(), theme));
    if let Some(state) = inputs.input(key) {
        col = col.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(div().flex_1().min_w(px(0.0)).child(text_input(state)))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child(unit.to_string()),
                ),
        );
    }
    col.into_any_element()
}

fn render_background_modal(
    theme: AppTheme,
    state: &BackgroundModalState,
    inputs: &ModalInputs<'_>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let spec = &state.spec;
    let scope = state.scope;
    let is_element = scope == BackgroundScope::Element;

    // Scope selector
    let mut scope_row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .w_full()
        .child(section_label("TARGET", theme))
        .child(chip_button(
            "bg-scope-slide",
            "This slide",
            scope == BackgroundScope::Slide,
            dispatch,
            Message::Background(BackgroundEdit::SetScope(BackgroundScope::Slide)),
        ))
        .child(chip_button(
            "bg-scope-all",
            "All slides",
            scope == BackgroundScope::AllSlides,
            dispatch,
            Message::Background(BackgroundEdit::SetScope(BackgroundScope::AllSlides)),
        ));
    if !state.element_label.is_empty() {
        scope_row = scope_row.child(chip_button(
            "bg-scope-element",
            format!("Selected block · {}", state.element_label),
            is_element,
            dispatch,
            Message::Background(BackgroundEdit::SetScope(BackgroundScope::Element)),
        ));
    }

    // Kind selector
    let kinds: Vec<BackgroundKind> = if is_element {
        vec![
            BackgroundKind::None,
            BackgroundKind::Solid,
            BackgroundKind::LinearGradient,
            BackgroundKind::RadialGradient,
        ]
    } else {
        vec![
            BackgroundKind::None,
            BackgroundKind::Solid,
            BackgroundKind::LinearGradient,
            BackgroundKind::RadialGradient,
            BackgroundKind::Image,
        ]
    };
    let mut kind_row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(4.0));
    for kind in kinds {
        kind_row = kind_row.child(chip_button(
            ("bg-kind", kind as usize),
            kind.label(),
            spec.kind == kind,
            dispatch,
            Message::Background(BackgroundEdit::SetKind(kind)),
        ));
    }

    let mut controls = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .flex_1()
        .min_w(px(0.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(section_label("BACKGROUND TYPE", theme))
                .child(kind_row),
        );

    match spec.kind {
        | BackgroundKind::None => {
            controls = controls.child(
                div()
                    .w_full()
                    .rounded(px(RADIUS_SM))
                    .bg(theme.bg_subtle())
                    .border_1()
                    .border_color(theme.border_subtle())
                    .px_3()
                    .py_2()
                    .text_size(px(11.0))
                    .text_color(theme.text_secondary())
                    .child(if is_element {
                        "No background wrapper. The selected block keeps its normal styling."
                    } else {
                        "No background wrapper. The slide inherits the deck theme's page fill."
                    }),
            );
        },
        | BackgroundKind::Solid => {
            controls = controls
                .child(bg_color_editor(
                    theme,
                    "BACKGROUND COLOR",
                    BackgroundColorField::Solid,
                    &spec.solid,
                    inputs,
                    dispatch,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(section_label("QUICK COLORS", theme))
                        .child(bg_color_presets(theme, spec, dispatch)),
                );
        },
        | BackgroundKind::LinearGradient | BackgroundKind::RadialGradient => {
            controls = controls
                .child(bg_color_editor(
                    theme,
                    "START COLOR",
                    BackgroundColorField::GradientStart,
                    &spec.grad_start,
                    inputs,
                    dispatch,
                ))
                .child(bg_mid_toggle_row(theme, spec, inputs, dispatch))
                .child(bg_color_editor(
                    theme,
                    "END COLOR",
                    BackgroundColorField::GradientEnd,
                    &spec.grad_end,
                    inputs,
                    dispatch,
                ));
            if spec.kind == BackgroundKind::LinearGradient {
                let mut angle_row = div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(bg_num_field(theme, "ANGLE", "bg_angle", "deg", inputs));
                for angle in [0.0_f32, 45.0, 90.0, 135.0, 180.0, 270.0] {
                    angle_row = angle_row.child(ghost_button(
                        ("bg-angle", angle as usize),
                        format!("{}°", angle as i32),
                        dispatch,
                        Message::Background(BackgroundEdit::SetAngle(angle)),
                    ));
                }
                controls = controls.child(angle_row);
            } else {
                controls = controls.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_end()
                        .gap(px(6.0))
                        .child(bg_num_field(theme, "CENTER X", "bg_radial_x", "%", inputs))
                        .child(bg_num_field(theme, "CENTER Y", "bg_radial_y", "%", inputs))
                        .child(ghost_button(
                            "bg-radial-center",
                            "Center",
                            dispatch,
                            Message::Background(BackgroundEdit::SetRadialX(50)),
                        )),
                );
            }
            controls = controls.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(section_label("GRADIENT PRESETS", theme))
                    .child(bg_gradient_presets(theme, spec, dispatch)),
            );
        },
        | BackgroundKind::Image => {
            let mut image_row = div().flex().flex_row().items_end().gap(px(6.0)).w_full();
            if let Some(path_state) = inputs.input("bg_image_path") {
                let mut field_col = div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(section_label("IMAGE PATH", theme))
                    .child(text_input(path_state));
                field_col = field_col.child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child("Relative to the project root, e.g. assets/background.png"),
                );
                image_row = image_row.child(field_col);
            }
            image_row = image_row.child(secondary_button(
                "bg-browse-image",
                "Browse…",
                dispatch,
                Message::BackgroundBrowseImage,
            ));
            controls = controls.child(image_row).child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(section_label("IMAGE FIT", theme))
                    .child(chip_button(
                        "bg-fit-cover",
                        "Cover",
                        spec.image_fit == "cover",
                        dispatch,
                        Message::Background(BackgroundEdit::SetImageFit("cover".to_string())),
                    ))
                    .child(chip_button(
                        "bg-fit-contain",
                        "Contain",
                        spec.image_fit == "contain",
                        dispatch,
                        Message::Background(BackgroundEdit::SetImageFit("contain".to_string())),
                    ))
                    .child(chip_button(
                        "bg-fit-stretch",
                        "Stretch",
                        spec.image_fit == "stretch",
                        dispatch,
                        Message::Background(BackgroundEdit::SetImageFit("stretch".to_string())),
                    )),
            );
        },
    }

    // Frame & border controls
    if spec.kind != BackgroundKind::None {
        let frame = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .w_full()
            .pt(px(4.0))
            .border_t_1()
            .border_color(theme.border_subtle())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(section_label("FRAME & BORDER", theme))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_muted())
                            .child("Inset and radius turn the background into a framed card; border width 0 disables the stroke."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(bg_num_field(theme, "INSET", "bg_inset", "pt", inputs))
                    .child(bg_num_field(theme, "RADIUS", "bg_radius", "pt", inputs))
                    .child(bg_num_field(theme, "BORDER", "bg_stroke_w", "pt", inputs)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_wrap()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_muted())
                            .child("Radius:"),
                    )
                    .child(ghost_button(
                        "bg-radius-0",
                        "0",
                        dispatch,
                        Message::Background(BackgroundEdit::SetRadius(0.0)),
                    ))
                    .child(ghost_button(
                        "bg-radius-6",
                        "6",
                        dispatch,
                        Message::Background(BackgroundEdit::SetRadius(6.0)),
                    ))
                    .child(ghost_button(
                        "bg-radius-12",
                        "12",
                        dispatch,
                        Message::Background(BackgroundEdit::SetRadius(12.0)),
                    ))
                    .child(ghost_button(
                        "bg-radius-18",
                        "18",
                        dispatch,
                        Message::Background(BackgroundEdit::SetRadius(18.0)),
                    ))
                    .child(ghost_button(
                        "bg-radius-24",
                        "24",
                        dispatch,
                        Message::Background(BackgroundEdit::SetRadius(24.0)),
                    ))
                    .child(
                        div()
                            .w(px(8.0)),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_muted())
                            .child("Inset:"),
                    )
                    .child(ghost_button(
                        "bg-inset-0",
                        "0",
                        dispatch,
                        Message::Background(BackgroundEdit::SetInset(0.0)),
                    ))
                    .child(ghost_button(
                        "bg-inset-8",
                        "8",
                        dispatch,
                        Message::Background(BackgroundEdit::SetInset(8.0)),
                    ))
                    .child(ghost_button(
                        "bg-inset-12",
                        "12",
                        dispatch,
                        Message::Background(BackgroundEdit::SetInset(12.0)),
                    ))
                    .child(ghost_button(
                        "bg-inset-20",
                        "20",
                        dispatch,
                        Message::Background(BackgroundEdit::SetInset(20.0)),
                    )),
            )
            .child(bg_color_editor(
                theme,
                "BORDER COLOR",
                BackgroundColorField::Stroke,
                &spec.stroke,
                inputs,
                dispatch,
            ));
        controls = controls.child(frame);
    }

    // Preview column
    let preview_box = bg_preview(theme, spec);
    let syntax_code = div()
        .id("bg-syntax-preview")
        .w_full()
        .max_h(px(176.0))
        .overflow_y_scroll()
        .rounded(px(RADIUS_SM))
        .bg(theme.code_bg())
        .border_1()
        .border_color(theme.border_subtle())
        .p_2()
        .font_family("monospace")
        .text_size(px(9.5))
        .line_height(relative(1.5))
        .text_color(theme.text_secondary())
        .child(spec.syntax_preview(scope));

    let preview_col = div()
        .w(px(248.0))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(section_label("PREVIEW", theme))
        .child(preview_box)
        .child(section_label("TYPST SYNTAX", theme))
        .child(syntax_code);

    let main_row = div()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(16.0))
        .w_full()
        .child(controls)
        .child(preview_col);

    let apply_label = match scope {
        | BackgroundScope::Slide => "Apply to slide",
        | BackgroundScope::AllSlides => "Apply to all slides",
        | BackgroundScope::Element => {
            if state.has_existing {
                "Update block background"
            } else {
                "Wrap block"
            }
        },
    };
    let mut footer = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .w_full()
        .pt(px(4.0));
    if state.has_existing {
        footer = footer.child(danger_button(
            "bg-remove",
            "Remove background",
            dispatch,
            Message::BackgroundRemove,
        ));
    }
    footer = footer
        .child(div().flex_1())
        .child(secondary_button(
            "bg-cancel",
            "Cancel",
            dispatch,
            Message::CloseModal,
        ))
        .child(primary_button(
            "bg-apply",
            apply_label,
            dispatch,
            Message::BackgroundApply,
        ));

    let subtitle = match scope {
        | BackgroundScope::Slide => {
            "Style this slide with a scoped #set page(...) wrapper.".to_string()
        },
        | BackgroundScope::AllSlides => {
            "Apply the same background wrapper to every slide.".to_string()
        },
        | BackgroundScope::Element => {
            format!(
                "Wrap the selected {} in a #block(...)[...] background wrapper.",
                if state.element_label.is_empty() {
                    "block"
                } else {
                    &state.element_label
                }
            )
        },
    };

    let content = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .w_full()
        .child(scope_row)
        .child(main_row)
        .child(div().w_full().h(px(1.0)).bg(theme.border_subtle()))
        .child(footer);

    modal_shell(
        "modal-background",
        theme,
        780.0,
        "Background Studio",
        Some(subtitle),
        dispatch,
        Message::CloseModal,
        content,
    )
}

fn bg_mid_toggle_row(
    theme: AppTheme,
    spec: &BackgroundSpec,
    inputs: &ModalInputs<'_>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let d_toggle = dispatch.clone();
    let mut row = div().flex().flex_row().items_end().gap(px(8.0)).child(
        div().pb(px(4.0)).child(
            Checkbox::new("bg-mid-toggle")
                .checked(spec.grad_mid.is_some())
                .label("Middle stop")
                .on_click(move |next, window, cx| {
                    d_toggle.send(
                        Message::Background(BackgroundEdit::ToggleMidStop(*next)),
                        window,
                        cx,
                    );
                }),
        ),
    );
    if let Some(ref mid) = spec.grad_mid {
        row = row
            .child(bg_color_editor(
                theme,
                "MIDDLE COLOR",
                BackgroundColorField::GradientMid,
                mid,
                inputs,
                dispatch,
            ))
            .child(bg_num_field(theme, "MID POS", "bg_mid_pos", "%", inputs));
    }
    row.into_any_element()
}

fn bg_color_presets(
    theme: AppTheme,
    spec: &BackgroundSpec,
    dispatch: &Dispatcher,
) -> AnyElement {
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(5.0));
    for (idx, (_name, hex)) in BG_COLOR_PRESETS.iter().enumerate() {
        let d = dispatch.clone();
        let hex_static: &'static str = *hex;
        let active =
            spec.kind == BackgroundKind::Solid && spec.solid.css_hex().eq_ignore_ascii_case(hex);
        row = row.child(
            div()
                .id(("bg-swatch", idx))
                .w(px(22.0))
                .h(px(22.0))
                .rounded(px(6.0))
                .bg(bg_hsla(&BackgroundColor::new(hex_static)))
                .border_1()
                .border_color(if active {
                    theme.accent()
                } else {
                    theme.border_strong()
                })
                .cursor_pointer()
                .hover(|s| s.border_color(theme.accent()))
                .on_click(move |_, window, cx| {
                    d.send(
                        Message::Background(BackgroundEdit::ApplySolidPreset(hex_static)),
                        window,
                        cx,
                    );
                }),
        );
    }
    row.into_any_element()
}

fn bg_gradient_presets(
    theme: AppTheme,
    spec: &BackgroundSpec,
    dispatch: &Dispatcher,
) -> AnyElement {
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(5.0));
    for (idx, (_name, start, end, angle)) in BG_GRADIENT_PRESETS.iter().enumerate() {
        let d = dispatch.clone();
        let start_s: &'static str = *start;
        let end_s: &'static str = *end;
        let angle_v: f32 = *angle;
        let bg = linear_gradient(
            angle_v,
            linear_color_stop(bg_hsla(&BackgroundColor::new(start_s)), 0.0),
            linear_color_stop(bg_hsla(&BackgroundColor::new(end_s)), 1.0),
        );
        let active = spec.kind == BackgroundKind::LinearGradient
            && spec.grad_start.css_hex().eq_ignore_ascii_case(start_s)
            && spec.grad_end.css_hex().eq_ignore_ascii_case(end_s);
        row = row.child(
            div()
                .id(("bg-gpreset", idx))
                .w(px(46.0))
                .h(px(24.0))
                .rounded(px(6.0))
                .bg(bg)
                .border_1()
                .border_color(if active {
                    theme.accent()
                } else {
                    theme.border_strong()
                })
                .cursor_pointer()
                .hover(|s| s.border_color(theme.accent()))
                .on_click(move |_, window, cx| {
                    d.send(
                        Message::Background(BackgroundEdit::ApplyGradientPreset {
                            start: start_s,
                            end: end_s,
                            angle: angle_v,
                        }),
                        window,
                        cx,
                    );
                }),
        );
    }
    row.into_any_element()
}

fn bg_preview(
    theme: AppTheme,
    spec: &BackgroundSpec,
) -> AnyElement {
    let framed = spec.inset_pt > 0.0 || spec.radius_pt > 0.0 || spec.stroke_width_pt > 0.0;
    let inset_px = (spec.inset_pt * 0.5).clamp(0.0, 18.0);
    let radius_px = (spec.radius_pt * 0.6).clamp(0.0, 26.0);

    let paint_bg: Option<gpui::Background> = match spec.kind {
        | BackgroundKind::Solid => Some(gpui::solid_background(bg_hsla(&spec.solid))),
        | BackgroundKind::LinearGradient | BackgroundKind::RadialGradient => {
            let c1 = bg_hsla(&spec.grad_start);
            let c2 = bg_hsla(&spec.grad_end);
            let angle = if spec.kind == BackgroundKind::LinearGradient {
                spec.angle_deg
            } else {
                45.0
            };
            Some(linear_gradient(
                angle,
                linear_color_stop(c1, 0.0),
                linear_color_stop(c2, 1.0),
            ))
        },
        | _ => None,
    };

    let mut outer = div()
        .w_full()
        .h(px(132.0))
        .rounded(px(10.0))
        .overflow_hidden()
        .border_1()
        .border_color(theme.border_color())
        .flex()
        .bg(if framed {
            theme.bg_canvas()
        } else {
            theme.bg_subtle()
        });
    if framed {
        outer = outer.p(px(inset_px));
    }

    let mut inner = div()
        .flex_1()
        .h_full()
        .min_w(px(0.0))
        .rounded(px(if framed { radius_px } else { 0.0 }))
        .overflow_hidden();
    if let Some(bg) = paint_bg {
        inner = inner.bg(bg);
    }
    if framed && spec.stroke_width_pt > 0.0 {
        inner = if spec.stroke_width_pt > 2.0 {
            inner.border_2().border_color(bg_hsla(&spec.stroke))
        } else {
            inner.border_1().border_color(bg_hsla(&spec.stroke))
        };
    }
    match spec.kind {
        | BackgroundKind::None => {
            inner = inner.flex().items_center().justify_center().child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_muted())
                    .child("Theme default"),
            );
        },
        | BackgroundKind::Image => {
            let label = if spec.image_path.trim().is_empty() {
                "No image selected".to_string()
            } else {
                spec.image_path.clone()
            };
            inner = inner
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .bg(theme.bg_subtle())
                .child(icon(IconName::ImagePlus).text_color(theme.text_muted()))
                .child(
                    div()
                        .max_w(px(200.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(10.0))
                        .text_color(theme.text_secondary())
                        .child(label),
                );
        },
        | _ => {},
    }
    outer.child(inner).into_any_element()
}

/// Helper used by the editor runtime to know which input keys a modal needs.
#[must_use]
pub fn modal_input_keys(modal: &ActiveModal) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    match modal {
        | ActiveModal::Export => {
            keys.extend(
                [
                    "export_path",
                    "export_custom_range",
                    "export_passphrase",
                    "export_custom_mnemonic",
                    "export_piv_pin",
                ]
                .iter()
                .map(|s| (*s).to_string()),
            );
        },
        | ActiveModal::Open => keys.push("open_path".to_string()),
        | ActiveModal::FontSelector { .. } => keys.push("font_search".to_string()),
        | ActiveModal::HeaderFooter { .. } => {
            keys.extend(
                [
                    "header_left",
                    "header_right",
                    "footer_left",
                    "footer_right_custom",
                ]
                .iter()
                .map(|s| (*s).to_string()),
            );
        },
        | ActiveModal::CommandPalette { .. } => keys.push("palette_query".to_string()),
        | ActiveModal::Background(_) => {
            keys.extend(
                [
                    "bg_hex_solid",
                    "bg_alpha_solid",
                    "bg_hex_start",
                    "bg_alpha_start",
                    "bg_hex_mid",
                    "bg_alpha_mid",
                    "bg_mid_pos",
                    "bg_hex_end",
                    "bg_alpha_end",
                    "bg_hex_stroke",
                    "bg_alpha_stroke",
                    "bg_angle",
                    "bg_radial_x",
                    "bg_radial_y",
                    "bg_inset",
                    "bg_radius",
                    "bg_stroke_w",
                    "bg_image_path",
                ]
                .iter()
                .map(|s| (*s).to_string()),
            );
        },
        | ActiveModal::ComplexElement(modal) => {
            match &modal.state {
                | ComplexModalState::Table {
                    cols,
                    header_cells,
                    rows,
                    ..
                } => {
                    keys.push("tbl_colspec".to_string());
                    for c in 0..*cols {
                        keys.push(format!("tbl_header_{c}"));
                        for r in 0..rows.len() {
                            keys.push(format!("tbl_{r}_{c}"));
                        }
                    }
                    let _ = header_cells;
                },
                | ComplexModalState::Chart { items, .. } => {
                    keys.extend(
                        [
                            "chart_title",
                            "chart_unit",
                            "chart_prefix",
                            "chart_source",
                            "chart_sql",
                            "chart_dsl",
                            "chart_format",
                            "chart_height",
                        ]
                        .iter()
                        .map(|s| (*s).to_string()),
                    );
                    for i in 0..items.len() {
                        keys.push(format!("chart_item_label_{i}"));
                        keys.push(format!("chart_item_value_{i}"));
                    }
                },
                | ComplexModalState::Callout { .. } => {
                    keys.extend(["callout_title", "callout_stroke"].map(String::from));
                },
                | ComplexModalState::BoxBlock { .. } => {
                    keys.extend(
                        [
                            "box_fill",
                            "box_stroke",
                            "box_radius",
                            "box_inset",
                            "box_width",
                        ]
                        .map(String::from),
                    );
                },
                | ComplexModalState::Link { .. } => {
                    keys.extend(["link_url", "link_label"].map(String::from));
                },
                | ComplexModalState::TitleSlide { extra_args, .. } => {
                    keys.extend(
                        [
                            "title_title",
                            "title_subtitle",
                            "title_author",
                            "title_date",
                            "title_version",
                            "title_institution",
                        ]
                        .map(String::from),
                    );
                    for i in 0..extra_args.len() {
                        keys.push(format!("title_extra_key_{i}"));
                        keys.push(format!("title_extra_val_{i}"));
                    }
                },
                | ComplexModalState::Badge { .. } => {
                    keys.extend(
                        ["badge_label", "badge_fill", "badge_text_color"].map(String::from),
                    );
                },
                | ComplexModalState::Video { .. } => {
                    keys.extend(
                        [
                            "video_source",
                            "video_caption",
                            "video_duration",
                            "video_width",
                        ]
                        .map(String::from),
                    );
                },
                | ComplexModalState::Audio { .. } => {
                    keys.extend(
                        ["audio_source", "audio_title", "audio_artist", "audio_width"]
                            .map(String::from),
                    );
                },
                | ComplexModalState::Grid { .. } => {},
            }
        },
        | _ => {},
    }
    keys
}

/// Helper used by the editor runtime to know which textarea keys a modal needs.
#[must_use]
pub fn modal_textarea_keys(modal: &ActiveModal) -> Vec<String> {
    let mut keys = Vec::new();
    if let ActiveModal::ComplexElement(modal) = modal {
        match &modal.state {
            | ComplexModalState::Grid { columns, .. } => {
                for i in 0..columns.len() {
                    keys.push(format!("grid_col_{i}"));
                }
            },
            | ComplexModalState::Callout { .. } => keys.push("callout_body".to_string()),
            | ComplexModalState::BoxBlock { .. } => keys.push("box_content".to_string()),
            | ComplexModalState::TitleSlide { .. } => keys.push("title_body".to_string()),
            | _ => {},
        }
    }
    keys
}

/// Compatibility wrapper for the open-dialog layout smoke test.
#[must_use]
pub fn view_open_modal(
    theme: AppTheme,
    path: &str,
    error: Option<&str>,
    recents: &[String],
) -> AnyElement {
    let content = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .px_3()
                .py_2()
                .text_size(px(11.5))
                .text_color(theme.text_primary())
                .child(path.to_string()),
        )
        .when_some(error, |this, err| {
            this.child(
                div()
                    .w_full()
                    .rounded(px(RADIUS_SM))
                    .bg(theme.bg_subtle())
                    .px_3()
                    .py_2()
                    .text_size(px(11.5))
                    .text_color(theme.danger())
                    .child(err.to_string()),
            )
        })
        .when(!recents.is_empty(), |this| {
            this.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_muted())
                    .child(format!("{} recent files", recents.len())),
            )
        });
    modal_shell(
        "modal-open-compat",
        theme,
        580.0,
        "Open presentation",
        None,
        &Dispatcher::noop(),
        Message::CloseModal,
        content,
    )
}

/// Compatibility wrapper for the export-dialog layout smoke test.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn view_export_modal(
    theme: AppTheme,
    format: ExportFormat,
    path: &str,
    png_scale: f32,
    page_selection: ExportPageSelection,
    custom_range: &str,
    include_source: bool,
    active_slide: usize,
    total_slides: usize,
    status: Option<&str>,
    encrypt: bool,
    auth_mode: slide_core::security::AuthMode,
    passphrase: &str,
    mnemonic_words: usize,
    custom_mnemonic: &str,
    piv_pin: &str,
) -> AnyElement {
    let _ = (
        png_scale,
        page_selection,
        custom_range,
        include_source,
        active_slide,
        total_slides,
        encrypt,
        auth_mode,
        passphrase,
        mnemonic_words,
        custom_mnemonic,
        piv_pin,
    );
    let content = div()
        .flex()
        .flex_col()
        .gap_2()
        .w_full()
        .child(
            div()
                .text_size(px(11.5))
                .text_color(theme.text_secondary())
                .child(format!("Format: {:?} · Output: {path}", format)),
        )
        .when_some(status, |this, status| {
            this.child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_secondary())
                    .child(status.to_string()),
            )
        });
    modal_shell(
        "modal-export-compat",
        theme,
        620.0,
        "Export presentation",
        None,
        &Dispatcher::noop(),
        Message::CloseModal,
        content,
    )
}
