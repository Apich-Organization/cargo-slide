//! Clean, calm visual block renderers for structured Typst components
//! (tables, 2D multi-column grids, callouts, boxes, charts, title slides, and media).
//!
//! Detailed property editing and structural actions live in the right-hand Inspector
//! and double-click modals, keeping the slide composition surface uncluttered.

use crate::app::Message;
use crate::model::ast_engine::WysiwygBlock;
use crate::model::block_mutations::extract_column_items;
use crate::model::block_mutations::extract_table_cells;
use crate::model::block_mutations::parse_audio_data;
use crate::model::block_mutations::parse_box_data;
use crate::model::block_mutations::parse_callout_data;
use crate::model::block_mutations::parse_chart_data;
use crate::model::block_mutations::parse_column_count;
use crate::model::block_mutations::parse_title_slide_data;
use crate::model::block_mutations::parse_video_data;
use crate::model::typst_utils::extract_bracket_contents;
use crate::model::typst_utils::extract_named_string;
use crate::model::typst_utils::is_named_arg;
use crate::model::typst_utils::split_args;
use crate::ui::theme::AppTheme;
use crate::ui::theme::{
    self,
};
use crate::ui::wysiwyg::rich_text::parse_color_spec;
use crate::ui::wysiwyg::rich_text::render_callout_body;
use crate::ui::wysiwyg::rich_text::render_rich_text;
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
use iced::widget::row;
use iced::widget::text;
use typst_syntax::LinkedNode;
use typst_syntax::SyntaxKind;
use typst_syntax::ast::{
    self,
};

/// Shared rendering context passed to structured block renderers
#[derive(Clone, Copy)]
pub struct BlockRenderCtx<'a> {
    pub theme: AppTheme,
    pub slide_idx: usize,
    pub block: &'a WysiwygBlock,
    pub scale: f32,
    pub is_active: bool,
}

/// Render a clean `#table(...)` block
#[must_use]
pub fn render_table_block<'a>(
    ctx: BlockRenderCtx<'a>,
    args: &'a str,
    raw: &'a str,
) -> Element<'a, Message> {
    let theme = ctx.theme;
    let scale = ctx.scale;
    let is_active = ctx.is_active;
    let cols = parse_column_count(args);
    let cells = extract_table_cells(args);

    let rows: Vec<Vec<&'a str>> = if cells.is_empty() {
        vec![vec!["Header 1", "Header 2"], vec!["Data A", "Data B"]]
    } else {
        cells
            .chunks(cols.max(1))
            .map(|chunk| chunk.to_vec())
            .collect()
    };

    let row_count = rows.len();
    let col_count = cols;

    let mut table_col = column![].spacing(1).width(Length::Fill);

    for (r_idx, row_cells) in rows.into_iter().enumerate() {
        let is_header = r_idx == 0;
        let mut row_widget = row![]
            .spacing(1)
            .width(Length::Fill)
            .align_y(Alignment::Center);

        for cell_text in row_cells {
            let cell_text_display = cell_text.trim();
            let cell_content = text(if cell_text_display.is_empty() {
                " "
            } else {
                cell_text_display
            })
            .size((11.0 * scale).max(10.0))
            .color(if is_header {
                theme.accent()
            } else {
                theme.text_primary()
            });

            let cell_box = container(cell_content)
                .width(Length::FillPortion(1))
                .padding([4, 6])
                .style(move |_| {
                    if is_header {
                        container::Style {
                            background: Some(Background::Color(theme.bg_subtle())),
                            border: Border {
                                color: theme.border_color(),
                                width: 0.5,
                                radius: border::Radius::from(theme::RADIUS_XS),
                            },
                            ..container::Style::default()
                        }
                    } else {
                        container::Style {
                            background: Some(Background::Color(if r_idx % 2 == 1 {
                                theme.bg_subtle().scale_alpha(0.45)
                            } else {
                                Color::TRANSPARENT
                            })),
                            border: Border {
                                color: theme.border_subtle(),
                                width: 0.5,
                                radius: border::Radius::from(theme::RADIUS_XS),
                            },
                            ..container::Style::default()
                        }
                    }
                });

            row_widget = row_widget.push(cell_box);
        }

        table_col = table_col.push(row_widget);
    }

    let mut content = column![].spacing(4).width(Length::Fill);
    if is_active {
        let r_modal = ctx.block.range();
        let raw_modal = raw.to_string();
        let id_modal = ctx.block.id().to_string();
        let edit_btn = button(text("Edit Table").size(9))
            .padding([1, 7])
            .style(move |_t, _s| theme::primary_button_style(theme))
            .on_press(Message::OpenComplexModal {
                slide_idx: ctx.slide_idx,
                block_id: id_modal,
                range: r_modal,
                raw: raw_modal,
                callee: "table".to_string(),
            });
        content = content.push(
            row![
                text(format!("Table {row_count}×{col_count}"))
                    .size(9.5)
                    .color(theme.accent()),
                Space::new().width(Length::Fill),
                edit_btn,
            ]
            .align_y(Alignment::Center),
        );
    }
    content = content.push(table_col);

    container(content)
        .width(Length::Fill)
        .padding([6, 8])
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_card())),
                border: Border {
                    color: if is_active {
                        theme.border_active()
                    } else {
                        theme.border_color()
                    },
                    width: 1.0,
                    radius: border::Radius::from(theme::RADIUS_MD),
                },
                shadow: theme::elevation_subtle(theme),
                ..container::Style::default()
            }
        })
        .into()
}

/// Render a 2D multi-column `#grid(...)`, `#cols(...)`, or `#columns(...)` block
/// with proportional column widths matching Typst's `fr` weights and rich nested elements.
#[must_use]
pub fn render_grid_block<'a>(
    ctx: BlockRenderCtx<'a>,
    callee: &'a str,
    args: &'a str,
    raw: &'a str,
) -> Element<'a, Message> {
    let theme = ctx.theme;
    let scale = ctx.scale;
    let is_active = ctx.is_active;

    let col_items = extract_column_items(raw);
    let items: Vec<(&'a str, u16)> = if col_items.is_empty() {
        let brackets = extract_bracket_contents(args);
        if brackets.is_empty() {
            vec![("*Column 1*\nContent", 1), ("*Column 2*\nContent", 1)]
        } else {
            brackets.into_iter().map(|b| (b, 1)).collect()
        }
    } else {
        col_items
            .into_iter()
            .map(|item| (item.display_text, item.portion))
            .collect()
    };

    let col_count = items.len().max(1);
    let mut cols_row = row![]
        .spacing((8.0 * scale).max(5.0))
        .width(Length::Fill)
        .align_y(Alignment::Start);

    let nested_ctx = BlockRenderCtx {
        is_active: false,
        ..ctx
    };

    for (c_idx, (item_text, portion)) in items.into_iter().enumerate() {
        let col_content = render_grid_cell_content(nested_ctx, item_text);

        let mut col_inner = column![];
        if is_active {
            col_inner = col_inner.push(
                text(format!("Col {} ({}fr)", c_idx + 1, portion.max(1)))
                    .size(8.5)
                    .color(theme.text_muted()),
            );
        }
        col_inner = col_inner.push(col_content);

        let col_card = container(col_inner.spacing(4))
            .width(Length::FillPortion(portion.max(1)))
            .padding([6, 8])
            .style(move |_| {
                container::Style {
                    background: Some(Background::Color(theme.bg_card().scale_alpha(0.75))),
                    border: Border {
                        color: if is_active {
                            theme.accent().scale_alpha(0.35)
                        } else {
                            theme.border_subtle()
                        },
                        width: 0.8,
                        radius: border::Radius::from(theme::RADIUS_SM),
                    },
                    ..container::Style::default()
                }
            });

        cols_row = cols_row.push(col_card);
    }

    let mut wrapper = column![].spacing(4).width(Length::Fill);
    if is_active {
        let r_modal = ctx.block.range();
        let raw_modal = raw.to_string();
        let id_modal = ctx.block.id().to_string();
        let modal_callee = if callee.contains("col") {
            "cols".to_string()
        } else {
            "grid".to_string()
        };
        let edit_btn = button(text("Edit Columns").size(9))
            .padding([1, 7])
            .style(move |_t, _s| theme::primary_button_style(theme))
            .on_press(Message::OpenComplexModal {
                slide_idx: ctx.slide_idx,
                block_id: id_modal,
                range: r_modal,
                raw: raw_modal,
                callee: modal_callee,
            });
        wrapper = wrapper.push(
            row![
                text(format!("2D Columns ({col_count})"))
                    .size(9.5)
                    .color(theme.accent()),
                Space::new().width(Length::Fill),
                edit_btn,
            ]
            .align_y(Alignment::Center),
        );
    }
    wrapper = wrapper.push(cols_row);

    container(wrapper)
        .width(Length::Fill)
        .padding([6, 8])
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_subtle().scale_alpha(0.55))),
                border: Border {
                    color: if is_active {
                        theme.border_active()
                    } else {
                        theme.border_color()
                    },
                    width: if is_active { 1.2 } else { 0.8 },
                    radius: border::Radius::from(theme::RADIUS_MD),
                },
                ..container::Style::default()
            }
        })
        .into()
}

/// Render arbitrary nested Typst elements inside a 2D column cell
/// (supports `#video`, `#audio`, `#callout`, `#chart`, `#table`, `#box`, `#image`, headings, code, math, lists, text).
fn render_grid_cell_content<'a>(
    ctx: BlockRenderCtx<'a>,
    item_text: &'a str,
) -> Element<'a, Message> {
    let theme = ctx.theme;
    let scale = (ctx.scale * 0.92).max(0.7);
    let trimmed = item_text.trim();
    if trimmed.is_empty() {
        return text("Empty column")
            .size(10.5)
            .color(theme.text_muted())
            .into();
    }

    let root = typst_syntax::parse(item_text);
    let linked = LinkedNode::new(&root);

    let mut rendered: Vec<Element<'a, Message>> = Vec::new();
    let mut text_buf_start: Option<usize> = None;
    let mut text_buf_end: usize = 0;

    let flush_text =
        |start: &mut Option<usize>, end: usize, out: &mut Vec<Element<'a, Message>>| {
            if let Some(s) = start.take() {
                let slice = item_text.get(s..end).unwrap_or("").trim();
                if !slice.is_empty() {
                    out.push(render_callout_body(slice, theme, theme.accent(), scale));
                }
            }
        };

    for child in linked.children() {
        let kind = child.kind();
        let range = child.range();
        if matches!(kind, SyntaxKind::Space | SyntaxKind::Parbreak) {
            continue;
        }
        let node_raw = item_text.get(range.clone()).unwrap_or("");
        let node_trimmed = node_raw.trim();
        if node_trimmed.is_empty() || node_trimmed == "#" {
            continue;
        }

        if child.get().cast::<ast::FuncCall>().is_some() {
            flush_text(&mut text_buf_start, text_buf_end, &mut rendered);
            let no_hash = node_trimmed.strip_prefix('#').unwrap_or(node_trimmed);
            let callee_end = no_hash
                .find(|c: char| c == '(' || c == '[' || c.is_whitespace())
                .unwrap_or(no_hash.len());
            let callee_name = no_hash[..callee_end].trim();
            let args_slice = &no_hash[callee_end..];

            let nested_ctx = BlockRenderCtx {
                scale,
                is_active: false,
                ..ctx
            };

            let elem: Element<'a, Message> = match callee_name {
                | "video" => render_video_block(nested_ctx, args_slice, node_trimmed),
                | "audio" | "audio-player" => {
                    render_audio_block(nested_ctx, callee_name, args_slice, node_trimmed)
                },
                | "callout" | "note" | "tip" | "warning" | "info" | "alert" | "quote" => {
                    render_callout_block(nested_ctx, callee_name, args_slice, node_trimmed)
                },
                | "chart" | "chart-bar" | "chart-pie" | "chart-line" | "plot" => {
                    render_chart_block(nested_ctx, callee_name, args_slice, node_trimmed)
                },
                | "table" => render_table_block(nested_ctx, args_slice, node_trimmed),
                | "box" | "block" | "rect" => {
                    render_box_block(nested_ctx, callee_name, args_slice, node_trimmed)
                },
                | "badge" | "pill" => render_badge_block(theme, args_slice, scale),
                | "link" => render_link_block(theme, args_slice, scale),
                | "title-slide" => render_title_slide_block(nested_ctx, callee_name, node_trimmed),
                | "image" => {
                    let clean_path = args_slice
                        .trim()
                        .trim_matches(|c| c == '(' || c == ')' || c == '"' || c == '\'');
                    container(
                        row![
                            text("IMG").size(9).color(theme.accent()),
                            text(clean_path)
                                .size((10.5 * scale).max(9.0))
                                .color(theme.text_secondary()),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([4, 8])
                    .width(Length::Fill)
                    .style(move |_| {
                        container::Style {
                            background: Some(Background::Color(theme.bg_subtle())),
                            border: border::rounded(theme::RADIUS_XS),
                            ..container::Style::default()
                        }
                    })
                    .into()
                },
                | _ => {
                    container(
                        row![
                            text(format!("#{callee_name}"))
                                .size(10)
                                .color(theme.accent()),
                            text(args_slice)
                                .size(9.5)
                                .color(theme.text_muted())
                                .wrapping(iced::widget::text::Wrapping::Word),
                        ]
                        .spacing(4),
                    )
                    .padding([2, 4])
                    .into()
                },
            };
            rendered.push(elem);
            continue;
        }

        if let Some(heading) = child.get().cast::<ast::Heading>() {
            flush_text(&mut text_buf_start, text_buf_end, &mut rendered);
            let lvl = heading.depth().get();
            let h_size = match lvl {
                | 1 => (16.0 * scale).max(13.0),
                | 2 => (14.0 * scale).max(11.5),
                | _ => (12.5 * scale).max(10.5),
            };
            let title_slice = node_trimmed.trim_start_matches('=').trim();
            rendered.push(render_rich_text(title_slice, h_size, theme.accent(), theme));
            continue;
        }

        if kind == SyntaxKind::Raw && node_trimmed.starts_with("```") {
            flush_text(&mut text_buf_start, text_buf_end, &mut rendered);
            rendered.push(render_callout_body(
                node_trimmed,
                theme,
                theme.accent(),
                scale,
            ));
            continue;
        }

        if kind == SyntaxKind::Equation {
            flush_text(&mut text_buf_start, text_buf_end, &mut rendered);
            rendered.push(
                container(
                    text(node_trimmed)
                        .size((12.0 * scale).max(10.5))
                        .font(iced::Font {
                            style: iced::font::Style::Italic,
                            ..iced::Font::DEFAULT
                        })
                        .color(theme.accent()),
                )
                .padding([4, 6])
                .width(Length::Fill)
                .align_x(Alignment::Center)
                .into(),
            );
            continue;
        }

        if text_buf_start.is_none() {
            text_buf_start = Some(range.start);
        }
        text_buf_end = range.end;
    }

    flush_text(&mut text_buf_start, text_buf_end, &mut rendered);

    if rendered.is_empty() {
        return render_callout_body(trimmed, theme, theme.accent(), scale);
    }

    let mut col = column![].spacing(5).width(Length::Fill);
    for elem in rendered {
        col = col.push(elem);
    }
    col.into()
}

/// Render `#callout(...)`, `#note`, `#tip`, `#warning`, `#info`, `#alert`, `#quote`
#[must_use]
pub fn render_callout_block<'a>(
    ctx: BlockRenderCtx<'a>,
    callee: &'a str,
    args: &'a str,
    raw: &'a str,
) -> Element<'a, Message> {
    let theme = ctx.theme;
    let scale = ctx.scale;
    let is_active = ctx.is_active;
    let data = parse_callout_data(callee, args);

    let default_accent = match data.kind {
        | "tip" | "hint" => Color::from_rgb(0.06, 0.72, 0.50),
        | "note" | "info" => Color::from_rgb(0.12, 0.55, 0.95),
        | "warning" | "caution" => Color::from_rgb(0.96, 0.62, 0.05),
        | "alert" | "danger" => Color::from_rgb(0.94, 0.27, 0.27),
        | "quote" => Color::from_rgb(0.65, 0.40, 0.95),
        | _ => theme.accent(),
    };

    let accent_color = data
        .stroke_color
        .and_then(|sc| parse_color_spec(sc, theme))
        .unwrap_or(default_accent);

    let label_str = match data.kind {
        | "tip" | "hint" => "TIP",
        | "note" | "info" => "NOTE",
        | "warning" | "caution" => "WARNING",
        | "alert" | "danger" => "ALERT",
        | "quote" => "QUOTE",
        | _ => "CALLOUT",
    };

    let pill_bar = container(
        Space::new()
            .width(Length::Fixed(3.5))
            .height(Length::Fixed(14.0)),
    )
    .style(move |_| {
        container::Style {
            background: Some(Background::Color(accent_color)),
            border: border::rounded(theme::RADIUS_FULL),
            ..container::Style::default()
        }
    });

    let badge = container(
        text(label_str)
            .size((9.0 * scale).max(8.0))
            .color(Color::WHITE)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::DEFAULT
            }),
    )
    .padding([1.5, 6.0])
    .style(move |_| {
        container::Style {
            background: Some(Background::Color(accent_color)),
            border: border::rounded(theme::RADIUS_XS),
            ..container::Style::default()
        }
    });

    let mut top_bar = if data.title.is_empty() {
        row![pill_bar, badge].spacing(6).align_y(Alignment::Center)
    } else {
        row![
            pill_bar,
            badge,
            text(data.title)
                .size((11.5 * scale).max(10.0))
                .color(theme.text_primary())
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..iced::Font::DEFAULT
                }),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
    };

    if is_active {
        let r_modal = ctx.block.range();
        let raw_modal = raw.to_string();
        let id_modal = ctx.block.id().to_string();
        let curr_callee_modal = callee.to_string();
        let btn_modal = button(text("Edit").size(9))
            .padding([1, 7])
            .style(move |_t, _s| theme::primary_button_style(theme))
            .on_press(Message::OpenComplexModal {
                slide_idx: ctx.slide_idx,
                block_id: id_modal,
                range: r_modal,
                raw: raw_modal,
                callee: curr_callee_modal,
            });
        top_bar = top_bar
            .push(Space::new().width(Length::Fill))
            .push(btn_modal);
    }

    let body_display: Element<'a, Message> =
        container(render_callout_body(data.body, theme, accent_color, scale))
            .width(Length::Fill)
            .padding([3, 4])
            .into();

    let mut content_col = column![top_bar.width(Length::Fill), body_display]
        .spacing(6)
        .width(Length::Fill);

    if let Some(author) = data.attribution {
        let attr_row = row![
            Space::new().width(Length::Fill),
            text(format!("— {author}"))
                .size(10)
                .color(theme.text_muted()),
        ]
        .width(Length::Fill);
        content_col = content_col.push(attr_row);
    }

    container(content_col)
        .width(Length::Fill)
        .padding([8, 12])
        .style(move |_| theme::callout_container_style(theme, accent_color))
        .into()
}

/// Render `#box(...)`, `#block(...)`, `#rect(...)`
#[must_use]
pub fn render_box_block<'a>(
    ctx: BlockRenderCtx<'a>,
    callee: &'a str,
    args: &'a str,
    raw: &'a str,
) -> Element<'a, Message> {
    let theme = ctx.theme;
    let scale = ctx.scale;
    let is_active = ctx.is_active;
    let body_text = parse_box_data(raw);

    let (bg_color, border_color) =
        if args.contains("blue") || args.contains("3b82f6") || args.contains("eff6ff") {
            (
                Color::from_rgba(0.2, 0.5, 0.9, 0.08),
                Color::from_rgba(0.2, 0.5, 0.9, 0.35),
            )
        } else if args.contains("green") || args.contains("10b981") || args.contains("f0fdf4") {
            (
                Color::from_rgba(0.1, 0.7, 0.3, 0.08),
                Color::from_rgba(0.1, 0.7, 0.3, 0.35),
            )
        } else if args.contains("amber") || args.contains("f59e0b") || args.contains("fffbeb") {
            (
                Color::from_rgba(0.9, 0.6, 0.1, 0.08),
                Color::from_rgba(0.9, 0.6, 0.1, 0.35),
            )
        } else if args.contains("red") || args.contains("ef4444") || args.contains("fef2f2") {
            (
                Color::from_rgba(0.9, 0.2, 0.2, 0.08),
                Color::from_rgba(0.9, 0.2, 0.2, 0.35),
            )
        } else {
            (theme.bg_subtle(), theme.border_color())
        };

    let body_display: Element<'a, Message> = container(render_rich_text(
        body_text,
        (12.0 * scale).max(10.0),
        theme.text_primary(),
        theme,
    ))
    .width(Length::Fill)
    .padding([4, 6])
    .into();

    let mut content = column![].spacing(4).width(Length::Fill);
    if is_active {
        let r_modal = ctx.block.range();
        let raw_modal = raw.to_string();
        let id_modal = ctx.block.id().to_string();
        let btn_modal = button(text("Edit Box").size(9))
            .padding([1, 7])
            .style(move |_t, _s| theme::primary_button_style(theme))
            .on_press(Message::OpenComplexModal {
                slide_idx: ctx.slide_idx,
                block_id: id_modal,
                range: r_modal,
                raw: raw_modal,
                callee: callee.to_string(),
            });
        content = content.push(
            row![
                text(format!("#{callee}")).size(9.5).color(theme.accent()),
                Space::new().width(Length::Fill),
                btn_modal,
            ]
            .align_y(Alignment::Center),
        );
    }
    content = content.push(body_display);

    container(content)
        .width(Length::Fill)
        .padding([6, 10])
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(bg_color)),
                border: Border {
                    color: if is_active {
                        theme.border_active()
                    } else {
                        border_color
                    },
                    width: 1.0,
                    radius: border::Radius::from(theme::RADIUS_SM),
                },
                ..container::Style::default()
            }
        })
        .into()
}

/// Render `#link("url")[label]`
#[must_use]
pub fn render_link_block<'a>(
    theme: AppTheme,
    args: &'a str,
    scale: f32,
) -> Element<'a, Message> {
    let url = args
        .split('"')
        .nth(1)
        .or_else(|| args.split('\'').nth(1))
        .unwrap_or("https://...");
    let bracketed = extract_bracket_contents(args);
    let label = bracketed.into_iter().next().unwrap_or(url);

    container(
        row![
            text("Link").size(9.5).color(theme.accent_cyan()),
            text(label)
                .size((12.0 * scale).max(10.0))
                .color(theme.accent()),
            Space::new().width(Length::Fill),
            text(url).size(10).color(theme.text_muted()),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 10])
    .style(move |_| {
        container::Style {
            background: Some(Background::Color(theme.bg_subtle().scale_alpha(0.6))),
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

/// Render `#badge(...)` or `#pill(...)`
#[must_use]
pub fn render_badge_block<'a>(
    theme: AppTheme,
    args: &'a str,
    scale: f32,
) -> Element<'a, Message> {
    let brackets = extract_bracket_contents(args);
    let label = if let Some(b) = brackets.into_iter().next() {
        b.to_string()
    } else if let Some(lbl) = extract_named_string(args, "label") {
        lbl.to_string()
    } else {
        let inner = args
            .trim()
            .trim_start_matches('(')
            .trim_end_matches(')')
            .trim();
        let parts = split_args(inner);
        parts
            .into_iter()
            .find(|p| !is_named_arg(p))
            .map(|p| p.trim_matches('"').trim_matches('\'').trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Badge".to_string())
    };

    container(
        text(label)
            .size((10.5 * scale).max(9.0))
            .color(theme.accent())
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::DEFAULT
            }),
    )
    .padding([3, 10])
    .style(move |_| {
        container::Style {
            background: Some(Background::Color(theme.accent().scale_alpha(0.12))),
            border: Border {
                color: theme.accent().scale_alpha(0.35),
                width: 1.0,
                radius: border::Radius::from(theme::RADIUS_FULL),
            },
            ..container::Style::default()
        }
    })
    .into()
}

/// Render `#title-slide(...)`
#[must_use]
pub fn render_title_slide_block<'a>(
    ctx: BlockRenderCtx<'a>,
    callee: &'a str,
    raw: &'a str,
) -> Element<'a, Message> {
    let theme = ctx.theme;
    let scale = ctx.scale;
    let is_active = ctx.is_active;
    let data = parse_title_slide_data(raw);

    let title_str = if data.title.is_empty() {
        "Untitled Presentation".to_string()
    } else {
        data.title
    };

    let mut col = column![].spacing(6).width(Length::Fill);
    if is_active {
        let r_modal = ctx.block.range();
        let raw_modal = raw.to_string();
        let id_modal = ctx.block.id().to_string();
        let btn_modal = button(text("Edit Title Slide").size(9))
            .padding([1, 7])
            .style(move |_t, _s| theme::primary_button_style(theme))
            .on_press(Message::OpenComplexModal {
                slide_idx: ctx.slide_idx,
                block_id: id_modal,
                range: r_modal,
                raw: raw_modal,
                callee: callee.to_string(),
            });
        col = col.push(
            row![
                text("Title Slide").size(9.5).color(theme.accent()),
                Space::new().width(Length::Fill),
                btn_modal,
            ]
            .align_y(Alignment::Center),
        );
    }

    col = col.push(
        text(title_str)
            .size((20.0 * scale).max(16.0))
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::DEFAULT
            })
            .color(theme.text_primary()),
    );

    if !data.subtitle.is_empty() {
        col = col.push(
            text(data.subtitle)
                .size((13.0 * scale).max(11.0))
                .color(theme.text_secondary()),
        );
    }

    let meta_parts: Vec<String> = [data.author, data.institution, data.date]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect();
    if !meta_parts.is_empty() {
        col = col.push(
            text(meta_parts.join("  •  "))
                .size((10.5 * scale).max(9.5))
                .color(theme.text_muted()),
        );
    }

    container(col)
        .width(Length::Fill)
        .padding([14, 16])
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.accent().scale_alpha(0.06))),
                border: Border {
                    color: if is_active {
                        theme.border_active()
                    } else {
                        theme.accent().scale_alpha(0.25)
                    },
                    width: 1.0,
                    radius: border::Radius::from(theme::RADIUS_MD),
                },
                ..container::Style::default()
            }
        })
        .into()
}

/// Render `#chart(...)` / `#chart-bar(...)` / `#chart-pie(...)` / `#chart-line(...)`
#[must_use]
pub fn render_chart_block<'a>(
    ctx: BlockRenderCtx<'a>,
    callee: &'a str,
    args: &'a str,
    raw: &'a str,
) -> Element<'a, Message> {
    let theme = ctx.theme;
    let scale = ctx.scale;
    let is_active = ctx.is_active;
    let data = parse_chart_data(args);
    let kind_tag = if callee.contains("pie") {
        "Pie Chart"
    } else if callee.contains("line") || callee == "plot" {
        "Line Chart"
    } else {
        "Bar Chart"
    };

    let max_val = data
        .items
        .iter()
        .map(|(_, v)| *v)
        .fold(1.0_f32, f32::max)
        .max(1.0);

    let mut header = row![
        text(data.title)
            .size((12.0 * scale).max(10.5))
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::DEFAULT
            })
            .color(theme.text_primary()),
        Space::new().width(Length::Fixed(6.0)),
        text(kind_tag).size(9.5).color(theme.text_muted()),
        Space::new().width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    if is_active {
        let r_modal = ctx.block.range();
        let raw_modal = raw.to_string();
        let id_modal = ctx.block.id().to_string();
        let curr_callee_modal = callee.to_string();
        let btn_modal = button(text("Edit Chart").size(9))
            .padding([1, 7])
            .style(move |_t, _s| theme::primary_button_style(theme))
            .on_press(Message::OpenComplexModal {
                slide_idx: ctx.slide_idx,
                block_id: id_modal,
                range: r_modal,
                raw: raw_modal,
                callee: curr_callee_modal,
            });
        header = header.push(btn_modal);
    }

    let mut bars_col = column![].spacing(4).width(Length::Fill);
    for (label, val) in data.items.iter().take(6) {
        let ratio = (*val / max_val).clamp(0.05, 1.0);
        let fill_pct = (ratio * 100.0).round() as u16;
        let rem_pct = 100u16.saturating_sub(fill_pct);
        let bar_track = row![
            container(Space::new().height(Length::Fixed(8.0)))
                .width(Length::FillPortion(fill_pct.max(1)))
                .style(move |_| {
                    container::Style {
                        background: Some(Background::Color(theme.accent())),
                        border: border::rounded(theme::RADIUS_FULL),
                        ..container::Style::default()
                    }
                }),
            Space::new().width(Length::FillPortion(rem_pct.max(1))),
        ]
        .width(Length::Fill);

        bars_col = bars_col.push(
            row![
                text(*label)
                    .size((10.0 * scale).max(9.0))
                    .color(theme.text_secondary())
                    .width(Length::Fixed(80.0)),
                bar_track,
                text(format!("{val:.0}"))
                    .size((10.0 * scale).max(9.0))
                    .color(theme.text_muted())
                    .width(Length::Fixed(36.0)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    container(column![header, bars_col].spacing(8))
        .width(Length::Fill)
        .padding([8, 10])
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_card())),
                border: Border {
                    color: if is_active {
                        theme.border_active()
                    } else {
                        theme.border_color()
                    },
                    width: 1.0,
                    radius: border::Radius::from(theme::RADIUS_MD),
                },
                ..container::Style::default()
            }
        })
        .into()
}

/// Render `#video(...)`
#[must_use]
pub fn render_video_block<'a>(
    ctx: BlockRenderCtx<'a>,
    args: &'a str,
    raw: &'a str,
) -> Element<'a, Message> {
    let theme = ctx.theme;
    let scale = ctx.scale;
    let is_active = ctx.is_active;
    let data = parse_video_data(args);
    let mut header = row![
        text("VIDEO").size(9).color(theme.accent()),
        text(data.source)
            .size((11.5 * scale).max(10.0))
            .color(theme.text_primary()),
        Space::new().width(Length::Fill),
        text(data.quality).size(9.5).color(theme.text_muted()),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if is_active {
        let r_modal = ctx.block.range();
        let raw_modal = raw.to_string();
        let id_modal = ctx.block.id().to_string();
        let btn_modal = button(text("Edit").size(9))
            .padding([1, 7])
            .style(move |_t, _s| theme::primary_button_style(theme))
            .on_press(Message::OpenComplexModal {
                slide_idx: ctx.slide_idx,
                block_id: id_modal,
                range: r_modal,
                raw: raw_modal,
                callee: "video".to_string(),
            });
        header = header.push(btn_modal);
    }

    let mut col = column![header].spacing(4);
    if let Some(cap) = data.caption {
        col = col.push(text(cap).size(10).color(theme.text_secondary()));
    }

    container(col)
        .width(Length::Fill)
        .padding([8, 12])
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_card())),
                border: Border {
                    color: if is_active {
                        theme.border_active()
                    } else {
                        theme.border_color()
                    },
                    width: 1.0,
                    radius: border::Radius::from(theme::RADIUS_MD),
                },
                ..container::Style::default()
            }
        })
        .into()
}

/// Render `#audio(...)` or `#audio-player(...)`
#[must_use]
pub fn render_audio_block<'a>(
    ctx: BlockRenderCtx<'a>,
    callee: &'a str,
    args: &'a str,
    raw: &'a str,
) -> Element<'a, Message> {
    let theme = ctx.theme;
    let scale = ctx.scale;
    let is_active = ctx.is_active;
    let data = parse_audio_data(callee, args);
    let mut header = row![
        text("AUDIO").size(9).color(theme.accent_cyan()),
        text(data.title)
            .size((11.5 * scale).max(10.0))
            .color(theme.text_primary()),
        Space::new().width(Length::Fill),
        text(data.source).size(9.5).color(theme.text_muted()),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if is_active {
        let r_modal = ctx.block.range();
        let raw_modal = raw.to_string();
        let id_modal = ctx.block.id().to_string();
        let btn_modal = button(text("Edit").size(9))
            .padding([1, 7])
            .style(move |_t, _s| theme::primary_button_style(theme))
            .on_press(Message::OpenComplexModal {
                slide_idx: ctx.slide_idx,
                block_id: id_modal,
                range: r_modal,
                raw: raw_modal,
                callee: callee.to_string(),
            });
        header = header.push(btn_modal);
    }

    container(header)
        .width(Length::Fill)
        .padding([8, 12])
        .style(move |_| {
            container::Style {
                background: Some(Background::Color(theme.bg_card())),
                border: Border {
                    color: if is_active {
                        theme.border_active()
                    } else {
                        theme.border_color()
                    },
                    width: 1.0,
                    radius: border::Radius::from(theme::RADIUS_MD),
                },
                ..container::Style::default()
            }
        })
        .into()
}
