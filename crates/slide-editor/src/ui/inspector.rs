//! Contextual right-hand Inspector panel for slide and 2D block properties (GPUI).
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;

use crate::app::ColorTarget;
use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::model::ast_engine::WysiwygBlock;
use crate::model::background::BackgroundColor;
use crate::model::background::BackgroundKind;
use crate::model::background::BackgroundSpec;
use crate::model::background::strip_text_color_wrapper;
use crate::model::deck_theme::extract_deck_theme;
use crate::model::layout_ops::ColumnRatioPreset;
use crate::model::layout_ops::HorizontalAlign;
use crate::model::layout_ops::LayoutPreset;
use crate::ui::theme::AppTheme;
use crate::ui::theme::RADIUS_MD;
use crate::ui::widgets::Dispatcher;
use crate::ui::widgets::badge;
use crate::ui::widgets::chip_button;
use crate::ui::widgets::danger_button;
use crate::ui::widgets::divider;
use crate::ui::widgets::ghost_button;
use crate::ui::widgets::icon;
use crate::ui::widgets::icon_button;
use crate::ui::widgets::secondary_button;
use crate::ui::widgets::secondary_icon_button;
use crate::ui::widgets::section_label;
use crate::ui::widgets::stat_pill;
use crate::ui::wysiwyg::block_kind_label;
use gpui::AnyElement;
use gpui::Hsla;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::Styled;
use gpui::div;
use gpui::linear_color_stop;
use gpui::linear_gradient;
use gpui::prelude::FluentBuilder as _;
use gpui::px;
use gpui::relative;
use gpui_kit_assets::IconName;

/// Render the right inspector panel.
#[must_use]
pub fn render_inspector(
    app: &SlideEditorApp,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = app.theme;
    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .flex_shrink_0()
        .px(px(14.0))
        .py(px(10.0))
        .border_b_1()
        .border_color(theme.border_subtle())
        .child(
            div().flex().flex_row().items_center().gap_2().child(
                div()
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary())
                    .child("Inspector"),
            ),
        )
        .child(ghost_button(
            "inspector-close",
            "Hide",
            dispatch,
            Message::ToggleInspector,
        ));

    let mut body = div()
        .id("inspector-panel")
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(12.0))
        .overflow_y_scroll();

    let selected_block = app.selected_block.and_then(|(s_idx, b_idx)| {
        app.engine
            .slides
            .get(s_idx)
            .and_then(|s| s.blocks.get(b_idx).map(|b| (s_idx, b_idx, b)))
    });

    body = body.child(render_background_card(theme, app, dispatch));
    body = body.child(render_text_color_card(theme, app, dispatch));
    body = body.child(render_deck_theme_card(theme, app, dispatch));
    body = body.child(render_editor_theme_card(theme, app, dispatch));

    if let Some((slide_idx, block_idx, block)) = selected_block {
        body = body.child(render_block_inspector(
            theme, app, slide_idx, block_idx, block, dispatch,
        ));
    }

    body = body.child(render_slide_inspector(theme, app, dispatch));
    div()
        .w(px(304.0))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(theme.bg_surface_solid())
        .border_l_1()
        .border_color(theme.border_subtle())
        .child(header)
        .child(body)
        .into_any_element()
}

fn render_block_inspector(
    theme: AppTheme,
    app: &SlideEditorApp,
    slide_idx: usize,
    block_idx: usize,
    block: &WysiwygBlock,
    dispatch: &Dispatcher,
) -> AnyElement {
    let id = block.id().to_string();
    let range = block.range();
    let raw = block.raw().to_string();
    let kind = block_kind_label(block);
    let is_func = matches!(block, WysiwygBlock::FuncCall { .. });
    let callee = match block {
        | WysiwygBlock::FuncCall { callee, .. } => callee.clone(),
        | _ => String::new(),
    };
    let is_multi_col = block.is_multi_column();

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(12.5))
                .text_color(theme.text_primary())
                .child("Selected block"),
        )
        .child(badge(kind, theme.accent(), theme.accent_soft()));

    let raw_preview = div()
        .w_full()
        .max_h(px(110.0))
        .overflow_hidden()
        .rounded(px(6.0))
        .bg(theme.code_bg())
        .p_2()
        .font_family("monospace")
        .text_size(px(10.0))
        .line_height(relative(1.45))
        .text_color(theme.text_secondary())
        .child(raw.clone());

    let actions = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_1()
        .child(ghost_button(
            "blk-move-up",
            "↑ Up",
            dispatch,
            Message::MoveBlockUp { slide_idx, block_idx },
        ))
        .child(ghost_button(
            "blk-move-down",
            "↓ Down",
            dispatch,
            Message::MoveBlockDown { slide_idx, block_idx },
        ))
        .child(ghost_button(
            "blk-dup",
            "Duplicate",
            dispatch,
            Message::DuplicateBlock(range.clone()),
        ))
        .child(ghost_button(
            "blk-raw",
            if app.raw_code_blocks.contains(&id) {
                "Visual"
            } else {
                "Raw code"
            },
            dispatch,
            Message::ToggleBlockRawCode(id.clone()),
        ))
        .child(secondary_icon_button(
            "blk-bg",
            IconName::PaintBucket,
            "Background",
            dispatch,
            Message::OpenElementBackgroundModal,
        ))
        .child({
            let existing_color = strip_text_color_wrapper(&raw).map(|(c, _)| c);
            let has_existing = existing_color.is_some();
            let initial = existing_color.unwrap_or_else(|| default_text_color(theme));
            secondary_icon_button(
                "blk-text-color",
                IconName::Palette,
                "Text color",
                dispatch,
                Message::OpenColorPicker {
                    target: ColorTarget::ElementTextColor { slide_idx, block_idx },
                    title: format!("{} text color", kind.to_lowercase()),
                    color: initial,
                    has_existing,
                },
            )
        })
        .when(is_func, |this| {
            this.child(secondary_button(
                "blk-edit-element",
                "Edit element…",
                dispatch,
                Message::OpenComplexModal {
                    slide_idx,
                    block_id: id.clone(),
                    range: range.clone(),
                    raw: raw.clone(),
                    callee: callee.clone(),
                },
            ))
        })
        .child(secondary_button(
            "blk-transition",
            "Step animation",
            dispatch,
            Message::OpenElementTransitionModal { slide_idx, block_idx },
        ))
        .child(danger_button(
            "blk-delete",
            "Delete",
            dispatch,
            Message::DeleteBlockAtRange(range.clone()),
        ));

    let spacing = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme.text_secondary())
                .child("Vertical spacing"),
        )
        .child(ghost_button(
            "blk-spacing-dec",
            "− 4pt",
            dispatch,
            Message::AdjustBlockSpacing {
                slide_idx,
                block_idx,
                delta_pt: -4,
            },
        ))
        .child(ghost_button(
            "blk-spacing-inc",
            "+ 4pt",
            dispatch,
            Message::AdjustBlockSpacing {
                slide_idx,
                block_idx,
                delta_pt: 4,
            },
        ));

    let mut col = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(header)
        .child(raw_preview);

    // Heading level controls
    if let WysiwygBlock::Heading { level, .. } = block {
        let mut levels = div().flex().flex_row().gap_1();
        for l in 1..=4usize {
            levels = levels.child(chip_button(
                ("heading-level", l),
                format!("H{l}"),
                *level == l,
                dispatch,
                Message::SetHeadingLevel {
                    slide_idx,
                    block_idx,
                    level: l,
                },
            ));
        }
        col = col.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(section_label("HEADING LEVEL", theme))
                .child(levels),
        );
    }

    // Alignment
    let mut aligns = div().flex().flex_row().gap_1();
    for align in [
        HorizontalAlign::Left,
        HorizontalAlign::Center,
        HorizontalAlign::Right,
    ] {
        aligns = aligns.child(ghost_button(
            ("blk-align", align as usize),
            align.label(),
            dispatch,
            Message::SetBlockAlignment {
                slide_idx,
                block_idx,
                align,
            },
        ));
    }
    col = col.child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(section_label("ALIGNMENT", theme))
            .child(aligns),
    );

    // Multi-column / grid controls
    if is_multi_col {
        let col_count = match block {
            | WysiwygBlock::FuncCall { args, raw, .. } => {
                let _ = args;
                crate::model::block_mutations::parse_column_count(raw).max(2)
            },
            | _ => 2,
        };
        let mut ratios = div().flex().flex_row().flex_wrap().gap_1();
        for preset in ColumnRatioPreset::presets_for_count(col_count) {
            ratios = ratios.child(ghost_button(
                ("grid-ratio", *preset as usize),
                preset.label(),
                dispatch,
                Message::SetGridColumnRatio {
                    slide_idx,
                    block_idx,
                    ratio: *preset,
                },
            ));
        }
        let mut grid_controls = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(section_label("COLUMN LAYOUT", theme))
            .child(ratios)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .child(ghost_button(
                        "grid-gutter-dec",
                        "Gutter −",
                        dispatch,
                        Message::SetGridGutter {
                            slide_idx,
                            block_idx,
                            gutter_pt: 8,
                        },
                    ))
                    .child(ghost_button(
                        "grid-gutter-inc",
                        "Gutter +",
                        dispatch,
                        Message::SetGridGutter {
                            slide_idx,
                            block_idx,
                            gutter_pt: 20,
                        },
                    ))
                    .child(ghost_button(
                        "grid-add-col",
                        "+ Column",
                        dispatch,
                        Message::AddGridColumn { slide_idx, block_idx },
                    ))
                    .child(ghost_button(
                        "grid-del-col",
                        "− Column",
                        dispatch,
                        Message::DeleteGridColumn {
                            slide_idx,
                            block_idx,
                            col_idx: col_count.saturating_sub(1),
                        },
                    ))
                    .child(ghost_button(
                        "grid-swap",
                        "Swap",
                        dispatch,
                        Message::SwapGridColumns { slide_idx, block_idx },
                    ))
                    .child(ghost_button(
                        "grid-unwrap",
                        "Unwrap",
                        dispatch,
                        Message::UnwrapGridBlock { slide_idx, block_idx },
                    )),
            );
        grid_controls = grid_controls.child(
            div()
                .flex()
                .flex_row()
                .gap_1()
                .child(ghost_button(
                    "split-cols",
                    "Split block",
                    dispatch,
                    Message::SplitBlockIntoColumns {
                        slide_idx,
                        block_idx,
                        ratio: ColumnRatioPreset::Equal2,
                    },
                ))
                .child(ghost_button(
                    "combine-cols",
                    "Merge next",
                    dispatch,
                    Message::CombineBlocksIntoColumns {
                        slide_idx,
                        block_idx,
                        ratio: ColumnRatioPreset::Equal2,
                    },
                )),
        );
        col = col.child(grid_controls);
    }

    col.child(spacing)
        .child(actions)
        .child(
            div()
                .text_size(px(10.0))
                .text_color(theme.text_muted())
                .child(format!("Slide {} · Block {}", slide_idx + 1, block_idx + 1)),
        )
        .into_any_element()
}

fn render_slide_inspector(
    theme: AppTheme,
    app: &SlideEditorApp,
    dispatch: &Dispatcher,
) -> AnyElement {
    let slide_idx = app.active_slide;
    let total = app.doc.total_slides().max(1);
    let slide = app.engine.slides.get(slide_idx);
    let title = slide
        .map(|s| s.title.clone())
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| format!("Slide {}", slide_idx + 1));
    let transition = slide
        .and_then(|s| s.transition.clone())
        .unwrap_or_else(|| "cut".to_string());

    let stats = div()
        .flex()
        .flex_row()
        .gap_2()
        .w_full()
        .child(stat_pill(
            "SLIDE",
            format!("{} / {}", slide_idx + 1, total),
            theme,
        ))
        .child(stat_pill("TRANSITION", transition.clone(), theme));

    let slide_actions = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_1()
        .child(secondary_button(
            "insp-slide-transition",
            "Transition…",
            dispatch,
            Message::OpenTransitionModal(slide_idx),
        ))
        .child(secondary_button(
            "insp-slide-dup",
            "Duplicate",
            dispatch,
            Message::DuplicateActiveSlide,
        ))
        .child(secondary_button(
            "insp-slide-up",
            "Move up",
            dispatch,
            Message::MoveActiveSlideUp,
        ))
        .child(secondary_button(
            "insp-slide-down",
            "Move down",
            dispatch,
            Message::MoveActiveSlideDown,
        ))
        .child(secondary_button(
            "insp-slide-agenda",
            "Agenda slide",
            dispatch,
            Message::GenerateAgendaSlide,
        ))
        .child(danger_button(
            "insp-slide-delete",
            "Delete",
            dispatch,
            Message::DeleteActiveSlide,
        ));

    let mut preset_buttons = div().flex().flex_row().flex_wrap().gap_1();
    for preset in LayoutPreset::ALL {
        preset_buttons = preset_buttons.child(secondary_button(
            ("layout-preset", *preset as usize),
            preset.label(),
            dispatch,
            Message::InsertLayoutPreset(*preset),
        ));
    }

    let mut col = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .rounded(px(RADIUS_MD))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border_color())
        .shadow_xs()
        .p(px(12.0))
        .child(section_label("ACTIVE SLIDE", theme))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme.text_primary())
                .child(title),
        )
        .child(stats)
        .child(divider(theme))
        .child(slide_actions)
        .child(divider(theme))
        .child(section_label("INSERT LAYOUT PRESET", theme))
        .child(preset_buttons);

    col = col
        .child(divider(theme))
        .child(section_label("DOCUMENT", theme))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_1()
                .child(secondary_button(
                    "insp-header-footer",
                    "Header & footer",
                    dispatch,
                    Message::OpenHeaderFooterModal,
                ))
                .child(secondary_button(
                    "insp-template-library",
                    "Templates",
                    dispatch,
                    Message::OpenTemplateLibraryModal,
                ))
                .child(secondary_button(
                    "insp-health",
                    "Deck health",
                    dispatch,
                    Message::OpenPresentationHealthModal,
                ))
                .child(secondary_button(
                    "insp-cheatsheet",
                    "Shortcuts",
                    dispatch,
                    Message::OpenCheatsheetModal,
                )),
        );

    col.into_any_element()
}


fn bg_color_hsla(color: &BackgroundColor) -> Hsla {
    let (r, g, b) = color.rgb();
    let a = ((f32::from(color.alpha.min(100)) / 100.0) * 255.0).round() as u32;
    gpui::rgba((u32::from(r) << 24) | (u32::from(g) << 16) | (u32::from(b) << 8) | (a & 0xff))
        .into()
}

fn render_background_card(
    theme: AppTheme,
    app: &SlideEditorApp,
    dispatch: &Dispatcher,
) -> AnyElement {
    let (spec, _) = app.slide_background(app.active_slide);
    let has_bg = spec.as_ref().is_some_and(BackgroundSpec::is_custom);

    let mut swatch = div()
        .w_full()
        .h(px(48.0))
        .rounded(px(8.0))
        .overflow_hidden()
        .border_1()
        .border_color(theme.border_subtle());
    match spec.as_ref() {
        | Some(s) if s.kind == BackgroundKind::Solid => {
            swatch = swatch.bg(bg_color_hsla(&s.solid));
        },
        | Some(s)
            if s.kind == BackgroundKind::LinearGradient
                || s.kind == BackgroundKind::RadialGradient =>
        {
            let c1 = bg_color_hsla(&s.grad_start);
            let c2 = bg_color_hsla(&s.grad_end);
            let angle = if s.kind == BackgroundKind::LinearGradient {
                s.angle_deg
            } else {
                45.0
            };
            swatch = swatch.bg(linear_gradient(
                angle,
                linear_color_stop(c1, 0.0),
                linear_color_stop(c2, 1.0),
            ));
        },
        | Some(s) if s.kind == BackgroundKind::Image => {
            swatch = swatch
                .bg(theme.bg_subtle())
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .child(icon(IconName::ImagePlus).text_color(theme.text_secondary()))
                .child(
                    div()
                        .max_w(px(170.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(10.0))
                        .text_color(theme.text_secondary())
                        .child(if s.image_path.trim().is_empty() {
                            "No image selected".to_string()
                        } else {
                            s.image_path.clone()
                        }),
                );
        },
        | _ => {
            swatch = swatch
                .bg(theme.bg_canvas())
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_muted())
                        .child("Theme default background"),
                );
        },
    }

    let summary = spec.as_ref().filter(|s| s.is_custom()).map_or_else(
        || "Inherits deck theme".to_string(),
        BackgroundSpec::summary,
    );

    let mut actions = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .w_full()
        .child(
            secondary_icon_button(
                "insp-bg-edit",
                IconName::PaintBucket,
                "Edit background…",
                dispatch,
                Message::OpenBackgroundModal,
            )
            .flex_1(),
        );
    if has_bg {
        actions = actions.child(icon_button(
            "insp-bg-clear",
            IconName::X,
            "Remove custom background",
            dispatch,
            Message::ClearSlideBackground,
        ));
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .rounded(px(RADIUS_MD))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border_color())
        .shadow_xs()
        .p(px(12.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_label("SLIDE BACKGROUND", theme))
                .child(if has_bg {
                    badge("CUSTOM", theme.accent(), theme.accent_soft())
                } else {
                    badge("THEME", theme.text_muted(), theme.bg_subtle())
                }),
        )
        .child(swatch)
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme.text_secondary())
                .child(summary),
        )
        .child(actions)
        .into_any_element()
}


fn default_text_color(theme: AppTheme) -> BackgroundColor {
    BackgroundColor::new(if theme.is_dark() {
        "#e6edf3"
    } else {
        "#1f2328"
    })
}

fn render_text_color_card(
    theme: AppTheme,
    app: &SlideEditorApp,
    dispatch: &Dispatcher,
) -> AnyElement {
    let (spec, _) = app.slide_background(app.active_slide);
    let text_color = spec.as_ref().and_then(|s| s.text_color.clone());
    let has_color = text_color.is_some();

    let swatch = if let Some(ref c) = text_color {
        div()
            .w_full()
            .h(px(38.0))
            .rounded(px(8.0))
            .bg(bg_color_hsla(c))
            .border_1()
            .border_color(theme.border_subtle())
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .px(px(10.0))
                    .py(px(2.0))
                    .rounded(px(5.0))
                    .bg(gpui::rgba(0x00000066))
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary())
                    .child("Aa Text sample"),
            )
            .into_any_element()
    } else {
        div()
            .w_full()
            .h(px(38.0))
            .rounded(px(8.0))
            .bg(theme.bg_canvas())
            .border_1()
            .border_color(theme.border_subtle())
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.5))
            .text_color(theme.text_muted())
            .child("Theme default text color")
            .into_any_element()
    };

    let summary = text_color.as_ref().map_or_else(
        || "Inherits deck theme text color".to_string(),
        |c| format!("Text fill {} · {}%", c.css_hex(), c.alpha.min(100)),
    );

    let mut actions = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .w_full()
        .child(
            secondary_icon_button(
                "insp-text-color-edit",
                IconName::Palette,
                "Edit text color…",
                dispatch,
                Message::OpenColorPicker {
                    target: ColorTarget::SlideTextColor,
                    title: "Slide text color".to_string(),
                    color: text_color
                        .clone()
                        .unwrap_or_else(|| default_text_color(theme)),
                    has_existing: has_color,
                },
            )
            .flex_1(),
        );
    if has_color {
        actions = actions.child(icon_button(
            "insp-text-color-clear",
            IconName::X,
            "Remove custom text color",
            dispatch,
            Message::ClearSlideTextColor,
        ));
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .rounded(px(RADIUS_MD))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border_color())
        .shadow_xs()
        .p(px(12.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_label("SLIDE TEXT COLOR", theme))
                .child(if has_color {
                    badge("CUSTOM", theme.accent(), theme.accent_soft())
                } else {
                    badge("THEME", theme.text_muted(), theme.bg_subtle())
                }),
        )
        .child(swatch)
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme.text_secondary())
                .child(summary),
        )
        .child(actions)
        .into_any_element()
}


fn render_deck_theme_card(
    theme: AppTheme,
    app: &SlideEditorApp,
    dispatch: &Dispatcher,
) -> AnyElement {
    let cfg = extract_deck_theme(&app.doc.source_text);
    let is_dark = cfg.theme == "dark";

    let mut card = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .rounded(px(RADIUS_MD))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border_color())
        .shadow_xs()
        .p(px(12.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_label("PRESENTATION THEME", theme))
                .child(if cfg.uses_slide_theme {
                    badge("SLIDE-THEME", theme.accent(), theme.accent_soft())
                } else {
                    badge("DOCUMENT", theme.text_muted(), theme.bg_subtle())
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(chip_button(
                    "deck-theme-light",
                    "Light",
                    !is_dark,
                    dispatch,
                    Message::SetDeckTheme("light".to_string()),
                ))
                .child(chip_button(
                    "deck-theme-dark",
                    "Dark",
                    is_dark,
                    dispatch,
                    Message::SetDeckTheme("dark".to_string()),
                )),
        );
    if cfg.uses_slide_theme {
        card = card.child(section_label("ASPECT RATIO", theme)).child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(4.0))
                .child(chip_button(
                    "deck-ratio-16-9",
                    "16:9",
                    cfg.aspect_ratio == "16-9",
                    dispatch,
                    Message::SetDeckAspectRatio("16-9".to_string()),
                ))
                .child(chip_button(
                    "deck-ratio-16-10",
                    "16:10",
                    cfg.aspect_ratio == "16-10",
                    dispatch,
                    Message::SetDeckAspectRatio("16-10".to_string()),
                ))
                .child(chip_button(
                    "deck-ratio-4-3",
                    "4:3",
                    cfg.aspect_ratio == "4-3",
                    dispatch,
                    Message::SetDeckAspectRatio("4-3".to_string()),
                ))
                .child(chip_button(
                    "deck-ratio-3-2",
                    "3:2",
                    cfg.aspect_ratio == "3-2",
                    dispatch,
                    Message::SetDeckAspectRatio("3-2".to_string()),
                )),
        );
    }
    card = card.child(
        div()
            .text_size(px(10.5))
            .line_height(relative(1.4))
            .text_color(theme.text_muted())
            .child(if cfg.uses_slide_theme {
                "Updates #show: slide-theme.with(...) while keeping fonts, header and footer."
            } else {
                "Applies document-wide page and text colors for decks without slide-theme."
            }),
    );
    card.into_any_element()
}

fn render_editor_theme_card(
    theme: AppTheme,
    app: &SlideEditorApp,
    dispatch: &Dispatcher,
) -> AnyElement {
    let is_dark = app.theme.is_dark();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .rounded(px(RADIUS_MD))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border_color())
        .shadow_xs()
        .p(px(12.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_label("EDITOR APPEARANCE", theme))
                .child(badge("UI", theme.text_muted(), theme.bg_subtle())),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(chip_button(
                    "ui-theme-light",
                    "Light",
                    !is_dark,
                    dispatch,
                    Message::SetUiTheme("light".to_string()),
                ))
                .child(chip_button(
                    "ui-theme-dark",
                    "Dark",
                    is_dark,
                    dispatch,
                    Message::SetUiTheme("dark".to_string()),
                )),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(theme.text_muted())
                .child("Controls the editor interface theme only."),
        )
        .into_any_element()
}
