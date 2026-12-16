//! Flagship Typora-style Live Preview canvas with 16:9 slide cards and
//! in-place block editing (GPUI).
use gpui::InteractiveElement as _;
use gpui::StyledImage as _;

use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::app::StageViewMode;
use crate::model::ast_engine::WysiwygBlock;
use crate::ui::theme::RADIUS_LG;
use crate::ui::theme::RADIUS_MD;
use crate::ui::theme::RADIUS_SM;
use crate::ui::theme::with_alpha;
use crate::ui::widgets::Dispatcher;
use crate::ui::widgets::badge;
use crate::ui::widgets::ghost_button;
use crate::ui::widgets::ghost_icon_button;
use crate::ui::widgets::icon;
use crate::ui::widgets::icon_button;
use crate::ui::widgets::primary_button;
use crate::ui::widgets::primary_icon_button;
use crate::ui::widgets::secondary_button;
use crate::ui::widgets::section_label;
use crate::ui::widgets::segment_button;
use crate::ui::widgets::segmented_group;
use crate::ui::wysiwyg::InsertBlockKind;
use crate::ui::wysiwyg::block_kind_label;
use crate::ui::wysiwyg::render_block_content;
use gpui::AnyElement;
use gpui::Entity;
use gpui::FontWeight;
use gpui::IntoElement;
use gpui::MouseButton;
use gpui::ParentElement as _;
use gpui::ScrollHandle;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled;
use gpui::div;
use gpui::img;
use gpui::prelude::FluentBuilder as _;
use gpui::px;
use gpui_component::Sizable as _;
use gpui_component::input::Textarea;
use gpui_component::input::TextareaState;
use gpui_kit_assets::IconName;

fn formula_for_block(block: &WysiwygBlock) -> Option<String> {
    match block {
        | WysiwygBlock::Equation { formula, .. } => Some(formula.clone()),
        | _ => {
            block
                .raw()
                .lines()
                .find_map(crate::model::ast_engine::extract_math_formula_from_line)
        },
    }
}

/// Render the Live Preview workspace.
#[must_use]
pub fn render_live_preview(
    app: &SlideEditorApp,
    dispatch: &Dispatcher,
    preview_scroll: &ScrollHandle,
    in_place_editor: &Entity<TextareaState>,
    active_block_editor: &Entity<TextareaState>,
    available_width: f32,
) -> AnyElement {
    let theme = app.theme;
    let is_editable = app.doc.has_editable_source();
    let total = app.doc.total_slides().max(app.engine.slides.len()).max(1);
    let zoom = (app.zoom_percent as f32 / 100.0).clamp(0.5, 2.0);
    let card_w = ((available_width - 56.0).clamp(380.0, 960.0) * zoom).clamp(340.0, 1180.0);
    let inner_w = (card_w - 28.0).max(280.0);
    let preview_h = (inner_w * 9.0 / 16.0).clamp(160.0, 640.0);

    let top_bar = div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .px(px(16.0))
        .pt(px(12.0))
        .pb(px(10.0))
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w(px(0.0))
                .child(section_label("LIVE PREVIEW", theme))
                .child(badge(
                    format!("{total} slides"),
                    theme.text_secondary(),
                    theme.bg_subtle(),
                ))
                .when(!is_editable, |this| {
                    this.child(badge(
                        "Read-only package",
                        theme.warning(),
                        theme.bg_subtle(),
                    ))
                }),
        )
        .child(
            segmented_group(theme)
                .child(segment_button(
                    "stage-mode-visual",
                    "Visual",
                    app.stage_view_mode == StageViewMode::VisualStage,
                    theme,
                    dispatch,
                    Message::SetStageViewMode(StageViewMode::VisualStage),
                ))
                .child(segment_button(
                    "stage-mode-split",
                    "Split",
                    app.stage_view_mode == StageViewMode::SplitCompose,
                    theme,
                    dispatch,
                    Message::SetStageViewMode(StageViewMode::SplitCompose),
                ))
                .child(segment_button(
                    "stage-mode-layout",
                    "Layout",
                    app.stage_view_mode == StageViewMode::LayoutCanvas,
                    theme,
                    dispatch,
                    Message::SetStageViewMode(StageViewMode::LayoutCanvas),
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .flex_shrink_0()
                .child(icon_button(
                    "preview-zoom-out",
                    IconName::Minus,
                    "Zoom out (Ctrl+-)",
                    dispatch,
                    Message::ZoomOut,
                ))
                .child(
                    div()
                        .id("preview-zoom-reset")
                        .h(px(24.0))
                        .px(px(6.0))
                        .rounded(px(RADIUS_SM))
                        .flex()
                        .items_center()
                        .text_size(px(11.0))
                        .text_color(theme.text_secondary())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.hover_bg()))
                        .on_click({
                            let d = dispatch.clone();
                            move |_, window, cx| {
                                d.send(Message::ResetZoom, window, cx);
                            }
                        })
                        .child(format!("{}%", app.zoom_percent)),
                )
                .child(icon_button(
                    "preview-zoom-in",
                    IconName::Plus,
                    "Zoom in (Ctrl+=)",
                    dispatch,
                    Message::ZoomIn,
                ))
                .when(is_editable, |this| {
                    this.child(div().w(px(4.0))).child(
                        primary_icon_button(
                            "preview-add-slide",
                            IconName::Plus,
                            "Slide",
                            dispatch,
                            Message::InsertSlideAfterActive,
                        )
                        .tooltip("Add a new slide after the active one"),
                    )
                }),
        );

    let mut scroll_col = div()
        .id("live-preview-scrollable")
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .overflow_y_scroll()
        .track_scroll(preview_scroll)
        .px(px(16.0))
        .pt(px(2.0))
        .pb(px(28.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(16.0));

    if !is_editable && app.engine.slides.is_empty() {
        scroll_col = scroll_col.child(
            div()
                .mt(px(72.0))
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(icon(IconName::Presentation).text_color(theme.text_muted()))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(theme.text_secondary())
                        .child("No slides in this package."),
                ),
        );
    }

    for idx in 0..total {
        let is_active_slide = idx == app.active_slide;
        let slide = app.engine.slides.get(idx);
        let title = app
            .slide_titles
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("Slide {}", idx + 1));
        let transition = slide.and_then(|s| s.transition.clone());
        let blocks: &[WysiwygBlock] = slide.map_or(&[], |s| s.blocks.as_slice());
        let in_place = app.in_place_editing_slide == Some(idx);

        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .min_w(px(24.0))
                    .h(px(22.0))
                    .px(px(6.0))
                    .rounded(px(6.0))
                    .bg(if is_active_slide {
                        theme.accent()
                    } else {
                        theme.bg_subtle()
                    })
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if is_active_slide {
                        gpui::rgb(0xffffff).into()
                    } else {
                        theme.text_secondary()
                    })
                    .child(format!("{}", idx + 1)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary())
                    .child(title),
            )
            .when_some(transition, |this, tr| {
                this.child(badge(
                    tr.to_uppercase(),
                    theme.accent_cyan(),
                    theme.bg_subtle(),
                ))
            })
            .when(is_active_slide, |this| {
                this.child(badge("ACTIVE", theme.accent(), theme.accent_soft()))
            })
            .when(is_editable, |this| {
                this.child(ghost_icon_button(
                    "slide-edit-chunk",
                    if in_place {
                        IconName::Eye
                    } else {
                        IconName::Pencil
                    },
                    if in_place {
                        "Preview"
                    } else {
                        "Edit source"
                    },
                    "Toggle raw slide source editor",
                    dispatch,
                    Message::ToggleInPlaceEdit(idx),
                ))
                .child(icon_button(
                    "slide-transition",
                    IconName::Sparkles,
                    "Slide transition",
                    dispatch,
                    Message::OpenTransitionModal(idx),
                ))
                .child(icon_button(
                    "slide-more",
                    IconName::Ellipsis,
                    "Slide actions",
                    dispatch,
                    Message::OpenSlideContextMenu(idx),
                ))
            });

        let mut card = div()
            .id(("slide-card", idx))
            .w_full()
            .max_w(px(card_w))
            .rounded(px(RADIUS_LG))
            .bg(theme.bg_card())
            .border_1()
            .border_color(if is_active_slide {
                with_alpha(theme.accent(), 0.55)
            } else {
                theme.border_color()
            })
            .shadow_sm()
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .on_click({
                let d = dispatch.clone();
                move |_, window, cx| {
                    if !is_active_slide {
                        d.send(Message::SelectSlide(idx), window, cx);
                    }
                }
            })
            .child(header);

        // In-place slide source editor
        if in_place {
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w_full()
                    .rounded(px(RADIUS_MD))
                    .bg(theme.code_bg())
                    .border_1()
                    .border_color(with_alpha(theme.accent(), 0.5))
                    .p_2()
                    .child(
                        Textarea::new(in_place_editor)
                            .h(px(260.0))
                            .bordered(false)
                            .appearance(false)
                            .w_full()
                            .font_family("monospace"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px(px(4.0))
                            .pb(px(2.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.text_muted())
                                    .child("Editing slide source — changes recompile as you type."),
                            )
                            .child(primary_button(
                                "inplace-done",
                                "Done",
                                dispatch,
                                Message::ToggleInPlaceEdit(idx),
                            )),
                    ),
            );
        } else if app.stage_view_mode != StageViewMode::LayoutCanvas {
            // Compiled slide preview
            if let Some(img_handle) = app.slide_images.get(idx) {
                card = card.child(
                    div()
                        .w_full()
                        .h(px(preview_h))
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
                card = card.child(
                    div()
                        .w_full()
                        .h(px(preview_h))
                        .rounded(px(RADIUS_MD))
                        .bg(theme.bg_subtle())
                        .border_1()
                        .border_color(theme.border_subtle())
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(icon(IconName::Presentation).text_color(theme.text_muted()))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme.text_muted())
                                .child("Compiled preview appears after a successful compile"),
                        ),
                );
            }
        }

        // Block chips (Visual mode only — Split/Layout show the composer)
        if is_editable && app.stage_view_mode == StageViewMode::VisualStage && !in_place {
            let mut chips = div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(4.0))
                .min_w(px(0.0));
            for (b_idx, block) in blocks.iter().enumerate() {
                if !block.is_content_element() || matches!(block, WysiwygBlock::Comment { .. }) {
                    continue;
                }
                let selected = app.selected_block == Some((idx, b_idx));
                let label = block_kind_label(block);
                let hover_formula = formula_for_block(block);
                let d = dispatch.clone();
                let b_idx_copy = b_idx;
                let mut chip = div()
                    .id(format!("block-chip-{idx}-{b_idx}"))
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(if selected {
                        with_alpha(theme.accent(), 0.6)
                    } else {
                        theme.border_subtle()
                    })
                    .bg(if selected {
                        theme.accent_soft()
                    } else {
                        theme.bg_subtle()
                    })
                    .text_size(px(10.5))
                    .text_color(if selected {
                        theme.accent()
                    } else {
                        theme.text_secondary()
                    })
                    .cursor_pointer()
                    .hover(|s| s.border_color(with_alpha(theme.accent(), 0.6)))
                    .on_click(move |_, window, cx| {
                        d.send(
                            Message::SelectBlockFromStage {
                                slide_idx: idx,
                                block_idx: b_idx_copy,
                            },
                            window,
                            cx,
                        );
                    })
                    .child(label);
                if let Some(formula) = hover_formula {
                    let d_hover = dispatch.clone();
                    chip = chip.on_hover(move |hovered, window, cx| {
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
                chips = chips.child(chip);
            }
            if !blocks.is_empty() {
                card = card.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(section_label("BLOCKS", theme))
                        .child(chips),
                );
            }
        }

        // Block composer (Split and Layout modes)
        if is_editable && app.stage_view_mode != StageViewMode::VisualStage && !in_place {
            let insert_offset = app.engine.get_slide_content_insert_offset(idx);
            let insert_kinds: &[InsertBlockKind] = &[
                InsertBlockKind::Paragraph,
                InsertBlockKind::Heading1,
                InsertBlockKind::Heading2,
                InsertBlockKind::Bullet,
                InsertBlockKind::Table,
                InsertBlockKind::Grid,
                InsertBlockKind::Chart,
                InsertBlockKind::Equation,
                InsertBlockKind::CodeBlock,
                InsertBlockKind::Callout,
                InsertBlockKind::Video,
                InsertBlockKind::Audio,
                InsertBlockKind::SpeakerNote,
            ];
            let mut insert_row = div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(4.0))
                .w_full();
            for kind in insert_kinds {
                let d = dispatch.clone();
                let kind = *kind;
                insert_row = insert_row.child(
                    div()
                        .id(format!("insert-{idx}-{}", kind.label()))
                        .h(px(22.0))
                        .px(px(8.0))
                        .rounded(px(RADIUS_SM))
                        .border_1()
                        .border_color(theme.border_subtle())
                        .bg(theme.bg_card())
                        .flex()
                        .items_center()
                        .text_size(px(10.0))
                        .text_color(theme.text_secondary())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.hover_bg()).text_color(theme.text_primary()))
                        .on_click(move |_, window, cx| {
                            d.send(
                                Message::InsertBlockAfter {
                                    offset: insert_offset,
                                    kind,
                                },
                                window,
                                cx,
                            );
                        })
                        .child(format!("+ {}", kind.label())),
                );
            }
            {
                let d = dispatch.clone();
                insert_row = insert_row.child(
                    div()
                        .id(format!("insert-{idx}-image"))
                        .h(px(22.0))
                        .px(px(8.0))
                        .rounded(px(RADIUS_SM))
                        .border_1()
                        .border_color(with_alpha(theme.accent(), 0.35))
                        .bg(theme.accent_soft())
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(10.0))
                        .text_color(theme.accent())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.accent_soft_hover()))
                        .on_click(move |_, window, cx| {
                            d.send(Message::ImportImage, window, cx);
                        })
                        .child(icon(IconName::ImagePlus).with_size(px(11.0)))
                        .child("Image"),
                );
            }

            let mut composer = div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .rounded(px(RADIUS_MD))
                .bg(theme.bg_canvas())
                .border_1()
                .border_color(theme.border_subtle())
                .p(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(section_label("BLOCKS", theme))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme.text_muted())
                                .child("Click a block to select · click again to edit"),
                        ),
                )
                .child(insert_row);

            let mut content_blocks = 0usize;
            for (b_idx, block) in blocks.iter().enumerate() {
                if !block.is_content_element() || matches!(block, WysiwygBlock::Comment { .. }) {
                    continue;
                }
                content_blocks += 1;
                let selected = app.selected_block == Some((idx, b_idx));
                let is_active = app.active_block_id.as_deref() == Some(block.id());
                let block_id = block.id().to_string();
                let block_range = block.range();
                let block_raw = block.raw().to_string();
                let kind = block_kind_label(block);
                let hover_formula = formula_for_block(block);

                let mut block_row = div()
                    .id(format!("composer-block-{idx}-{b_idx}"))
                    .w_full()
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(if is_active {
                        with_alpha(theme.accent(), 0.7)
                    } else if selected {
                        with_alpha(theme.accent(), 0.45)
                    } else {
                        theme.border_subtle()
                    })
                    .bg(theme.bg_card())
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .hover(|s| s.border_color(with_alpha(theme.accent(), 0.45)));

                let meta_row = div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id(format!("block-drag-{idx}-{b_idx}"))
                            .w(px(18.0))
                            .h(px(18.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.0))
                            .text_color(theme.text_muted())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme.hover_bg()))
                            .child("⋮⋮")
                            .on_mouse_down(MouseButton::Left, {
                                let d = dispatch.clone();
                                move |_, window, cx| {
                                    d.send(
                                        Message::StartDragBlock {
                                            slide_idx: idx,
                                            block_idx: b_idx,
                                        },
                                        window,
                                        cx,
                                    );
                                }
                            }),
                    )
                    .child(badge(kind, theme.text_secondary(), theme.bg_subtle()))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_muted())
                            .child(format!("#{}", b_idx + 1)),
                    )
                    .child(div().flex_1())
                    .when(!is_active, |this| {
                        this.child(icon_button(
                            "block-edit",
                            IconName::Pencil,
                            "Edit block in place",
                            dispatch,
                            Message::ActivateBlock {
                                slide_idx: idx,
                                id: block_id.clone(),
                                range: block_range.clone(),
                                raw: block_raw.clone(),
                            },
                        ))
                        .child(icon_button(
                            "block-more",
                            IconName::Ellipsis,
                            "Block actions",
                            dispatch,
                            Message::OpenBlockContextMenu {
                                slide_idx: idx,
                                block_idx: b_idx,
                                range: block_range.clone(),
                                block_label: kind.to_string(),
                                block_id: block_id.clone(),
                            },
                        ))
                    });

                block_row = block_row.child(meta_row);

                if is_active {
                    block_row = block_row.child(
                        div()
                            .w_full()
                            .rounded(px(RADIUS_SM))
                            .bg(theme.code_bg())
                            .border_1()
                            .border_color(with_alpha(theme.accent(), 0.45))
                            .p(px(8.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                Textarea::new(active_block_editor)
                                    .h(px(140.0))
                                    .bordered(false)
                                    .appearance(false)
                                    .w_full()
                                    .font_family("monospace"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .flex_wrap()
                                    .gap(px(4.0))
                                    .child(ghost_button(
                                        "active-fmt-bold",
                                        "Bold",
                                        dispatch,
                                        Message::FormatBlock(
                                            crate::ui::wysiwyg::FormatAction::Bold,
                                        ),
                                    ))
                                    .child(ghost_button(
                                        "active-fmt-italic",
                                        "Italic",
                                        dispatch,
                                        Message::FormatBlock(
                                            crate::ui::wysiwyg::FormatAction::Italic,
                                        ),
                                    ))
                                    .child(ghost_button(
                                        "active-fmt-mono",
                                        "Code",
                                        dispatch,
                                        Message::FormatBlock(
                                            crate::ui::wysiwyg::FormatAction::Monospace,
                                        ),
                                    ))
                                    .child(ghost_button(
                                        "active-fmt-math",
                                        "Math",
                                        dispatch,
                                        Message::FormatBlock(
                                            crate::ui::wysiwyg::FormatAction::Equation,
                                        ),
                                    ))
                                    .child(div().flex_1())
                                    .child(ghost_button(
                                        "active-raw-toggle",
                                        if app.raw_code_blocks.contains(&block_id) {
                                            "Visual"
                                        } else {
                                            "Raw"
                                        },
                                        dispatch,
                                        Message::ToggleBlockRawCode(block_id.clone()),
                                    ))
                                    .child(primary_button(
                                        "active-done",
                                        "Done",
                                        dispatch,
                                        Message::DeactivateBlock,
                                    )),
                            ),
                    );
                } else {
                    let eq_img = match block {
                        | WysiwygBlock::Equation { id, formula, .. } => {
                            app.equation_images
                                .get(id)
                                .or_else(|| app.equation_images.get(formula))
                        },
                        | _ => None,
                    };
                    let code_img = match block {
                        | WysiwygBlock::CodeBlock { id, code, .. } => {
                            app.code_images
                                .get(id)
                                .or_else(|| app.code_images.get(code))
                        },
                        | _ => None,
                    };
                    let content = render_block_content(theme, block, eq_img, code_img);
                    let d = dispatch.clone();
                    let mut content_wrap = div()
                        .id(format!("block-content-{idx}-{b_idx}"))
                        .w_full()
                        .on_click(move |_, window, cx| {
                            d.send(
                                Message::SelectBlockFromStage {
                                    slide_idx: idx,
                                    block_idx: b_idx,
                                },
                                window,
                                cx,
                            );
                        })
                        .child(content);
                    if let Some(formula) = hover_formula {
                        let d_hover = dispatch.clone();
                        content_wrap = content_wrap.on_hover(move |hovered, window, cx| {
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
                    block_row = block_row.child(content_wrap);
                }

                composer = composer.child(block_row);
            }

            if content_blocks == 0 {
                composer = composer.child(
                    div()
                        .py_4()
                        .flex()
                        .justify_center()
                        .text_size(px(11.5))
                        .text_color(theme.text_muted())
                        .child("This slide has no editable blocks yet — insert one above."),
                );
            }

            card = card.child(composer);
        }

        // Non-editable package: show slide selector
        if !is_editable {
            card = card.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(secondary_button(
                        "pkg-prev",
                        "Previous",
                        dispatch,
                        Message::SelectSlide(idx.saturating_sub(1)),
                    ))
                    .child(secondary_button(
                        "pkg-next",
                        "Next",
                        dispatch,
                        Message::SelectSlide((idx + 1).min(total.saturating_sub(1))),
                    )),
            );
        }

        scroll_col = scroll_col.child(card);
    }

    let mut root = div()
        .relative()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .h_full()
        .bg(theme.bg_canvas())
        .flex()
        .flex_col()
        .child(top_bar)
        .child(scroll_col);

    // Floating math formula preview card (hover over a formula block / chip)
    if let Some(formula) = app.active_hover_formula.as_deref() {
        let mut card = div()
            .absolute()
            .bottom(px(18.0))
            .right(px(18.0))
            .w(px(330.0))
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
                    .gap_2()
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
            card = card.child(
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
        card = card.child(
            div()
                .w_full()
                .font_family("monospace")
                .text_size(px(10.5))
                .line_height(gpui::relative(1.45))
                .text_color(theme.text_secondary())
                .child(formula.to_string()),
        );
        root = root.child(card);
    }

    root.into_any_element()
}
