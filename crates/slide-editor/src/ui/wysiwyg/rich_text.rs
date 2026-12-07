//! Typst inline rich-text parser/renderer, color spec parsers, input styles,
//! and structured callout body renderer.

use crate::app::Message;
use crate::model::typst_utils::extract_inner_content_block;
use crate::model::typst_utils::extract_named_string;
use crate::model::typst_utils::find_balanced_closing_bracket;
use crate::model::typst_utils::find_balanced_closing_paren;
use crate::ui::theme::AppTheme;
use crate::ui::theme::{
    self,
};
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
use iced::widget::column;
use iced::widget::container;
use iced::widget::rich_text;
use iced::widget::row;
use iced::widget::span;
use iced::widget::text;
use iced::widget::text_input;

type FormattedSegment<'a> = (&'a str, Option<&'a str>, bool, bool, bool, bool);
type DelimiterMatch<'a> = (usize, char, usize, usize, Option<&'a str>, usize);

fn intern_font_name(name: &str) -> &'static str {
    use std::collections::HashSet;
    use std::sync::Mutex;
    static INTERNED: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut lock = INTERNED.lock().unwrap_or_else(|p| p.into_inner());
    let set = lock.get_or_insert_with(HashSet::new);
    if let Some(&s) = set.get(name) {
        s
    } else {
        let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
        set.insert(leaked);
        leaked
    }
}

/// Parse Typst inline markup (`*bold*`, `_italic_`, `` `code` ``, `$math$`,
/// `#font("...")[...]`, `#text(font: "...")[...]`) into iced `rich_text` spans.
#[must_use]
pub fn render_rich_text<'a>(
    raw_text: &'a str,
    base_size: f32,
    base_color: Color,
    theme: AppTheme,
) -> Element<'a, Message> {
    let mut spans = Vec::new();
    let mut segments = Vec::new();

    parse_typst_segments(raw_text, None, false, false, &mut segments);

    for (seg_text, custom_font, bold, italic, code, math) in segments {
        if seg_text.is_empty() {
            continue;
        }
        let (font, color) = if code {
            let code_color = if theme.is_dark() {
                Color::from_rgb(0.95, 0.75, 0.40)
            } else {
                Color::from_rgb(0.70, 0.25, 0.10)
            };
            (iced::Font::MONOSPACE, code_color)
        } else if math {
            (
                iced::Font {
                    style: iced::font::Style::Italic,
                    ..iced::Font::DEFAULT
                },
                theme.accent(),
            )
        } else {
            let weight = if bold {
                iced::font::Weight::Bold
            } else {
                iced::font::Weight::Normal
            };
            let style = if italic {
                iced::font::Style::Italic
            } else {
                iced::font::Style::Normal
            };
            let family = if let Some(fname) = custom_font {
                iced::font::Family::Name(intern_font_name(fname))
            } else {
                iced::font::Family::SansSerif
            };
            (
                iced::Font {
                    family,
                    weight,
                    style,
                    ..iced::Font::DEFAULT
                },
                base_color,
            )
        };
        spans.push(span(seg_text).font(font).color(color));
    }

    if spans.is_empty() {
        text(raw_text)
            .size(base_size)
            .wrapping(iced::widget::text::Wrapping::Word)
            .color(base_color)
            .into()
    } else {
        rich_text(spans)
            .size(base_size)
            .wrapping(iced::widget::text::Wrapping::Word)
            .on_link_click(iced::never)
            .into()
    }
}

fn parse_typst_segments<'a>(
    input: &'a str,
    font_family: Option<&'a str>,
    is_bold: bool,
    is_italic: bool,
    out: &mut Vec<FormattedSegment<'a>>,
) {
    if input.is_empty() {
        return;
    }

    let mut earliest_delim: Option<DelimiterMatch<'a>> = None;

    let bytes = input.as_bytes();
    let mut search_from = 0;
    while let Some(rel_pos) = input[search_from..].find('`') {
        let pos = search_from + rel_pos;
        let is_fence =
            (pos > 0 && bytes.get(pos - 1) == Some(&b'`')) || bytes.get(pos + 1) == Some(&b'`');
        if !is_fence {
            let after = &input[pos + 1..];
            let after_bytes = after.as_bytes();
            let mut close_from = 0;
            while let Some(rel_close) = after[close_from..].find('`') {
                let close_pos = close_from + rel_close;
                let close_is_fence = (close_pos > 0
                    && after_bytes.get(close_pos - 1) == Some(&b'`'))
                    || after_bytes.get(close_pos + 1) == Some(&b'`');
                if !close_is_fence {
                    let end_pos = pos + 1 + close_pos;
                    if earliest_delim.is_none() || pos < earliest_delim.unwrap().0 {
                        earliest_delim = Some((pos, '`', pos + 1, end_pos, None, end_pos));
                    }
                    break;
                }
                close_from = close_pos + 1;
            }
            break;
        }
        search_from = pos + 1;
    }

    if let Some(pos) = input.find('$')
        && let Some(end_rel) = input[pos + 1..].find('$')
    {
        let end_pos = pos + 1 + end_rel;
        if earliest_delim.is_none() || pos < earliest_delim.unwrap().0 {
            earliest_delim = Some((pos, '$', pos + 1, end_pos, None, end_pos));
        }
    }

    if !is_bold {
        let mut search_from = 0;
        while let Some(rel_pos) = input[search_from..].find('*') {
            let pos = search_from + rel_pos;
            let after = &input[pos + 1..];
            if !after.starts_with(' ')
                && !after.starts_with('\t')
                && !after.starts_with('\n')
                && let Some(end_rel) = after.find('*')
            {
                let end_pos = pos + 1 + end_rel;
                let inner = &input[pos + 1..end_pos];
                if !inner.is_empty()
                    && !inner.ends_with(' ')
                    && !inner.ends_with('\t')
                    && !inner.ends_with('\n')
                {
                    if earliest_delim.is_none() || pos < earliest_delim.unwrap().0 {
                        earliest_delim = Some((pos, '*', pos + 1, end_pos, None, end_pos));
                    }
                    break;
                }
            }
            search_from = pos + 1;
        }
    }

    if !is_italic {
        let mut search_from = 0;
        while let Some(rel_pos) = input[search_from..].find('_') {
            let pos = search_from + rel_pos;
            let after = &input[pos + 1..];
            if !after.starts_with(' ')
                && !after.starts_with('\t')
                && !after.starts_with('\n')
                && let Some(end_rel) = after.find('_')
            {
                let end_pos = pos + 1 + end_rel;
                let inner = &input[pos + 1..end_pos];
                if !inner.is_empty()
                    && !inner.ends_with(' ')
                    && !inner.ends_with('\t')
                    && !inner.ends_with('\n')
                {
                    if earliest_delim.is_none() || pos < earliest_delim.unwrap().0 {
                        earliest_delim = Some((pos, '_', pos + 1, end_pos, None, end_pos));
                    }
                    break;
                }
            }
            search_from = pos + 1;
        }
    }

    if let Some(pos) = input.find("#font(") {
        let after_call = &input[pos + 6..];
        if let Some(first_quote) = after_call.find('"')
            && let Some(second_quote) = after_call[first_quote + 1..].find('"')
        {
            let font_name = &after_call[first_quote + 1..first_quote + 1 + second_quote];
            let after_quotes = &after_call[first_quote + 1 + second_quote + 1..];
            if let Some(bracket_start_rel) = after_quotes.find('[') {
                let bracket_start =
                    pos + 6 + (first_quote + 1 + second_quote + 1) + bracket_start_rel;
                let inside_brackets = &input[bracket_start + 1..];
                if let Some(bracket_end_rel) = find_balanced_closing_bracket(inside_brackets) {
                    let inner_start = bracket_start + 1;
                    let inner_end = bracket_start + 1 + bracket_end_rel;
                    let full_end = inner_end;
                    if earliest_delim.is_none() || pos < earliest_delim.unwrap().0 {
                        earliest_delim =
                            Some((pos, 'F', inner_start, inner_end, Some(font_name), full_end));
                    }
                }
            }
        }
    }

    if let Some(pos) = input.find("#text(") {
        let after_call = &input[pos + 6..];
        if let Some(closing_paren_rel) = find_balanced_closing_paren(after_call) {
            let args_slice = &after_call[..closing_paren_rel];
            if let Some(font_pos) = args_slice.find("font:") {
                let after_font = &args_slice[font_pos + 5..];
                if let Some(first_quote) = after_font.find('"')
                    && let Some(second_quote) = after_font[first_quote + 1..].find('"')
                {
                    let font_name = &after_font[first_quote + 1..first_quote + 1 + second_quote];
                    let after_paren = &after_call[closing_paren_rel + 1..];
                    if let Some(bracket_start_rel) = after_paren.find('[') {
                        let bracket_start = pos + 6 + closing_paren_rel + 1 + bracket_start_rel;
                        let inside_brackets = &input[bracket_start + 1..];
                        if let Some(bracket_end_rel) =
                            find_balanced_closing_bracket(inside_brackets)
                        {
                            let inner_start = bracket_start + 1;
                            let inner_end = bracket_start + 1 + bracket_end_rel;
                            let full_end = inner_end;
                            if earliest_delim.is_none() || pos < earliest_delim.unwrap().0 {
                                earliest_delim = Some((
                                    pos,
                                    'T',
                                    inner_start,
                                    inner_end,
                                    Some(font_name),
                                    full_end,
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some((start_pos, delim, inner_start, inner_end, custom_font, full_end)) = earliest_delim
    {
        if start_pos > 0 {
            out.push((
                &input[..start_pos],
                font_family,
                is_bold,
                is_italic,
                false,
                false,
            ));
        }

        let inner_text = &input[inner_start..inner_end];
        match delim {
            | '`' => out.push((inner_text, font_family, false, false, true, false)),
            | '$' => out.push((inner_text, font_family, false, false, false, true)),
            | '*' => parse_typst_segments(inner_text, font_family, true, is_italic, out),
            | '_' => parse_typst_segments(inner_text, font_family, is_bold, true, out),
            | 'F' | 'T' => parse_typst_segments(inner_text, custom_font, is_bold, is_italic, out),
            | _ => out.push((inner_text, font_family, is_bold, is_italic, false, false)),
        }

        let next_start = full_end + 1;
        if next_start < input.len() {
            parse_typst_segments(&input[next_start..], font_family, is_bold, is_italic, out);
        }
    } else {
        out.push((input, font_family, is_bold, is_italic, false, false));
    }
}

#[must_use]
pub fn clean_input_style(
    theme: AppTheme,
    text_color: Color,
) -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        icon: theme.text_muted(),
        placeholder: theme.text_muted(),
        value: text_color,
        selection: Color::from_rgba(0.2, 0.5, 0.9, 0.25),
    }
}

#[must_use]
pub fn bordered_input_style(
    theme: AppTheme,
    text_color: Color,
) -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::from_rgba(0.5, 0.5, 0.5, 0.06)),
        border: Border {
            color: Color::from_rgba(0.5, 0.5, 0.5, 0.15),
            width: 0.5,
            radius: border::Radius::from(3.0),
        },
        icon: theme.text_muted(),
        placeholder: theme.text_muted(),
        value: text_color,
        selection: Color::from_rgba(0.2, 0.5, 0.9, 0.25),
    }
}

#[must_use]
pub fn parse_hex_color(hex: &str) -> Option<Color> {
    let clean = hex.trim().trim_start_matches('#').trim_matches('"');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).ok()? as f32 / 255.0;
        let g = u8::from_str_radix(&clean[2..4], 16).ok()? as f32 / 255.0;
        let b = u8::from_str_radix(&clean[4..6], 16).ok()? as f32 / 255.0;
        Some(Color::from_rgb(r, g, b))
    } else if clean.len() == 8 {
        let r = u8::from_str_radix(&clean[0..2], 16).ok()? as f32 / 255.0;
        let g = u8::from_str_radix(&clean[2..4], 16).ok()? as f32 / 255.0;
        let b = u8::from_str_radix(&clean[4..6], 16).ok()? as f32 / 255.0;
        let a = u8::from_str_radix(&clean[6..8], 16).ok()? as f32 / 255.0;
        Some(Color::from_rgba(r, g, b, a))
    } else if clean.len() == 3 {
        let r = clean.get(0..1)?;
        let g = clean.get(1..2)?;
        let b = clean.get(2..3)?;
        let r_val = u8::from_str_radix(&format!("{r}{r}"), 16).ok()? as f32 / 255.0;
        let g_val = u8::from_str_radix(&format!("{g}{g}"), 16).ok()? as f32 / 255.0;
        let b_val = u8::from_str_radix(&format!("{b}{b}"), 16).ok()? as f32 / 255.0;
        Some(Color::from_rgb(r_val, g_val, b_val))
    } else {
        None
    }
}

/// Parse stroke or accent color spec into an Iced Color
#[must_use]
pub fn parse_color_spec(
    spec: &str,
    theme: AppTheme,
) -> Option<Color> {
    let trimmed = spec.trim().trim_matches('"');
    if trimmed.contains("accent-cyan") {
        return Some(Color::from_rgb(0.06, 0.72, 0.50));
    }
    if trimmed.contains("accent-orange") {
        return Some(Color::from_rgb(0.96, 0.62, 0.05));
    }
    if trimmed.contains("accent-red") {
        return Some(Color::from_rgb(0.94, 0.27, 0.27));
    }
    if trimmed.contains("accent-purple") {
        return Some(Color::from_rgb(0.65, 0.40, 0.95));
    }
    if trimmed.contains("accent-yellow") {
        return Some(Color::from_rgb(0.95, 0.75, 0.15));
    }
    if trimmed.contains("accent-dark") {
        return Some(Color::from_rgb(0.12, 0.43, 0.92));
    }
    if trimmed.contains("accent") {
        return Some(theme.accent());
    }

    if let Some(pos) = trimmed.find("rgb(") {
        let inside = trimmed[pos + 4..].trim_end_matches(')').trim();
        if inside.starts_with('"') || inside.starts_with('#') {
            return parse_hex_color(inside);
        }
        let parts: Vec<&str> = inside.split(',').collect();
        if parts.len() >= 3 {
            let r = parts[0].trim().parse::<f32>().ok()? / 255.0;
            let g = parts[1].trim().parse::<f32>().ok()? / 255.0;
            let b = parts[2].trim().parse::<f32>().ok()? / 255.0;
            return Some(Color::from_rgb(
                r.clamp(0.0, 1.0),
                g.clamp(0.0, 1.0),
                b.clamp(0.0, 1.0),
            ));
        }
    }

    if trimmed.starts_with('#') {
        return parse_hex_color(trimmed);
    }

    None
}

/// Structured elements parsed from a callout body
#[derive(Debug)]
pub enum CalloutSegment<'a> {
    CodeBlock { lang: &'a str, code: &'a str },
    CodeWindow { title: &'a str, code: &'a str },
    Bullet { text: &'a str },
    Numbered { num: &'a str, text: &'a str },
    Paragraph(&'a str),
}

/// Parse lines of callout body into structured segments
#[must_use]
pub fn parse_callout_segments<'a>(body: &'a str) -> Vec<CalloutSegment<'a>> {
    let mut segments = Vec::new();
    let mut line_spans: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    for (idx, b) in body.bytes().enumerate() {
        if b == b'\n' {
            let line_end = if idx > start && body.as_bytes()[idx - 1] == b'\r' {
                idx - 1
            } else {
                idx
            };
            line_spans.push((start, line_end));
            start = idx + 1;
        }
    }
    if start <= body.len() {
        line_spans.push((start, body.len()));
    }

    let mut i = 0;
    let mut para_start: Option<usize> = None;
    let mut para_end: Option<usize> = None;

    let flush_para = |p_start: &mut Option<usize>,
                      p_end: &mut Option<usize>,
                      segs: &mut Vec<CalloutSegment<'a>>| {
        if let (Some(s), Some(e)) = (p_start.take(), p_end.take()) {
            let p_text = body[line_spans[s].0..line_spans[e].1].trim();
            if !p_text.is_empty() {
                segs.push(CalloutSegment::Paragraph(p_text));
            }
        }
    };

    while i < line_spans.len() {
        let line = &body[line_spans[i].0..line_spans[i].1];
        let trimmed_line = line.trim();

        if trimmed_line.starts_with("```") {
            flush_para(&mut para_start, &mut para_end, &mut segments);
            let lang = trimmed_line.trim_start_matches('`').trim();
            let code_start_line = i + 1;
            i += 1;
            let mut code_end_line = i;
            while i < line_spans.len() {
                let check_line = body[line_spans[i].0..line_spans[i].1].trim();
                if check_line.starts_with("```") {
                    code_end_line = i;
                    i += 1;
                    break;
                }
                i += 1;
                code_end_line = i;
            }
            let code = if code_end_line > code_start_line {
                &body[line_spans[code_start_line].0..line_spans[code_end_line - 1].1]
            } else {
                ""
            };
            segments.push(CalloutSegment::CodeBlock { lang, code });
            continue;
        }

        if trimmed_line.starts_with("#code-window") || trimmed_line.starts_with("code-window") {
            flush_para(&mut para_start, &mut para_end, &mut segments);
            let win_start = line_spans[i].0;
            let mut win_end = line_spans[i].1;
            while i < line_spans.len() {
                let check_line = body[line_spans[i].0..line_spans[i].1].trim();
                win_end = line_spans[i].1;
                i += 1;
                if check_line.ends_with(']') {
                    break;
                }
            }
            let full_window = &body[win_start..win_end];
            let title = extract_named_string(full_window, "title").unwrap_or("code");
            let code = extract_inner_content_block(full_window);
            segments.push(CalloutSegment::CodeWindow { title, code });
            continue;
        }

        if trimmed_line.starts_with("- ") || trimmed_line.starts_with("* ") {
            flush_para(&mut para_start, &mut para_end, &mut segments);
            let leading_spaces = line.len() - line.trim_start().len();
            let item_start = line_spans[i].0 + leading_spaces + 2;
            let mut item_end = line_spans[i].1;
            i += 1;
            while i < line_spans.len() {
                let next_line = &body[line_spans[i].0..line_spans[i].1];
                let next_trimmed = next_line.trim();
                if (next_line.starts_with("  ") || next_line.starts_with('\t'))
                    && !next_trimmed.starts_with("- ")
                    && !next_trimmed.starts_with("* ")
                    && !next_trimmed.starts_with("+ ")
                    && !next_trimmed.starts_with("```")
                {
                    item_end = line_spans[i].1;
                    i += 1;
                } else {
                    break;
                }
            }
            let text = body[item_start..item_end].trim();
            segments.push(CalloutSegment::Bullet { text });
            continue;
        }

        let is_numbered = if trimmed_line.starts_with("+ ") {
            Some(("+", 2))
        } else if let Some(dot_pos) = trimmed_line.find(". ") {
            let prefix = &trimmed_line[..dot_pos];
            if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) {
                Some((prefix, dot_pos + 2))
            } else {
                None
            }
        } else {
            None
        };

        if let Some((num_str, skip_len)) = is_numbered {
            flush_para(&mut para_start, &mut para_end, &mut segments);
            let leading_spaces = line.len() - line.trim_start().len();
            let item_start = line_spans[i].0 + leading_spaces + skip_len;
            let mut item_end = line_spans[i].1;
            i += 1;
            while i < line_spans.len() {
                let next_line = &body[line_spans[i].0..line_spans[i].1];
                let next_trimmed = next_line.trim();
                let next_is_num = next_trimmed.starts_with("+ ")
                    || next_trimmed.find(". ").is_some_and(|dp| {
                        let p = &next_trimmed[..dp];
                        !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())
                    });
                if (next_line.starts_with("  ") || next_line.starts_with('\t'))
                    && !next_trimmed.starts_with("- ")
                    && !next_trimmed.starts_with("* ")
                    && !next_is_num
                    && !next_trimmed.starts_with("```")
                {
                    item_end = line_spans[i].1;
                    i += 1;
                } else {
                    break;
                }
            }
            let text = body[item_start..item_end].trim();
            segments.push(CalloutSegment::Numbered { num: num_str, text });
            continue;
        }

        if trimmed_line.is_empty() {
            flush_para(&mut para_start, &mut para_end, &mut segments);
            i += 1;
            continue;
        }

        if para_start.is_none() {
            para_start = Some(i);
        }
        para_end = Some(i);
        i += 1;
    }

    flush_para(&mut para_start, &mut para_end, &mut segments);
    segments
}

/// Renders structured callout body content, including fenced code blocks,
/// nested #code-window mockups, bullet lists, and formatted paragraphs.
#[must_use]
pub fn render_callout_body<'a>(
    body: &'a str,
    theme: AppTheme,
    accent_color: Color,
    scale: f32,
) -> Element<'a, Message> {
    let segments = parse_callout_segments(body);
    let mut col = column![]
        .spacing((5.0 * scale).max(3.0))
        .width(Length::Fill);
    let mut num_counter = 1usize;

    for seg in segments {
        match seg {
            | CalloutSegment::CodeBlock { lang, code } => {
                let lang_display = if lang.is_empty() {
                    "CODE".to_string()
                } else {
                    lang.to_uppercase()
                };

                let lang_badge = container(
                    text(lang_display)
                        .size(8.5)
                        .font(iced::Font::MONOSPACE)
                        .color(theme.text_muted()),
                )
                .padding([1, 5])
                .style(move |_| {
                    container::Style {
                        background: Some(Background::Color(theme.bg_subtle())),
                        border: border::rounded(theme::RADIUS_XS),
                        ..container::Style::default()
                    }
                });

                let code_header = row![Space::new().width(Length::Fill), lang_badge,]
                    .align_y(Alignment::Center)
                    .padding([2, 6]);

                let code_text = text(code)
                    .size((11.0 * scale).max(9.5))
                    .font(iced::Font::MONOSPACE)
                    .color(if theme.is_dark() {
                        Color::from_rgb(0.92, 0.94, 0.98)
                    } else {
                        Color::from_rgb(0.12, 0.14, 0.18)
                    });

                let code_content = container(code_text).padding([4, 8]).width(Length::Fill);

                let code_card = container(column![code_header, code_content].spacing(1))
                    .width(Length::Fill)
                    .style(move |_| {
                        container::Style {
                            background: Some(Background::Color(if theme.is_dark() {
                                Color::from_rgb(0.07, 0.09, 0.12)
                            } else {
                                Color::from_rgb(0.95, 0.96, 0.98)
                            })),
                            border: Border {
                                color: theme.border_subtle(),
                                width: 0.5,
                                radius: border::Radius::from(theme::RADIUS_SM),
                            },
                            ..container::Style::default()
                        }
                    });

                col = col.push(code_card);
            },

            | CalloutSegment::CodeWindow { title, code } => {
                let dots = row![
                    container(
                        Space::new()
                            .width(Length::Fixed(5.0))
                            .height(Length::Fixed(5.0))
                    )
                    .style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb(1.0, 0.37, 0.34))),
                            border: border::rounded(theme::RADIUS_FULL),
                            ..container::Style::default()
                        }
                    }),
                    container(
                        Space::new()
                            .width(Length::Fixed(5.0))
                            .height(Length::Fixed(5.0))
                    )
                    .style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb(1.0, 0.74, 0.18))),
                            border: border::rounded(theme::RADIUS_FULL),
                            ..container::Style::default()
                        }
                    }),
                    container(
                        Space::new()
                            .width(Length::Fixed(5.0))
                            .height(Length::Fixed(5.0))
                    )
                    .style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb(0.15, 0.79, 0.25))),
                            border: border::rounded(theme::RADIUS_FULL),
                            ..container::Style::default()
                        }
                    }),
                ]
                .spacing(3)
                .align_y(Alignment::Center);

                let win_header = row![
                    dots,
                    text(title)
                        .size(9.0)
                        .color(theme.text_secondary())
                        .font(iced::Font::MONOSPACE),
                    Space::new().width(Length::Fill),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .padding([3, 8]);

                let code_text = text(code)
                    .size((11.0 * scale).max(9.5))
                    .font(iced::Font::MONOSPACE)
                    .color(theme.text_primary());

                let code_content = container(code_text).padding([4, 8]).width(Length::Fill);

                let win_card = container(column![win_header, code_content].spacing(1))
                    .width(Length::Fill)
                    .style(move |_| theme::code_block_container_style(theme));

                col = col.push(win_card);
            },

            | CalloutSegment::Bullet { text: item_text } => {
                num_counter = 1;
                let bullet_dot = text("•").size((13.0 * scale).max(10.5)).color(accent_color);
                let text_elem = container(render_rich_text(
                    item_text,
                    (12.0 * scale).max(10.0),
                    theme.text_primary(),
                    theme,
                ))
                .width(Length::Fill);
                let bullet_row = row![bullet_dot, text_elem]
                    .spacing(6)
                    .width(Length::Fill)
                    .align_y(Alignment::Start);
                col = col.push(bullet_row);
            },

            | CalloutSegment::Numbered { num, text: item_text } => {
                let num_str = if num == "+" {
                    let s = format!("{num_counter}.");
                    num_counter += 1;
                    s
                } else if num.ends_with('.') {
                    num.to_string()
                } else {
                    format!("{num}.")
                };
                let num_label = text(num_str)
                    .size((11.5 * scale).max(9.5))
                    .color(accent_color);
                let text_elem = container(render_rich_text(
                    item_text,
                    (12.0 * scale).max(10.0),
                    theme.text_primary(),
                    theme,
                ))
                .width(Length::Fill);
                let num_row = row![num_label, text_elem]
                    .spacing(6)
                    .width(Length::Fill)
                    .align_y(Alignment::Start);
                col = col.push(num_row);
            },

            | CalloutSegment::Paragraph(para_text) => {
                num_counter = 1;
                let para_elem = render_rich_text(
                    para_text,
                    (12.0 * scale).max(10.0),
                    theme.text_primary(),
                    theme,
                );
                col = col.push(container(para_elem).width(Length::Fill));
            },
        }
    }

    col.into()
}
