//! Typst inline rich-text parser and GPUI renderer, plus structured callout bodies.

use crate::model::typst_utils::extract_inner_content_block;
use crate::model::typst_utils::extract_named_string;
use crate::model::typst_utils::find_balanced_closing_bracket;
use crate::model::typst_utils::find_balanced_closing_paren;
use crate::ui::theme::AppTheme;
use gpui::AnyElement;
use gpui::FontStyle;
use gpui::FontWeight;
use gpui::HighlightStyle;
use gpui::Hsla;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::Styled;
use gpui::StyledText;
use gpui::div;
use gpui::px;
use gpui::relative;

type FormattedSegment<'a> = (&'a str, Option<&'a str>, bool, bool, bool, bool);
type DelimiterMatch<'a> = (usize, char, usize, usize, Option<&'a str>, usize);

#[must_use]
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
            let _ =
                parse_typst_segments(&input[next_start..], font_family, is_bold, is_italic, out);
        }
    } else {
        out.push((input, font_family, is_bold, is_italic, false, false));
    }
}

/// Parse Typst inline markup (`*bold*`, `_italic_`, `` `code` ``, `$math$`,
/// `#font("...")[...]`, `#text(font: "...")[...]`) into GPUI rich text.
#[must_use]
pub fn render_rich_text(
    raw_text: &str,
    base_size: f32,
    base_color: Hsla,
    theme: AppTheme,
) -> AnyElement {
    let mut segments = Vec::new();
    let _ = parse_typst_segments(raw_text, None, false, false, &mut segments);

    let mut full = String::new();
    let mut highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    for (seg_text, _custom_font, bold, italic, code, math) in segments {
        if seg_text.is_empty() {
            continue;
        }
        let start = full.len();
        full.push_str(seg_text);
        let end = full.len();
        let (color, weight, style) = if code {
            let code_color = if theme.is_dark() {
                gpui::rgb(0xf2bf66).into()
            } else {
                gpui::rgb(0xb2401a).into()
            };
            (code_color, None, None)
        } else if math {
            (theme.accent(), None, Some(FontStyle::Italic))
        } else {
            let weight = if bold {
                Some(FontWeight::BOLD)
            } else {
                None
            };
            let style = if italic {
                Some(FontStyle::Italic)
            } else {
                None
            };
            (base_color, weight, style)
        };
        highlights.push((
            start..end,
            HighlightStyle {
                color: Some(color),
                font_weight: weight,
                font_style: style,
                ..Default::default()
            },
        ));
    }

    let text_content = if full.is_empty() {
        raw_text.to_string()
    } else {
        full
    };

    let styled = StyledText::new(text_content).with_highlights(highlights);
    div()
        .text_size(px(base_size))
        .line_height(relative(1.45))
        .text_color(base_color)
        .child(styled)
        .into_any_element()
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
///
/// Render a structured callout body (code blocks, bullets, numbered lists,
/// paragraphs) as a GPUI element.
#[must_use]
pub fn render_callout_body(
    body: &str,
    theme: AppTheme,
    accent: Hsla,
    font_size: f32,
) -> AnyElement {
    let segments = parse_callout_segments(body);
    let mut col = div().flex().flex_col().gap_1();
    let text_color = theme.text_primary();
    let muted = theme.text_secondary();

    for seg in segments {
        match seg {
            | CalloutSegment::CodeBlock { lang: _, code } => {
                col = col.child(
                    div()
                        .w_full()
                        .rounded(px(8.0))
                        .bg(theme.code_bg())
                        .border_1()
                        .border_color(theme.border_subtle())
                        .px_3()
                        .py_2()
                        .font_family("monospace")
                        .text_size(px((font_size - 1.5).max(9.0)))
                        .text_color(text_color)
                        .child(code.to_string()),
                );
            },
            | CalloutSegment::CodeWindow { title, code } => {
                col = col.child(
                    div()
                        .w_full()
                        .rounded(px(8.0))
                        .bg(theme.code_bg())
                        .border_1()
                        .border_color(theme.border_subtle())
                        .overflow_hidden()
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .bg(theme.bg_subtle())
                                .text_size(px(10.0))
                                .text_color(muted)
                                .child(title.to_string()),
                        )
                        .child(
                            div()
                                .px_3()
                                .py_2()
                                .font_family("monospace")
                                .text_size(px((font_size - 1.5).max(9.0)))
                                .text_color(text_color)
                                .child(code.to_string()),
                        ),
                );
            },
            | CalloutSegment::Bullet { text } => {
                col = col.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap_2()
                        .child(
                            div()
                                .mt(px(1.0))
                                .text_size(px(font_size))
                                .text_color(accent)
                                .child("•"),
                        )
                        .child(render_rich_text(text, font_size, text_color, theme)),
                );
            },
            | CalloutSegment::Numbered { num, text } => {
                col = col.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap_2()
                        .child(
                            div()
                                .min_w(px(18.0))
                                .text_size(px(font_size))
                                .text_color(accent)
                                .child(num.to_string()),
                        )
                        .child(render_rich_text(text, font_size, text_color, theme)),
                );
            },
            | CalloutSegment::Paragraph(text) => {
                if !text.trim().is_empty() {
                    col = col.child(render_rich_text(text, font_size, text_color, theme));
                }
            },
        }
    }
    col.into_any_element()
}

/// Compatibility re-export: parse a hex color spec.
#[must_use]
pub fn parse_hex_color(hex: &str) -> Option<Hsla> {
    crate::ui::theme::parse_hex_color(hex)
}

/// Compatibility re-export: resolve a color specification.
#[must_use]
pub fn parse_color_spec(
    spec: &str,
    theme: AppTheme,
) -> Option<Hsla> {
    crate::ui::theme::parse_color_spec(spec, theme)
}
