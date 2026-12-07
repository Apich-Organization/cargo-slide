//! 16:9 True WYSIWYG Live Preview Workspace for Typst presentations.
//!
//! Combines three seamless stage modes:
//! - `SplitCompose` (Default): Interactive Typst Vector Stage + synced 2D Layout Composer
//! - `VisualStage`: Full-canvas Interactive Vector Stage with docked inline editor
//! - `LayoutCanvas`: Full 2D Block & Multi-Column Composer with mini live reference

use crate::app::Message;
use crate::app::StageViewMode;
use crate::model::ast_engine::TypstDocumentEngine;
use crate::model::ast_engine::WysiwygBlock;
use crate::model::ast_engine::WysiwygSlide;
use crate::ui::theme::AppTheme;
use crate::ui::theme::{
    self,
};
use crate::ui::wysiwyg::block_view::InsertBlockKind;
use crate::ui::wysiwyg::block_view::view_active_block_editor;
use crate::ui::wysiwyg::block_view::view_block_with_highlight;
use crate::ui::wysiwyg::block_view::view_insert_bar;
use crate::ui::wysiwyg::vector_stage::view_stage_header_bar;
use crate::ui::wysiwyg::vector_stage::view_vector_stage;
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
use iced::widget::image;
use iced::widget::mouse_area;
use iced::widget::row;
use iced::widget::scrollable;
use iced::widget::text;
use iced::widget::text_editor;
use slide_core::model::SlideDeck;
use std::collections::HashMap;
use std::collections::HashSet;

/// Structured properties for rendering the WYSIWYG slide canvas
pub struct CanvasViewProps<'a> {
    pub theme: AppTheme,
    pub slides: &'a [WysiwygSlide],
    pub deck: Option<&'a SlideDeck>,
    pub slide_images: &'a [image::Handle],
    pub equation_images: &'a HashMap<String, image::Handle>,
    pub code_images: &'a HashMap<String, image::Handle>,
    pub active_slide_idx: usize,
    pub active_block_id: Option<&'a str>,
    pub active_block_content: Option<&'a text_editor::Content>,
    pub selected_block: Option<(usize, usize)>,
    pub hovered_block: Option<(usize, usize)>,
    pub stage_view_mode: StageViewMode,
    pub zoom_percent: u32,
    pub dragging_block: Option<(usize, usize)>,
    pub raw_code_blocks: &'a HashSet<String>,
    pub engine: &'a TypstDocumentEngine,
    pub window_width: f32,
    pub is_editable: bool,
}

/// Render the WYSIWYG Live Preview stage using `CanvasViewProps`
#[must_use]
pub fn view_slide_canvas_props<'a>(props: CanvasViewProps<'a>) -> Element<'a, Message> {
    let theme = props.theme;
    let total_slides = props.slides.len();
    let slide_idx = props.active_slide_idx.min(total_slides.saturating_sub(1));

    let Some(slide) = props.slides.get(slide_idx) else {
        return container(
            button(text("+ Create First Slide").size(14).color(theme.accent()))
                .padding([12, 24])
                .style(move |_t, _s| theme::subtle_button_style(theme, false))
                .on_press(Message::InsertSlide),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_canvas())),
                ..container::Style::default()
            }
        })
        .into();
    };

    let header_bar = view_stage_header_bar(
        theme,
        slide,
        slide_idx,
        total_slides,
        props.stage_view_mode,
        props.is_editable,
    );

    if !props.is_editable {
        let stage_w = (780.0 * (props.zoom_percent as f32 / 100.0)).clamp(360.0, 1080.0);
        let stage = view_vector_stage(
            theme,
            slide,
            slide_idx,
            &props.engine.source_text,
            props.deck,
            props.slide_images.get(slide_idx),
            None,
            None,
            stage_w,
            false,
        );
        return container(
            column![
                header_bar,
                container(stage)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .padding(24),
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_canvas())),
                ..container::Style::default()
            }
        })
        .into();
    }

    let scale = (props.zoom_percent as f32 / 100.0).clamp(0.65, 1.6);

    let body: Element<'a, Message> = match props.stage_view_mode {
        | StageViewMode::VisualStage => {
            let stage_w = (820.0 * scale).clamp(380.0, 1080.0);
            let stage = view_vector_stage(
                theme,
                slide,
                slide_idx,
                &props.engine.source_text,
                props.deck,
                props.slide_images.get(slide_idx),
                props.selected_block,
                props.hovered_block,
                stage_w,
                true,
            );

            let mut stage_col = column![
                container(stage)
                    .width(Length::Fill)
                    .align_x(Alignment::Center)
                    .padding([18, 24]),
            ]
            .spacing(12)
            .width(Length::Fill);

            // Docked inline editor when a block is actively being edited in VisualStage
            if let Some(active_id) = props.active_block_id
                && let Some((b_idx, active_blk)) = slide
                    .blocks
                    .iter()
                    .enumerate()
                    .find(|(_, b)| b.id() == active_id)
            {
                let tr = slide.element_transitions.get(active_blk.id());
                let editor_card = container(view_active_block_editor(
                    theme,
                    slide_idx,
                    b_idx,
                    active_blk,
                    props.active_block_content,
                    1.0,
                    tr,
                ))
                .width(Length::Fixed(stage_w))
                .padding([8, 12])
                .style(move |_| theme::card_style(theme));
                stage_col = stage_col.push(
                    container(editor_card)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                );
            } else {
                let hint = text("Click any element on the slide to select it, or switch to Split / Layout for 2D block composition.")
                    .size(11)
                    .color(theme.text_muted());
                stage_col = stage_col.push(
                    container(hint)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                );
            }

            scrollable(stage_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        },

        | StageViewMode::SplitCompose => {
            let use_horizontal = props.window_width >= 1180.0;
            let stage_w = if use_horizontal {
                (520.0 * scale).clamp(360.0, 680.0)
            } else {
                (700.0 * scale).clamp(360.0, 860.0)
            };

            let stage = view_vector_stage(
                theme,
                slide,
                slide_idx,
                &props.engine.source_text,
                props.deck,
                props.slide_images.get(slide_idx),
                props.selected_block,
                props.hovered_block,
                stage_w,
                true,
            );

            let stage_pane = container(
                column![
                    row![
                        text("TYPOGRAPHIC STAGE (1:1)")
                            .size(10)
                            .color(theme.text_muted()),
                        Space::new().width(Length::Fill),
                        text("Click element to sync").size(10).color(theme.accent()),
                    ]
                    .width(Length::Fixed(stage_w))
                    .align_y(Alignment::Center),
                    stage,
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .padding([16, 16])
            .align_x(Alignment::Center);

            let composer_pane = view_layout_composer_pane(&props, slide, slide_idx, scale);

            if use_horizontal {
                row![
                    container(stage_pane)
                        .width(Length::Shrink)
                        .height(Length::Fill),
                    container(composer_pane)
                        .width(Length::Fill)
                        .height(Length::Fill),
                ]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            } else {
                scrollable(
                    column![
                        container(stage_pane)
                            .width(Length::Fill)
                            .align_x(Alignment::Center),
                        container(composer_pane)
                            .width(Length::Fill)
                            .height(Length::Shrink),
                    ]
                    .spacing(8)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            }
        },

        | StageViewMode::LayoutCanvas => {
            let composer_pane = view_layout_composer_pane(&props, slide, slide_idx, scale);
            let mini_thumb: Element<'a, Message> =
                if let Some(handle) = props.slide_images.get(slide_idx) {
                    container(
                        column![
                            text("LIVE VECTOR REF").size(9).color(theme.text_muted()),
                            mouse_area(
                                image(handle.clone())
                                    .width(Length::Fixed(220.0))
                                    .height(Length::Fixed(123.75))
                                    .content_fit(iced::ContentFit::Contain)
                                    .filter_method(image::FilterMethod::Linear),
                            )
                            .interaction(iced::mouse::Interaction::Pointer)
                            .on_press(Message::SetStageViewMode(StageViewMode::SplitCompose)),
                        ]
                        .spacing(4),
                    )
                    .padding(8)
                    .style(move |_| theme::card_style(theme))
                    .into()
                } else {
                    Space::new().width(Length::Shrink).into()
                };

            row![
                container(composer_pane)
                    .width(Length::Fill)
                    .height(Length::Fill),
                container(mini_thumb)
                    .padding([16, 12])
                    .align_y(Alignment::Start),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        },
    };

    container(
        column![header_bar, body]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_| {
        container::Style {
            background: Some(Background::Color(theme.bg_canvas())),
            ..container::Style::default()
        }
    })
    .into()
}

fn view_layout_composer_pane<'a>(
    props: &CanvasViewProps<'a>,
    slide: &'a WysiwygSlide,
    slide_idx: usize,
    scale: f32,
) -> Element<'a, Message> {
    let theme = props.theme;
    let content_blocks: Vec<(usize, &WysiwygBlock)> = slide
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.is_content_element())
        .collect();

    let mut flow_col = column![]
        .spacing((8.0 * scale).max(5.0))
        .padding([14, 16])
        .width(Length::Fill);

    flow_col = flow_col.push(
        row![
            text("2D BLOCK COMPOSER").size(10).color(theme.text_muted()),
            Space::new().width(Length::Fill),
            text(format!("{} elements", content_blocks.len()))
                .size(10)
                .color(theme.text_muted()),
        ]
        .align_y(Alignment::Center),
    );

    if content_blocks.is_empty() {
        let empty_card = button(
            container(
                column![
                    text("+ Click to add your first block")
                        .size(13)
                        .color(theme.accent()),
                    text("Or pick a 2D Layout Preset from the right Inspector")
                        .size(11)
                        .color(theme.text_muted()),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(24)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .style(move |_t, _s| theme::subtle_button_style(theme, false))
        .on_press(Message::InsertBlockAfter {
            offset: props.engine.get_slide_content_insert_offset(slide_idx),
            kind: InsertBlockKind::Heading1,
        });
        flow_col = flow_col.push(empty_card);
    } else {
        for (content_pos, (raw_b_idx, block)) in content_blocks.iter().enumerate() {
            let is_active = props.active_block_id == Some(block.id());
            let is_selected = props.selected_block == Some((slide_idx, *raw_b_idx));
            let is_hovered = props.hovered_block == Some((slide_idx, *raw_b_idx));
            let is_raw_code = props.raw_code_blocks.contains(block.id());
            let eq_img = props.equation_images.get(block.id()).or_else(|| {
                match block {
                    | WysiwygBlock::Equation { formula, .. } => props.equation_images.get(formula),
                    | _ => None,
                }
            });
            let cd_img = props.code_images.get(block.id()).or_else(|| {
                match block {
                    | WysiwygBlock::CodeBlock { code, .. } => props.code_images.get(code),
                    | _ => None,
                }
            });
            let is_block_dragging = props.dragging_block == Some((slide_idx, content_pos));
            let spacing_pt = props.engine.get_block_spacing_pt(slide_idx, content_pos);
            let element_trans = slide.element_transitions.get(block.id());

            let block_widget = view_block_with_highlight(
                theme,
                slide_idx,
                *raw_b_idx,
                content_blocks.len(),
                block,
                is_active,
                is_selected,
                is_hovered,
                is_raw_code,
                props.active_block_content,
                scale.min(1.1),
                eq_img,
                cd_img,
                is_block_dragging,
                spacing_pt,
                element_trans,
            );
            flow_col = flow_col.push(block_widget);
        }
    }

    flow_col = flow_col.push(view_insert_bar(
        theme,
        props.engine.get_slide_content_insert_offset(slide_idx),
    ));

    let composer_card = container(flow_col).width(Length::Fill).style(move |_| {
        container::Style {
            background: Some(Background::Color(theme.bg_card())),
            border: Border {
                color: theme.border_color(),
                width: 1.0,
                radius: border::Radius::from(theme::RADIUS_MD),
            },
            ..container::Style::default()
        }
    });

    scrollable(
        container(composer_card)
            .padding([12, 16])
            .width(Length::Fill),
    )
    .id(iced::widget::Id::new("live_preview_scrollable"))
    .direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new().width(5).scroller_width(5),
    ))
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Backwards-compatible wrapper for legacy callers
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn view_slide_canvas<'a>(
    theme: AppTheme,
    slides: &'a [WysiwygSlide],
    slide_images: &'a [image::Handle],
    equation_images: &'a HashMap<String, image::Handle>,
    code_images: &'a HashMap<String, image::Handle>,
    active_slide_idx: usize,
    active_block_id: Option<&'a str>,
    active_block_content: Option<&'a text_editor::Content>,
    _in_place_editing_slide: Option<usize>,
    _in_place_content: Option<&'a text_editor::Content>,
    zoom_percent: u32,
    _slide_view_vector: &'a HashSet<usize>,
    dragging_block: Option<(usize, usize)>,
    raw_code_blocks: &'a HashSet<String>,
    engine: &'a TypstDocumentEngine,
    is_editable: bool,
) -> Element<'a, Message> {
    view_slide_canvas_props(CanvasViewProps {
        theme,
        slides,
        deck: None,
        slide_images,
        equation_images,
        code_images,
        active_slide_idx,
        active_block_id,
        active_block_content,
        selected_block: None,
        hovered_block: None,
        stage_view_mode: StageViewMode::SplitCompose,
        zoom_percent,
        dragging_block,
        raw_code_blocks,
        engine,
        window_width: 1280.0,
        is_editable,
    })
}
