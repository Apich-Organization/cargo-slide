//! Typora-style visual block types and GPUI renderers.

use crate::model::ast_engine::WysiwygBlock;
use crate::ui::image::ImageHandle;
use crate::ui::theme::AppTheme;
use crate::ui::theme::RADIUS_SM;
use crate::ui::wysiwyg::block_renderers::render_complex_block;
use crate::ui::wysiwyg::rich_text::render_rich_text;
use gpui::AnyElement;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::Styled;
use gpui::div;
use gpui::img;
use gpui::px;
use gpui::relative;

pub use crate::model::block_mutations::*;
pub use crate::model::typst_utils::extract_bracket_contents;
pub use crate::model::typst_utils::extract_bracket_spans;
pub use crate::model::typst_utils::extract_inner_content_block;
pub use crate::model::typst_utils::extract_named_string;
pub use crate::model::typst_utils::is_named_arg;
pub use crate::model::typst_utils::split_args;
pub use crate::ui::wysiwyg::rich_text::CalloutSegment;
pub use crate::ui::wysiwyg::rich_text::parse_callout_segments;
pub use crate::ui::wysiwyg::rich_text::parse_color_spec;
pub use crate::ui::wysiwyg::rich_text::parse_hex_color;
pub use crate::ui::wysiwyg::rich_text::render_callout_body;
pub use crate::ui::wysiwyg::rich_text::render_rich_text as render_rich_text_element;

/// Action kinds for inserting new Typst blocks.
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
    /// Return the Typst snippet for this block kind.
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

    /// Short display label.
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

    /// All insertable block kinds in menu order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Heading1,
            Self::Heading2,
            Self::Heading3,
            Self::Paragraph,
            Self::Bullet,
            Self::Numbered,
            Self::CodeBlock,
            Self::Equation,
            Self::Table,
            Self::Grid,
            Self::Callout,
            Self::BoxBlock,
            Self::Chart,
            Self::TitleSlide,
            Self::Link,
            Self::Video,
            Self::Audio,
            Self::SpeakerNote,
            Self::Comment,
        ]
    }
}

/// Text formatting actions for the active block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatAction {
    Bold,
    Italic,
    Monospace,
    Equation,
}

/// Human-readable block kind label for the inspector and block headers.
#[must_use]
pub fn block_kind_label(block: &WysiwygBlock) -> &'static str {
    match block {
        | WysiwygBlock::Heading { level, .. } => {
            match level {
                | 1 => "Heading 1",
                | 2 => "Heading 2",
                | 3 => "Heading 3",
                | _ => "Heading",
            }
        },
        | WysiwygBlock::ListItem { .. } => "Bullet",
        | WysiwygBlock::EnumItem { .. } => "Numbered",
        | WysiwygBlock::TermItem { .. } => "Term",
        | WysiwygBlock::CodeBlock { .. } => "Code block",
        | WysiwygBlock::Equation { .. } => "Equation",
        | WysiwygBlock::Paragraph { .. } => "Paragraph",
        | WysiwygBlock::SetRule { .. } => "Set rule",
        | WysiwygBlock::ShowRule { .. } => "Show rule",
        | WysiwygBlock::LetBinding { .. } => "Let binding",
        | WysiwygBlock::Module { .. } => "Module",
        | WysiwygBlock::FuncCall { callee, .. } => {
            match callee.as_str() {
                | "table" => "Table",
                | "chart" | "chart-bar" | "chart-line" | "chart-pie" | "plot" => "Chart",
                | "grid" | "cols" | "columns" | "two-columns" => "Grid",
                | "callout" | "note" | "tip" | "warning" | "info" | "alert" | "quote" => "Callout",
                | "box" => "Box",
                | "link" => "Link",
                | "badge" => "Badge",
                | "title-slide" => "Title slide",
                | "video" => "Video",
                | "audio" | "audio-player" => "Audio",
                | _ => "Element",
            }
        },
        | WysiwygBlock::PureCode { .. } => "Code",
        | WysiwygBlock::ContentBlock { .. } => "Content",
        | WysiwygBlock::ControlFlow { .. } => "Control flow",
        | WysiwygBlock::Expression { .. } => "Expression",
        | WysiwygBlock::SpeakerNote { .. } => "Speaker note",
        | WysiwygBlock::Comment { .. } => "Comment",
    }
}

/// Render the visual content of a WYSIWYG block.
#[must_use]
pub fn render_block_content(
    theme: AppTheme,
    block: &WysiwygBlock,
    equation_image: Option<&ImageHandle>,
    code_image: Option<&ImageHandle>,
) -> AnyElement {
    let text_color = theme.text_primary();
    match block {
        | WysiwygBlock::Heading { level, title, .. } => {
            let size = match level {
                | 1 => 23.0,
                | 2 => 18.0,
                | 3 => 15.0,
                | _ => 13.0,
            };
            let mut el = render_rich_text(title, size, text_color, theme);
            // Heading markers are visually distinct via weight/size; keep rich text.
            if *level == 1 {
                el = div()
                    .border_l_2()
                    .border_color(theme.accent())
                    .pl_2()
                    .child(el)
                    .into_any_element();
            }
            el
        },
        | WysiwygBlock::ListItem { body, .. } => {
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(theme.accent())
                        .child("•"),
                )
                .child(render_rich_text(body, 13.0, text_color, theme))
                .into_any_element()
        },
        | WysiwygBlock::EnumItem { number, body, .. } => {
            let marker = number.map_or_else(|| "+".to_string(), |n| format!("{n}."));
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .min_w(px(20.0))
                        .text_size(px(13.0))
                        .text_color(theme.accent())
                        .child(marker),
                )
                .child(render_rich_text(body, 13.0, text_color, theme))
                .into_any_element()
        },
        | WysiwygBlock::TermItem {
            term, description, ..
        } => {
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(13.0))
                        .text_color(text_color)
                        .child(format!("{term}:")),
                )
                .child(render_rich_text(
                    description,
                    13.0,
                    theme.text_secondary(),
                    theme,
                ))
                .into_any_element()
        },
        | WysiwygBlock::CodeBlock { language, code, .. } => {
            let mut col = div().w_full().flex().flex_col().gap_1();
            if let Some(img_handle) = code_image {
                col = col.child(
                    img(img_handle.to_render_image())
                        .w_full()
                        .rounded(px(RADIUS_SM))
                        .border_1()
                        .border_color(theme.border_subtle()),
                );
            }
            col.child(
                div()
                    .w_full()
                    .rounded(px(RADIUS_SM))
                    .bg(theme.code_bg())
                    .border_1()
                    .border_color(theme.border_subtle())
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px_3()
                            .py_1()
                            .bg(theme.bg_subtle())
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(theme.text_secondary())
                                    .child(if language.is_empty() {
                                        "code".to_string()
                                    } else {
                                        language.clone()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .font_family("monospace")
                            .text_size(px(11.5))
                            .line_height(relative(1.5))
                            .text_color(text_color)
                            .child(code.clone()),
                    ),
            )
            .into_any_element()
        },
        | WysiwygBlock::Equation { formula, .. } => {
            if let Some(img_handle) = equation_image {
                div()
                    .py_1()
                    .child(
                        img(img_handle.to_render_image())
                            .max_w_full()
                            .rounded(px(RADIUS_SM)),
                    )
                    .into_any_element()
            } else {
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(RADIUS_SM))
                    .bg(theme.bg_subtle())
                    .border_1()
                    .border_color(theme.border_subtle())
                    .font_family("monospace")
                    .text_size(px(12.5))
                    .text_color(theme.accent())
                    .child(formula.clone())
                    .into_any_element()
            }
        },
        | WysiwygBlock::Paragraph { text, .. } => render_rich_text(text, 13.0, text_color, theme),
        | WysiwygBlock::ContentBlock { body, .. } => {
            render_rich_text(body.trim(), 13.0, text_color, theme)
        },
        | WysiwygBlock::FuncCall {
            id,
            callee,
            args,
            range,
            raw,
        } => {
            let modal = crate::ui::wysiwyg::complex_modal::ComplexElementModal::from_raw(
                0,
                id.clone(),
                range.clone(),
                callee,
                raw,
            );
            let _ = args;
            render_complex_block(theme, &modal)
        },
        | WysiwygBlock::SpeakerNote { content, .. } => {
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .border_l_2()
                .border_color(theme.accent_cyan())
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(theme.accent_cyan())
                        .child("SPEAKER NOTE"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .line_height(relative(1.45))
                        .text_color(theme.text_secondary())
                        .child(content.clone()),
                )
                .into_any_element()
        },
        | WysiwygBlock::Comment { content, .. } => {
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .px_3()
                .py_2()
                .flex()
                .flex_row()
                .gap_2()
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child("//"),
                )
                .child(
                    div()
                        .flex_1()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary())
                        .child(content.clone()),
                )
                .into_any_element()
        },
        | WysiwygBlock::ShowRule { raw, .. } => {
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.code_bg())
                .px_3()
                .py_1()
                .font_family("monospace")
                .text_size(px(10.5))
                .text_color(theme.text_muted())
                .child(format!("show · {}", raw.lines().next().unwrap_or("")))
                .into_any_element()
        },
        | WysiwygBlock::SetRule { target, raw, .. }
        | WysiwygBlock::LetBinding {
            name: target, raw, ..
        }
        | WysiwygBlock::Module {
            path: target, raw, ..
        }
        | WysiwygBlock::PureCode {
            body: target, raw, ..
        }
        | WysiwygBlock::ControlFlow {
            kind: target, raw, ..
        }
        | WysiwygBlock::Expression {
            kind: target, raw, ..
        } => {
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.code_bg())
                .px_3()
                .py_1()
                .font_family("monospace")
                .text_size(px(10.5))
                .text_color(theme.text_muted())
                .child(format!("{target} · {}", raw.lines().next().unwrap_or("")))
                .into_any_element()
        },
    }
}
