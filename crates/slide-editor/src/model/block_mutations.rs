//! Pure Typst source-splicing mutations and data parsers for structured WYSIWYG blocks
//! (tables, grids/columns, callouts, boxes, charts, title slides, and media).

use crate::model::typst_utils::extract_arg_str;
use crate::model::typst_utils::extract_bracket_contents;
use crate::model::typst_utils::extract_bracket_spans;
use crate::model::typst_utils::extract_inner_content_block;
use crate::model::typst_utils::extract_named_string;
use crate::model::typst_utils::is_named_arg;
use crate::model::typst_utils::split_args;
use std::ops::Range;

/// Extract cells from `#table(...)` arguments
#[must_use]
pub fn extract_table_cells(args: &str) -> Vec<&str> {
    let bracketed = extract_bracket_contents(args);
    if !bracketed.is_empty() {
        return bracketed;
    }

    let mut cells = Vec::new();
    let inner = args
        .trim()
        .trim_start_matches('(')
        .trim_end_matches(')')
        .trim();
    for part in split_args(inner) {
        let part = part.trim();
        if part.is_empty() || is_named_arg(part) {
            continue;
        }
        let clean = part.trim_matches('"').trim_matches('\'').trim();
        if !clean.is_empty() {
            cells.push(clean);
        }
    }
    cells
}

/// Top-level column item parsed from `#cols(...)` or `#grid(...)`
#[derive(Debug, Clone, PartialEq)]
pub struct GridColItem<'a> {
    pub raw: &'a str,
    pub display_text: &'a str,
    pub range_in_raw: Range<usize>,
    pub portion: u16,
}

/// Extract top-level column items from `#cols(...)` or `#grid(...)`
#[must_use]
pub fn extract_column_items<'a>(raw: &'a str) -> Vec<GridColItem<'a>> {
    let mut items = Vec::new();
    let trimmed = raw.trim();
    let raw_offset = raw.find(trimmed).unwrap_or(0);

    // 1. Find the primary function call parentheses if present
    let open_paren = trimmed.find('(');
    let close_paren = if let Some(open) = open_paren {
        let mut depth = 0usize;
        let mut found = None;
        for (idx, c) in trimmed[open..].char_indices() {
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
                if depth == 0 {
                    found = Some(open + idx);
                    break;
                }
            }
        }
        found
    } else {
        None
    };

    // 2. Extract column ratios if present (e.g. ratio: (1fr, 2fr, 1fr) or columns: (1fr, 1fr, 1fr))
    let mut portions: Vec<u16> = Vec::new();
    if let (Some(open), Some(close)) = (open_paren, close_paren) {
        let inner_call = &trimmed[open + 1..close];
        for key in &["ratio:", "columns:"] {
            if let Some(pos) = inner_call.find(key) {
                let after = &inner_call[pos + key.len()..].trim_start();
                if after.starts_with('(')
                    && let Some(end) = after.find(')')
                {
                    for part in after[1..end].split(',') {
                        let p_trimmed = part.trim();
                        if let Some(first_non_digit) = p_trimmed.find(|c: char| !c.is_ascii_digit())
                            && let Ok(val) = p_trimmed[..first_non_digit].parse::<u16>()
                        {
                            portions.push(val.max(1));
                            continue;
                        }
                        if !p_trimmed.is_empty() {
                            portions.push(1);
                        }
                    }
                    if !portions.is_empty() {
                        break;
                    }
                }
            }
        }
    }

    // 3. Check if trailing content blocks follow the closing parenthesis:
    // e.g. #cols(2)[\n Left\n][\n Right\n] or #cols()[...][...]
    if let Some(close) = close_paren {
        let after_call = &trimmed[close + 1..];
        if after_call.trim_start().starts_with('[') {
            let offset_in_trimmed = close + 1;
            let spans = extract_bracket_spans(after_call);
            for (col_idx, span) in spans.into_iter().enumerate() {
                let abs_start = raw_offset + offset_in_trimmed + span.start;
                let abs_end = raw_offset + offset_in_trimmed + span.end;
                let item_raw = &raw[abs_start..abs_end];
                let display_text = if item_raw.starts_with('[')
                    && item_raw.ends_with(']')
                    && item_raw.len() >= 2
                {
                    item_raw[1..item_raw.len() - 1].trim()
                } else {
                    item_raw.trim()
                };
                let portion = portions.get(col_idx).copied().unwrap_or(1);
                items.push(GridColItem {
                    raw: item_raw,
                    display_text,
                    range_in_raw: abs_start..abs_end,
                    portion,
                });
            }
            if !items.is_empty() {
                return items;
            }
        }
    }

    // 4. Otherwise, the column blocks are arguments inside the parentheses
    let (arg_start, arg_end) = if let (Some(open), Some(close)) = (open_paren, close_paren) {
        (open + 1, close)
    } else if let Some(last_paren) = trimmed.rfind(')') {
        if let Some(open) = open_paren {
            (open + 1, last_paren)
        } else {
            (0, trimmed.len())
        }
    } else {
        (0, trimmed.len())
    };

    let inner = &trimmed[arg_start..arg_end];
    let abs_base = raw_offset + arg_start;

    let mut depth_paren = 0usize;
    let mut depth_bracket = 0usize;
    let mut depth_brace = 0usize;
    let mut in_quote = false;
    let mut escape = false;
    let mut start = 0usize;

    let mut raw_args = Vec::new();

    for (byte_idx, c) in inner.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if c == '\\' {
            escape = true;
            continue;
        }
        if c == '"' {
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }

        match c {
            | '(' => depth_paren = depth_paren.saturating_add(1),
            | ')' => depth_paren = depth_paren.saturating_sub(1),
            | '[' => depth_bracket = depth_bracket.saturating_add(1),
            | ']' => depth_bracket = depth_bracket.saturating_sub(1),
            | '{' => depth_brace = depth_brace.saturating_add(1),
            | '}' => depth_brace = depth_brace.saturating_sub(1),
            | ',' if depth_paren == 0 && depth_bracket == 0 && depth_brace == 0 => {
                let slice = &inner[start..byte_idx];
                raw_args.push((abs_base + start, abs_base + byte_idx, slice));
                start = byte_idx + 1;
            },
            | _ => {},
        }
    }

    if start < inner.len() {
        let slice = &inner[start..];
        raw_args.push((abs_base + start, abs_base + inner.len(), slice));
    }

    let mut col_idx = 0usize;
    for (abs_start, abs_end, arg_str) in raw_args {
        let trimmed_arg = arg_str.trim();
        if trimmed_arg.is_empty()
            || is_named_arg(trimmed_arg)
            || trimmed_arg.parse::<usize>().is_ok()
        {
            continue;
        }

        let leading_spaces = arg_str.len() - arg_str.trim_start().len();
        let trailing_spaces = arg_str.len() - arg_str.trim_end().len();
        let real_start = abs_start + leading_spaces;
        let real_end = abs_end.saturating_sub(trailing_spaces);

        let portion = portions.get(col_idx).copied().unwrap_or(1);

        let display_text: &'a str =
            if trimmed_arg.starts_with('[') && trimmed_arg.ends_with(']') && trimmed_arg.len() >= 2
            {
                trimmed_arg[1..trimmed_arg.len() - 1].trim()
            } else if let Some(bracket_start) = trimmed_arg.find('[')
                && let Some(bracket_end) = trimmed_arg.rfind(']')
                && bracket_start < bracket_end
            {
                trimmed_arg[bracket_start + 1..bracket_end].trim()
            } else {
                trimmed_arg
            };

        items.push(GridColItem {
            raw: trimmed_arg,
            display_text,
            range_in_raw: real_start..real_end,
            portion,
        });

        col_idx += 1;
    }

    if items.is_empty() {
        let spans = extract_bracket_spans(raw);
        for (idx, span) in spans.into_iter().enumerate() {
            let item_raw = &raw[span.clone()];
            let display_text =
                if item_raw.starts_with('[') && item_raw.ends_with(']') && item_raw.len() >= 2 {
                    item_raw[1..item_raw.len() - 1].trim()
                } else {
                    item_raw.trim()
                };
            let portion = portions.get(idx).copied().unwrap_or(1);
            items.push(GridColItem {
                raw: item_raw,
                display_text,
                range_in_raw: span,
                portion,
            });
        }
    }

    items
}

/// Parse column count from arguments (e.g. `columns: 3`, `ratio: (1fr, 1fr, 1fr)`, or positional count)
#[must_use]
pub fn parse_column_count(args: &str) -> usize {
    if let Some(col_idx) = args.find("columns:") {
        let after = &args[col_idx + 8..].trim_start();
        if after.starts_with('(') {
            if let Some(end_paren) = after.find(')') {
                let inner = &after[1..end_paren];
                let count = inner.split(',').filter(|s| !s.trim().is_empty()).count();
                if count > 0 {
                    return count;
                }
            }
        } else if let Some(first_non_digit) = after.find(|c: char| !c.is_ascii_digit()) {
            if let Ok(n) = after[..first_non_digit].trim().parse::<usize>()
                && n > 0
            {
                return n;
            }
        } else if let Ok(n) = after.parse::<usize>()
            && n > 0
        {
            return n;
        }
    }

    if let Some(ratio_idx) = args.find("ratio:") {
        let after = &args[ratio_idx + 6..].trim_start();
        if after.starts_with('(')
            && let Some(end_paren) = after.find(')')
        {
            let inner = &after[1..end_paren];
            let count = inner.split(',').filter(|s| !s.trim().is_empty()).count();
            if count > 0 {
                return count;
            }
        }
    }

    let trimmed = args.trim_start();
    let search_str = if let Some(open) = trimmed.find('(') {
        trimmed[open + 1..].trim_start()
    } else {
        trimmed
    };
    if let Some(digit_len) = search_str.find(|c: char| !c.is_ascii_digit()) {
        if digit_len > 0
            && let Ok(n) = search_str[..digit_len].parse::<usize>()
            && n > 0
            && (search_str[digit_len..].starts_with(',')
                || search_str[digit_len..].starts_with(')')
                || search_str[digit_len..].trim_start().starts_with('[')
                || search_str[digit_len..].is_empty())
        {
            return n;
        }
    } else if let Ok(n) = search_str.parse::<usize>()
        && n > 0
    {
        return n;
    }

    let items = extract_column_items(args);
    if !items.is_empty() {
        return items.len();
    }

    2
}

/// Add an empty row of cells to `#table(...)`
#[must_use]
pub fn add_row_to_table(
    raw: &str,
    cols: usize,
) -> String {
    if let Some(last_paren) = raw.rfind(')') {
        let new_cells = (0..cols.max(1))
            .map(|_| "[ ]")
            .collect::<Vec<_>>()
            .join(", ");
        let (before, after) = raw.split_at(last_paren);
        let separator = if before.trim_end().ends_with(',') {
            "\n  "
        } else {
            ",\n  "
        };
        format!("{before}{separator}{new_cells}\n{after}")
    } else {
        format!("{raw}\n  [ ], [ ]")
    }
}

/// Add a column to `#table(...)`
#[must_use]
pub fn add_col_to_table(
    raw: &str,
    current_cols: usize,
) -> String {
    let mut updated = raw.to_string();
    let new_cols = current_cols + 1;

    if let Some(col_pos) = updated.find("columns:") {
        let after = &updated[col_pos + 8..];
        let leading_spaces = after.len() - after.trim_start().len();
        let val_start = col_pos + 8 + leading_spaces;
        if updated[val_start..].starts_with('(') {
            if let Some(end_paren) = updated[val_start..].find(')') {
                let paren_pos = val_start + end_paren;
                updated.insert_str(paren_pos, ", 1fr");
            }
        } else if let Some(digit_end) = updated[val_start..].find(|c: char| !c.is_ascii_digit())
            && updated[val_start..val_start + digit_end]
                .parse::<usize>()
                .is_ok()
        {
            updated.replace_range(val_start..val_start + digit_end, &new_cols.to_string());
        }
    }

    if let Some(last_paren) = updated.rfind(')') {
        let (before, after) = updated.split_at(last_paren);
        let separator = if before.trim_end().ends_with(',') {
            "\n  "
        } else {
            ",\n  "
        };
        format!("{before}{separator}[ ]\n{after}")
    } else {
        updated
    }
}

/// Find byte ranges of each table cell inside `#table(...)`
#[must_use]
pub fn extract_table_cell_spans(raw: &str) -> Vec<Range<usize>> {
    let bracketed = extract_bracket_spans(raw);
    if !bracketed.is_empty() {
        return bracketed;
    }

    let mut spans = Vec::new();
    let Some(first_paren) = raw.find('(') else {
        return spans;
    };
    let Some(last_paren) = raw.rfind(')') else {
        return spans;
    };
    if first_paren >= last_paren {
        return spans;
    }

    let inner = &raw[first_paren + 1..last_paren];
    let offset = first_paren + 1;

    let mut depth_paren = 0usize;
    let mut depth_bracket = 0usize;
    let mut arg_start = None;

    for (byte_idx, c) in inner.char_indices() {
        if arg_start.is_none() && !c.is_whitespace() && c != ',' {
            arg_start = Some(byte_idx);
        }

        match c {
            | '(' => depth_paren += 1,
            | ')' => depth_paren = depth_paren.saturating_sub(1),
            | '[' => depth_bracket += 1,
            | ']' => depth_bracket = depth_bracket.saturating_sub(1),
            | ',' if depth_paren == 0 && depth_bracket == 0 => {
                if let Some(start) = arg_start {
                    let candidate = inner[start..byte_idx].trim();
                    if !candidate.is_empty() && !is_named_arg(candidate) {
                        let rel_start = start
                            + (inner[start..byte_idx].len()
                                - inner[start..byte_idx].trim_start().len());
                        let rel_end = start + inner[start..byte_idx].trim_end().len();
                        spans.push((offset + rel_start)..(offset + rel_end));
                    }
                    arg_start = None;
                }
            },
            | _ => {},
        }
    }

    if let Some(start) = arg_start {
        let candidate = inner[start..].trim();
        if !candidate.is_empty() && !is_named_arg(candidate) {
            let rel_start = start + (inner[start..].len() - inner[start..].trim_start().len());
            let rel_end = start + inner[start..].trim_end().len();
            spans.push((offset + rel_start)..(offset + rel_end));
        }
    }

    spans
}

/// Update a table cell at `cell_idx` with `new_text`
#[must_use]
pub fn update_table_cell(
    raw: &str,
    cell_idx: usize,
    new_text: &str,
) -> String {
    let spans = extract_table_cell_spans(raw);
    if let Some(span) = spans.get(cell_idx) {
        let mut res = raw.to_string();
        res.replace_range(span.clone(), &format!("[{new_text}]"));
        res
    } else {
        raw.to_string()
    }
}

/// Delete the last row of `#table(...)`
#[must_use]
pub fn delete_row_from_table(
    raw: &str,
    cols: usize,
) -> String {
    let spans = extract_table_cell_spans(raw);
    let n = spans.len();
    let to_remove = cols.max(1);
    if n <= to_remove {
        return raw.to_string();
    }

    let first_remove = &spans[n - to_remove];
    let last_remove = &spans[n - 1];

    let before = &raw[..first_remove.start];
    let trim_start = before.rfind(',').unwrap_or(first_remove.start);

    let mut res = raw.to_string();
    res.replace_range(trim_start..last_remove.end, "");
    res
}

/// Delete a column from `#table(...)`
#[must_use]
pub fn delete_col_from_table(
    raw: &str,
    current_cols: usize,
) -> String {
    if current_cols <= 1 {
        return raw.to_string();
    }
    let mut updated = raw.to_string();

    let new_cols = current_cols - 1;
    if let Some(col_pos) = updated.find("columns:") {
        let after = &updated[col_pos + 8..];
        let leading_spaces = after.len() - after.trim_start().len();
        let val_start = col_pos + 8 + leading_spaces;
        if updated[val_start..].starts_with('(') {
            if let Some(last_comma) = updated[val_start..].rfind(',')
                && let Some(end_paren) = updated[val_start + last_comma..].find(')')
            {
                let range_to_del = (val_start + last_comma)..(val_start + last_comma + end_paren);
                updated.replace_range(range_to_del, "");
            }
        } else if let Some(digit_end) = updated[val_start..].find(|c: char| !c.is_ascii_digit())
            && updated[val_start..val_start + digit_end]
                .parse::<usize>()
                .is_ok()
        {
            updated.replace_range(val_start..val_start + digit_end, &new_cols.to_string());
        }
    }

    let spans = extract_table_cell_spans(&updated);
    let mut indices_to_remove = Vec::new();
    let mut r = 0;
    while (r + 1) * current_cols <= spans.len() {
        indices_to_remove.push((r + 1) * current_cols - 1);
        r += 1;
    }
    for &idx in indices_to_remove.iter().rev() {
        let spans_now = extract_table_cell_spans(&updated);
        if let Some(span) = spans_now.get(idx) {
            let before = &updated[..span.start];
            let trim_start = before.rfind(',').unwrap_or(span.start);
            updated.replace_range(trim_start..span.end, "");
        }
    }

    updated
}

/// Update column content in `#grid(...)` or `#cols(...)`
#[must_use]
pub fn update_grid_col(
    raw: &str,
    col_idx: usize,
    new_text: &str,
) -> String {
    let col_items = extract_column_items(raw);
    if let Some(item) = col_items.get(col_idx) {
        let mut res = raw.to_string();
        let replacement: String = if item.raw.starts_with("callout") {
            if let Some(start) = item.raw.find('[')
                && let Some(end) = item.raw.rfind(']')
                && start < end
            {
                let mut c_raw = item.raw.to_string();
                c_raw.replace_range((start + 1)..end, &format!("\n  {new_text}\n"));
                c_raw
            } else {
                format!("[\n  {new_text}\n]")
            }
        } else {
            format!("[\n  {new_text}\n]")
        };
        res.replace_range(item.range_in_raw.clone(), &replacement);
        res
    } else {
        let spans = extract_bracket_spans(raw);
        if let Some(span) = spans.get(col_idx) {
            let mut res = raw.to_string();
            res.replace_range(span.clone(), &format!("[\n  {new_text}\n]"));
            res
        } else {
            raw.to_string()
        }
    }
}

/// Delete a column from `#grid(...)` or `#cols(...)`
#[must_use]
pub fn grid_delete_col(
    raw: &str,
    col_idx: usize,
) -> String {
    let col_items = extract_column_items(raw);
    if col_items.len() <= 1 || col_idx >= col_items.len() {
        return raw.to_string();
    }

    let mut updated = raw.to_string();

    if let Some(pos) = updated.find("ratio:") {
        let after_idx = pos + 6;
        let after = &updated[after_idx..];
        let leading_spaces = after.len() - after.trim_start().len();
        let val_start = after_idx + leading_spaces;
        if updated[val_start..].starts_with('(')
            && let Some(end_paren) = updated[val_start..].find(')')
        {
            let inner = &updated[val_start + 1..val_start + end_paren];
            let parts: Vec<&str> = inner.split(',').collect();
            if parts.len() > 1 && col_idx < parts.len() {
                let mut new_parts = parts;
                new_parts.remove(col_idx);
                let new_inner = new_parts.join(",");
                let range_to_replace = (val_start + 1)..(val_start + end_paren);
                updated.replace_range(range_to_replace, &new_inner);
            }
        }
    }

    if let Some(col_pos) = updated.find("columns:") {
        let after = &updated[col_pos + 8..];
        let leading_spaces = after.len() - after.trim_start().len();
        let val_start = col_pos + 8 + leading_spaces;
        if updated[val_start..].starts_with('(')
            && let Some(end_paren) = updated[val_start..].find(')')
        {
            let inner = &updated[val_start + 1..val_start + end_paren];
            let parts: Vec<&str> = inner.split(',').collect();
            if parts.len() > 1 && col_idx < parts.len() {
                let mut new_parts = parts;
                new_parts.remove(col_idx);
                let new_inner = new_parts.join(",");
                let range_to_replace = (val_start + 1)..(val_start + end_paren);
                updated.replace_range(range_to_replace, &new_inner);
            }
        } else if let Some(digit_end) = updated[val_start..].find(|c: char| !c.is_ascii_digit())
            && let Ok(n) = updated[val_start..val_start + digit_end].parse::<usize>()
            && n > 1
        {
            let new_n = n - 1;
            updated.replace_range(val_start..val_start + digit_end, &new_n.to_string());
        }
    }

    if let Some(pos) = updated.find("cols(") {
        let after_idx = pos + 5;
        let after = &updated[after_idx..];
        let leading_spaces = after.len() - after.trim_start().len();
        let val_start = after_idx + leading_spaces;
        if let Some(digit_end) = updated[val_start..].find(|c: char| !c.is_ascii_digit())
            && digit_end > 0
            && let Ok(n) = updated[val_start..val_start + digit_end].parse::<usize>()
            && n > 1
        {
            let new_n = n - 1;
            updated.replace_range(val_start..val_start + digit_end, &new_n.to_string());
        }
    }

    let re_items = extract_column_items(&updated);
    if let Some(target) = re_items.get(col_idx) {
        let span = &target.range_in_raw;
        let before = &updated[..span.start];
        let before_trimmed = before.trim_end();
        if before_trimmed.ends_with(',') {
            let comma_idx = before_trimmed.len() - 1;
            updated.replace_range(comma_idx..span.end, "");
        } else {
            let after = &updated[span.end..];
            let after_trimmed = after.trim_start();
            if after_trimmed.starts_with(',') {
                let comma_offset = after.len() - after_trimmed.len();
                updated.replace_range(span.start..(span.end + comma_offset + 1), "");
            } else {
                updated.replace_range(span.start..span.end, "");
            }
        }
    }

    updated
}

/// Add a column to `#grid(...)` or `#cols(...)`
#[must_use]
pub fn add_col_to_grid(raw: &str) -> String {
    let mut updated = raw.to_string();

    if let Some(pos) = updated.find("ratio:") {
        let after_idx = pos + 6;
        let after = &updated[after_idx..];
        let leading_spaces = after.len() - after.trim_start().len();
        let val_start = after_idx + leading_spaces;
        if updated[val_start..].starts_with('(')
            && let Some(end_paren) = updated[val_start..].find(')')
        {
            let paren_pos = val_start + end_paren;
            let prefix = if updated[val_start..paren_pos].trim_end().ends_with(',') {
                " 1fr"
            } else {
                ", 1fr"
            };
            updated.insert_str(paren_pos, prefix);
        }
    }

    if let Some(col_pos) = updated.find("columns:") {
        let after = &updated[col_pos + 8..];
        let leading_spaces = after.len() - after.trim_start().len();
        let val_start = col_pos + 8 + leading_spaces;
        if updated[val_start..].starts_with('(') {
            if let Some(end_paren) = updated[val_start..].find(')') {
                let paren_pos = val_start + end_paren;
                let prefix = if updated[val_start..paren_pos].trim_end().ends_with(',') {
                    " 1fr"
                } else {
                    ", 1fr"
                };
                updated.insert_str(paren_pos, prefix);
            }
        } else if let Some(digit_end) = updated[val_start..].find(|c: char| !c.is_ascii_digit())
            && let Ok(n) = updated[val_start..val_start + digit_end].parse::<usize>()
        {
            let new_n = n + 1;
            updated.replace_range(val_start..val_start + digit_end, &new_n.to_string());
        }
    }

    if let Some(pos) = updated.find("cols(") {
        let after_idx = pos + 5;
        let after = &updated[after_idx..];
        let leading_spaces = after.len() - after.trim_start().len();
        let val_start = after_idx + leading_spaces;
        if let Some(digit_end) = updated[val_start..].find(|c: char| !c.is_ascii_digit())
            && digit_end > 0
            && let Ok(n) = updated[val_start..val_start + digit_end].parse::<usize>()
        {
            let new_n = n + 1;
            updated.replace_range(val_start..val_start + digit_end, &new_n.to_string());
        }
    }

    let has_trailing_brackets = if let Some(open) = updated.find('(') {
        let mut depth = 0usize;
        let mut first_close = None;
        for (idx, c) in updated[open..].char_indices() {
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
                if depth == 0 {
                    first_close = Some(open + idx);
                    break;
                }
            }
        }
        if let Some(close) = first_close {
            updated[close + 1..].trim_start().starts_with('[')
        } else {
            false
        }
    } else {
        false
    };

    if has_trailing_brackets {
        format!("{updated}[\n  *New Column*\n  Content here\n]")
    } else if let Some(last_paren) = updated.rfind(')') {
        let (before, after) = updated.split_at(last_paren);
        let separator = if before.trim_end().ends_with(',') {
            "\n  "
        } else {
            ",\n  "
        };
        format!("{before}{separator}[\n    *New Column*\n    Content here\n  ]\n{after}")
    } else {
        format!("{updated}\n[\n  *New Column*\n  Content here\n]")
    }
}

/// Switch callout kind (e.g. #note -> #tip)
#[must_use]
pub fn switch_callout_kind(
    raw: &str,
    old_callee: &str,
    new_callee: &str,
) -> String {
    let target = format!("#{old_callee}");
    if let Some(pos) = raw.find(&target) {
        let mut res = raw.to_string();
        res.replace_range(pos..pos + target.len(), &format!("#{new_callee}"));
        res
    } else {
        raw.to_string()
    }
}

/// Add data point to `#chart(...)`
#[must_use]
pub fn add_data_point_to_chart(raw: &str) -> String {
    if let Some(last_paren) = raw.rfind(')') {
        let (before, after) = raw.split_at(last_paren);
        let separator = if before.trim_end().ends_with(',') {
            "\n  "
        } else {
            ",\n  "
        };
        format!("{before}{separator}(\"New\", 50)\n{after}")
    } else {
        format!("{raw}, (\"New\", 50)")
    }
}

/// Switch chart kind
#[must_use]
pub fn switch_chart_kind(
    raw: &str,
    new_macro: &str,
) -> String {
    for candidate in &["#chart-bar", "#chart-pie", "#chart-line", "#chart", "#plot"] {
        if let Some(pos) = raw.find(candidate) {
            let mut res = raw.to_string();
            res.replace_range(pos..pos + candidate.len(), new_macro);
            return res;
        }
    }
    raw.to_string()
}

/// Update chart title
#[must_use]
pub fn update_chart_title(
    raw: &str,
    new_title: &str,
) -> String {
    if let Some(title_pos) = raw.find("title:") {
        let after = &raw[title_pos + 6..];
        let leading = after.len() - after.trim_start().len();
        let val_start = title_pos + 6 + leading;
        if let Some(stripped) = raw[val_start..].strip_prefix('"')
            && let Some(end_quote) = stripped.find('"')
        {
            let mut res = raw.to_string();
            res.replace_range(
                val_start..val_start + end_quote + 2,
                &format!("\"{new_title}\""),
            );
            return res;
        }
    } else if let Some(first_paren) = raw.find('(') {
        let mut res = raw.to_string();
        res.insert_str(first_paren + 1, &format!("title: \"{new_title}\", "));
        return res;
    }
    raw.to_string()
}

/// Find the byte spans of data tuple items in `#chart(...)`, e.g. `("Label", 50)`
#[must_use]
pub fn extract_chart_item_spans(raw: &str) -> Vec<(Range<usize>, Range<usize>, Range<usize>)> {
    let mut spans = Vec::new();
    let Some(first_paren) = raw.find('(') else {
        return spans;
    };
    let Some(last_paren) = raw.rfind(')') else {
        return spans;
    };
    if first_paren >= last_paren {
        return spans;
    }

    let inner = &raw[first_paren + 1..last_paren];
    let offset = first_paren + 1;

    let mut cursor = 0;
    while let Some(start_paren) = inner[cursor..].find('(') {
        let abs_start = cursor + start_paren;
        if let Some(end_paren) = inner[abs_start..].find(')') {
            let abs_end = abs_start + end_paren;
            let tuple_content = &inner[abs_start + 1..abs_end];
            if let Some((lbl_part, val_part)) = tuple_content.split_once(',')
                && !is_named_arg(lbl_part)
            {
                let full_span = (offset + abs_start)..(offset + abs_end + 1);

                let lbl_trim_start = lbl_part.len() - lbl_part.trim_start().len();
                let lbl_len = lbl_part.trim().len();
                let lbl_abs_start = offset + abs_start + 1 + lbl_trim_start;
                let lbl_span = lbl_abs_start..(lbl_abs_start + lbl_len);

                let val_offset = abs_start + 1 + lbl_part.len() + 1;
                let val_trim_start = val_part.len() - val_part.trim_start().len();
                let val_len = val_part.trim().len();
                let val_abs_start = offset + val_offset + val_trim_start;
                let val_span = val_abs_start..(val_abs_start + val_len);

                spans.push((full_span, lbl_span, val_span));
            }
            cursor = abs_end + 1;
        } else {
            break;
        }
    }
    spans
}

/// Update chart item label
#[must_use]
pub fn update_chart_item_label(
    raw: &str,
    item_idx: usize,
    new_label: &str,
) -> String {
    let spans = extract_chart_item_spans(raw);
    if let Some((_, lbl_span, _)) = spans.get(item_idx) {
        let mut res = raw.to_string();
        res.replace_range(lbl_span.clone(), &format!("\"{new_label}\""));
        res
    } else {
        raw.to_string()
    }
}

/// Update chart item value
#[must_use]
pub fn update_chart_item_value(
    raw: &str,
    item_idx: usize,
    new_val: f32,
) -> String {
    let spans = extract_chart_item_spans(raw);
    if let Some((_, _, val_span)) = spans.get(item_idx) {
        let mut res = raw.to_string();
        res.replace_range(val_span.clone(), &format!("{new_val}"));
        res
    } else {
        raw.to_string()
    }
}

/// Delete chart item
#[must_use]
pub fn chart_delete_item(
    raw: &str,
    item_idx: usize,
) -> String {
    let spans = extract_chart_item_spans(raw);
    if spans.len() <= 1 || item_idx >= spans.len() {
        return raw.to_string();
    }
    if let Some((full_span, _, _)) = spans.get(item_idx) {
        let before = &raw[..full_span.start];
        let trim_start = before.rfind(',').unwrap_or(full_span.start);
        let mut res = raw.to_string();
        res.replace_range(trim_start..full_span.end, "");
        res
    } else {
        raw.to_string()
    }
}

/// Update callout title
#[must_use]
pub fn update_callout_title(
    raw: &str,
    new_title: &str,
) -> String {
    if let Some(pos) = raw.find("title:") {
        let after = &raw[pos + 6..];
        let leading = after.len() - after.trim_start().len();
        let val_start = pos + 6 + leading;
        if let Some(stripped) = raw[val_start..].strip_prefix('"')
            && let Some(end_quote) = stripped.find('"')
        {
            let mut res = raw.to_string();
            res.replace_range(
                val_start..val_start + end_quote + 2,
                &format!("\"{new_title}\""),
            );
            return res;
        } else if let Some(stripped) = raw[val_start..].strip_prefix('[')
            && let Some(end_bracket) = stripped.find(']')
        {
            let mut res = raw.to_string();
            res.replace_range(
                val_start..val_start + end_bracket + 2,
                &format!("\"{new_title}\""),
            );
            return res;
        }
    } else if let Some(first_paren) = raw.find('(') {
        let mut res = raw.to_string();
        res.insert_str(first_paren + 1, &format!("title: \"{new_title}\", "));
        return res;
    } else if let Some(bracket_pos) = raw.find('[') {
        let mut res = raw.to_string();
        res.insert_str(bracket_pos, &format!("(title: \"{new_title}\")"));
        return res;
    }
    raw.to_string()
}

/// Update callout body
#[must_use]
pub fn update_callout_body(
    raw: &str,
    new_body: &str,
) -> String {
    if let Some(open) = raw.find('(') {
        let mut depth = 0usize;
        let mut close_paren = None;
        let mut in_str = false;
        let mut esc = false;
        for (idx, c) in raw[open..].char_indices() {
            if esc {
                esc = false;
                continue;
            }
            if c == '\\' {
                esc = true;
                continue;
            }
            if c == '"' {
                in_str = !in_str;
                continue;
            }
            if in_str {
                continue;
            }
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
                if depth == 0 {
                    close_paren = Some(open + idx);
                    break;
                }
            }
        }
        if let Some(cp) = close_paren {
            let after_offset = cp + 1;
            let spans = extract_bracket_spans(&raw[after_offset..]);
            if let Some(first) = spans.first() {
                let abs_span = (after_offset + first.start)..(after_offset + first.end);
                let mut res = raw.to_string();
                res.replace_range(abs_span, &format!("[\n  {new_body}\n]"));
                return res;
            }
        }
    }

    let spans = extract_bracket_spans(raw);
    if let Some(first) = spans.first() {
        let mut res = raw.to_string();
        res.replace_range(first.clone(), &format!("[\n  {new_body}\n]"));
        res
    } else {
        format!("{raw}[\n  {new_body}\n]")
    }
}

/// Update box content
#[must_use]
pub fn update_box_content(
    raw: &str,
    new_content: &str,
) -> String {
    let spans = extract_bracket_spans(raw);
    if let Some(first) = spans.first() {
        let mut res = raw.to_string();
        res.replace_range(first.clone(), &format!("[\n  {new_content}\n]"));
        res
    } else {
        raw.to_string()
    }
}

/// Parsed data for callouts
#[derive(Debug, Clone)]
pub struct CalloutData<'a> {
    pub kind: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    pub attribution: Option<&'a str>,
    pub stroke_color: Option<&'a str>,
}

#[must_use]
pub fn parse_callout_data<'a>(
    callee: &'a str,
    args: &'a str,
) -> CalloutData<'a> {
    let title = extract_named_string(args, "title").unwrap_or("");
    let attribution =
        extract_named_string(args, "attribution").or_else(|| extract_named_string(args, "author"));
    let stroke_color = extract_named_string(args, "stroke-color")
        .or_else(|| extract_named_string(args, "stroke"))
        .or_else(|| extract_named_string(args, "color"))
        .or_else(|| {
            if let Some(pos) = args.find("stroke-color:") {
                let after = args[pos + 13..].trim_start();
                let mut depth = 0usize;
                let mut in_str = false;
                let mut esc = false;
                let mut end_pos = after.len();
                for (i, c) in after.char_indices() {
                    if esc {
                        esc = false;
                        continue;
                    }
                    if c == '\\' {
                        esc = true;
                        continue;
                    }
                    if c == '"' {
                        in_str = !in_str;
                        continue;
                    }
                    if in_str {
                        continue;
                    }
                    if c == '(' {
                        depth += 1;
                    } else if c == ')' {
                        if depth == 0 {
                            end_pos = i;
                            break;
                        }
                        depth -= 1;
                    } else if (c == ',' || c == '\n') && depth == 0 {
                        end_pos = i;
                        break;
                    }
                }
                let val = after[..end_pos].trim();
                if !val.is_empty() {
                    Some(val)
                } else {
                    None
                }
            } else {
                None
            }
        });

    let body = if let Some(open) = args.find('(') {
        let mut depth = 0usize;
        let mut close_paren = None;
        let mut in_str = false;
        let mut esc = false;
        for (idx, c) in args[open..].char_indices() {
            if esc {
                esc = false;
                continue;
            }
            if c == '\\' {
                esc = true;
                continue;
            }
            if c == '"' {
                in_str = !in_str;
                continue;
            }
            if in_str {
                continue;
            }
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
                if depth == 0 {
                    close_paren = Some(open + idx);
                    break;
                }
            }
        }
        if let Some(cp) = close_paren {
            let after = args[cp + 1..].trim_start();
            if after.starts_with('[') {
                extract_inner_content_block(after)
            } else {
                let bracketed = extract_bracket_contents(args);
                bracketed
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| args[open + 1..cp].trim())
            }
        } else {
            let bracketed = extract_bracket_contents(args);
            bracketed.into_iter().next().unwrap_or_else(|| {
                args.trim()
                    .trim_start_matches('(')
                    .trim_end_matches(')')
                    .trim()
            })
        }
    } else {
        let bracketed = extract_bracket_contents(args);
        bracketed.into_iter().next().unwrap_or_else(|| {
            args.trim()
                .trim_start_matches('(')
                .trim_end_matches(')')
                .trim()
        })
    };

    CalloutData {
        kind: callee,
        title,
        body,
        attribution,
        stroke_color,
    }
}

/// Parsed data for charts
#[derive(Debug, Clone)]
pub struct ChartData<'a> {
    pub title: &'a str,
    pub items: Vec<(&'a str, f32)>,
}

#[must_use]
pub fn parse_chart_data<'a>(args: &'a str) -> ChartData<'a> {
    let title = extract_named_string(args, "title").unwrap_or("Data Chart");

    let mut items = Vec::new();
    let trimmed = args.trim();
    let inner_content = if trimmed.starts_with('(') && trimmed.ends_with(')') {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    if let Some(cat_pos) = inner_content.find("categories:") {
        let after_cat = &inner_content[cat_pos + 11..];
        if let Some(open_p) = after_cat.find('(')
            && let Some(close_p) = after_cat[open_p..].find(')')
        {
            let cats_str = &after_cat[open_p + 1..open_p + close_p];
            let cats: Vec<&str> = cats_str
                .split(',')
                .map(|s| s.trim().trim_matches('"').trim_matches('\'').trim())
                .filter(|s| !s.is_empty())
                .collect();

            if let Some(val_pos) = inner_content.find("values:") {
                let after_val = &inner_content[val_pos + 7..];
                if let Some(v_open) = after_val.find('(')
                    && let Some(v_close) = after_val[v_open..].find(')')
                {
                    let vals_str = &after_val[v_open + 1..v_open + v_close];
                    let vals: Vec<f32> = vals_str
                        .split(',')
                        .filter_map(|s| {
                            let clean = s
                                .trim()
                                .trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
                            clean.parse::<f32>().ok()
                        })
                        .collect();

                    for (c, v) in cats.into_iter().zip(vals) {
                        items.push((c, v));
                    }
                }
            }
        }
    }

    if items.is_empty() {
        let mut cursor = 0;
        while let Some(start_paren) = inner_content[cursor..].find('(') {
            let abs_start = cursor + start_paren;
            if let Some(end_paren) = inner_content[abs_start..].find(')') {
                let abs_end = abs_start + end_paren;
                let inner = inner_content[abs_start + 1..abs_end].trim();
                if let Some((label_raw, val_raw)) = inner.split_once(',') {
                    let label = label_raw.trim().trim_matches('"').trim_matches('\'').trim();
                    let val_str = val_raw
                        .trim()
                        .trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
                    if let Ok(val) = val_str.parse::<f32>()
                        && !label.is_empty()
                        && !is_named_arg(label_raw)
                    {
                        items.push((label, val));
                    }
                }
                cursor = abs_end + 1;
            } else {
                break;
            }
        }
    }

    if items.is_empty() {
        let parts = split_args(inner_content);
        let non_named: Vec<&str> = parts
            .into_iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && !is_named_arg(s))
            .collect();
        for chunk in non_named.as_chunks::<2>().0 {
            let label = chunk[0]
                .trim_matches('[')
                .trim_matches(']')
                .trim_matches('"')
                .trim_matches('\'')
                .trim();
            let val_str = chunk[1].trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
            if let Ok(val) = val_str.parse::<f32>()
                && !label.is_empty()
            {
                items.push((label, val));
            }
        }
    }

    if items.is_empty() {
        items = vec![("Item A", 40.0), ("Item B", 75.0), ("Item C", 55.0)];
    }

    ChartData { title, items }
}

#[must_use]
pub fn parse_box_data(raw_or_args: &str) -> &str {
    if let Some(first_bracket) = raw_or_args.find('[')
        && let Some(last_bracket) = raw_or_args.rfind(']')
        && first_bracket < last_bracket
    {
        raw_or_args[first_bracket + 1..last_bracket].trim()
    } else {
        let bracketed = extract_bracket_contents(raw_or_args);
        if let Some(first) = bracketed.into_iter().next() {
            first
        } else {
            raw_or_args
                .trim()
                .trim_start_matches('(')
                .trim_end_matches(')')
                .trim()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TitleSlideData {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub date: String,
    pub version: String,
    pub institution: String,
    pub extra_args: Vec<(String, String)>,
    pub body: String,
}

#[must_use]
pub fn parse_title_slide_data(raw: &str) -> TitleSlideData {
    let title = extract_arg_str(raw, "title").unwrap_or_default();
    let subtitle = extract_arg_str(raw, "subtitle").unwrap_or_default();
    let author = extract_arg_str(raw, "author").unwrap_or_default();
    let date = extract_arg_str(raw, "date").unwrap_or_default();
    let version = extract_arg_str(raw, "version").unwrap_or_default();
    let institution = extract_arg_str(raw, "institution")
        .or_else(|| extract_arg_str(raw, "affiliation"))
        .or_else(|| extract_arg_str(raw, "org"))
        .unwrap_or_default();

    let mut extra_args = Vec::new();
    let args_slice = if let Some(first_paren) = raw.find('(')
        && let Some(last_paren) = raw.rfind(')')
        && last_paren > first_paren
    {
        &raw[first_paren + 1..last_paren]
    } else {
        ""
    };

    for part in args_slice.split(',') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once(':') {
            let k = k.trim();
            let v = v.trim().trim_matches('"').trim_matches('\'');
            if !k.is_empty()
                && !matches!(
                    k,
                    "title"
                        | "subtitle"
                        | "author"
                        | "date"
                        | "version"
                        | "institution"
                        | "affiliation"
                        | "org"
                )
            {
                extra_args.push((k.to_string(), v.to_string()));
            }
        }
    }

    let body = if let Some(first_bracket) = raw.find('[')
        && let Some(last_bracket) = raw.rfind(']')
        && last_bracket > first_bracket
    {
        raw[first_bracket + 1..last_bracket].trim().to_string()
    } else {
        String::new()
    };

    TitleSlideData {
        title,
        subtitle,
        author,
        date,
        version,
        institution,
        extra_args,
        body,
    }
}

#[must_use]
pub fn update_title_slide_param(
    raw: &str,
    key: &str,
    new_val: &str,
) -> String {
    let pattern = format!("{key}:");
    if let Some(pos) = raw.find(&pattern) {
        let after_key = pos + pattern.len();
        let rest = &raw[after_key..];
        let trimmed_rest = rest.trim_start();
        let leading_spaces = rest.len() - trimmed_rest.len();
        let val_start = after_key + leading_spaces;

        if let Some(stripped) = trimmed_rest.strip_prefix('"') {
            if let Some(end_quote_idx) = stripped.find('"') {
                let quote_content_start = val_start + 1;
                let quote_content_end = val_start + 1 + end_quote_idx;
                let mut updated = raw.to_string();
                updated.replace_range(quote_content_start..quote_content_end, new_val);
                return updated;
            }
        } else {
            let end_val = trimmed_rest
                .find([',', '\n', ')'])
                .unwrap_or(trimmed_rest.len());
            let val_end = val_start + end_val;
            let mut updated = raw.to_string();
            updated.replace_range(val_start..val_end, &format!("\"{new_val}\""));
            return updated;
        }
    }

    if new_val.trim().is_empty() {
        return raw.to_string();
    }

    if let Some(last_paren) = raw.rfind(')') {
        let before_paren = &raw[..last_paren];
        let after_paren = &raw[last_paren..];

        let mut updated = String::new();
        updated.push_str(before_paren);

        let trimmed_before = before_paren.trim_end();
        let needs_comma = !trimmed_before.ends_with(',') && !trimmed_before.ends_with('(');

        if before_paren.contains('\n') {
            if needs_comma {
                updated.push(',');
            }
            updated.push('\n');
            updated.push_str(&format!("  {key}: \"{new_val}\",\n"));
        } else {
            if needs_comma {
                updated.push_str(", ");
            }
            updated.push_str(&format!("{key}: \"{new_val}\""));
        }
        updated.push_str(after_paren);
        return updated;
    }

    raw.to_string()
}

/// Shared helper to extract first positional string source from media macro args
fn extract_media_source<'a>(
    args: &'a str,
    fallback: &'a str,
) -> &'a str {
    let trimmed = args.trim().trim_start_matches('(').trim_end_matches(')');
    if let Some(s_idx) = trimmed.find('"') {
        let after = &trimmed[s_idx + 1..];
        if let Some(e_idx) = after.find('"') {
            return &after[..e_idx];
        }
        return fallback;
    }
    let first = trimmed
        .split(',')
        .next()
        .unwrap_or(fallback)
        .trim()
        .trim_matches('"')
        .trim_matches('\'');
    if first.is_empty() || is_named_arg(first) {
        fallback
    } else {
        first
    }
}

/// Parsed data for #video(...)
#[derive(Debug, Clone, PartialEq)]
pub struct VideoData<'a> {
    pub source: &'a str,
    pub caption: Option<&'a str>,
    pub duration: Option<&'a str>,
    pub quality: &'a str,
    pub style: &'a str,
    pub width: &'a str,
}

#[must_use]
pub fn parse_video_data<'a>(args: &'a str) -> VideoData<'a> {
    VideoData {
        source: extract_media_source(args, "assets/demo.mp4"),
        caption: extract_named_string(args, "caption"),
        duration: extract_named_string(args, "duration"),
        quality: extract_named_string(args, "quality").unwrap_or("4K 60FPS"),
        style: extract_named_string(args, "style").unwrap_or("glass"),
        width: extract_named_string(args, "width").unwrap_or("90%"),
    }
}

/// Parsed data for #audio(...) and #audio-player(...)
#[derive(Debug, Clone, PartialEq)]
pub struct AudioData<'a> {
    pub source: &'a str,
    pub is_player: bool,
    pub title: &'a str,
    pub artist: &'a str,
    pub autoplay: bool,
    pub loop_playback: bool,
    pub volume: f32,
    pub width: &'a str,
}

#[must_use]
pub fn parse_audio_data<'a>(
    callee: &str,
    args: &'a str,
) -> AudioData<'a> {
    let is_player = callee == "audio-player";
    let autoplay = if let Some(pos) = args.find("autoplay:") {
        args[pos + 9..].trim_start().starts_with("true")
    } else {
        !is_player
    };
    let loop_playback = if let Some(pos) = args.find("loop:") {
        !args[pos + 5..].trim_start().starts_with("false")
    } else {
        true
    };
    let volume = if let Some(pos) = args.find("volume:") {
        let after = args[pos + 7..].trim_start();
        let end = after.find([',', ')', '\n']).unwrap_or(after.len());
        after[..end].trim().parse::<f32>().unwrap_or(0.8)
    } else {
        0.8
    };

    AudioData {
        source: extract_media_source(args, "assets/soundtrack.mp3"),
        is_player,
        title: extract_named_string(args, "title").unwrap_or("Background Music"),
        artist: extract_named_string(args, "artist").unwrap_or("cargo-slide soundtrack"),
        autoplay,
        loop_playback,
        volume,
        width: extract_named_string(args, "width").unwrap_or("100%"),
    }
}
