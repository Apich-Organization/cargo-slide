//! Source mode: full-document Typst code editor with line numbers and syntax highlighting (GPUI).
use gpui::InteractiveElement as _;
use gpui::StyledImage as _;

use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::ui::theme::RADIUS_LG;
use crate::ui::theme::RADIUS_MD;
use crate::ui::theme::with_alpha;
use crate::ui::widgets::Dispatcher;
use crate::ui::widgets::badge;
use crate::ui::widgets::ghost_button;
use crate::ui::widgets::icon;
use crate::ui::widgets::secondary_icon_button;
use crate::ui::widgets::section_label;
use gpui::AnyElement;
use gpui::Entity;
use gpui::FontWeight;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled;
use gpui::div;
use gpui::img;
use gpui::px;
use gpui::relative;
use gpui_component::Sizable as _;
use gpui_component::input::Editor;
use gpui_component::input::EditorState;
use gpui_kit_assets::IconName;

/// Render Source mode.
#[must_use]
pub fn render_source_mode(
    app: &SlideEditorApp,
    dispatch: &Dispatcher,
    editor_state: &Entity<EditorState>,
) -> AnyElement {
    let theme = app.theme;
    let path_label = app
        .doc
        .file_path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| format!("{} (unsaved)", app.doc.title));
    let line_count = app.doc.source_text.lines().count().max(1);
    let char_count = app.doc.source_text.chars().count();

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .w_full()
        .px(px(14.0))
        .py(px(9.0))
        .flex_shrink_0()
        .bg(theme.bg_surface_solid())
        .border_b_1()
        .border_color(theme.border_subtle())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .min_w(px(0.0))
                .child(section_label("TYPST SOURCE", theme))
                .child(badge(
                    format!("{line_count} lines"),
                    theme.text_secondary(),
                    theme.bg_subtle(),
                ))
                .child(badge(
                    format!("{char_count} chars"),
                    theme.text_secondary(),
                    theme.bg_subtle(),
                ))
                .child(
                    div()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(10.5))
                        .text_color(theme.text_muted())
                        .child(path_label),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .flex_shrink_0()
                .child(ghost_button(
                    "source-find",
                    "Find & Replace",
                    dispatch,
                    Message::OpenSearchModal,
                ))
                .child(ghost_button(
                    "source-save",
                    "Save",
                    dispatch,
                    Message::SaveDocument,
                ))
                .child(secondary_icon_button(
                    "source-preview",
                    IconName::Eye,
                    "Live Preview",
                    dispatch,
                    Message::SwitchMode(crate::app::EditorMode::LivePreview),
                )),
        );

    let editor_area = div()
        .id("source-editor-area")
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .overflow_hidden()
        .p(px(6.0))
        .on_mouse_move({
            let state = editor_state.clone();
            let d = dispatch.clone();
            move |event: &gpui::MouseMoveEvent, window, cx| {
                let formula = {
                    let st = state.read(cx);
                    st.hit_test(event.position)
                        .and_then(|hit| hit.row)
                        .and_then(|row| {
                            let text = st.value().to_string();
                            text.lines()
                                .nth(row)
                                .and_then(crate::model::ast_engine::extract_math_formula_from_line)
                        })
                };
                d.send(Message::HoverFormula(formula), window, cx);
            }
        })
        .on_hover({
            let d = dispatch.clone();
            move |hovered, window, cx| {
                if !*hovered {
                    d.send(Message::HoverFormula(None), window, cx);
                }
            }
        })
        .child(
            Editor::new(editor_state)
                .h_full()
                .w_full()
                .bordered(false)
                .appearance(false),
        );

    let mut root = div()
        .relative()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .h_full()
        .p(px(12.0))
        .bg(theme.bg_canvas())
        .flex()
        .flex_col()
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .rounded(px(RADIUS_LG))
                .bg(theme.bg_card())
                .border_1()
                .border_color(theme.border_color())
                .overflow_hidden()
                .child(header)
                .child(editor_area),
        );

    if let Some(formula) = app.active_hover_formula.as_deref() {
        let mut hud = div()
            .absolute()
            .right(px(26.0))
            .bottom(px(26.0))
            .w(px(340.0))
            .rounded(px(RADIUS_MD))
            .bg(theme.bg_elevated())
            .border_1()
            .border_color(with_alpha(theme.accent(), 0.55))
            .shadow_lg()
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        icon(IconName::Sigma)
                            .with_size(px(12.0))
                            .text_color(theme.accent()),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.accent())
                            .child("FORMULA PREVIEW"),
                    ),
            );
        if let Some(eq_img) = app.equation_images.get(formula) {
            hud = hud.child(
                div()
                    .w_full()
                    .rounded(px(8.0))
                    .bg(theme.bg_card())
                    .border_1()
                    .border_color(theme.border_subtle())
                    .p_2()
                    .flex()
                    .justify_center()
                    .child(
                        img(eq_img.to_render_image())
                            .max_w_full()
                            .max_h(px(120.0))
                            .object_fit(gpui::ObjectFit::Contain),
                    ),
            );
        }
        hud = hud.child(
            div()
                .w_full()
                .font_family("monospace")
                .text_size(px(10.5))
                .line_height(relative(1.45))
                .text_color(theme.text_secondary())
                .child(formula.to_string()),
        );
        root = root.child(hud);
    }

    root.into_any_element()
}
