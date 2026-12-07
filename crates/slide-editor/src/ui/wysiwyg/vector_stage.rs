//! Interactive 16:9 Typst Vector Stage with compiler-accurate element hotspots.
//!
//! Displays the real Typst-rendered slide with clickable, hover-synced bounding-box
//! overlays derived from `slide-loc:{line}` hotspots, giving 1:1 visual correspondence
//! with the 2D Layout Composer and right-hand Inspector.

use crate::app::Message;
use crate::app::StageViewMode;
use crate::model::ast_engine::WysiwygBlock;
use crate::model::ast_engine::WysiwygSlide;
use crate::ui::theme::AppTheme;
use crate::ui::theme::{
    self,
};
use crate::ui::wysiwyg::rich_text::clean_input_style;
use iced::Alignment;
use iced::Background;
use iced::Color;
use iced::Element;
use iced::Length;
use iced::border::Border;
use iced::border::{
    self,
};
use iced::widget::Space;
use iced::widget::button;
use iced::widget::container;
use iced::widget::image;
use iced::widget::mouse_area;
use iced::widget::row;
use iced::widget::stack;
use iced::widget::text;
use iced::widget::text_input;
use slide_core::model::Hotspot;
use slide_core::model::Rect;
use slide_core::model::SlideDeck;

/// Compact stage header bar with slide navigation, editable title, and Visual | Split | Layout switcher
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn view_stage_header_bar<'a>(
    theme: AppTheme,
    slide: &'a WysiwygSlide,
    slide_idx: usize,
    total_slides: usize,
    stage_mode: StageViewMode,
    is_editable: bool,
) -> Element<'a, Message> {
    let slide_num = slide_idx.saturating_add(1);

    let prev_btn = button(text("<").size(11))
        .padding([3, 7])
        .style(move |_t, _s| theme::subtle_button_style(theme, false))
        .on_press_maybe(if slide_idx > 0 {
            Some(Message::SelectSlide(slide_idx.saturating_sub(1)))
        } else {
            None
        });

    let page_pill = container(
        text(format!("{slide_num} / {}", total_slides.max(1)))
            .size(11)
            .color(theme.text_secondary()),
    )
    .padding([3, 8])
    .style(move |_| {
        container::Style {
            background: Some(Background::Color(theme.bg_subtle())),
            border: border::rounded(theme::RADIUS_FULL),
            ..container::Style::default()
        }
    });

    let next_btn = button(text(">").size(11))
        .padding([3, 7])
        .style(move |_t, _s| theme::subtle_button_style(theme, false))
        .on_press_maybe(if slide_num < total_slides {
            Some(Message::SelectSlide(slide_idx.saturating_add(1)))
        } else {
            None
        });

    let title_widget: Element<'a, Message> = if is_editable {
        text_input("Slide title...", &slide.title)
            .size(13)
            .padding([3, 8])
            .style(move |_t, _s| clean_input_style(theme, theme.text_primary()))
            .on_input(move |new_title| Message::UpdateSlideTitle { slide_idx, new_title })
            .width(Length::Fill)
            .into()
    } else {
        let display_title = if slide.title.trim().is_empty() {
            format!("Slide {slide_num}")
        } else {
            slide.title.clone()
        };
        text(display_title)
            .size(13)
            .color(theme.text_primary())
            .width(Length::Fill)
            .into()
    };

    let trans_label = match slide.transition.as_deref() {
        | Some(t) if !t.is_empty() => format!("Trans: {t}"),
        | _ => "Cut".to_string(),
    };
    let has_trans = slide.transition.is_some();
    let trans_btn = button(text(trans_label).size(10).color(if has_trans {
        theme.accent()
    } else {
        theme.text_secondary()
    }))
    .padding([3, 8])
    .style(move |_t, _s| theme::subtle_button_style(theme, has_trans))
    .on_press(Message::OpenTransitionModal(slide_idx));

    let make_stage_tab = |mode: StageViewMode, label: &'static str| {
        let active = stage_mode == mode;
        button(text(label).size(10.5))
            .padding([3, 9])
            .style(move |_t, _s| theme::segmented_button_style(theme, active))
            .on_press(Message::SetStageViewMode(mode))
    };

    let stage_switcher = container(
        row![
            make_stage_tab(StageViewMode::VisualStage, "Visual"),
            make_stage_tab(StageViewMode::SplitCompose, "Split"),
            make_stage_tab(StageViewMode::LayoutCanvas, "Layout"),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding(2)
    .style(move |_| theme::segmented_pill_container_style(theme));

    let bar = row![
        prev_btn,
        page_pill,
        next_btn,
        Space::new().width(Length::Fixed(6.0)),
        title_widget,
        Space::new().width(Length::Fixed(8.0)),
        trans_btn,
        stage_switcher,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .padding([6, 12]);

    container(bar)
        .width(Length::Fill)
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

/// Render the 16:9 Interactive Vector Stage with compiler-generated hotspot overlays
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn view_vector_stage<'a>(
    theme: AppTheme,
    slide: &'a WysiwygSlide,
    slide_idx: usize,
    source_text: &'a str,
    deck: Option<&'a SlideDeck>,
    slide_image: Option<&'a image::Handle>,
    selected_block: Option<(usize, usize)>,
    hovered_block: Option<(usize, usize)>,
    stage_width: f32,
    is_editable: bool,
) -> Element<'a, Message> {
    let stage_w = stage_width.clamp(320.0, 1080.0);
    let stage_h = stage_w * 9.0 / 16.0;

    let img_widget: Element<'a, Message> = if let Some(handle) = slide_image {
        image(handle.clone())
            .width(Length::Fixed(stage_w))
            .height(Length::Fixed(stage_h))
            .content_fit(iced::ContentFit::Contain)
            .filter_method(image::FilterMethod::Linear)
            .into()
    } else {
        container(
            text(format!("Compiling slide {} preview...", slide_idx + 1))
                .size(13)
                .color(theme.text_muted()),
        )
        .width(Length::Fixed(stage_w))
        .height(Length::Fixed(stage_h))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_subtle())),
                ..container::Style::default()
            }
        })
        .into()
    };

    let mut loc_hotspots: Vec<(usize, Rect)> = Vec::new();
    let mut view_box = Rect {
        x: 0.0,
        y: 0.0,
        width: 841.89,
        height: 595.28,
    };

    if let Some(deck_slide) = deck.and_then(|d| d.slides.get(slide_idx)) {
        if deck_slide.view_box.width > 0.0 && deck_slide.view_box.height > 0.0 {
            view_box = deck_slide.view_box;
        }
        for hs in &deck_slide.hotspots {
            if let Hotspot::Link { target, rect } = hs
                && let Some(rest) = target.strip_prefix("slide-loc:")
                && let Ok(line) = rest.parse::<usize>()
            {
                loc_hotspots.push((line, *rect));
            }
        }
    }

    let vb_w = view_box.width.max(1.0);
    let vb_h = view_box.height.max(1.0);
    let aspect = vb_w / vb_h;
    let target_aspect = stage_w / stage_h;

    let (offset_x, offset_y, ratio, actual_w, actual_h) = if aspect >= target_aspect {
        let actual_h = stage_w / aspect;
        let off_y = (stage_h - actual_h) / 2.0;
        (0.0, off_y, stage_w / vb_w, stage_w, actual_h)
    } else {
        let actual_w = stage_h * aspect;
        let off_x = (stage_w - actual_w) / 2.0;
        (off_x, 0.0, stage_h / vb_h, actual_w, stage_h)
    };

    // Clicking empty stage background clears block selection to show Slide Inspector
    let base_layer = mouse_area(img_widget).on_press(Message::SelectSlide(slide_idx));

    let mut stage_stack = stack![base_layer]
        .width(Length::Fixed(stage_w))
        .height(Length::Fixed(stage_h));

    if is_editable && !loc_hotspots.is_empty() {
        let slide_range_start = slide.range.start;
        let slide_text = source_text.get(slide_range_start..).unwrap_or("");
        let content_blocks: Vec<(usize, &WysiwygBlock)> = slide
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| b.is_content_element())
            .collect();

        for &(hs_line, ref hs_rect) in &loc_hotspots {
            if hs_rect.width >= vb_w * 0.88 && hs_rect.height >= vb_h * 0.75 {
                continue;
            }

            let matched = content_blocks.iter().find(|&&(_, block)| {
                let b_start = block.range().start.saturating_sub(slide_range_start);
                let b_end = block.range().end.saturating_sub(slide_range_start);
                let b_start_line = slide_text[..b_start.min(slide_text.len())]
                    .bytes()
                    .filter(|&b| b == b'\n')
                    .count()
                    + 1;
                let b_end_line = slide_text[..b_end.min(slide_text.len())]
                    .bytes()
                    .filter(|&b| b == b'\n')
                    .count()
                    + 1;
                hs_line >= b_start_line && hs_line <= b_end_line
            });

            let Some(&(target_block_idx, target_block)) = matched else {
                continue;
            };

            let sx = (offset_x + (hs_rect.x - view_box.x) * ratio).max(offset_x);
            let sy = (offset_y + (hs_rect.y - view_box.y) * ratio).max(offset_y);
            let max_w = (offset_x + actual_w - sx).max(28.0);
            let max_h = (offset_y + actual_h - sy).max(16.0);
            let sw = (hs_rect.width * ratio).min(max_w).max(28.0);
            let sh = (hs_rect.height * ratio).min(max_h).max(16.0);

            let is_selected = selected_block == Some((slide_idx, target_block_idx));
            let is_hovered = hovered_block == Some((slide_idx, target_block_idx));
            let label = target_block.display_kind_label();

            let overlay_content: Element<'a, Message> = if is_selected || is_hovered {
                let tag = container(text(label).size(8.5).color(Color::WHITE))
                    .padding([1, 5])
                    .style(move |_| {
                        container::Style {
                            background: Some(Background::Color(if is_selected {
                                theme.accent()
                            } else {
                                theme.accent().scale_alpha(0.8)
                            })),
                            border: border::rounded(theme::RADIUS_XS),
                            ..container::Style::default()
                        }
                    });
                container(tag)
                    .width(Length::Fixed(sw))
                    .height(Length::Fixed(sh))
                    .align_x(Alignment::Start)
                    .align_y(Alignment::Start)
                    .into()
            } else {
                Space::new()
                    .width(Length::Fixed(sw))
                    .height(Length::Fixed(sh))
                    .into()
            };

            let hotspot_box = container(overlay_content)
                .width(Length::Fixed(sw))
                .height(Length::Fixed(sh))
                .style(move |_| {
                    if is_selected {
                        container::Style {
                            background: Some(Background::Color(theme.accent().scale_alpha(0.08))),
                            border: Border {
                                color: theme.accent(),
                                width: 2.0,
                                radius: border::Radius::from(4.0),
                            },
                            ..container::Style::default()
                        }
                    } else if is_hovered {
                        container::Style {
                            background: Some(Background::Color(theme.accent().scale_alpha(0.05))),
                            border: Border {
                                color: theme.accent().scale_alpha(0.70),
                                width: 1.5,
                                radius: border::Radius::from(4.0),
                            },
                            ..container::Style::default()
                        }
                    } else {
                        container::Style::default()
                    }
                });

            let interactive_hs = mouse_area(hotspot_box)
                .interaction(iced::mouse::Interaction::Pointer)
                .on_enter(Message::HoverBlock(Some((slide_idx, target_block_idx))))
                .on_exit(Message::HoverBlock(None))
                .on_press(Message::SelectBlockFromStage {
                    slide_idx,
                    block_idx: target_block_idx,
                });

            let placed = container(interactive_hs)
                .padding(iced::Padding {
                    top: sy.max(0.0),
                    left: sx.max(0.0),
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fixed(stage_w))
                .height(Length::Fixed(stage_h));

            stage_stack = stage_stack.push(placed);
        }
    }

    container(stage_stack)
        .width(Length::Fixed(stage_w))
        .height(Length::Fixed(stage_h))
        .clip(true)
        .style(move |_| theme::slide_presentation_surface_style(theme, true))
        .into()
}
