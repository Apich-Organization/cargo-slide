//! Pure 2D layout transformation operations on Typst slide source.
//!
//! Enables Keynote/Pitch-grade side-by-side column composition, ratio presets,
//! gutter tuning, column swapping, unwrapping, alignment, and slide layout presets.

use crate::model::block_mutations::extract_column_items;
use crate::model::typst_utils::extract_inner_content_block;
use std::ops::Range;

/// 1-click slide layout presets for rapid 2D composition
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPreset {
    TitleHero,
    TwoColumnEven,
    TwoColumnWideLeft,
    TwoColumnWideRight,
    ThreeColumnCards,
    BentoGrid2x2,
    SplitMediaText,
    CenteredFocus,
}

impl LayoutPreset {
    /// All available slide layout presets in display order
    pub const ALL: &'static [Self] = &[
        Self::TitleHero,
        Self::TwoColumnEven,
        Self::TwoColumnWideLeft,
        Self::TwoColumnWideRight,
        Self::ThreeColumnCards,
        Self::BentoGrid2x2,
        Self::SplitMediaText,
        Self::CenteredFocus,
    ];

    /// Short display title for the preset card
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            | Self::TitleHero => "Title Hero",
            | Self::TwoColumnEven => "2-Col 50/50",
            | Self::TwoColumnWideLeft => "2-Col 2:1",
            | Self::TwoColumnWideRight => "2-Col 1:2",
            | Self::ThreeColumnCards => "3-Col Cards",
            | Self::BentoGrid2x2 => "2x2 Bento",
            | Self::SplitMediaText => "Media + Text",
            | Self::CenteredFocus => "Centered Focus",
        }
    }

    /// Brief visual description
    #[must_use]
    pub const fn description(&self) -> &'static str {
        match self {
            | Self::TitleHero => "Centered hero title & subtitle",
            | Self::TwoColumnEven => "Balanced side-by-side columns",
            | Self::TwoColumnWideLeft => "Wide main column + sidebar",
            | Self::TwoColumnWideRight => "Sidebar + wide main column",
            | Self::ThreeColumnCards => "Three equal feature cards",
            | Self::BentoGrid2x2 => "Four-quadrant 2D bento grid",
            | Self::SplitMediaText => "Visual/chart left, notes right",
            | Self::CenteredFocus => "Single centered statement",
        }
    }

    /// Typst markup snippet inserted for this layout preset
    #[must_use]
    pub const fn typst_snippet(&self) -> &'static str {
        match self {
            | Self::TitleHero => {
                "#title-slide(\n  title: \"Presentation Title\",\n  subtitle: \"Subtitle or Key Message\",\n  author: \"Presenter\",\n  date: \"2026\",\n)\n"
            },
            | Self::TwoColumnEven => {
                "#grid(\n  columns: (1fr, 1fr),\n  gutter: 16pt,\n  [\n    *Left Column*\n    - Key point A\n    - Key point B\n  ],\n  [\n    *Right Column*\n    - Supporting detail\n    - Takeaway\n  ],\n)\n"
            },
            | Self::TwoColumnWideLeft => {
                "#grid(\n  columns: (2fr, 1fr),\n  gutter: 16pt,\n  [\n    *Primary Content*\n    Main narrative, architecture, or code walkthrough.\n  ],\n  [\n    *Key Metrics*\n    Summary highlights.\n  ],\n)\n"
            },
            | Self::TwoColumnWideRight => {
                "#grid(\n  columns: (1fr, 2fr),\n  gutter: 16pt,\n  [\n    *Agenda / Context*\n    Quick framing points.\n  ],\n  [\n    *Deep Dive*\n    Detailed explanation or comparison.\n  ],\n)\n"
            },
            | Self::ThreeColumnCards => {
                "#grid(\n  columns: (1fr, 1fr, 1fr),\n  gutter: 14pt,\n  [\n    *01. Pillar One*\n    First key capability.\n  ],\n  [\n    *02. Pillar Two*\n    Second key capability.\n  ],\n  [\n    *03. Pillar Three*\n    Third key capability.\n  ],\n)\n"
            },
            | Self::BentoGrid2x2 => {
                "#grid(\n  columns: (1fr, 1fr),\n  gutter: 14pt,\n  [\n    #box(stroke: 1pt + rgb(\"3b82f6\"), inset: 10pt, radius: 6pt)[\n      *Top Left*\n      Key metric or summary.\n    ]\n  ],\n  [\n    #box(stroke: 1pt + rgb(\"10b981\"), inset: 10pt, radius: 6pt)[\n      *Top Right*\n      Performance highlight.\n    ]\n  ],\n  [\n    #box(stroke: 1pt + rgb(\"8b5cf6\"), inset: 10pt, radius: 6pt)[\n      *Bottom Left*\n      Architecture note.\n    ]\n  ],\n  [\n    #box(stroke: 1pt + rgb(\"f59e0b\"), inset: 10pt, radius: 6pt)[\n      *Bottom Right*\n      Next steps.\n    ]\n  ],\n)\n"
            },
            | Self::SplitMediaText => {
                "#grid(\n  columns: (1fr, 1fr),\n  gutter: 16pt,\n  [\n    #chart-bar(\n      title: \"Key Metrics\",\n      (\"Q1\", 65),\n      (\"Q2\", 85),\n      (\"Q3\", 95),\n    )\n  ],\n  [\n    *Analysis & Takeaways*\n    - Steady quarter-over-quarter growth\n    - Strong adoption in Q3\n  ],\n)\n"
            },
            | Self::CenteredFocus => {
                "#align(center)[\n  = Key Insight\n  A focused, high-impact statement centered on the slide.\n]\n"
            },
        }
    }
}

/// Column ratio presets for `#grid` / `#cols`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnRatioPreset {
    Equal2,
    WideLeft,
    WideRight,
    GoldenLeft,
    GoldenRight,
    Equal3,
    CenterFocus,
    LeadLeft3,
    LeadRight3,
}

impl ColumnRatioPreset {
    /// 2-column presets
    pub const PRESETS_2: &'static [Self] = &[
        Self::Equal2,
        Self::WideLeft,
        Self::WideRight,
        Self::GoldenLeft,
        Self::GoldenRight,
    ];
    /// 3-column presets
    pub const PRESETS_3: &'static [Self] = &[
        Self::Equal3,
        Self::CenterFocus,
        Self::LeadLeft3,
        Self::LeadRight3,
    ];

    /// Return the presets applicable to `count` columns
    #[must_use]
    pub const fn presets_for_count(count: usize) -> &'static [Self] {
        match count {
            | 2 => Self::PRESETS_2,
            | 3 => Self::PRESETS_3,
            | _ => &[],
        }
    }

    /// Number of columns targeted by this preset
    #[must_use]
    pub const fn column_count(&self) -> usize {
        match self {
            | Self::Equal2
            | Self::WideLeft
            | Self::WideRight
            | Self::GoldenLeft
            | Self::GoldenRight => 2,
            | Self::Equal3 | Self::CenterFocus | Self::LeadLeft3 | Self::LeadRight3 => 3,
        }
    }

    /// Short UI label
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            | Self::Equal2 => "1:1",
            | Self::WideLeft => "2:1",
            | Self::WideRight => "1:2",
            | Self::GoldenLeft => "3:2",
            | Self::GoldenRight => "2:3",
            | Self::Equal3 => "1:1:1",
            | Self::CenterFocus => "1:2:1",
            | Self::LeadLeft3 => "2:1:1",
            | Self::LeadRight3 => "1:1:2",
        }
    }

    /// Typst `columns:` tuple expression
    #[must_use]
    pub const fn typst_tuple(&self) -> &'static str {
        match self {
            | Self::Equal2 => "(1fr, 1fr)",
            | Self::WideLeft => "(2fr, 1fr)",
            | Self::WideRight => "(1fr, 2fr)",
            | Self::GoldenLeft => "(3fr, 2fr)",
            | Self::GoldenRight => "(2fr, 3fr)",
            | Self::Equal3 => "(1fr, 1fr, 1fr)",
            | Self::CenterFocus => "(1fr, 2fr, 1fr)",
            | Self::LeadLeft3 => "(2fr, 1fr, 1fr)",
            | Self::LeadRight3 => "(1fr, 1fr, 2fr)",
        }
    }
}

/// Horizontal alignment options for block wrapping
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizontalAlign {
    Left,
    Center,
    Right,
}

impl HorizontalAlign {
    /// Typst alignment keyword
    #[must_use]
    pub const fn keyword(&self) -> &'static str {
        match self {
            | Self::Left => "left",
            | Self::Center => "center",
            | Self::Right => "right",
        }
    }

    /// Short UI label
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            | Self::Left => "Left",
            | Self::Center => "Center",
            | Self::Right => "Right",
        }
    }
}

/// Combine two adjacent vertical blocks in `source` into a side-by-side `#grid(...)` row.
#[must_use]
pub fn wrap_blocks_into_columns(
    source: &str,
    first_range: Range<usize>,
    second_range: Range<usize>,
    ratio: ColumnRatioPreset,
) -> Option<String> {
    if first_range.start > first_range.end
        || second_range.start > second_range.end
        || first_range.end > second_range.start
        || second_range.end > source.len()
    {
        return None;
    }

    let first_raw = source[first_range.clone()].trim();
    let second_raw = source[second_range.clone()].trim();
    let grid = format!(
        "#grid(\n  columns: {},\n  gutter: 16pt,\n  [\n    {}\n  ],\n  [\n    {}\n  ],\n)",
        ratio.typst_tuple(),
        indent_multiline(first_raw, "    "),
        indent_multiline(second_raw, "    "),
    );

    let mut out = String::with_capacity(source.len() + 64);
    out.push_str(&source[..first_range.start]);
    out.push_str(&grid);
    out.push_str(&source[second_range.end..]);
    Some(out)
}

/// Wrap a single block into the left column of a new 2-column `#grid(...)`.
#[must_use]
pub fn split_block_into_columns(
    raw: &str,
    ratio: ColumnRatioPreset,
) -> String {
    let trimmed = raw.trim();
    format!(
        "#grid(\n  columns: {},\n  gutter: 16pt,\n  [\n    {}\n  ],\n  [\n    *Right Column*\n    Add content here.\n  ],\n)",
        ratio.typst_tuple(),
        indent_multiline(trimmed, "    "),
    )
}

/// Unpack a `#grid(...)` / `#cols(...)` / `#columns(...)` block into sequential vertical blocks.
#[must_use]
pub fn unwrap_grid_to_vertical(raw: &str) -> Option<String> {
    let items = extract_column_items(raw);
    if items.is_empty() {
        return None;
    }
    let parts: Vec<&str> = items
        .into_iter()
        .map(|item| item.display_text.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("\n\n"))
}

/// Update `columns:` or `ratio:` in an existing `#grid(...)` / `#cols(...)` block.
#[must_use]
pub fn set_grid_column_ratio(
    raw: &str,
    ratio: ColumnRatioPreset,
) -> String {
    let tuple = ratio.typst_tuple();
    for key in &["columns:", "ratio:"] {
        if let Some(pos) = raw.find(key) {
            let after_idx = pos + key.len();
            let after = &raw[after_idx..];
            let leading = after.len() - after.trim_start().len();
            let val_start = after_idx + leading;
            let rest = &raw[val_start..];
            if rest.starts_with('(') {
                if let Some(end_paren) = rest.find(')') {
                    let mut out = raw.to_string();
                    out.replace_range(val_start..=(val_start + end_paren), tuple);
                    return out;
                }
            } else {
                let end = rest.find([',', '\n', ')']).unwrap_or(rest.len());
                let mut out = raw.to_string();
                out.replace_range(val_start..(val_start + end), tuple);
                return out;
            }
        }
    }

    if let Some(open_paren) = raw.find('(') {
        let mut out = raw.to_string();
        out.insert_str(open_paren + 1, &format!("columns: {tuple}, "));
        return out;
    }

    raw.to_string()
}

/// Update or insert `gutter: {n}pt` in a `#grid(...)` / `#cols(...)` block.
#[must_use]
pub fn set_grid_gutter(
    raw: &str,
    gutter_pt: u32,
) -> String {
    let replacement = format!("{gutter_pt}pt");
    if let Some(pos) = raw.find("gutter:") {
        let after_idx = pos + 7;
        let after = &raw[after_idx..];
        let leading = after.len() - after.trim_start().len();
        let val_start = after_idx + leading;
        let rest = &raw[val_start..];
        let end = rest.find([',', '\n', ')']).unwrap_or(rest.len());
        let mut out = raw.to_string();
        out.replace_range(val_start..(val_start + end), &replacement);
        return out;
    }

    if let Some(open_paren) = raw.find('(') {
        let mut out = raw.to_string();
        out.insert_str(open_paren + 1, &format!("gutter: {replacement}, "));
        return out;
    }

    raw.to_string()
}

/// Swap two columns (`idx_a` and `idx_b`) inside a `#grid(...)` / `#cols(...)` block.
#[must_use]
pub fn swap_grid_columns(
    raw: &str,
    idx_a: usize,
    idx_b: usize,
) -> Option<String> {
    if idx_a == idx_b {
        return Some(raw.to_string());
    }
    let items = extract_column_items(raw);
    let a = items.get(idx_a)?;
    let b = items.get(idx_b)?;
    let (first, second) = if a.range_in_raw.start < b.range_in_raw.start {
        (a, b)
    } else {
        (b, a)
    };
    if first.range_in_raw.end > second.range_in_raw.start {
        return None;
    }
    let first_text = raw[first.range_in_raw.clone()].to_string();
    let second_text = raw[second.range_in_raw.clone()].to_string();

    let mut out = raw.to_string();
    out.replace_range(second.range_in_raw.clone(), &first_text);
    out.replace_range(first.range_in_raw.clone(), &second_text);
    Some(out)
}

/// Wrap or update horizontal alignment (`#align(left|center|right)[...]`) for a block.
#[must_use]
pub fn set_block_alignment(
    raw: &str,
    align: HorizontalAlign,
) -> String {
    let trimmed = raw.trim();
    let kw = align.keyword();
    if trimmed.starts_with("#align(") {
        let inner = extract_inner_content_block(trimmed);
        return format!("#align({kw})[\n  {}\n]", indent_multiline(inner, "  "));
    }
    format!("#align({kw})[\n  {}\n]", indent_multiline(trimmed, "  "))
}

/// Extract per-column width tokens (e.g. `["1fr", "2fr"]`, `["35%", "65%"]`) from `#grid` / `#cols`.
/// Falls back to `1fr` per parsed column item if no explicit tuple is present.
#[must_use]
pub fn extract_grid_column_specs(raw: &str) -> Vec<String> {
    let col_count = extract_column_items(raw).len().max(1);
    for key in &["columns:", "ratio:"] {
        if let Some(pos) = raw.find(key) {
            let after = raw[pos + key.len()..].trim_start();
            if after.starts_with('(')
                && let Some(end_paren) = after.find(')')
            {
                let inner = &after[1..end_paren];
                let mut specs: Vec<String> = inner
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !specs.is_empty() {
                    while specs.len() < col_count {
                        specs.push("1fr".to_string());
                    }
                    return specs;
                }
            }
        }
    }
    vec!["1fr".to_string(); col_count]
}

/// Write an explicit `columns: (s1, s2, ...)` (or `ratio: (...)`) tuple into `#grid` / `#cols`.
#[must_use]
pub fn set_grid_columns_spec(
    raw: &str,
    specs: &[String],
) -> String {
    let tuple = format!("({})", specs.join(", "));
    for key in &["columns:", "ratio:"] {
        if let Some(pos) = raw.find(key) {
            let after_idx = pos + key.len();
            let after = &raw[after_idx..];
            let leading = after.len() - after.trim_start().len();
            let val_start = after_idx + leading;
            let rest = &raw[val_start..];
            if rest.starts_with('(') {
                if let Some(end_paren) = rest.find(')') {
                    let mut out = raw.to_string();
                    out.replace_range(val_start..=(val_start + end_paren), &tuple);
                    return out;
                }
            } else {
                let end = rest.find([',', '\n', ')']).unwrap_or(rest.len());
                let mut out = raw.to_string();
                out.replace_range(val_start..(val_start + end), &tuple);
                return out;
            }
        }
    }

    if let Some(open_paren) = raw.find('(') {
        let mut out = raw.to_string();
        out.insert_str(open_paren + 1, &format!("columns: {tuple}, "));
        return out;
    }

    raw.to_string()
}

/// Update a single column's width token (`1fr`, `40%`, `180pt`, `auto`, etc.).
#[must_use]
pub fn set_grid_column_width(
    raw: &str,
    col_idx: usize,
    width: &str,
) -> String {
    let mut specs = extract_grid_column_specs(raw);
    let trimmed = width.trim();
    if trimmed.is_empty() || col_idx >= specs.len() {
        return raw.to_string();
    }
    specs[col_idx] = trimmed.to_string();
    set_grid_columns_spec(raw, &specs)
}

/// Step-adjust a single column's width weight (`fr` by `delta`, `%` by `delta * 5`, `pt` by `delta * 10`).
#[must_use]
pub fn adjust_grid_column_weight(
    raw: &str,
    col_idx: usize,
    delta: i32,
) -> String {
    let mut specs = extract_grid_column_specs(raw);
    let Some(curr) = specs.get(col_idx) else {
        return raw.to_string();
    };
    let trimmed = curr.trim();
    let updated = if let Some(num_str) = trimmed.strip_suffix("fr") {
        let val = num_str.trim().parse::<i32>().unwrap_or(1);
        format!("{}fr", (val + delta).clamp(1, 12))
    } else if let Some(num_str) = trimmed.strip_suffix('%') {
        let val = num_str.trim().parse::<i32>().unwrap_or(50);
        format!("{}%", (val + delta * 5).clamp(10, 90))
    } else if let Some(num_str) = trimmed.strip_suffix("pt") {
        let val = num_str.trim().parse::<i32>().unwrap_or(160);
        format!("{}pt", (val + delta * 10).clamp(40, 600))
    } else {
        "1fr".to_string()
    };
    specs[col_idx] = updated;
    set_grid_columns_spec(raw, &specs)
}

fn indent_multiline(
    s: &str,
    indent: &str,
) -> String {
    let lines: Vec<&str> = s.lines().collect();
    if lines.len() <= 1 {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + lines.len() * indent.len());
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            out.push('\n');
            if !line.trim().is_empty() {
                out.push_str(indent);
            }
        }
        out.push_str(line.trim_start());
    }
    out
}
