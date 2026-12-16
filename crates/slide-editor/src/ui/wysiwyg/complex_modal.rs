//! Deep interactive editing modal data model for complex elements
//! (Tables, Charts, Grids/Columns, Callouts, Boxes, Title Slides, Media).

use crate::model::block_mutations::extract_column_items;
use crate::model::block_mutations::extract_table_cells;
use crate::model::block_mutations::parse_callout_data;
use crate::model::block_mutations::parse_chart_data;
use crate::model::block_mutations::parse_column_count;
use crate::model::typst_utils::extract_bracket_contents;
use crate::model::typst_utils::extract_bracket_spans;
use crate::model::typst_utils::split_args;
use std::ops::Range;

/// Active complex element modal state
#[derive(Debug, Clone, PartialEq)]
pub struct ComplexElementModal {
    pub slide_idx: usize,
    pub block_id: String,
    pub range: Range<usize>,
    pub callee: String,
    pub original_raw: String,
    pub state: ComplexModalState,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ComplexModalState {
    Table {
        cols: usize,
        col_spec: String,
        has_header: bool,
        header_cells: Vec<String>,
        rows: Vec<Vec<String>>,
        properties: Vec<String>,
    },
    Chart {
        title: String,
        chart_type: String, // "bar", "line", "area", "pie", "donut", "scatter"
        source: String,     // e.g. "assets/benchmarks.csv", "assets/telemetry.db?query=..."
        sql: String,        // e.g. "SELECT stage, p50, p95 FROM latency_stats"
        dsl: String,        // e.g. "filter throughput > 8000 | sort desc | limit 5"
        format: String,     // e.g. "currency", "percentage", "compact", "standard"
        unit: String,       // e.g. "USD", "ms", "MB"
        prefix: String,     // e.g. "$", "¥"
        height: String,     // e.g. "120pt"
        items: Vec<(String, f32)>,
    },
    Grid {
        cols: usize,
        columns: Vec<String>,
    },
    Callout {
        title: String,
        body: String,
        stroke_color: String,
    },
    BoxBlock {
        content: String,
        fill: String,
        stroke: String,
        radius: String,
        inset: String,
        width: String,
    },
    Link {
        url: String,
        label: String,
    },
    TitleSlide {
        title: String,
        subtitle: String,
        author: String,
        date: String,
        version: String,
        institution: String,
        extra_args: Vec<(String, String)>,
        body: String,
    },
    Badge {
        label: String,
        fill: String,
        text_color: String,
    },
    Video {
        source: String,
        caption: String,
        duration: String,
        quality: String,
        style: String,
        width: String,
    },
    Audio {
        source: String,
        is_player: bool,
        title: String,
        artist: String,
        autoplay: bool,
        loop_playback: bool,
        volume: f32,
        width: String,
    },
}

fn extract_first_string_arg(args: &str) -> Option<String> {
    let trimmed = args.trim().trim_start_matches('(').trim_end_matches(')');
    if let Some(s_idx) = trimmed.find('"') {
        let after = &trimmed[s_idx + 1..];
        if let Some(e_idx) = after.find('"') {
            return Some(after[..e_idx].to_string());
        }
    }
    let first = trimmed
        .split(',')
        .next()?
        .trim()
        .trim_matches('"')
        .trim_matches('\'');
    if first.is_empty() {
        None
    } else {
        Some(first.to_string())
    }
}

use crate::model::typst_utils::extract_arg_str;

type ParsedTableData = (
    usize,
    String,
    bool,
    Vec<String>,
    Vec<Vec<String>>,
    Vec<String>,
);

fn parse_table_data(
    args: &str,
    raw: &str,
) -> ParsedTableData {
    let cols = parse_column_count(args).max(1);
    let mut col_spec = format!("{cols}");
    if let Some(pos) = args.find("columns:") {
        let after = args[pos + 8..].trim_start();
        if after.starts_with('(')
            && let Some(end_paren) = after.find(')')
        {
            col_spec = after[..=end_paren].trim().to_string();
        }
    }

    let mut properties = Vec::new();
    for part in split_args(args) {
        let trimmed = part.trim();
        if let Some((key, _)) = trimmed.split_once(':') {
            let key = key.trim();
            if [
                "stroke",
                "fill",
                "inset",
                "align",
                "gutter",
                "stroke-color",
                "fill-color",
            ]
            .contains(&key)
            {
                properties.push(trimmed.to_string());
            }
        }
    }

    let mut has_header = false;
    let mut header_cells = Vec::new();

    // Check table.header(...)
    if let Some(h_start) = raw.find("table.header(") {
        has_header = true;
        let after_h = &raw[h_start + 13..];
        if let Some(h_end) = after_h.find(')') {
            let h_content = &after_h[..h_end];
            for span in extract_bracket_spans(h_content) {
                let cell_raw = h_content[span]
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .trim();
                header_cells.push(cell_raw.to_string());
            }
        }
    }

    let cells = extract_table_cells(args);
    let mut rows = Vec::new();

    let body_cells = if has_header && !header_cells.is_empty() && cells.len() >= header_cells.len()
    {
        &cells[header_cells.len()..]
    } else {
        &cells[..]
    };

    if !body_cells.is_empty() {
        for chunk in body_cells.chunks(cols) {
            let mut row_vec: Vec<String> = chunk.iter().map(|s| (*s).to_string()).collect();
            while row_vec.len() < cols {
                row_vec.push(String::new());
            }
            rows.push(row_vec);
        }
    }

    if header_cells.is_empty() && !has_header {
        for i in 0..cols {
            header_cells.push(format!("Header {}", i + 1));
        }
    }

    while header_cells.len() < cols {
        header_cells.push(format!("Header {}", header_cells.len() + 1));
    }

    if rows.is_empty() {
        rows.push(vec![String::new(); cols]);
    }

    (cols, col_spec, has_header, header_cells, rows, properties)
}

impl ComplexElementModal {
    /// Construct modal state by parsing the raw Typst block syntax
    #[must_use]
    pub fn from_raw(
        slide_idx: usize,
        block_id: String,
        range: Range<usize>,
        callee: &str,
        raw: &str,
    ) -> Self {
        let trimmed_callee = callee.trim_start_matches('#');
        let args = if let Some(first_paren) = raw.find('(') {
            let last_paren = raw.rfind(')').unwrap_or(raw.len());
            if first_paren < last_paren {
                &raw[first_paren + 1..last_paren]
            } else {
                raw
            }
        } else {
            raw
        };

        let state = match trimmed_callee {
            | "table" => {
                let (cols, col_spec, has_header, header_cells, rows, properties) =
                    parse_table_data(args, raw);
                ComplexModalState::Table {
                    cols,
                    col_spec,
                    has_header,
                    header_cells,
                    rows,
                    properties,
                }
            },
            | "chart" | "chart-bar" | "chart-pie" | "chart-line" | "plot" => {
                let data = parse_chart_data(args);
                let chart_type = extract_arg_str(args, "type").unwrap_or_else(|| {
                    if trimmed_callee.contains("pie") {
                        "pie".to_string()
                    } else if trimmed_callee.contains("line") || trimmed_callee == "plot" {
                        "line".to_string()
                    } else if trimmed_callee.contains("area") {
                        "area".to_string()
                    } else if trimmed_callee.contains("donut") {
                        "donut".to_string()
                    } else if trimmed_callee.contains("scatter") {
                        "scatter".to_string()
                    } else {
                        "bar".to_string()
                    }
                });

                let title =
                    extract_arg_str(args, "title").unwrap_or_else(|| data.title.to_string());
                let source = extract_arg_str(args, "source").unwrap_or_default();
                let sql = extract_arg_str(args, "sql").unwrap_or_default();
                let dsl = extract_arg_str(args, "dsl").unwrap_or_default();
                let format = extract_arg_str(args, "format").unwrap_or_default();
                let unit = extract_arg_str(args, "unit").unwrap_or_default();
                let prefix = extract_arg_str(args, "prefix").unwrap_or_default();
                let height = extract_arg_str(args, "height").unwrap_or_else(|| "120pt".to_string());

                let items = if data.items.is_empty() {
                    vec![("Item A".to_string(), 40.0), ("Item B".to_string(), 70.0)]
                } else {
                    data.items
                        .into_iter()
                        .map(|(l, v)| (l.to_string(), v))
                        .collect()
                };

                ComplexModalState::Chart {
                    title,
                    chart_type,
                    source,
                    sql,
                    dsl,
                    format,
                    unit,
                    prefix,
                    height,
                    items,
                }
            },
            | "grid" | "cols" | "columns" => {
                let col_items = extract_column_items(raw);
                let columns: Vec<String> = if col_items.is_empty() {
                    let brackets = extract_bracket_contents(args);
                    if brackets.is_empty() {
                        let outer_brackets = extract_bracket_spans(raw);
                        if outer_brackets.is_empty() {
                            vec![
                                "*Column 1*\nContent".to_string(),
                                "*Column 2*\nContent".to_string(),
                            ]
                        } else {
                            outer_brackets
                                .into_iter()
                                .map(|span| {
                                    raw[span]
                                        .trim_start_matches('[')
                                        .trim_end_matches(']')
                                        .trim()
                                        .to_string()
                                })
                                .collect()
                        }
                    } else {
                        brackets.into_iter().map(|s| s.to_string()).collect()
                    }
                } else {
                    col_items
                        .into_iter()
                        .map(|item| item.display_text.to_string())
                        .collect()
                };
                let cols = columns.len().max(1);
                ComplexModalState::Grid { cols, columns }
            },
            | "callout" | "note" | "tip" | "warning" | "info" | "alert" | "quote" => {
                let data = parse_callout_data(trimmed_callee, raw);
                let default_color = match trimmed_callee {
                    | "tip" | "hint" => "slide-colors.accent-cyan",
                    | "warning" | "alert" | "caution" => "slide-colors.accent-orange",
                    | "quote" => "slide-colors.accent-purple",
                    | _ => "slide-colors.accent",
                };
                let stroke_color = data.stroke_color.unwrap_or(default_color).to_string();
                ComplexModalState::Callout {
                    title: data.title.to_string(),
                    body: data.body.to_string(),
                    stroke_color,
                }
            },
            | "link" => {
                let url = extract_first_string_arg(args).unwrap_or_else(|| {
                    let trimmed = args
                        .trim()
                        .trim_matches(|c| c == '(' || c == ')' || c == '"' || c == '\'');
                    if trimmed.is_empty() {
                        "https://cargo-slide.dev".to_string()
                    } else {
                        trimmed.to_string()
                    }
                });
                let label = if let Some(first_bracket) = raw.find('[')
                    && let Some(last_bracket) = raw.rfind(']')
                    && first_bracket < last_bracket
                {
                    raw[first_bracket + 1..last_bracket].trim().to_string()
                } else {
                    url.clone()
                };
                ComplexModalState::Link { url, label }
            },
            | "title-slide" => {
                let title = extract_arg_str(args, "title").unwrap_or_default();
                let subtitle = extract_arg_str(args, "subtitle").unwrap_or_default();
                let author = extract_arg_str(args, "author").unwrap_or_default();
                let date = extract_arg_str(args, "date").unwrap_or_default();
                let version = extract_arg_str(args, "version").unwrap_or_default();
                let institution = extract_arg_str(args, "institution")
                    .or_else(|| extract_arg_str(args, "affiliation"))
                    .or_else(|| extract_arg_str(args, "org"))
                    .unwrap_or_default();

                let mut extra_args = Vec::new();
                for part in args.split(',') {
                    let trimmed = part.trim().trim_start_matches('(').trim_end_matches(')');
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
                    && first_bracket < last_bracket
                {
                    raw[first_bracket + 1..last_bracket].trim().to_string()
                } else {
                    String::new()
                };

                ComplexModalState::TitleSlide {
                    title,
                    subtitle,
                    author,
                    date,
                    version,
                    institution,
                    extra_args,
                    body,
                }
            },
            | "badge" | "pill" => {
                let label = extract_first_string_arg(args).unwrap_or_else(|| {
                    extract_arg_str(args, "label").unwrap_or_else(|| "Badge".to_string())
                });
                let fill = extract_arg_str(args, "fill").unwrap_or_else(|| {
                    if let Some(pos) = args.find("fill:") {
                        let after = args[pos + 5..].trim_start();
                        let end = after.find([',', ')', '\n']).unwrap_or(after.len());
                        let val = after[..end].trim();
                        if val.is_empty() {
                            "slide-colors.accent".to_string()
                        } else {
                            val.to_string()
                        }
                    } else {
                        "slide-colors.accent".to_string()
                    }
                });
                let text_color = extract_arg_str(args, "text-color").unwrap_or_default();
                ComplexModalState::Badge {
                    label,
                    fill,
                    text_color,
                }
            },
            | "video" => {
                let source =
                    extract_first_string_arg(args).unwrap_or_else(|| "assets/demo.mp4".to_string());
                let caption = extract_arg_str(args, "caption").unwrap_or_default();
                let duration = extract_arg_str(args, "duration").unwrap_or_default();
                let quality =
                    extract_arg_str(args, "quality").unwrap_or_else(|| "4K 60FPS".to_string());
                let style = extract_arg_str(args, "style").unwrap_or_else(|| "glass".to_string());
                let width = extract_arg_str(args, "width").unwrap_or_else(|| "90%".to_string());
                ComplexModalState::Video {
                    source,
                    caption,
                    duration,
                    quality,
                    style,
                    width,
                }
            },
            | "audio" | "audio-player" => {
                let is_player = trimmed_callee == "audio-player";
                let source = extract_first_string_arg(args)
                    .unwrap_or_else(|| "assets/soundtrack.mp3".to_string());
                let title = extract_arg_str(args, "title")
                    .unwrap_or_else(|| "Background Music".to_string());
                let artist = extract_arg_str(args, "artist")
                    .unwrap_or_else(|| "cargo-slide soundtrack".to_string());
                let autoplay = if let Some(pos) = args.find("autoplay:") {
                    let after = args[pos + 9..].trim_start();
                    after.starts_with("true")
                } else {
                    !is_player
                };
                let loop_playback = if let Some(pos) = args.find("loop:") {
                    let after = args[pos + 5..].trim_start();
                    !after.starts_with("false")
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
                let width = extract_arg_str(args, "width").unwrap_or_else(|| "100%".to_string());
                ComplexModalState::Audio {
                    source,
                    is_player,
                    title,
                    artist,
                    autoplay,
                    loop_playback,
                    volume,
                    width,
                }
            },
            | _ => {
                let fill = extract_arg_str(args, "fill").unwrap_or_default();
                let stroke = extract_arg_str(args, "stroke").unwrap_or_default();
                let radius = extract_arg_str(args, "radius").unwrap_or_default();
                let inset = extract_arg_str(args, "inset").unwrap_or_default();
                let width = extract_arg_str(args, "width").unwrap_or_default();
                let body = if let Some(first_bracket) = raw.find('[')
                    && let Some(last_bracket) = raw.rfind(']')
                    && first_bracket < last_bracket
                {
                    raw[first_bracket + 1..last_bracket].trim().to_string()
                } else {
                    let bracketed = extract_bracket_contents(args);
                    if let Some(first) = bracketed.into_iter().next() {
                        first.to_string()
                    } else {
                        raw.trim().to_string()
                    }
                };
                ComplexModalState::BoxBlock {
                    content: body,
                    fill,
                    stroke,
                    radius,
                    inset,
                    width,
                }
            },
        };

        Self {
            slide_idx,
            block_id,
            range,
            callee: trimmed_callee.to_string(),
            original_raw: raw.to_string(),
            state,
        }
    }

    /// Generate updated Typst markup from modal state
    #[must_use]
    pub fn to_typst(&self) -> String {
        match &self.state {
            | ComplexModalState::Table {
                cols,
                col_spec,
                has_header,
                header_cells,
                rows,
                properties,
            } => {
                let safe_cols = (*cols).max(1);
                let spec = if col_spec.trim().is_empty() || col_spec.trim().parse::<usize>().is_ok()
                {
                    format!("{safe_cols}")
                } else {
                    col_spec.trim().to_string()
                };

                let prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                let mut out = format!("{prefix}table(\n  columns: {spec},\n");
                for prop in properties {
                    out.push_str(&format!("  {prop},\n"));
                }
                if *has_header && !header_cells.is_empty() {
                    out.push_str("  table.header(");
                    let h_strs = header_cells
                        .iter()
                        .map(|c| format!("[{c}]"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    out.push_str(&h_strs);
                    out.push_str("),\n");
                }
                for row in rows {
                    out.push_str("  ");
                    for cell in row {
                        out.push_str(&format!("[{cell}], "));
                    }
                    out.push('\n');
                }
                out.push(')');
                out
            },
            | ComplexModalState::Chart {
                title,
                chart_type,
                source,
                sql,
                dsl,
                format,
                unit,
                prefix,
                height,
                items,
            } => {
                let code_prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                if self.callee.starts_with("chart-")
                    && source.trim().is_empty()
                    && sql.trim().is_empty()
                    && dsl.trim().is_empty()
                {
                    let macro_name = match chart_type.as_str() {
                        | "pie" => format!("{code_prefix}chart-pie"),
                        | "line" => format!("{code_prefix}chart-line"),
                        | _ => format!("{code_prefix}chart-bar"),
                    };
                    let mut out = format!("{macro_name}(\n");
                    if !title.trim().is_empty() {
                        out.push_str(&format!("  title: \"{}\",\n", title.trim()));
                    }
                    for (lbl, val) in items {
                        out.push_str(&format!("  (\"{lbl}\", {val:.0}),\n"));
                    }
                    out.push(')');
                    out
                } else {
                    let mut out = format!("{code_prefix}chart(\n  type: \"{chart_type}\",\n");
                    if !title.trim().is_empty() {
                        out.push_str(&format!("  title: \"{}\",\n", title.trim()));
                    }
                    if !source.trim().is_empty() {
                        out.push_str(&format!("  source: \"{}\",\n", source.trim()));
                    }
                    if !sql.trim().is_empty() {
                        out.push_str(&format!("  sql: \"{}\",\n", sql.trim()));
                    }
                    if !dsl.trim().is_empty() {
                        out.push_str(&format!("  dsl: \"{}\",\n", dsl.trim()));
                    }
                    if !format.trim().is_empty() {
                        out.push_str(&format!("  format: \"{}\",\n", format.trim()));
                    }
                    if !unit.trim().is_empty() {
                        out.push_str(&format!("  unit: \"{}\",\n", unit.trim()));
                    }
                    if !prefix.trim().is_empty() {
                        out.push_str(&format!("  prefix: \"{}\",\n", prefix.trim()));
                    }
                    let h = if height.trim().is_empty() {
                        "120pt"
                    } else {
                        height.trim()
                    };
                    out.push_str(&format!("  height: {h},\n"));
                    if source.trim().is_empty() && sql.trim().is_empty() && !items.is_empty() {
                        let cat_strs = if items.len() == 1 {
                            format!("\"{}\",", items[0].0)
                        } else {
                            items
                                .iter()
                                .map(|(l, _)| format!("\"{l}\""))
                                .collect::<Vec<_>>()
                                .join(", ")
                        };
                        let val_strs = if items.len() == 1 {
                            format!("{:.0},", items[0].1)
                        } else {
                            items
                                .iter()
                                .map(|(_, v)| format!("{v:.0}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        };
                        out.push_str(&format!(
                            "  data: (\n    categories: ({cat_strs}),\n    series: ((name: \"Data\", values: ({val_strs})),),\n  ),\n"
                        ));
                    }
                    out.push(')');
                    out
                }
            },
            | ComplexModalState::Grid { cols: _, columns } => {
                let code_prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                let safe_cols = columns.len().max(1);
                let is_cols_macro = self.callee == "cols"
                    || self.original_raw.contains("#cols(")
                    || self.original_raw.contains("cols(");

                if is_cols_macro {
                    let mut out = format!("{code_prefix}cols(\n");
                    for col in columns {
                        out.push_str(&format!("  [\n    {col}\n  ],\n"));
                    }
                    out.push(')');
                    out
                } else {
                    let mut out = format!("{code_prefix}grid(\n  columns: {safe_cols},\n");
                    for col in columns {
                        out.push_str(&format!("  [\n    {col}\n  ],\n"));
                    }
                    out.push(')');
                    out
                }
            },
            | ComplexModalState::Callout {
                title,
                body,
                stroke_color,
            } => {
                let code_prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                let mut args = Vec::new();
                let t_trim = title.trim();
                if !t_trim.is_empty() {
                    args.push(format!("title: \"{t_trim}\""));
                }
                let sc = stroke_color.trim();
                if !sc.is_empty() {
                    args.push(format!("stroke-color: {sc}"));
                }
                let args_str = if args.is_empty() {
                    String::new()
                } else {
                    format!("({})", args.join(", "))
                };
                let clean_body = body.trim();
                if clean_body.contains('\n') {
                    format!("{code_prefix}callout{args_str}[\n  {clean_body}\n]")
                } else if clean_body.is_empty() {
                    format!("{code_prefix}callout{args_str}[]")
                } else {
                    format!("{code_prefix}callout{args_str}[{clean_body}]")
                }
            },
            | ComplexModalState::BoxBlock {
                content,
                fill,
                stroke,
                radius,
                inset,
                width,
            } => {
                let code_prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                let mut props = Vec::new();
                let f_trim = fill.trim();
                if !f_trim.is_empty() && f_trim != "none" {
                    props.push(format!("fill: {f_trim}"));
                }
                let s_trim = stroke.trim();
                if !s_trim.is_empty() && s_trim != "none" {
                    props.push(format!("stroke: {s_trim}"));
                }
                let r_trim = radius.trim();
                if !r_trim.is_empty() && r_trim != "0pt" && r_trim != "none" {
                    props.push(format!("radius: {r_trim}"));
                }
                let i_trim = inset.trim();
                if !i_trim.is_empty() && i_trim != "0pt" && i_trim != "none" {
                    props.push(format!("inset: {i_trim}"));
                }
                let w_trim = width.trim();
                if !w_trim.is_empty() && w_trim != "auto" && w_trim != "none" {
                    props.push(format!("width: {w_trim}"));
                }

                let callee = if self.callee.is_empty() {
                    "box"
                } else {
                    &self.callee
                };
                if props.is_empty() {
                    format!("{code_prefix}{callee}[\n  {content}\n]")
                } else {
                    format!(
                        "{code_prefix}{callee}({})[\n  {content}\n]",
                        props.join(", ")
                    )
                }
            },
            | ComplexModalState::Link { url, label } => {
                let code_prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                let u = url.trim();
                let l = label.trim();
                if l.is_empty() || l == u {
                    format!("{code_prefix}link(\"{u}\")")
                } else {
                    format!("{code_prefix}link(\"{u}\")[{l}]")
                }
            },
            | ComplexModalState::TitleSlide {
                title,
                subtitle,
                author,
                date,
                version,
                institution,
                extra_args,
                body,
            } => {
                let code_prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                let mut out = format!("{code_prefix}title-slide(\n");
                out.push_str(&format!("  title: \"{}\",\n", title.trim()));
                if !subtitle.trim().is_empty() {
                    out.push_str(&format!("  subtitle: \"{}\",\n", subtitle.trim()));
                }
                if !author.trim().is_empty() {
                    out.push_str(&format!("  author: \"{}\",\n", author.trim()));
                }
                if !date.trim().is_empty() {
                    out.push_str(&format!("  date: \"{}\",\n", date.trim()));
                }
                if !version.trim().is_empty() {
                    out.push_str(&format!("  version: \"{}\",\n", version.trim()));
                }
                if !institution.trim().is_empty() {
                    out.push_str(&format!("  institution: \"{}\",\n", institution.trim()));
                }
                for (k, v) in extra_args {
                    let kt = k.trim();
                    let vt = v.trim();
                    if !kt.is_empty() {
                        out.push_str(&format!("  {kt}: \"{vt}\",\n"));
                    }
                }
                out.push(')');
                if !body.trim().is_empty() {
                    out.push_str(&format!("[\n  {}\n]", body.trim()));
                }
                out
            },
            | ComplexModalState::Badge {
                label,
                fill,
                text_color,
            } => {
                let code_prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                let callee = if self.callee.is_empty() {
                    "badge"
                } else {
                    &self.callee
                };
                let mut args = vec![format!("\"{}\"", label.trim())];
                let f_trim = fill.trim();
                if !f_trim.is_empty() {
                    args.push(format!("fill: {f_trim}"));
                }
                let tc_trim = text_color.trim();
                if !tc_trim.is_empty() {
                    args.push(format!("text-color: {tc_trim}"));
                }
                format!("{code_prefix}{callee}({})", args.join(", "))
            },
            | ComplexModalState::Video {
                source,
                caption,
                duration,
                quality,
                style,
                width,
            } => {
                let code_prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                let mut args = vec![format!("\"{}\"", source.trim())];
                let c = caption.trim();
                if !c.is_empty() {
                    args.push(format!("caption: \"{c}\""));
                }
                let d = duration.trim();
                if !d.is_empty() {
                    args.push(format!("duration: \"{d}\""));
                }
                let q = quality.trim();
                if !q.is_empty() && q != "4K 60FPS" {
                    args.push(format!("quality: \"{q}\""));
                }
                let s = style.trim();
                if !s.is_empty() && s != "glass" {
                    args.push(format!("style: \"{s}\""));
                }
                let w = width.trim();
                if !w.is_empty() && w != "90%" {
                    args.push(format!("width: {w}"));
                }
                if args.len() == 1 {
                    format!("{code_prefix}video(\"{}\")", source.trim())
                } else {
                    format!("{code_prefix}video(\n  {},\n)", args.join(",\n  "))
                }
            },
            | ComplexModalState::Audio {
                source,
                is_player,
                title,
                artist,
                autoplay,
                loop_playback,
                volume,
                width,
            } => {
                let code_prefix = if self.original_raw.trim_start().starts_with('#') {
                    "#"
                } else {
                    ""
                };
                if *is_player {
                    let mut args = vec![format!("\"{}\"", source.trim())];
                    let t = title.trim();
                    if !t.is_empty() && t != "Background Music" {
                        args.push(format!("title: \"{t}\""));
                    }
                    let a = artist.trim();
                    if !a.is_empty() && a != "cargo-slide soundtrack" {
                        args.push(format!("artist: \"{a}\""));
                    }
                    if *autoplay {
                        args.push("autoplay: true".to_string());
                    }
                    if !*loop_playback {
                        args.push("loop: false".to_string());
                    }
                    if (*volume - 0.8).abs() > 0.01 {
                        args.push(format!("volume: {:.1}", volume));
                    }
                    let w = width.trim();
                    if !w.is_empty() && w != "100%" {
                        args.push(format!("width: {w}"));
                    }
                    format!("{code_prefix}audio-player(\n  {},\n)", args.join(",\n  "))
                } else {
                    let mut args = vec![format!("\"{}\"", source.trim())];
                    if !*autoplay {
                        args.push("autoplay: false".to_string());
                    }
                    if !*loop_playback {
                        args.push("loop: false".to_string());
                    }
                    if (*volume - 0.8).abs() > 0.01 {
                        args.push(format!("volume: {:.1}", volume));
                    }
                    if args.len() == 1 {
                        format!("{code_prefix}audio(\"{}\")", source.trim())
                    } else {
                        format!("{code_prefix}audio({})", args.join(", "))
                    }
                }
            },
        }
    }
}
