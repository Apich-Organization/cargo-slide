//! Focus mode: single-slide Typst editor with synchronized live preview (GPUI).
use gpui::InteractiveElement as _;
use gpui::StyledImage as _;

use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::model::ast_engine::WysiwygBlock;
use crate::ui::theme::RADIUS_LG;
use crate::ui::theme::RADIUS_MD;
use crate::ui::theme::RADIUS_SM;
use crate::ui::theme::with_alpha;
use crate::ui::widgets::Dispatcher;
use crate::ui::widgets::badge;
use crate::ui::widgets::ghost_button;
use crate::ui::widgets::icon;
use crate::ui::widgets::icon_button;
use crate::ui::widgets::primary_icon_button;
use crate::ui::widgets::section_label;
use crate::ui::wysiwyg::block_kind_label;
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
use gpui_component::Disableable as _;
use gpui_component::Sizable as _;
use gpui_component::input::Editor;
use gpui_component::input::EditorState;
use gpui_kit_assets::IconName;

/// Render Focus mode.
#[must_use]
pub fn render_focus_mode(
    app: &SlideEditorApp,
    dispatch: &Dispatcher,
    editor_state: &Entity<EditorState>,
) -> AnyElement {
    let theme = app.theme;
    let total = app.doc.total_slides().max(1);
    let idx = app.active_slide.min(total.saturating_sub(1));
    let slide = app.engine.slides.get(idx);
    let title = app
        .slide_titles
        .get(idx)
        .cloned()
        .unwrap_or_else(|| format!("Slide {}", idx + 1));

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
        .border_b_1()
        .border_color(theme.border_subtle())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w(px(0.0))
                .child(section_label("FOCUS EDITOR", theme))
                .child(badge(
                    format!("{} / {}", idx + 1, total),
                    theme.accent(),
                    theme.accent_soft(),
                ))
                .child(
                    div()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary())
                        .child(title),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .flex_shrink_0()
                .child(
                    icon_button(
                        "focus-prev",
                        IconName::ChevronLeft,
                        "Previous slide",
                        dispatch,
                        Message::SelectSlide(idx.saturating_sub(1)),
                    )
                    .disabled(idx == 0),
                )
                .child(
                    icon_button(
                        "focus-next",
                        IconName::ChevronRight,
                        "Next slide",
                        dispatch,
                        Message::SelectSlide((idx + 1).min(total.saturating_sub(1))),
                    )
                    .disabled(idx + 1 >= total),
                )
                .child(primary_icon_button(
                    "focus-insert-slide",
                    IconName::Plus,
                    "Slide",
                    dispatch,
                    Message::InsertSlideAfterActive,
                )),
        );

    let editor_pane = div()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .h_full()
        .flex()
        .flex_col()
        .rounded(px(RADIUS_LG))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border_color())
        .overflow_hidden()
        .child(header)
        .child(
            div()
                .id("focus-editor-area")
                .flex_1()
                .min_h(px(0.0))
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
                                    text.lines().nth(row).and_then(
                                        crate::model::ast_engine::extract_math_formula_from_line,
                                    )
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
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .px(px(14.0))
                .py(px(7.0))
                .flex_shrink_0()
                .border_t_1()
                .border_color(theme.border_subtle())
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_muted())
                        .child("Edit the slide's Typst source — the preview updates as you type."),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(ghost_button(
                            "focus-jump-code",
                            "Jump to code",
                            dispatch,
                            Message::JumpToCodeFromPreview,
                        ))
                        .child(ghost_button(
                            "focus-open-source",
                            "Full source",
                            dispatch,
                            Message::SwitchMode(crate::app::EditorMode::SourceMode),
                        )),
                ),
        );

    // Preview pane (fixed width, fully scrollable block list)
    let pane_w = (app.window_size.width * 0.42).clamp(320.0, 460.0);
    let preview_h = ((pane_w - 24.0) * 9.0 / 16.0).clamp(150.0, 280.0);
    let mut preview_col = div()
        .w(px(pane_w))
        .max_w(relative(0.48))
        .min_w(px(280.0))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(12.0))
        .rounded(px(RADIUS_LG))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border_color())
        .overflow_hidden();

    preview_col = preview_col.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .flex_shrink_0()
            .child(section_label("LIVE PREVIEW", theme))
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(theme.text_muted())
                    .child("Click a block to jump to its code"),
            ),
    );

    if let Some(img_handle) = app.slide_images.get(idx) {
        preview_col = preview_col.child(
            div()
                .w_full()
                .h(px(preview_h))
                .flex_shrink_0()
                .rounded(px(RADIUS_MD))
                .overflow_hidden()
                .bg(gpui::rgb(0xffffff))
                .border_1()
                .border_color(theme.border_subtle())
                .child(
                    img(img_handle.to_render_image())
                        .w_full()
                        .h_full()
                        .object_fit(gpui::ObjectFit::Contain),
                ),
        );
    } else {
        preview_col = preview_col.child(
            div()
                .w_full()
                .h(px(preview_h))
                .flex_shrink_0()
                .rounded(px(RADIUS_MD))
                .bg(theme.bg_subtle())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.5))
                .text_color(theme.text_muted())
                .child("Preview unavailable until the slide compiles"),
        );
    }

    // Hover math formula preview card
    if let Some(formula) = app.active_hover_formula.as_deref() {
        let mut hud = div()
            .w_full()
            .flex_shrink_0()
            .rounded(px(RADIUS_MD))
            .bg(theme.bg_elevated())
            .border_1()
            .border_color(with_alpha(theme.accent(), 0.55))
            .shadow_sm()
            .p(px(10.0))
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
                            .max_h(px(96.0))
                            .object_fit(gpui::ObjectFit::Contain),
                    ),
            );
        } else {
            hud = hud.child(
                div()
                    .font_family("monospace")
                    .text_size(px(12.0))
                    .text_color(theme.text_primary())
                    .child(formula.to_string()),
            );
        }
        hud = hud.child(
            div()
                .w_full()
                .font_family("monospace")
                .text_size(px(10.0))
                .line_height(relative(1.4))
                .text_color(theme.text_secondary())
                .child(formula.to_string()),
        );
        preview_col = preview_col.child(hud);
    }

    // Block chips list (scrollable)
    let mut block_list = div()
        .id("focus-block-list")
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .pr(px(2.0));
    if let Some(slide) = slide {
        for (b_idx, block) in slide.blocks.iter().enumerate() {
            if !block.is_content_element() || matches!(block, WysiwygBlock::Comment { .. }) {
                continue;
            }
            let kind = block_kind_label(block);
            let raw = block.raw().to_string();
            let preview_text: String = raw
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim()
                .chars()
                .take(58)
                .collect();
            let hover_formula = match block {
                | WysiwygBlock::Equation { formula, .. } => Some(formula.clone()),
                | _ => {
                    raw.lines()
                        .find_map(crate::model::ast_engine::extract_math_formula_from_line)
                },
            };
            let d = dispatch.clone();
            let mut row = div()
                .id(("focus-block", b_idx))
                .w_full()
                .flex_shrink_0()
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(theme.border_subtle())
                .bg(theme.bg_canvas())
                .px(px(8.0))
                .py(px(6.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(|s| {
                    s.border_color(with_alpha(theme.accent(), 0.5))
                        .bg(theme.hover_bg())
                })
                .on_click(move |_, window, cx| {
                    d.send(Message::JumpToBlockCode(raw.clone()), window, cx);
                })
                .child(badge(kind, theme.text_secondary(), theme.bg_subtle()))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(11.0))
                        .text_color(theme.text_secondary())
                        .child(preview_text),
                );
            if let Some(formula) = hover_formula {
                let d_hover = dispatch.clone();
                row = row.on_hover(move |hovered, window, cx| {
                    d_hover.send(
                        Message::HoverFormula(if *hovered {
                            Some(formula.clone())
                        } else {
                            None
                        }),
                        window,
                        cx,
                    );
                });
            }
            block_list = block_list.child(row);
        }
    }
    preview_col = preview_col.child(block_list);

    div()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .h_full()
        .flex()
        .flex_row()
        .gap(px(12.0))
        .p(px(12.0))
        .bg(theme.bg_canvas())
        .child(editor_pane)
        .child(preview_col)
        .into_any_element()
}
