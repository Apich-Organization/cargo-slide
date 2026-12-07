//! Contextual right-hand Inspector panel for Slide & 2D Block properties.
//!
//! Displays 2D layout controls, column ratios, alignment, spacing, transitions,
//! and 1-click Slide Layout Presets without cluttering the slide canvas itself.

use crate::app::Message;
use crate::model::ast_engine::TypstDocumentEngine;
use crate::model::ast_engine::WysiwygBlock;
use crate::model::block_mutations::extract_column_items;
use crate::model::block_mutations::switch_callout_kind;
use crate::model::layout_ops::ColumnRatioPreset;
use crate::model::layout_ops::HorizontalAlign;
use crate::model::layout_ops::LayoutPreset;
use crate::model::layout_ops::extract_grid_column_specs;
use crate::ui::theme::AppTheme;
use crate::ui::theme::{
    self,
};
use crate::ui::wysiwyg::block_view::InsertBlockKind;
use crate::ui::wysiwyg::rich_text::bordered_input_style;
use iced::Alignment;
use iced::Background;
use iced::Element;
use iced::Length;
use iced::border::Border;
use iced::border::{
    self,
};
use iced::widget::Space;
use iced::widget::button;
use iced::widget::column;
use iced::widget::container;
use iced::widget::row;
use iced::widget::scrollable;
use iced::widget::text;
use iced::widget::text_input;

/// Render the ~270px contextual Inspector panel
#[must_use]
pub fn view_inspector<'a>(
    theme: AppTheme,
    engine: &'a TypstDocumentEngine,
    active_slide: usize,
    selected_block: Option<(usize, usize)>,
) -> Element<'a, Message> {
    let mut content = column![].spacing(12).padding([12, 12]).width(Length::Fill);

    let slide = engine.slides.get(active_slide);

    if let Some((s_idx, b_idx)) = selected_block
        && s_idx == active_slide
        && let Some(slide_ref) = slide
        && let Some(block) = slide_ref.blocks.get(b_idx)
    {
        content = content.push(view_block_inspector(
            theme, engine, slide_ref, s_idx, b_idx, block,
        ));
    } else {
        content = content.push(view_slide_inspector(theme, engine, slide, active_slide));
    }

    let scroll = scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Length::Fill)
        .height(Length::Fill);

    container(scroll)
        .width(Length::Fixed(272.0))
        .height(Length::Fill)
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_surface_solid())),
                border: Border {
                    color: theme.border_subtle(),
                    width: 1.0,
                    radius: border::Radius::from(0.0),
                },
                ..container::Style::default()
            }
        })
        .into()
}

fn section_header<'a>(
    theme: AppTheme,
    label: &'static str,
) -> Element<'a, Message> {
    text(label)
        .size(10)
        .font(iced::Font {
            weight: iced::font::Weight::Bold,
            ..iced::Font::DEFAULT
        })
        .color(theme.text_muted())
        .into()
}

fn section_card<'a>(
    theme: AppTheme,
    inner: Element<'a, Message>,
) -> Element<'a, Message> {
    container(inner)
        .width(Length::Fill)
        .padding([8, 10])
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_subtle().scale_alpha(0.5))),
                border: Border {
                    color: theme.border_subtle(),
                    width: 1.0,
                    radius: border::Radius::from(theme::RADIUS_SM),
                },
                ..container::Style::default()
            }
        })
        .into()
}

fn view_block_inspector<'a>(
    theme: AppTheme,
    engine: &'a TypstDocumentEngine,
    slide: &'a crate::model::ast_engine::WysiwygSlide,
    slide_idx: usize,
    block_idx: usize,
    block: &'a WysiwygBlock,
) -> Element<'a, Message> {
    let mut col = column![].spacing(12).width(Length::Fill);

    // 1. Header
    let back_btn = button(text("< Slide").size(10))
        .padding([2, 6])
        .style(move |_t, _s| theme::subtle_button_style(theme, false))
        .on_press(Message::SelectSlide(slide_idx));

    let kind_badge = container(
        text(block.display_kind_label())
            .size(10)
            .color(theme.accent()),
    )
    .padding([2, 8])
    .style(move |_| {
        container::Style {
            background: Some(Background::Color(theme.accent().scale_alpha(0.12))),
            border: border::rounded(theme::RADIUS_FULL),
            ..container::Style::default()
        }
    });

    let del_btn = button(text("Delete").size(10))
        .padding([2, 7])
        .style(move |_t, _s| theme::danger_button_style(theme))
        .on_press(Message::DeleteBlockAtRange(block.range()));

    col = col.push(
        row![
            back_btn,
            kind_badge,
            Space::new().width(Length::Fill),
            del_btn
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    );

    // 2. 2D Layout Controls
    let layout_section: Element<'a, Message> = if block.is_multi_column() {
        let col_items = extract_column_items(block.raw());
        let col_count = col_items.len().max(1);
        let col_specs = extract_grid_column_specs(block.raw());
        let curr_tuple = format!("({})", col_specs.join(", "));

        let presets = ColumnRatioPreset::presets_for_count(col_count);
        let mut layout_col = column![section_header(theme, "2D COLUMNS LAYOUT")].spacing(6);

        if !presets.is_empty() {
            let mut ratio_row = row![].spacing(4);
            for &preset in presets {
                let is_curr = curr_tuple == preset.typst_tuple();
                ratio_row =
                    ratio_row.push(make_ratio_btn(theme, slide_idx, block_idx, preset, is_curr));
            }
            layout_col = layout_col.push(ratio_row);
        }

        // Per-column manual width controls (- [width] + ×)
        let mut widths_col = column![section_header(theme, "COLUMN WIDTHS")].spacing(4);
        for (c_idx, spec) in col_specs.iter().enumerate() {
            let mut c_row = row![
                text(format!("C{}", c_idx + 1))
                    .size(9.5)
                    .color(theme.text_muted())
                    .width(Length::Fixed(20.0)),
                button(text("-").size(10))
                    .padding([2, 6])
                    .style(move |_t, _s| theme::subtle_button_style(theme, false))
                    .on_press(Message::AdjustGridColumnWeight {
                        slide_idx,
                        block_idx,
                        col_idx: c_idx,
                        delta: -1,
                    }),
                text_input("1fr", spec)
                    .size(10)
                    .padding([2, 6])
                    .width(Length::Fill)
                    .style(move |_t, _s| bordered_input_style(theme, theme.text_primary()))
                    .on_input(move |new_w| {
                        Message::SetGridColumnWidth {
                            slide_idx,
                            block_idx,
                            col_idx: c_idx,
                            width: new_w,
                        }
                    }),
                button(text("+").size(10))
                    .padding([2, 6])
                    .style(move |_t, _s| theme::subtle_button_style(theme, false))
                    .on_press(Message::AdjustGridColumnWeight {
                        slide_idx,
                        block_idx,
                        col_idx: c_idx,
                        delta: 1,
                    }),
            ]
            .spacing(3)
            .align_y(Alignment::Center);

            if col_count > 1 {
                c_row = c_row.push(
                    button(text("×").size(10))
                        .padding([2, 5])
                        .style(move |_t, _s| theme::danger_button_style(theme))
                        .on_press(Message::DeleteGridColumn {
                            slide_idx,
                            block_idx,
                            col_idx: c_idx,
                        }),
                );
            }
            widths_col = widths_col.push(c_row);
        }
        layout_col = layout_col.push(widths_col);

        let gutter_row = row![
            text("Gutter").size(10).color(theme.text_secondary()),
            Space::new().width(Length::Fill),
            make_gutter_btn(theme, slide_idx, block_idx, 8),
            make_gutter_btn(theme, slide_idx, block_idx, 16),
            make_gutter_btn(theme, slide_idx, block_idx, 24),
        ]
        .spacing(4)
        .align_y(Alignment::Center);
        layout_col = layout_col.push(gutter_row);

        let add_col_btn = button(text("+ Col").size(10))
            .padding([4, 8])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::AddGridColumn { slide_idx, block_idx });

        let swap_btn = button(text("Swap").size(10))
            .padding([4, 8])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press_maybe(if col_count >= 2 {
                Some(Message::SwapGridColumns { slide_idx, block_idx })
            } else {
                None
            });

        let unwrap_btn = button(text("Unwrap").size(10))
            .padding([4, 8])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::UnwrapGridBlock { slide_idx, block_idx });

        let edit_cols_btn = button(text("Edit Columns...").size(10))
            .width(Length::Fill)
            .padding([4, 8])
            .style(move |_t, _s| theme::primary_button_style(theme))
            .on_press(Message::OpenComplexModal {
                slide_idx,
                block_id: block.id().to_string(),
                range: block.range(),
                raw: block.raw().to_string(),
                callee: "grid".to_string(),
            });

        layout_col = layout_col
            .push(row![add_col_btn, swap_btn, unwrap_btn].spacing(4))
            .push(edit_cols_btn);

        section_card(theme, layout_col.into())
    } else {
        let split_btn = button(text("Split into 2 Columns").size(10.5))
            .width(Length::Fill)
            .padding([5, 8])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::SplitBlockIntoColumns {
                slide_idx,
                block_idx,
                ratio: ColumnRatioPreset::Equal2,
            });

        let has_next_content = slide
            .blocks
            .iter()
            .skip(block_idx + 1)
            .any(|b| b.is_content_element());

        let combine_btn = button(text("Combine w/ Next Side-by-Side").size(10.5))
            .width(Length::Fill)
            .padding([5, 8])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press_maybe(if has_next_content {
                Some(Message::CombineBlocksIntoColumns {
                    slide_idx,
                    block_idx,
                    ratio: ColumnRatioPreset::Equal2,
                })
            } else {
                None
            });

        let align_row = row![
            make_align_btn(theme, slide_idx, block_idx, HorizontalAlign::Left),
            make_align_btn(theme, slide_idx, block_idx, HorizontalAlign::Center),
            make_align_btn(theme, slide_idx, block_idx, HorizontalAlign::Right),
        ]
        .spacing(4);

        section_card(
            theme,
            column![
                section_header(theme, "2D LAYOUT & ALIGNMENT"),
                split_btn,
                combine_btn,
                align_row,
            ]
            .spacing(6)
            .into(),
        )
    };
    col = col.push(layout_section);

    // 3. Block-specific quick actions
    match block {
        | WysiwygBlock::Heading { level, .. } => {
            let mut lvl_row = row![].spacing(4);
            for h in 1..=4usize {
                let is_curr = *level == h;
                lvl_row = lvl_row.push(
                    button(text(format!("H{h}")).size(10))
                        .padding([4, 8])
                        .style(move |_t, _s| {
                            if is_curr {
                                theme::primary_button_style(theme)
                            } else {
                                theme::subtle_button_style(theme, false)
                            }
                        })
                        .on_press(Message::SetHeadingLevel {
                            slide_idx,
                            block_idx,
                            level: h,
                        }),
                );
            }
            col = col.push(section_card(
                theme,
                column![section_header(theme, "HEADING LEVEL"), lvl_row]
                    .spacing(6)
                    .into(),
            ));
        },
        | WysiwygBlock::FuncCall { callee, .. } => {
            if matches!(
                callee.as_str(),
                "callout" | "note" | "tip" | "warning" | "info" | "alert" | "quote"
            ) {
                let make_variant = |target: &'static str, lbl: &'static str| {
                    let is_curr = callee == target;
                    let r = block.range();
                    let new_text = switch_callout_kind(block.raw(), callee, target);
                    button(text(lbl).size(9.5))
                        .padding([3, 6])
                        .style(move |_t, _s| {
                            if is_curr {
                                theme::primary_button_style(theme)
                            } else {
                                theme::subtle_button_style(theme, false)
                            }
                        })
                        .on_press(Message::UpdateBlockRange {
                            slide_idx: Some(slide_idx),
                            range: r,
                            new_text,
                        })
                };
                col = col.push(section_card(
                    theme,
                    column![
                        section_header(theme, "CALLOUT STYLE"),
                        row![
                            make_variant("note", "Note"),
                            make_variant("tip", "Tip"),
                            make_variant("warning", "Warn"),
                            make_variant("alert", "Alert"),
                        ]
                        .spacing(4),
                        button(text("Edit Callout...").size(10))
                            .width(Length::Fill)
                            .padding([4, 8])
                            .style(move |_t, _s| theme::primary_button_style(theme))
                            .on_press(Message::OpenComplexModal {
                                slide_idx,
                                block_id: block.id().to_string(),
                                range: block.range(),
                                raw: block.raw().to_string(),
                                callee: callee.clone(),
                            }),
                    ]
                    .spacing(6)
                    .into(),
                ));
            } else if !block.is_multi_column() {
                col = col.push(
                    button(text("Open Visual Editor...").size(10.5))
                        .width(Length::Fill)
                        .padding([5, 10])
                        .style(move |_t, _s| theme::primary_button_style(theme))
                        .on_press(Message::OpenComplexModal {
                            slide_idx,
                            block_id: block.id().to_string(),
                            range: block.range(),
                            raw: block.raw().to_string(),
                            callee: callee.clone(),
                        }),
                );
            }
        },
        | _ => {},
    }

    // 4. Order & Vertical Spacing
    let content_pos = slide
        .blocks
        .iter()
        .take(block_idx + 1)
        .filter(|b| b.is_content_element())
        .count()
        .saturating_sub(1);
    let spacing_pt = engine
        .get_block_spacing_pt(slide_idx, content_pos)
        .unwrap_or(0.0);

    let order_row = row![
        button(text("Up").size(10))
            .padding([3, 8])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::MoveBlockUp {
                slide_idx,
                block_idx: content_pos,
            }),
        button(text("Down").size(10))
            .padding([3, 8])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::MoveBlockDown {
                slide_idx,
                block_idx: content_pos,
            }),
        button(text("To Slide...").size(10))
            .padding([3, 8])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::OpenMoveBlockModal {
                from_slide_idx: slide_idx,
                block_idx: content_pos,
                range: block.range(),
                block_label: block.display_kind_label().to_string(),
            }),
    ]
    .spacing(4);

    let spacing_row = row![
        text(format!("Gap: {spacing_pt:.0}pt"))
            .size(10)
            .color(theme.text_secondary()),
        Space::new().width(Length::Fill),
        button(text("-4").size(9.5))
            .padding([2, 6])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::AdjustBlockSpacing {
                slide_idx,
                block_idx: content_pos,
                delta_pt: -4,
            }),
        button(text("+4").size(9.5))
            .padding([2, 6])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::AdjustBlockSpacing {
                slide_idx,
                block_idx: content_pos,
                delta_pt: 4,
            }),
        button(text("Reset").size(9.5))
            .padding([2, 6])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::AdjustBlockSpacing {
                slide_idx,
                block_idx: content_pos,
                delta_pt: -999,
            }),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    col = col.push(section_card(
        theme,
        column![
            section_header(theme, "ORDER & SPACING"),
            order_row,
            spacing_row,
        ]
        .spacing(6)
        .into(),
    ));

    // 5. Animation & Source Toggle
    let tr = slide.element_transitions.get(block.id());
    let step_label = if let Some(t) = tr {
        format!("Step {} • {}", t.order, t.effect)
    } else {
        "+ Add Step Animation".to_string()
    };

    col = col.push(
        row![
            button(text(step_label).size(10))
                .padding([4, 8])
                .style(move |_t, _s| {
                    if tr.is_some() {
                        theme::primary_button_style(theme)
                    } else {
                        theme::subtle_button_style(theme, false)
                    }
                })
                .on_press(Message::OpenElementTransitionModal {
                    slide_idx,
                    block_idx: content_pos,
                }),
            Space::new().width(Length::Fill),
            button(text("</> Source").size(10))
                .padding([4, 8])
                .style(move |_t, _s| theme::subtle_button_style(theme, false))
                .on_press(Message::ToggleBlockRawCode(block.id().to_string())),
        ]
        .align_y(Alignment::Center),
    );

    col.into()
}

fn view_slide_inspector<'a>(
    theme: AppTheme,
    engine: &'a TypstDocumentEngine,
    slide: Option<&'a crate::model::ast_engine::WysiwygSlide>,
    slide_idx: usize,
) -> Element<'a, Message> {
    let mut col = column![].spacing(12).width(Length::Fill);

    col = col.push(
        row![
            text(format!("SLIDE {} INSPECTOR", slide_idx + 1))
                .size(10.5)
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..iced::Font::DEFAULT
                })
                .color(theme.accent()),
            Space::new().width(Length::Fill),
        ]
        .align_y(Alignment::Center),
    );

    // 1. 2D Layout Presets Grid (2 columns)
    let mut presets_col = column![section_header(theme, "2D LAYOUT PRESETS")].spacing(6);
    for pair in LayoutPreset::ALL.chunks(2) {
        let mut r = row![].spacing(6).width(Length::Fill);
        for &preset in pair {
            let card = button(
                column![
                    text(preset.label())
                        .size(10.5)
                        .font(iced::Font {
                            weight: iced::font::Weight::Bold,
                            ..iced::Font::DEFAULT
                        })
                        .color(theme.text_primary()),
                    text(preset.description()).size(9).color(theme.text_muted()),
                ]
                .spacing(2),
            )
            .width(Length::FillPortion(1))
            .padding([6, 8])
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .on_press(Message::InsertLayoutPreset(preset));
            r = r.push(card);
        }
        presets_col = presets_col.push(r);
    }
    col = col.push(section_card(theme, presets_col.into()));

    // 2. Quick Slide Transitions
    let curr_trans = slide.and_then(|s| s.transition.as_deref()).unwrap_or("cut");
    let make_trans_btn = |name: &'static str, label: &'static str| {
        let active =
            curr_trans.eq_ignore_ascii_case(name) || (name == "cut" && curr_trans == "none");
        let val = if name == "cut" {
            None
        } else {
            Some(name.to_string())
        };
        button(text(label).size(9.5))
            .padding([3, 7])
            .style(move |_t, _s| {
                if active {
                    theme::primary_button_style(theme)
                } else {
                    theme::subtle_button_style(theme, false)
                }
            })
            .on_press(Message::ApplySlideTransition {
                slide_idx,
                transition: val,
                all_slides: false,
            })
    };

    col = col.push(section_card(
        theme,
        column![
            section_header(theme, "SLIDE TRANSITION"),
            row![
                make_trans_btn("cut", "Cut"),
                make_trans_btn("fade", "Fade"),
                make_trans_btn("slide", "Slide"),
                make_trans_btn("zoom", "Zoom"),
            ]
            .spacing(4),
            button(text("All Transitions...").size(9.5))
                .padding([3, 8])
                .style(move |_t, _s| theme::subtle_button_style(theme, false))
                .on_press(Message::OpenTransitionModal(slide_idx)),
        ]
        .spacing(6)
        .into(),
    ));

    // 3. Slide Actions & Notes
    let insert_offset = engine.get_slide_content_insert_offset(slide_idx);
    col = col.push(section_card(
        theme,
        column![
            section_header(theme, "SLIDE ACTIONS"),
            row![
                button(text("+ Speaker Note").size(10))
                    .width(Length::FillPortion(1))
                    .padding([4, 6])
                    .style(move |_t, _s| theme::subtle_button_style(theme, false))
                    .on_press(Message::InsertBlockAfter {
                        offset: insert_offset,
                        kind: InsertBlockKind::SpeakerNote,
                    }),
                button(text("Header/Footer").size(10))
                    .width(Length::FillPortion(1))
                    .padding([4, 6])
                    .style(move |_t, _s| theme::subtle_button_style(theme, false))
                    .on_press(Message::OpenHeaderFooterModal),
            ]
            .spacing(4),
            row![
                button(text("Duplicate").size(10))
                    .width(Length::FillPortion(1))
                    .padding([4, 6])
                    .style(move |_t, _s| theme::subtle_button_style(theme, false))
                    .on_press(Message::DuplicateSlide(slide_idx)),
                button(text("Delete Slide").size(10))
                    .width(Length::FillPortion(1))
                    .padding([4, 6])
                    .style(move |_t, _s| theme::danger_button_style(theme))
                    .on_press(Message::DeleteSlide(slide_idx)),
            ]
            .spacing(4),
        ]
        .spacing(6)
        .into(),
    ));

    col.into()
}

fn make_ratio_btn<'a>(
    theme: AppTheme,
    slide_idx: usize,
    block_idx: usize,
    ratio: ColumnRatioPreset,
    is_active: bool,
) -> Element<'a, Message> {
    button(text(ratio.label()).size(9.5))
        .padding([3, 6])
        .style(move |_t, _s| {
            if is_active {
                theme::primary_button_style(theme)
            } else {
                theme::subtle_button_style(theme, false)
            }
        })
        .on_press(Message::SetGridColumnRatio {
            slide_idx,
            block_idx,
            ratio,
        })
        .into()
}

fn make_gutter_btn<'a>(
    theme: AppTheme,
    slide_idx: usize,
    block_idx: usize,
    gutter_pt: u32,
) -> Element<'a, Message> {
    button(text(format!("{gutter_pt}pt")).size(9.5))
        .padding([2, 6])
        .style(move |_t, _s| theme::subtle_button_style(theme, false))
        .on_press(Message::SetGridGutter {
            slide_idx,
            block_idx,
            gutter_pt,
        })
        .into()
}

fn make_align_btn<'a>(
    theme: AppTheme,
    slide_idx: usize,
    block_idx: usize,
    align: HorizontalAlign,
) -> Element<'a, Message> {
    button(text(align.label()).size(9.5))
        .width(Length::FillPortion(1))
        .padding([3, 6])
        .style(move |_t, _s| theme::subtle_button_style(theme, false))
        .on_press(Message::SetBlockAlignment {
            slide_idx,
            block_idx,
            align,
        })
        .into()
}
