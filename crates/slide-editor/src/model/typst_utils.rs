//! Shared Typst syntax scanning and argument-parsing utilities.
//!
//! Consolidates bracket/parenthesis matching, argument splitting, and named
//! parameter extraction used across the AST engine, block mutations, and modals.

use std::ops::Range;

/// Find matching closing parenthesis `)` for a string starting at `(` (depth starts at 0).
#[must_use]
pub fn find_matching_paren(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_quote = false;
    for (idx, b) in s.bytes().enumerate() {
        if b == b'"' {
            in_quote = !in_quote;
        } else if !in_quote {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(idx);
                }
            }
        }
    }
    None
}

/// Find the matching closing delimiter for an opening delimiter that preceded `s`.
/// Handles nested delimiters, string literals, and escape sequences.
#[must_use]
pub fn find_balanced_closing_delim(
    s: &str,
    open: char,
    close: char,
) -> Option<usize> {
    let mut depth: usize = 0;
    let mut in_string = false;
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            in_string = !in_string;
            continue;
        }
        if !in_string {
            if c == open {
                depth = depth.saturating_add(1);
            } else if c == close {
                if depth == 0 {
                    return Some(i);
                }
                depth = depth.saturating_sub(1);
            }
        }
    }
    None
}

/// Find the matching closing parenthesis `)` for an opening parenthesis that preceded `s`.
#[must_use]
pub fn find_balanced_closing_paren(s: &str) -> Option<usize> {
    find_balanced_closing_delim(s, '(', ')')
}

/// Find the matching closing bracket `]` for an opening bracket that preceded `s`.
#[must_use]
pub fn find_balanced_closing_bracket(s: &str) -> Option<usize> {
    find_balanced_closing_delim(s, '[', ']')
}

/// Extract string value of a named argument from an argument list or raw function call.
#[must_use]
pub fn extract_arg_str(
    args: &str,
    key: &str,
) -> Option<String> {
    let pattern = format!("{key}:");
    let idx = args.find(&pattern)?;
    let after = args[idx + pattern.len()..].trim_start();
    if let Some(stripped) = after.strip_prefix('"') {
        let end_quote = stripped.find('"')?;
        Some(stripped[..end_quote].to_string())
    } else {
        let end = after.find([',', '\n', ')']).unwrap_or(after.len());
        let val = after[..end].trim().trim_matches('"');
        if val.is_empty() || val == "none" {
            None
        } else {
            Some(val.to_string())
        }
    }
}

/// Extract named string literal or bracket content slice.
#[must_use]
pub fn extract_named_string<'a>(
    args: &'a str,
    key: &str,
) -> Option<&'a str> {
    let pattern = format!("{key}:");
    let idx = args.find(&pattern)?;
    let after = args[idx + pattern.len()..].trim_start();
    if let Some(stripped) = after.strip_prefix('"') {
        let end_quote = stripped.find('"')?;
        Some(&stripped[..end_quote])
    } else if let Some(stripped) = after.strip_prefix('[') {
        let end_bracket = stripped.find(']')?;
        Some(&stripped[..end_bracket])
    } else {
        None
    }
}

/// Split comma-separated items outside of parens/brackets/braces.
#[must_use]
pub fn split_args(s: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut depth_paren = 0usize;
    let mut depth_bracket = 0usize;
    let mut depth_brace = 0usize;
    let mut start = 0usize;

    for (byte_idx, c) in s.char_indices() {
        match c {
            | '(' => depth_paren += 1,
            | ')' => depth_paren = depth_paren.saturating_sub(1),
            | '[' => depth_bracket += 1,
            | ']' => depth_bracket = depth_bracket.saturating_sub(1),
            | '{' => depth_brace += 1,
            | '}' => depth_brace = depth_brace.saturating_sub(1),
            | ',' if depth_paren == 0 && depth_bracket == 0 && depth_brace == 0 => {
                let trimmed = s[start..byte_idx].trim();
                if !trimmed.is_empty() {
                    items.push(trimmed);
                }
                start = byte_idx + 1;
            },
            | _ => {},
        }
    }
    let trimmed = s[start..].trim();
    if !trimmed.is_empty() {
        items.push(trimmed);
    }
    items
}

/// Return true if an argument item is a `key: value` named parameter.
#[must_use]
pub fn is_named_arg(part: &str) -> bool {
    if let Some((name, _)) = part.split_once(':') {
        let name = name.trim();
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    } else {
        false
    }
}

/// Extract top-level `[...]` byte ranges (inclusive of `[` and `]`) from `raw`,
/// ignoring brackets inside code fences and string quotes.
#[must_use]
pub fn extract_bracket_spans(raw: &str) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut in_fence = false;
    let mut in_quote = false;
    let mut escape = false;

    let bytes = raw.as_bytes();
    let len = bytes.len();
    let mut idx = 0;

    while idx < len {
        let b = bytes[idx];

        if escape {
            escape = false;
            idx += 1;
            continue;
        }

        if b == b'\\' {
            escape = true;
            idx += 1;
            continue;
        }

        if b == b'`' && idx + 2 < len && bytes[idx + 1] == b'`' && bytes[idx + 2] == b'`' {
            in_fence = !in_fence;
            idx += 3;
            while idx < len && bytes[idx] == b'`' {
                idx += 1;
            }
            continue;
        }

        if in_fence {
            idx += 1;
            continue;
        }

        if b == b'"' {
            in_quote = !in_quote;
            idx += 1;
            continue;
        }

        if in_quote {
            idx += 1;
            continue;
        }

        if b == b'[' {
            if depth == 0 {
                start = idx;
            }
            depth += 1;
        } else if b == b']' && depth > 0 {
            depth -= 1;
            if depth == 0 {
                spans.push(start..(idx + 1));
            }
        }

        idx += 1;
    }
    spans
}

/// Extract top-level `[...]` inner trimmed contents from `args`.
#[must_use]
pub fn extract_bracket_contents(args: &str) -> Vec<&str> {
    extract_bracket_spans(args)
        .into_iter()
        .map(|span| args[span.start + 1..span.end - 1].trim())
        .collect()
}

/// Extract inner text from the first balanced `[...]` block in `s`,
/// ignoring brackets inside code fences, inline code, or quotes.
#[must_use]
pub fn extract_inner_content_block(s: &str) -> &str {
    let trimmed = s.trim();
    let Some(first_bracket) = trimmed.find('[') else {
        return trimmed;
    };

    let slice_from_bracket = &trimmed[first_bracket..];
    let mut depth = 0usize;
    let mut in_fence = false;
    let mut in_inline_code = false;
    let mut in_quote = false;
    let mut escape = false;

    let bytes = slice_from_bracket.as_bytes();
    let len = bytes.len();
    let mut idx = 0;
    let mut close_bracket = None;

    while idx < len {
        let b = bytes[idx];

        if escape {
            escape = false;
            idx += 1;
            continue;
        }

        if b == b'\\' {
            escape = true;
            idx += 1;
            continue;
        }

        if b == b'`' && idx + 2 < len && bytes[idx + 1] == b'`' && bytes[idx + 2] == b'`' {
            in_fence = !in_fence;
            idx += 3;
            while idx < len && bytes[idx] == b'`' {
                idx += 1;
            }
            continue;
        }

        if in_fence {
            idx += 1;
            continue;
        }

        if b == b'`' {
            in_inline_code = !in_inline_code;
            idx += 1;
            continue;
        }

        if in_inline_code {
            idx += 1;
            continue;
        }

        if b == b'"' {
            in_quote = !in_quote;
            idx += 1;
            continue;
        }

        if in_quote {
            idx += 1;
            continue;
        }

        if b == b'[' {
            depth += 1;
        } else if b == b']' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                close_bracket = Some(first_bracket + idx);
                break;
            }
        }

        idx += 1;
    }

    if let Some(close_idx) = close_bracket {
        trimmed[first_bracket + 1..close_idx].trim()
    } else if let Some(last_bracket) = trimmed.rfind(']') {
        if first_bracket < last_bracket {
            trimmed[first_bracket + 1..last_bracket].trim()
        } else {
            trimmed
        }
    } else {
        trimmed
    }
}
