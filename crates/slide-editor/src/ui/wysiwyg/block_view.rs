//! Interactive Typora-style visual block component.
//!
//! Renders each AST block either as a clean visual element (delegating complex
//! components to `block_renderers`) or as an in-place Typst editor when active.
//! Detailed property controls live in the right-hand Inspector panel.

use crate::app::Message;
use crate::model::ast_engine::ElementTransition;
use crate::model::ast_engine::WysiwygBlock;
use crate::ui::theme::AppTheme;
use crate::ui::theme::{
    self,
};
use crate::ui::typst_highlighter::TypstHighlightSettings;
use crate::ui::typst_highlighter::TypstHighlighter;
use crate::ui::typst_highlighter::to_typst_format;
use crate::ui::wysiwyg::block_renderers::BlockRenderCtx;
use crate::ui::wysiwyg::block_renderers::render_audio_block;
use crate::ui::wysiwyg::block_renderers::render_badge_block;
use crate::ui::wysiwyg::block_renderers::render_box_block;
use crate::ui::wysiwyg::block_renderers::render_callout_block;
use crate::ui::wysiwyg::block_renderers::render_chart_block;
use crate::ui::wysiwyg::block_renderers::render_grid_block;
use crate::ui::wysiwyg::block_renderers::render_link_block;
use crate::ui::wysiwyg::block_renderers::render_table_block;
use crate::ui::wysiwyg::block_renderers::render_title_slide_block;
use crate::ui::wysiwyg::block_renderers::render_video_block;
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
use iced::widget::column;
use iced::widget::container;
use iced::widget::image;
use iced::widget::mouse_area;
use iced::widget::row;
use iced::widget::text;
use iced::widget::text_editor;

// Re-export pure mutations, parsers, and rich-text utilities for backwards compatibility.
pub use crate::model::block_mutations::*;
pub use crate::model::typst_utils::extract_bracket_contents;
pub use crate::model::typst_utils::extract_bracket_spans;
pub use crate::model::typst_utils::extract_inner_content_block;
pub use crate::model::typst_utils::extract_named_string;
pub use crate::model::typst_utils::is_named_arg;
pub use crate::model::typst_utils::split_args;
pub use crate::ui::wysiwyg::rich_text::CalloutSegment;
pub use crate::ui::wysiwyg::rich_text::bordered_input_style;
pub use crate::ui::wysiwyg::rich_text::clean_input_style;
pub use crate::ui::wysiwyg::rich_text::parse_callout_segments;
pub use crate::ui::wysiwyg::rich_text::parse_color_spec;
pub use crate::ui::wysiwyg::rich_text::parse_hex_color;
pub use crate::ui::wysiwyg::rich_text::render_callout_body;
pub use crate::ui::wysiwyg::rich_text::render_rich_text;

/// Action kinds for inserting new Typst blocks
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertBlockKind {
    Heading1,
    Heading2,
    Heading3,
    Heading4,
    TitleSlide,
    Bullet,
    Numbered,
    Paragraph,
    Table,
    Grid,
    Callout,
    BoxBlock,
    Link,
    Chart,
    CodeBlock,
    Equation,
    Video,
    Audio,
    SpeakerNote,
    Comment,
}

impl InsertBlockKind {
    /// Return Typst snippet for this block kind
    #[must_use]
    pub const fn template(&self) -> &'static str {
        match self {
            | Self::Heading1 => "= New Section Title\n",
            | Self::Heading2 => "== Subtitle / Key Topic\n",
            | Self::Heading3 => "=== Section Subheading\n",
            | Self::Heading4 => "==== Detail Topic\n",
            | Self::TitleSlide => {
                "#title-slide(\n  title: \"Presentation Title\",\n  subtitle: \"Subtitle or Tagline\",\n  author: \"Presenter Name\",\n  date: \"2026\",\n)\n"
            },
            | Self::Bullet => "- Key takeaway or bullet point\n",
            | Self::Numbered => "+ Ordered step or procedure\n",
            | Self::Paragraph => "Enter paragraph description here.\n",
            | Self::Table => {
                "#table(\n  columns: (1fr, 1fr),\n  [Header 1], [Header 2],\n  [Item A], [Item B],\n)\n"
            },
            | Self::Grid => {
                "#grid(\n  columns: (1fr, 1fr),\n  gutter: 12pt,\n  [\n    *Left Column*\n    Content for left column.\n  ],\n  [\n    *Right Column*\n    Content for right column.\n  ],\n)\n"
            },
            | Self::Callout => {
                "#callout(title: \"Key Takeaway\")[\n  Important summary callout here.\n]\n"
            },
            | Self::BoxBlock => {
                "#box(stroke: 1pt + rgb(\"3b82f6\"), inset: 8pt, radius: 4pt)[\n  Box container content here.\n]\n"
            },
            | Self::Link => "#link(\"https://cargo-slide.dev\")[Cargo Slide Documentation]\n",
            | Self::Chart => {
                "#chart-bar(\n  title: \"Performance Metrics\",\n  (\"Speed\", 85),\n  (\"Safety\", 95),\n  (\"Simplicity\", 80),\n)\n"
            },
            | Self::CodeBlock => {
                "```rust\nfn main() {\n    println!(\"Hello, Cargo Slide!\");\n}\n```\n"
            },
            | Self::Equation => "$ f(x) = sum_(i=1)^n x_i $\n",
            | Self::Video => "#video(\"assets/demo.mp4\", caption: \"Hardware Video Playback\")\n",
            | Self::Audio => {
                "#audio-player(\"assets/soundtrack.mp3\", title: \"Background Music\")\n"
            },
            | Self::SpeakerNote => "#speaker-note[\n  Speaker note cues for presenter.\n]\n",
            | Self::Comment => "// Comment: presentation memo or draft remark\n",
        }
    }

    /// Short label
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            | Self::Heading1 => "H1",
            | Self::Heading2 => "H2",
            | Self::Heading3 => "H3",
            | Self::Heading4 => "H4",
            | Self::TitleSlide => "Title Slide",
            | Self::Bullet => "List",
            | Self::Numbered => "1. Number",
            | Self::Paragraph => "Text",
            | Self::Table => "Table",
            | Self::Grid => "Grid",
            | Self::Callout => "Callout",
            | Self::BoxBlock => "Box",
            | Self::Link => "Link",
            | Self::Chart => "Chart",
            | Self::CodeBlock => "Code",
            | Self::Equation => "Math",
            | Self::Video => "Video",
            | Self::Audio => "Audio",
            | Self::SpeakerNote => "Note",
            | Self::Comment => "Comment",
        }
    }
}

/// Text formatting actions for active block
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatAction {
    Bold,
    Italic,
    Monospace,
    Equation,
}

/// Render a single WYSIWYG block (visual or inline active edit)
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn view_block<'a>(
    theme: AppTheme,
    slide_idx: usize,
    block_idx: usize,
    total_blocks: usize,
    block: &'a WysiwygBlock,
    is_active: bool,
    is_raw_code: bool,
    active_content: Option<&'a text_editor::Content>,
    scale: f32,
    equation_image: Option<&'a image::Handle>,
    code_image: Option<&'a image::Handle>,
    is_dragging: bool,
    spacing_pt: Option<f32>,
    transition: Option<&'a ElementTransition>,
) -> Element<'a, Message> {
    view_block_with_highlight(
        theme,
        slide_idx,
        block_idx,
        total_blocks,
        block,
        is_active,
        false,
        false,
        is_raw_code,
        active_content,
        scale,
        equation_image,
        code_image,
        is_dragging,
        spacing_pt,
        transition,
    )
}

/// Render a single WYSIWYG block with optional selection/hover highlight synced to the Vector Stage
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn view_block_with_highlight<'a>(
    theme: AppTheme,
    slide_idx: usize,
    block_idx: usize,
    total_blocks: usize,
    block: &'a WysiwygBlock,
    is_active: bool,
    is_selected: bool,
    is_hovered: bool,
    is_raw_code: bool,
    active_content: Option<&'a text_editor::Content>,
    scale: f32,
    equation_image: Option<&'a image::Handle>,
    code_image: Option<&'a image::Handle>,
    is_dragging: bool,
    spacing_pt: Option<f32>,
    transition: Option<&'a ElementTransition>,
) -> Element<'a, Message> {
    let is_complex = is_complex_callee(block);

    if is_complex {
        if is_raw_code {
            view_active_block_editor(
                theme,
                slide_idx,
                block_idx,
                block,
                active_content,
                scale,
                transition,
            )
        } else {
            view_visual_block_inner(
                theme,
                slide_idx,
                block_idx,
                total_blocks,
                block,
                is_active || is_selected,
                is_hovered,
                scale,
                equation_image,
                code_image,
                is_dragging,
                spacing_pt,
                transition,
            )
        }
    } else if is_active {
        view_active_block_editor(
            theme,
            slide_idx,
            block_idx,
            block,
            active_content,
            scale,
            transition,
        )
    } else {
        view_visual_block_inner(
            theme,
            slide_idx,
            block_idx,
            total_blocks,
            block,
            is_selected,
            is_hovered,
            scale,
            equation_image,
            code_image,
            is_dragging,
            spacing_pt,
            transition,
        )
    }
}

fn is_complex_callee(block: &WysiwygBlock) -> bool {
    match block {
        | WysiwygBlock::FuncCall { callee, .. } => {
            matches!(
                callee.as_str(),
                "title-slide"
                    | "table"
                    | "grid"
                    | "cols"
                    | "columns"
                    | "two-columns"
                    | "chart"
                    | "chart-bar"
                    | "chart-pie"
                    | "chart-line"
                    | "plot"
                    | "callout"
                    | "note"
                    | "tip"
                    | "warning"
                    | "info"
                    | "alert"
                    | "quote"
                    | "box"
                    | "block"
                    | "rect"
                    | "badge"
                    | "pill"
                    | "video"
                    | "audio"
                    | "audio-player"
            )
        },
        | _ => false,
    }
}

/// Render active in-place block editor (Typora-style seamless inline text editing right where the block is)
#[allow(clippy::too_many_arguments)]
pub fn view_active_block_editor<'a>(
    theme: AppTheme,
    slide_idx: usize,
    block_idx: usize,
    block: &'a WysiwygBlock,
    active_content: Option<&'a text_editor::Content>,
    scale: f32,
    transition: Option<&'a ElementTransition>,
) -> Element<'a, Message> {
    let (font_size, top_margin, bottom_margin) = match block {
        | WysiwygBlock::Heading { level, .. } => {
            match level {
                | 1 => ((24.0 * scale).max(18.0), 6.0 * scale, 4.0 * scale),
                | 2 => ((19.0 * scale).max(15.0), 5.0 * scale, 3.0 * scale),
                | 3 => ((15.0 * scale).max(13.0), 4.0 * scale, 2.0 * scale),
                | _ => ((13.0 * scale).max(11.0), 2.0 * scale, 2.0 * scale),
            }
        },
        | WysiwygBlock::ListItem { .. } | WysiwygBlock::EnumItem { .. } => {
            ((14.0 * scale).max(12.0), 2.0 * scale, 2.0 * scale)
        },
        | WysiwygBlock::CodeBlock { .. } => ((12.0 * scale).max(10.0), 4.0 * scale, 4.0 * scale),
        | WysiwygBlock::Equation { .. } => ((14.0 * scale).max(12.0), 4.0 * scale, 4.0 * scale),
        | WysiwygBlock::Paragraph { .. } => ((14.0 * scale).max(12.0), 2.0 * scale, 2.0 * scale),
        | WysiwygBlock::SpeakerNote { .. } | WysiwygBlock::Comment { .. } => {
            ((12.0 * scale).max(11.0), 3.0 * scale, 3.0 * scale)
        },
        | _ => ((13.0 * scale).max(11.0), 2.0 * scale, 2.0 * scale),
    };

    let editor_widget: Element<'a, Message> = if let Some(content) = active_content {
        text_editor(content)
            .id(iced::widget::Id::new("active_block_editor"))
            .placeholder("Typst markup...")
            .wrapping(iced::widget::text::Wrapping::Word)
            .size(font_size)
            .height(Length::Shrink)
            .min_height(font_size * 1.35)
            .padding([4.0, 6.0])
            .style(move |_t, _s| {
                text_editor::Style {
                    background: Background::Color(if theme.is_dark() {
                        Color::from_rgba(0.10, 0.13, 0.20, 0.95)
                    } else {
                        Color::from_rgba(0.97, 0.98, 1.0, 0.98)
                    }),
                    border: Border {
                        color: theme.accent(),
                        width: 1.5,
                        radius: border::Radius::from(theme::RADIUS_SM),
                    },
                    placeholder: theme.text_muted(),
                    value: theme.text_primary(),
                    selection: Color::from_rgba(0.2, 0.5, 0.9, 0.25),
                }
            })
            .highlight_with::<TypstHighlighter>(
                TypstHighlightSettings {
                    is_dark: theme.is_dark(),
                },
                to_typst_format,
            )
            .on_action(Message::ActiveBlockAction)
            .into()
    } else {
        container(text("Loading...").size(font_size).color(theme.text_muted())).into()
    };

    let mut top_bar = row![
        text(format!("Editing {}", block.display_kind_label()))
            .size(10)
            .color(theme.accent()),
        Space::new().width(Length::Fill),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .padding([2, 4]);

    if let Some(tr) = transition {
        top_bar = top_bar.push(
            button(text(format!("Step {} • {}", tr.order, tr.effect)).size(9))
                .padding([1, 6])
                .style(move |_t, _s| theme::primary_button_style(theme))
                .on_press(Message::OpenElementTransitionModal { slide_idx, block_idx }),
        );
    }

    if is_complex_callee(block) {
        top_bar = top_bar.push(
            button(text("Visual").size(9))
                .padding([1, 6])
                .style(move |_t, _s| theme::subtle_button_style(theme, false))
                .on_press(Message::ToggleBlockRawCode(block.id().to_string())),
        );
    }

    column![
        Space::new().height(Length::Fixed(top_margin)),
        top_bar,
        editor_widget,
        Space::new().height(Length::Fixed(bottom_margin)),
    ]
    .into()
}

/// Render visual presentation block (legacy signature kept for external callers)
#[allow(clippy::too_many_arguments)]
pub fn view_visual_block<'a>(
    theme: AppTheme,
    slide_idx: usize,
    block_idx: usize,
    total_blocks: usize,
    block: &'a WysiwygBlock,
    is_active: bool,
    scale: f32,
    equation_image: Option<&'a image::Handle>,
    code_image: Option<&'a image::Handle>,
    is_dragging: bool,
    spacing_pt: Option<f32>,
    transition: Option<&'a ElementTransition>,
) -> Element<'a, Message> {
    view_visual_block_inner(
        theme,
        slide_idx,
        block_idx,
        total_blocks,
        block,
        is_active,
        false,
        scale,
        equation_image,
        code_image,
        is_dragging,
        spacing_pt,
        transition,
    )
}

#[allow(clippy::too_many_arguments)]
fn view_visual_block_inner<'a>(
    theme: AppTheme,
    slide_idx: usize,
    block_idx: usize,
    _total_blocks: usize,
    block: &'a WysiwygBlock,
    is_selected: bool,
    is_hovered: bool,
    scale: f32,
    equation_image: Option<&'a image::Handle>,
    code_image: Option<&'a image::Handle>,
    is_dragging: bool,
    spacing_pt: Option<f32>,
    transition: Option<&'a ElementTransition>,
) -> Element<'a, Message> {
    let inner_content: Element<'a, Message> = match block {
        | WysiwygBlock::Heading { level, title, .. } => {
            let (font_size, top_margin, bottom_margin, font_color) = match level {
                | 1 => {
                    (
                        (24.0 * scale).max(18.0),
                        8.0 * scale,
                        4.0 * scale,
                        theme.accent(),
                    )
                },
                | 2 => {
                    (
                        (19.5 * scale).max(16.0),
                        6.0 * scale,
                        3.0 * scale,
                        theme.text_primary(),
                    )
                },
                | 3 => {
                    (
                        (16.0 * scale).max(13.5),
                        4.0 * scale,
                        2.0 * scale,
                        theme.text_primary(),
                    )
                },
                | 4 => {
                    (
                        (14.0 * scale).max(12.0),
                        3.0 * scale,
                        2.0 * scale,
                        theme.text_secondary(),
                    )
                },
                | _ => {
                    (
                        (12.5 * scale).max(11.0),
                        2.0 * scale,
                        2.0 * scale,
                        theme.text_muted(),
                    )
                },
            };

            let heading_text = render_rich_text(title, font_size, font_color, theme);
            column![
                Space::new().height(Length::Fixed(top_margin)),
                heading_text,
                Space::new().height(Length::Fixed(bottom_margin)),
            ]
            .width(Length::Fill)
            .into()
        },

        | WysiwygBlock::ListItem { body, .. } => {
            let bullet_symbol = text("•")
                .size((14.0 * scale).max(11.0))
                .color(theme.accent());
            let item_text =
                render_rich_text(body, (13.5 * scale).max(11.5), theme.text_primary(), theme);
            row![bullet_symbol, container(item_text).width(Length::Fill)]
                .width(Length::Fill)
                .spacing(8)
                .align_y(Alignment::Start)
                .into()
        },

        | WysiwygBlock::EnumItem { number, body, .. } => {
            let num_str = format!("{}.", number.unwrap_or(1));
            let num_text = text(num_str)
                .size((13.5 * scale).max(11.5))
                .color(theme.accent());
            let item_text =
                render_rich_text(body, (13.5 * scale).max(11.5), theme.text_primary(), theme);
            row![num_text, container(item_text).width(Length::Fill)]
                .width(Length::Fill)
                .spacing(8)
                .align_y(Alignment::Start)
                .into()
        },

        | WysiwygBlock::TermItem {
            term, description, ..
        } => {
            let term_text = text(format!("{term}:"))
                .size((13.5 * scale).max(11.5))
                .color(theme.accent());
            let desc_text = render_rich_text(
                description,
                (13.5 * scale).max(11.5),
                theme.text_primary(),
                theme,
            );
            row![term_text, container(desc_text).width(Length::Fill)]
                .width(Length::Fill)
                .spacing(8)
                .align_y(Alignment::Start)
                .into()
        },

        | WysiwygBlock::CodeBlock { language, code, .. } => {
            if let Some(handle) = code_image {
                let img = image(handle.clone()).content_fit(iced::ContentFit::Contain);
                container(img).padding([2, 4]).width(Length::Fill).into()
            } else {
                let lang_display = if language.is_empty() {
                    "CODE".to_string()
                } else {
                    language.to_uppercase()
                };
                let window_header = row![
                    text(lang_display)
                        .size(9)
                        .font(iced::Font::MONOSPACE)
                        .color(theme.text_muted()),
                    Space::new().width(Length::Fill),
                ]
                .align_y(Alignment::Center)
                .padding([4, 10]);

                let code_display = text(code)
                    .size((11.5 * scale).max(10.0))
                    .font(iced::Font::MONOSPACE)
                    .color(theme.text_primary());

                container(
                    column![window_header, container(code_display).padding([4, 10])].spacing(2),
                )
                .width(Length::Fill)
                .style(move |_| theme::code_block_container_style(theme))
                .into()
            }
        },

        | WysiwygBlock::Equation { formula, .. } => {
            if let Some(handle) = equation_image {
                let img = image(handle.clone()).content_fit(iced::ContentFit::Contain);
                container(img)
                    .padding([4, 10])
                    .align_x(Alignment::Center)
                    .width(Length::Fill)
                    .into()
            } else {
                container(
                    text(format!("$ {formula} $"))
                        .size((15.0 * scale).max(12.5))
                        .font(iced::Font {
                            style: iced::font::Style::Italic,
                            ..iced::Font::DEFAULT
                        })
                        .color(theme.accent()),
                )
                .align_x(Alignment::Center)
                .width(Length::Fill)
                .padding([4, 10])
                .into()
            }
        },

        | WysiwygBlock::Paragraph { text: body_text, .. } => {
            render_rich_text(
                body_text,
                (13.5 * scale).max(11.5),
                theme.text_primary(),
                theme,
            )
        },

        | WysiwygBlock::SetRule { target, .. } => {
            row![
                text("#set").size(10).color(theme.accent()),
                text(target).size(10).color(theme.text_muted()),
            ]
            .spacing(4)
            .into()
        },

        | WysiwygBlock::ShowRule { target, .. } => {
            row![
                text("#show").size(10).color(theme.accent()),
                text(target.as_deref().unwrap_or("rule"))
                    .size(10)
                    .color(theme.text_muted()),
            ]
            .spacing(4)
            .into()
        },

        | WysiwygBlock::LetBinding { name, .. } => {
            row![
                text("#let").size(10).color(theme.accent()),
                text(name).size(10).color(theme.text_muted()),
            ]
            .spacing(4)
            .into()
        },

        | WysiwygBlock::Module { path, .. } => {
            row![
                text("#import").size(10).color(theme.accent()),
                text(path).size(10).color(theme.text_muted()),
            ]
            .spacing(4)
            .into()
        },

        | WysiwygBlock::FuncCall { callee, args, .. } => {
            let ctx = BlockRenderCtx {
                theme,
                slide_idx,
                block,
                scale,
                is_active: is_selected,
            };
            if callee == "image" {
                let clean_path = args
                    .trim()
                    .trim_matches(|c| c == '(' || c == ')' || c == '"' || c == '\'');
                row![
                    text("Image")
                        .size((10.0 * scale).max(9.0))
                        .color(theme.accent()),
                    text(clean_path)
                        .size((11.5 * scale).max(10.0))
                        .color(theme.text_secondary()),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .padding([4, 8])
                .into()
            } else if callee == "title-slide" {
                render_title_slide_block(ctx, callee, block.raw())
            } else if callee == "link" {
                render_link_block(theme, args, scale)
            } else if callee == "badge" || callee == "pill" {
                render_badge_block(theme, args, scale)
            } else if callee == "table" {
                render_table_block(ctx, args, block.raw())
            } else if callee == "grid"
                || callee == "cols"
                || callee == "columns"
                || callee == "two-columns"
            {
                render_grid_block(ctx, callee, args, block.raw())
            } else if matches!(
                callee.as_str(),
                "callout" | "note" | "tip" | "warning" | "info" | "alert" | "quote"
            ) {
                render_callout_block(ctx, callee, args, block.raw())
            } else if matches!(callee.as_str(), "box" | "block" | "rect") {
                render_box_block(ctx, callee, args, block.raw())
            } else if matches!(
                callee.as_str(),
                "chart" | "chart-bar" | "chart-pie" | "chart-line" | "plot"
            ) {
                render_chart_block(ctx, callee, args, block.raw())
            } else if callee == "video" {
                render_video_block(ctx, args, block.raw())
            } else if callee == "audio" || callee == "audio-player" {
                render_audio_block(ctx, callee, args, block.raw())
            } else {
                row![
                    text(format!("#{callee}"))
                        .size((11.0 * scale).max(10.0))
                        .color(theme.accent()),
                    container(
                        text(args)
                            .size((10.5 * scale).max(9.0))
                            .color(theme.text_secondary())
                            .wrapping(iced::widget::text::Wrapping::Word)
                    )
                    .width(Length::Fill),
                ]
                .width(Length::Fill)
                .spacing(6)
                .align_y(Alignment::Center)
                .padding([2, 6])
                .into()
            }
        },

        | WysiwygBlock::PureCode { body, .. } => {
            text(format!("{{ {body} }}"))
                .size(11)
                .color(theme.text_muted())
                .into()
        },

        | WysiwygBlock::ContentBlock { body, .. } => {
            text(format!("[ {body} ]"))
                .size(12)
                .color(theme.text_primary())
                .into()
        },

        | WysiwygBlock::ControlFlow { kind, .. } => {
            text(format!("#{kind}"))
                .size(10)
                .color(theme.accent())
                .into()
        },

        | WysiwygBlock::Expression { raw, .. } => {
            text(raw).size(11).color(theme.text_muted()).into()
        },

        | WysiwygBlock::SpeakerNote { content, .. } => {
            let (w_count, cjk_count) = slide_core::pacing::count_words_and_cjk(content);
            let total_words = w_count + cjk_count;
            let est_seconds = if total_words > 0 {
                ((w_count as f64 / 135.0 + cjk_count as f64 / 230.0) * 60.0)
                    .round()
                    .max(1.0) as u64
            } else {
                0
            };
            container(
                column![
                    row![
                        text("SPEAKER NOTE")
                            .size(9)
                            .font(iced::Font {
                                weight: iced::font::Weight::Bold,
                                ..iced::Font::DEFAULT
                            })
                            .color(theme.warning()),
                        Space::new().width(Length::Fill),
                        text(format!("~{est_seconds}s"))
                            .size(9.5)
                            .color(theme.text_muted()),
                    ]
                    .align_y(Alignment::Center),
                    text(if content.trim().is_empty() {
                        "Click to write speaker cues..."
                    } else {
                        content.as_str()
                    })
                    .size(11.5)
                    .color(if content.trim().is_empty() {
                        theme.text_muted()
                    } else {
                        theme.text_primary()
                    }),
                ]
                .spacing(3),
            )
            .padding([6, 10])
            .width(Length::Fill)
            .style(move |_| {
                container::Style {
                    background: Some(Background::Color(theme.warning().scale_alpha(0.08))),
                    border: Border {
                        color: theme.warning().scale_alpha(0.32),
                        width: 1.0,
                        radius: border::Radius::from(theme::RADIUS_SM),
                    },
                    ..container::Style::default()
                }
            })
            .into()
        },

        | WysiwygBlock::Comment { content, .. } => {
            container(
                row![
                    text("//").size(10).color(theme.accent_cyan()),
                    text(if content.trim().is_empty() {
                        "Comment..."
                    } else {
                        content.as_str()
                    })
                    .size(11)
                    .color(theme.text_muted()),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([4, 8])
            .width(Length::Fill)
            .style(move |_| {
                container::Style {
                    background: Some(Background::Color(theme.accent_cyan().scale_alpha(0.06))),
                    border: Border {
                        color: theme.accent_cyan().scale_alpha(0.22),
                        width: 1.0,
                        radius: border::Radius::from(theme::RADIUS_XS),
                    },
                    ..container::Style::default()
                }
            })
            .into()
        },
    };

    let is_complex_element = is_complex_callee(block);

    let block_surface = container(inner_content)
        .width(Length::Fill)
        .padding(if is_complex_element {
            [2, 2]
        } else {
            [4, 6]
        })
        .style(move |_| {
            if is_dragging || is_selected {
                container::Style {
                    background: Some(Background::Color(theme.accent().scale_alpha(0.06))),
                    border: Border {
                        color: theme.border_active(),
                        width: 1.25,
                        radius: border::Radius::from(theme::RADIUS_SM),
                    },
                    ..container::Style::default()
                }
            } else if is_hovered {
                container::Style {
                    background: Some(Background::Color(theme.accent().scale_alpha(0.03))),
                    border: Border {
                        color: theme.accent().scale_alpha(0.45),
                        width: 1.0,
                        radius: border::Radius::from(theme::RADIUS_SM),
                    },
                    ..container::Style::default()
                }
            } else {
                container::Style::default()
            }
        });

    let (chip_label, _) = block.chip_info();
    let open_context_menu_msg = Message::OpenBlockContextMenu {
        slide_idx,
        block_idx,
        range: block.range(),
        block_label: chip_label,
        block_id: block.id().to_string(),
    };

    let interactive_body: Element<'a, Message> = if is_complex_element {
        let (callee_str, raw_str) = match block {
            | WysiwygBlock::FuncCall { callee, raw, .. } => (callee.as_str(), raw.as_str()),
            | _ => ("", ""),
        };
        let open_modal_msg = Message::OpenComplexModal {
            slide_idx,
            block_id: block.id().to_string(),
            range: block.range(),
            raw: raw_str.to_string(),
            callee: callee_str.to_string(),
        };
        mouse_area(block_surface)
            .interaction(iced::mouse::Interaction::Pointer)
            .on_enter(Message::HoverBlock(Some((slide_idx, block_idx))))
            .on_exit(Message::HoverBlock(None))
            .on_press(Message::SelectBlock { slide_idx, block_idx })
            .on_double_click(open_modal_msg)
            .on_right_press(open_context_menu_msg)
            .into()
    } else {
        mouse_area(block_surface)
            .interaction(iced::mouse::Interaction::Text)
            .on_enter(Message::HoverBlock(Some((slide_idx, block_idx))))
            .on_exit(Message::HoverBlock(None))
            .on_press(Message::ActivateBlock {
                slide_idx,
                id: block.id().to_string(),
                range: block.range(),
                raw: block.raw().to_string(),
            })
            .on_right_press(open_context_menu_msg)
            .into()
    };

    if is_selected {
        let mut header_pill = row![
            mouse_area(text("::").size(11).color(theme.accent()))
                .interaction(if is_dragging {
                    iced::mouse::Interaction::Grabbing
                } else {
                    iced::mouse::Interaction::Grab
                })
                .on_press(Message::StartDragBlock { slide_idx, block_idx }),
            text(block.display_kind_label())
                .size(9.5)
                .color(theme.accent()),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if let Some(tr) = transition {
            header_pill = header_pill.push(
                container(
                    text(format!("Step {} • {}", tr.order, tr.effect))
                        .size(8.5)
                        .color(Color::WHITE),
                )
                .padding([1, 5])
                .style(move |_| {
                    container::Style {
                        background: Some(Background::Color(theme.accent())),
                        border: border::rounded(theme::RADIUS_FULL),
                        ..container::Style::default()
                    }
                }),
            );
        }

        if let Some(pt) = spacing_pt
            && pt > 0.0
        {
            header_pill = header_pill.push(
                text(format!("+{pt:.0}pt"))
                    .size(8.5)
                    .color(theme.text_muted()),
            );
        }

        column![header_pill.padding([0, 4]), interactive_body]
            .spacing(2)
            .width(Length::Fill)
            .into()
    } else {
        interactive_body
    }
}

/// Compact categorized insertion bar for adding blocks or 2D layouts
#[must_use]
pub fn view_insert_bar<'a>(
    theme: AppTheme,
    after_offset: usize,
) -> Element<'a, Message> {
    let make_insert_btn = |kind: InsertBlockKind| {
        button(text(kind.label()).size(10))
            .style(move |_t, _s| theme::subtle_button_style(theme, false))
            .padding([3, 8])
            .on_press(Message::InsertBlockAfter {
                offset: after_offset,
                kind,
            })
    };

    let items = row![
        text("+ Insert:").size(10).color(theme.text_muted()),
        make_insert_btn(InsertBlockKind::Heading1),
        make_insert_btn(InsertBlockKind::Paragraph),
        make_insert_btn(InsertBlockKind::Bullet),
        make_insert_btn(InsertBlockKind::Grid),
        make_insert_btn(InsertBlockKind::Table),
        make_insert_btn(InsertBlockKind::Chart),
        make_insert_btn(InsertBlockKind::CodeBlock),
        make_insert_btn(InsertBlockKind::Equation),
        make_insert_btn(InsertBlockKind::Callout),
        make_insert_btn(InsertBlockKind::SpeakerNote),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    container(items)
        .width(Length::Fill)
        .padding([6, 8])
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_subtle().scale_alpha(0.4))),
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
