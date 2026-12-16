//! Background styling model with full Typst syntax generation and parsing.
//!
//! Supports slide/page backgrounds (solid color, linear & radial gradients,
//! images, inset frames with radius and borders) wrapped in a scoped
//! `#[ #set page(...) ... ]` block, and element background wrappers using
//! `#block(...)[...]`.

use crate::model::typst_utils::find_balanced_closing_bracket;
use crate::model::typst_utils::find_matching_paren;
use crate::model::typst_utils::split_args;
use std::ops::Range;

/// Target scope for the background editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundScope {
    #[default]
    Slide,
    AllSlides,
    Element,
}

impl BackgroundScope {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            | Self::Slide => "This slide",
            | Self::AllSlides => "All slides",
            | Self::Element => "Selected block",
        }
    }
}

/// Background paint kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundKind {
    #[default]
    None,
    Solid,
    LinearGradient,
    RadialGradient,
    Image,
}

impl BackgroundKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            | Self::None => "None",
            | Self::Solid => "Solid",
            | Self::LinearGradient => "Linear",
            | Self::RadialGradient => "Radial",
            | Self::Image => "Image",
        }
    }
}

/// Which color slot of a [`BackgroundSpec`] is being edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundColorField {
    Solid,
    GradientStart,
    GradientMid,
    GradientEnd,
    Stroke,
}

/// Fine-grained edits dispatched from the Background Studio modal.
#[derive(Debug, Clone, PartialEq)]
pub enum BackgroundEdit {
    SetScope(BackgroundScope),
    SetKind(BackgroundKind),
    SetHex(BackgroundColorField, String),
    SetAlpha(BackgroundColorField, u8),
    ToggleMidStop(bool),
    SetMidPos(u8),
    SetAngle(f32),
    SetRadialX(u8),
    SetRadialY(u8),
    SetInset(f32),
    SetRadius(f32),
    SetStrokeWidth(f32),
    SetImagePath(String),
    SetImageFit(String),
    ApplySolidPreset(&'static str),
    ApplyGradientPreset {
        start: &'static str,
        end: &'static str,
        angle: f32,
    },
}

/// Color with an alpha percentage (0–100). `hex` stores user-typed hex text
/// (with or without `#`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundColor {
    pub hex: String,
    pub alpha: u8,
}

impl BackgroundColor {
    #[must_use]
    pub fn new(hex: &str) -> Self {
        Self {
            hex: hex.to_string(),
            alpha: 100,
        }
    }

    #[must_use]
    pub fn with_alpha(
        hex: &str,
        alpha: u8,
    ) -> Self {
        Self {
            hex: hex.to_string(),
            alpha: alpha.min(100),
        }
    }

    /// Parsed `(r, g, b)` channels.
    #[must_use]
    pub fn rgb(&self) -> (u8, u8, u8) {
        parse_hex_rgb(&self.hex).unwrap_or((15, 23, 42))
    }

    /// CSS-style `#rrggbb` string for previews and UI swatches.
    #[must_use]
    pub fn css_hex(&self) -> String {
        let (r, g, b) = self.rgb();
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// Construct from RGB channels and alpha percentage.
    #[must_use]
    pub fn from_rgb(
        r: u8,
        g: u8,
        b: u8,
        alpha: u8,
    ) -> Self {
        Self {
            hex: format!("#{r:02x}{g:02x}{b:02x}"),
            alpha: alpha.min(100),
        }
    }

    /// Current color as HSV `(hue 0..360, saturation 0..1, value 0..1)`.
    #[must_use]
    pub fn hsv(&self) -> (f32, f32, f32) {
        let (r, g, b) = self.rgb();
        rgb_to_hsv(r, g, b)
    }

    /// Hue in degrees `0..360`.
    #[must_use]
    pub fn hue_deg(&self) -> f32 {
        self.hsv().0
    }

    /// Build a color from HSV plus alpha percentage.
    #[must_use]
    pub fn from_hsv(
        hue: f32,
        sat: f32,
        val: f32,
        alpha: u8,
    ) -> Self {
        let (r, g, b) = hsv_to_rgb(hue, sat, val);
        Self::from_rgb(r, g, b, alpha)
    }

    /// Typst color expression.
    #[must_use]
    pub fn to_typst(&self) -> String {
        let (r, g, b) = self.rgb();
        let a = self.alpha.min(100);
        if a >= 100 {
            format!("rgb(\"#{r:02x}{g:02x}{b:02x}\")")
        } else {
            format!("rgb({r}, {g}, {b}, {a}%)")
        }
    }

    /// Parse a Typst color expression such as `rgb("#1e293b")` or
    /// `rgb(255, 30, 40, 20%)`.
    #[must_use]
    pub fn from_typst(value: &str) -> Option<Self> {
        let s = value.trim();
        if let Some(inner) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
            let inner = inner.trim();
            if inner.starts_with('"') || inner.starts_with('\'') {
                let hex = inner.trim_matches('"').trim_matches('\'').trim();
                let (r, g, b) = parse_hex_rgb(hex)?;
                return Some(Self {
                    hex: format!("#{r:02x}{g:02x}{b:02x}"),
                    alpha: 100,
                });
            }
            let parts = split_args(inner);
            if parts.len() >= 3 {
                let r: u8 = parts[0].trim().parse().ok()?;
                let g: u8 = parts[1].trim().parse().ok()?;
                let b: u8 = parts[2].trim().parse().ok()?;
                let alpha = parts
                    .get(3)
                    .and_then(|p| parse_percent(p.trim()))
                    .unwrap_or(100);
                return Some(Self {
                    hex: format!("#{r:02x}{g:02x}{b:02x}"),
                    alpha,
                });
            }
        }
        if let Some((r, g, b)) = parse_hex_rgb(s) {
            return Some(Self {
                hex: format!("#{r:02x}{g:02x}{b:02x}"),
                alpha: 100,
            });
        }
        None
    }
}

/// Complete background specification shared by slide and element scopes.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundSpec {
    pub kind: BackgroundKind,
    pub solid: BackgroundColor,
    pub grad_start: BackgroundColor,
    pub grad_mid: Option<BackgroundColor>,
    pub grad_mid_pos: u8,
    pub grad_end: BackgroundColor,
    pub angle_deg: f32,
    pub radial_x: u8,
    pub radial_y: u8,
    pub image_path: String,
    pub image_fit: String,
    pub inset_pt: f32,
    pub radius_pt: f32,
    pub stroke_width_pt: f32,
    pub stroke: BackgroundColor,
    /// Optional slide-level text fill applied via `#set text(fill: ...)`.
    pub text_color: Option<BackgroundColor>,
}

impl Default for BackgroundSpec {
    fn default() -> Self {
        Self {
            kind: BackgroundKind::Solid,
            solid: BackgroundColor::new("#1e293b"),
            grad_start: BackgroundColor::new("#4f46e5"),
            grad_mid: None,
            grad_mid_pos: 50,
            grad_end: BackgroundColor::new("#0ea5e9"),
            angle_deg: 135.0,
            radial_x: 50,
            radial_y: 50,
            image_path: String::new(),
            image_fit: "cover".to_string(),
            inset_pt: 0.0,
            radius_pt: 0.0,
            stroke_width_pt: 0.0,
            stroke: BackgroundColor::with_alpha("#ffffff", 40),
            text_color: None,
        }
    }
}

/// State of the Background Studio modal.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundModalState {
    pub scope: BackgroundScope,
    pub spec: BackgroundSpec,
    pub has_existing: bool,
    pub element_slide: usize,
    pub element_block: usize,
    pub element_callee: String,
    pub element_label: String,
}

impl BackgroundSpec {
    /// Whether any background or slide text styling is configured.
    #[must_use]
    pub fn is_custom(&self) -> bool {
        self.kind != BackgroundKind::None || self.text_color.is_some()
    }

    /// Color accessor for the requested field.
    #[must_use]
    pub fn color(
        &self,
        field: BackgroundColorField,
    ) -> &BackgroundColor {
        match field {
            | BackgroundColorField::Solid => &self.solid,
            | BackgroundColorField::GradientStart => &self.grad_start,
            | BackgroundColorField::GradientMid => {
                self.grad_mid.as_ref().unwrap_or(&self.grad_start)
            },
            | BackgroundColorField::GradientEnd => &self.grad_end,
            | BackgroundColorField::Stroke => &self.stroke,
        }
    }

    /// Mutable color accessor for the requested field.
    pub fn color_mut(
        &mut self,
        field: BackgroundColorField,
    ) -> &mut BackgroundColor {
        match field {
            | BackgroundColorField::Solid => &mut self.solid,
            | BackgroundColorField::GradientStart => &mut self.grad_start,
            | BackgroundColorField::GradientMid => {
                if self.grad_mid.is_none() {
                    self.grad_mid = Some(self.grad_start.clone());
                }
                if let Some(mid) = self.grad_mid.as_mut() {
                    mid
                } else {
                    &mut self.grad_start
                }
            },
            | BackgroundColorField::GradientEnd => &mut self.grad_end,
            | BackgroundColorField::Stroke => &mut self.stroke,
        }
    }

    /// Typst paint expression for solid / linear / radial fills.
    #[must_use]
    pub fn paint_typst(&self) -> Option<String> {
        match self.kind {
            | BackgroundKind::None | BackgroundKind::Image => None,
            | BackgroundKind::Solid => Some(self.solid.to_typst()),
            | BackgroundKind::LinearGradient => {
                let stops = self.gradient_stops_typst();
                Some(format!(
                    "gradient.linear({stops}, angle: {}deg)",
                    format_num(self.angle_deg)
                ))
            },
            | BackgroundKind::RadialGradient => {
                let stops = self.gradient_stops_typst();
                Some(format!(
                    "gradient.radial({stops}, center: ({}%, {}%))",
                    self.radial_x.min(100),
                    self.radial_y.min(100)
                ))
            },
        }
    }

    fn gradient_stops_typst(&self) -> String {
        let mut stops = vec![format!("({}, 0%)", self.grad_start.to_typst())];
        if let Some(ref mid) = self.grad_mid {
            stops.push(format!(
                "({}, {}%)",
                mid.to_typst(),
                self.grad_mid_pos.min(100)
            ));
        }
        stops.push(format!("({}, 100%)", self.grad_end.to_typst()));
        stops.join(", ")
    }

    fn frame_rect_args(
        &self,
        paint: &str,
    ) -> String {
        let mut args = vec![
            "width: 100%".to_string(),
            "height: 100%".to_string(),
            format!("fill: {paint}"),
        ];
        if self.inset_pt > 0.0 {
            args.push(format!("inset: {}pt", format_num(self.inset_pt)));
        }
        if self.radius_pt > 0.0 {
            args.push(format!("radius: {}pt", format_num(self.radius_pt)));
        }
        if self.stroke_width_pt > 0.0 {
            args.push(format!(
                "stroke: {}pt + {}",
                format_num(self.stroke_width_pt),
                self.stroke.to_typst()
            ));
        }
        args.join(", ")
    }

    fn image_expr(&self) -> String {
        let path = escape_typst_string(self.image_path.trim());
        let fit = match self.image_fit.as_str() {
            | "contain" | "stretch" => self.image_fit.as_str(),
            | _ => "cover",
        };
        format!("image(\"{path}\", width: 100%, height: 100%, fit: \"{fit}\")")
    }

    /// Arguments passed to `#set page(...)` for a slide background wrapper.
    #[must_use]
    pub fn page_args_typst(&self) -> Option<String> {
        match self.kind {
            | BackgroundKind::None => None,
            | BackgroundKind::Image => {
                if self.image_path.trim().is_empty() {
                    return None;
                }
                let img = self.image_expr();
                let framed =
                    self.inset_pt > 0.0 || self.radius_pt > 0.0 || self.stroke_width_pt > 0.0;
                if framed {
                    let mut args = vec![
                        "width: 100%".to_string(),
                        "height: 100%".to_string(),
                        "clip: true".to_string(),
                    ];
                    if self.inset_pt > 0.0 {
                        args.push(format!("inset: {}pt", format_num(self.inset_pt)));
                    }
                    if self.radius_pt > 0.0 {
                        args.push(format!("radius: {}pt", format_num(self.radius_pt)));
                    }
                    if self.stroke_width_pt > 0.0 {
                        args.push(format!(
                            "stroke: {}pt + {}",
                            format_num(self.stroke_width_pt),
                            self.stroke.to_typst()
                        ));
                    }
                    args.push(img);
                    Some(format!("background: block({})", args.join(", ")))
                } else {
                    Some(format!("background: {img}"))
                }
            },
            | BackgroundKind::Solid
            | BackgroundKind::LinearGradient
            | BackgroundKind::RadialGradient => {
                let paint = self.paint_typst()?;
                let framed =
                    self.inset_pt > 0.0 || self.radius_pt > 0.0 || self.stroke_width_pt > 0.0;
                if framed {
                    Some(format!(
                        "background: rect({})",
                        self.frame_rect_args(&paint)
                    ))
                } else {
                    Some(format!("fill: {paint}"))
                }
            },
        }
    }

    /// Arguments for a `#block(...)[...]` element background wrapper.
    #[must_use]
    pub fn block_args_typst(&self) -> Option<String> {
        let paint = match self.kind {
            | BackgroundKind::Solid
            | BackgroundKind::LinearGradient
            | BackgroundKind::RadialGradient => self.paint_typst()?,
            | BackgroundKind::None | BackgroundKind::Image => return None,
        };
        let mut args = vec!["width: 100%".to_string(), format!("fill: {paint}")];
        if self.inset_pt > 0.0 {
            args.push(format!("inset: {}pt", format_num(self.inset_pt)));
        }
        if self.radius_pt > 0.0 {
            args.push(format!("radius: {}pt", format_num(self.radius_pt)));
        }
        if self.stroke_width_pt > 0.0 {
            args.push(format!(
                "stroke: {}pt + {}",
                format_num(self.stroke_width_pt),
                self.stroke.to_typst()
            ));
        }
        Some(args.join(", "))
    }

    /// Human-readable summary for the inspector.
    #[must_use]
    pub fn summary(&self) -> String {
        match self.kind {
            | BackgroundKind::None => "Theme default".to_string(),
            | BackgroundKind::Solid => {
                let base = format!("Solid {}", self.solid.css_hex());
                if self.solid.alpha < 100 {
                    format!("{base} · {}% opacity", self.solid.alpha)
                } else {
                    base
                }
            },
            | BackgroundKind::LinearGradient => {
                format!("Linear gradient · {}°", format_num(self.angle_deg))
            },
            | BackgroundKind::RadialGradient => "Radial gradient".to_string(),
            | BackgroundKind::Image => {
                if self.image_path.trim().is_empty() {
                    "Image (no file selected)".to_string()
                } else {
                    format!("Image · {}", self.image_path)
                }
            },
        }
    }

    /// Generated Typst snippet shown in the modal preview.
    #[must_use]
    pub fn syntax_preview(
        &self,
        scope: BackgroundScope,
    ) -> String {
        match scope {
            | BackgroundScope::Element => {
                if let Some(args) = self.block_args_typst() {
                    format!("#block(\n  {args}\n)[\n  <selected block>\n]")
                } else {
                    "// No element background wrapper".to_string()
                }
            },
            | BackgroundScope::Slide | BackgroundScope::AllSlides => {
                let page_args = self.page_args_typst();
                let text_line = self
                    .text_color
                    .as_ref()
                    .map(|c| format!("  #set text(fill: {})\n", c.to_typst()));
                if page_args.is_none() && text_line.is_none() {
                    "// Theme default background (no wrapper)".to_string()
                } else {
                    let mut out = String::from("#[\n");
                    if let Some(args) = page_args {
                        out.push_str(&format!("  #set page({args})\n"));
                    }
                    if let Some(line) = text_line {
                        out.push_str(&line);
                    }
                    out.push_str("  <slide content>\n]");
                    out
                }
            },
        }
    }
}

/// Locate a scoped background wrapper (`#[ ... #set page(...) ... ]`) in a
/// slide chunk, allowing a preamble before it.
#[must_use]
pub fn find_slide_background_wrapper(chunk: &str) -> Option<Range<usize>> {
    let mut search_from = 0usize;
    while let Some(rel) = chunk[search_from..].find("#[") {
        let pos = search_from + rel;
        let line_start = chunk[..pos].rfind('\n').map_or(0, |i| i + 1);
        if chunk[line_start..pos].trim().is_empty() {
            let slice = &chunk[pos..];
            if let Some(close_rel) = find_balanced_closing_bracket(&slice[2..]) {
                let close = 2 + close_rel;
                let inner = &slice[2..close];
                if inner.contains("#set page(") || inner.contains("#set text(fill:") {
                    return Some(pos..pos + close + 1);
                }
            }
        }
        search_from = pos + 2;
    }
    None
}

/// Split a slide chunk into a leading preamble (imports, `#set`/`#show`
/// directives, comments, blank lines) and the actual slide content.
#[must_use]
pub fn split_slide_preamble(chunk: &str) -> (&str, &str) {
    let mut offset = 0usize;
    let mut depth = 0i32;
    for line in chunk.split_inclusive('\n') {
        let trimmed = line.trim();
        if depth > 0 {
            depth += bracket_delta(line);
            if depth < 0 {
                depth = 0;
            }
            offset += line.len();
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with("//") {
            offset += line.len();
            continue;
        }
        let is_directive = trimmed.starts_with("#set ")
            || trimmed.starts_with("#set(")
            || trimmed.starts_with("#show ")
            || trimmed.starts_with("#show:")
            || trimmed.starts_with("#import ")
            || trimmed.starts_with("#include ")
            || trimmed.starts_with("#let ");
        if is_directive {
            depth += bracket_delta(line);
            if depth < 0 {
                depth = 0;
            }
            offset += line.len();
            continue;
        }
        break;
    }
    (&chunk[..offset], &chunk[offset..])
}

fn bracket_delta(line: &str) -> i32 {
    let mut delta = 0i32;
    let mut in_quote = false;
    let mut escaped = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }
        if c == '/' && chars.peek() == Some(&'/') {
            break;
        }
        match c {
            | '(' | '[' | '{' => delta += 1,
            | ')' | ']' | '}' => delta -= 1,
            | _ => {},
        }
    }
    delta
}

/// Build a slide chunk wrapped with the given background, keeping any leading
/// preamble outside the wrapper.
#[must_use]
pub fn apply_slide_background(
    chunk: &str,
    spec: Option<&BackgroundSpec>,
) -> String {
    let (_, core) = strip_slide_background_wrapper(chunk);
    let (prefix, content) = split_slide_preamble(&core);
    let Some(spec) = spec.filter(|s| s.is_custom()) else {
        return core;
    };
    let mut set_lines = String::new();
    if let Some(args) = spec.page_args_typst() {
        set_lines.push_str(&format!("  #set page({args})\n"));
    }
    if let Some(ref tc) = spec.text_color {
        set_lines.push_str(&format!("  #set text(fill: {})\n", tc.to_typst()));
    }
    if set_lines.is_empty() {
        return core;
    }
    let body = indent_lines(content.trim_matches('\n'), 2);
    let wrapper = if body.trim().is_empty() {
        format!("#[\n{set_lines}]")
    } else {
        format!("#[\n{set_lines}{body}\n]")
    };
    let mut out = prefix.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&wrapper);
    if chunk.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Remove a slide background wrapper and return `(parsed_spec, inner_content)`.
#[must_use]
pub fn strip_slide_background_wrapper(chunk: &str) -> (Option<BackgroundSpec>, String) {
    let Some(range) = find_slide_background_wrapper(chunk) else {
        return (None, chunk.to_string());
    };
    let prefix = &chunk[..range.start];
    let slice = &chunk[range.clone()];
    let suffix = &chunk[range.end..];
    let Some(close_rel) = find_balanced_closing_bracket(&slice[2..]) else {
        return (None, chunk.to_string());
    };
    let close = 2 + close_rel;
    let inner = &slice[2..close];

    let mut spec = BackgroundSpec::default();
    spec.kind = BackgroundKind::None;
    let mut found = false;
    let mut cursor = 0usize;
    loop {
        let rest = &inner[cursor..];
        let trimmed_rest = rest.trim_start();
        cursor += rest.len() - trimmed_rest.len();
        let rest = &inner[cursor..];
        if rest.starts_with("#set page(") {
            let open = cursor + "#set page".len();
            let Some(paren_rel) = find_matching_paren(&inner[open..]) else {
                break;
            };
            let paren_end = open + paren_rel;
            let args = &inner[open + 1..paren_end];
            if let Some(parsed) = parse_page_args(args) {
                spec = parsed;
                found = true;
            }
            cursor = paren_end + 1;
        } else if rest.starts_with("#set text(") {
            let open = cursor + "#set text".len();
            let Some(paren_rel) = find_matching_paren(&inner[open..]) else {
                break;
            };
            let paren_end = open + paren_rel;
            let args = &inner[open + 1..paren_end];
            let named = named_args(args);
            if let Some(fill) = named_value(&named, "fill")
                && let Some(c) = BackgroundColor::from_typst(fill)
            {
                spec.text_color = Some(c);
                found = true;
            }
            cursor = paren_end + 1;
        } else {
            break;
        }
    }
    if !found {
        return (None, chunk.to_string());
    }
    let raw_content = &inner[cursor..];
    let content = dedent_lines(raw_content.trim_matches('\n'));
    let mut combined = String::new();
    combined.push_str(prefix);
    if !combined.is_empty() && !combined.ends_with('\n') && !content.is_empty() {
        combined.push('\n');
    }
    combined.push_str(content.trim_end_matches('\n'));
    if !suffix.is_empty() {
        let suffix_clean = suffix.trim_start_matches('\n');
        if !combined.is_empty() && !combined.ends_with('\n') && !suffix_clean.is_empty() {
            combined.push('\n');
        }
        combined.push_str(suffix_clean);
    }
    (Some(spec), combined)
}

/// Parse the arguments of `#set page(...)` into a [`BackgroundSpec`].
#[must_use]
pub fn parse_page_args(args: &str) -> Option<BackgroundSpec> {
    let named = named_args(args);
    let mut spec = BackgroundSpec::default();
    spec.kind = BackgroundKind::None;
    let mut found_any = false;

    if let Some(bg) = named_value(&named, "background") {
        found_any = true;
        parse_background_value(bg, &mut spec)?;
    }
    if let Some(fill) = named_value(&named, "fill") {
        if fill.trim() != "none" && fill.trim() != "auto" {
            if let Some((kind, start, mid, mid_pos, end, angle, rx, ry)) = parse_paint(fill) {
                found_any = true;
                if spec.kind == BackgroundKind::None || spec.kind != BackgroundKind::Image {
                    spec.kind = kind;
                    match kind {
                        | BackgroundKind::Solid => {
                            spec.solid = start;
                        },
                        | BackgroundKind::LinearGradient | BackgroundKind::RadialGradient => {
                            spec.grad_start = start;
                            spec.grad_mid = mid;
                            spec.grad_mid_pos = mid_pos;
                            spec.grad_end = end;
                            spec.angle_deg = angle;
                            spec.radial_x = rx;
                            spec.radial_y = ry;
                        },
                        | _ => {},
                    }
                }
            }
        }
    }
    if found_any {
        Some(spec)
    } else {
        None
    }
}

fn parse_background_value(
    value: &str,
    spec: &mut BackgroundSpec,
) -> Option<()> {
    let v = value.trim();
    if let Some(inner) = v.strip_prefix("rect(").and_then(|s| s.strip_suffix(')')) {
        let named = named_args(inner);
        if let Some(fill) = named_value(&named, "fill") {
            if let Some((kind, start, mid, mid_pos, end, angle, rx, ry)) = parse_paint(fill) {
                spec.kind = kind;
                match kind {
                    | BackgroundKind::Solid => spec.solid = start,
                    | BackgroundKind::LinearGradient | BackgroundKind::RadialGradient => {
                        spec.grad_start = start;
                        spec.grad_mid = mid;
                        spec.grad_mid_pos = mid_pos;
                        spec.grad_end = end;
                        spec.angle_deg = angle;
                        spec.radial_x = rx;
                        spec.radial_y = ry;
                    },
                    | _ => {},
                }
            }
        }
        if let Some(v) = named_value(&named, "inset") {
            spec.inset_pt = parse_length_pt(v).unwrap_or(0.0);
        }
        if let Some(v) = named_value(&named, "radius") {
            spec.radius_pt = parse_length_pt(v).unwrap_or(0.0);
        }
        if let Some(v) = named_value(&named, "stroke") {
            let (w, color) = parse_stroke(v);
            spec.stroke_width_pt = w;
            if let Some(c) = color {
                spec.stroke = c;
            }
        }
        return Some(());
    }
    if let Some(inner) = v.strip_prefix("block(").and_then(|s| s.strip_suffix(')')) {
        let named = named_args(inner);
        if let Some(v) = named_value(&named, "inset") {
            spec.inset_pt = parse_length_pt(v).unwrap_or(0.0);
        }
        if let Some(v) = named_value(&named, "radius") {
            spec.radius_pt = parse_length_pt(v).unwrap_or(0.0);
        }
        if let Some(v) = named_value(&named, "stroke") {
            let (w, color) = parse_stroke(v);
            spec.stroke_width_pt = w;
            if let Some(c) = color {
                spec.stroke = c;
            }
        }
        if let Some(fill) = named_value(&named, "fill") {
            if let Some((kind, start, mid, mid_pos, end, angle, rx, ry)) = parse_paint(fill) {
                spec.kind = kind;
                match kind {
                    | BackgroundKind::Solid => spec.solid = start,
                    | BackgroundKind::LinearGradient | BackgroundKind::RadialGradient => {
                        spec.grad_start = start;
                        spec.grad_mid = mid;
                        spec.grad_mid_pos = mid_pos;
                        spec.grad_end = end;
                        spec.angle_deg = angle;
                        spec.radial_x = rx;
                        spec.radial_y = ry;
                    },
                    | _ => {},
                }
            }
        }
        if let Some(img_args) = find_positional_image(inner) {
            if let Some((path, fit)) = parse_image_call(img_args) {
                spec.kind = BackgroundKind::Image;
                spec.image_path = path;
                spec.image_fit = fit;
            }
        }
        return Some(());
    }
    if let Some(inner) = v.strip_prefix("image(").and_then(|s| s.strip_suffix(')')) {
        if let Some((path, fit)) = parse_image_call(inner) {
            spec.kind = BackgroundKind::Image;
            spec.image_path = path;
            spec.image_fit = fit;
            return Some(());
        }
    }
    // Direct paint (e.g. `background: rgb(...)` or gradient).
    if let Some((kind, start, mid, mid_pos, end, angle, rx, ry)) = parse_paint(v) {
        spec.kind = kind;
        match kind {
            | BackgroundKind::Solid => spec.solid = start,
            | BackgroundKind::LinearGradient | BackgroundKind::RadialGradient => {
                spec.grad_start = start;
                spec.grad_mid = mid;
                spec.grad_mid_pos = mid_pos;
                spec.grad_end = end;
                spec.angle_deg = angle;
                spec.radial_x = rx;
                spec.radial_y = ry;
            },
            | _ => {},
        }
        return Some(());
    }
    None
}

fn find_positional_image(args: &str) -> Option<&str> {
    for part in split_args(args) {
        let p = part.trim();
        if !is_named_arg(p) && p.starts_with("image(") {
            return Some(p.strip_prefix("image(")?.strip_suffix(')')?);
        }
    }
    None
}

fn parse_image_call(args: &str) -> Option<(String, String)> {
    let mut path: Option<String> = None;
    let mut fit = "cover".to_string();
    for part in split_args(args) {
        let p = part.trim();
        if let Some((k, v)) = split_named(p) {
            if k == "fit" {
                fit = unquote(v).to_string();
            }
        } else if path.is_none() {
            let clean = unquote(p);
            if !clean.is_empty() {
                path = Some(clean.to_string());
            }
        }
    }
    path.map(|p| (p, fit))
}

/// Parsed paint representation.
#[allow(clippy::type_complexity)]
fn parse_paint(
    value: &str
) -> Option<(
    BackgroundKind,
    BackgroundColor,
    Option<BackgroundColor>,
    u8,
    BackgroundColor,
    f32,
    u8,
    u8,
)> {
    let v = value.trim();
    if let Some(inner) = v
        .strip_prefix("gradient.linear(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (stops, angle, _cx, _cy) = parse_gradient_parts(inner, false);
        if stops.is_empty() {
            return None;
        }
        let start = stops.first()?.1.clone();
        let end = stops.last()?.1.clone();
        let (mid, mid_pos) = if stops.len() >= 3 {
            (Some(stops[1].1.clone()), stops[1].0)
        } else {
            (None, 50)
        };
        return Some((
            BackgroundKind::LinearGradient,
            start,
            mid,
            mid_pos,
            end,
            angle,
            50,
            50,
        ));
    }
    if let Some(inner) = v
        .strip_prefix("gradient.radial(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (stops, _angle, cx, cy) = parse_gradient_parts(inner, true);
        if stops.is_empty() {
            return None;
        }
        let start = stops.first()?.1.clone();
        let end = stops.last()?.1.clone();
        let (mid, mid_pos) = if stops.len() >= 3 {
            (Some(stops[1].1.clone()), stops[1].0)
        } else {
            (None, 50)
        };
        return Some((
            BackgroundKind::RadialGradient,
            start,
            mid,
            mid_pos,
            end,
            135.0,
            cx,
            cy,
        ));
    }
    let color = BackgroundColor::from_typst(v)?;
    Some((
        BackgroundKind::Solid,
        color.clone(),
        None,
        50,
        color,
        135.0,
        50,
        50,
    ))
}

fn parse_gradient_parts(
    inner: &str,
    radial: bool,
) -> (Vec<(u8, BackgroundColor)>, f32, u8, u8) {
    let mut stops: Vec<(u8, BackgroundColor)> = Vec::new();
    let mut angle = 135.0_f32;
    let mut cx = 50_u8;
    let mut cy = 50_u8;
    for part in split_args(inner) {
        let p = part.trim();
        if let Some((k, v)) = split_named(p) {
            match k {
                | "angle" => {
                    angle = v
                        .trim()
                        .trim_end_matches("deg")
                        .trim()
                        .parse::<f32>()
                        .unwrap_or(angle);
                },
                | "center" => {
                    let clean = v.trim().trim_start_matches('(').trim_end_matches(')');
                    let coords = split_args(clean);
                    if coords.len() >= 2 {
                        cx = parse_percent(coords[0].trim()).unwrap_or(50);
                        cy = parse_percent(coords[1].trim()).unwrap_or(50);
                    }
                },
                | _ => {},
            }
            continue;
        }
        if p.starts_with('(') && p.ends_with(')') {
            let tuple = &p[1..p.len().saturating_sub(1)];
            let parts = split_args(tuple);
            if parts.len() >= 2 {
                let color = BackgroundColor::from_typst(parts[0].trim());
                let pos = parse_percent(parts[1].trim()).unwrap_or(0);
                if let Some(c) = color {
                    stops.push((pos, c));
                }
                continue;
            }
        }
        if let Some(color) = BackgroundColor::from_typst(p) {
            stops.push((0, color));
        }
    }
    // Normalize positions if none were specified explicitly.
    if stops.len() == 2 && stops[0].0 == 0 && stops[1].0 == 0 {
        stops[1].0 = 100;
    }
    let _ = radial;
    (stops, angle, cx, cy)
}

/// Strip an element background wrapper, returning `(spec, inner, callee)`.
#[must_use]
pub fn strip_block_background_wrapper(raw: &str) -> Option<(BackgroundSpec, String, String)> {
    let trimmed = raw.trim();
    let trimmed = trimmed.strip_prefix('#').unwrap_or(trimmed).trim_start();
    let (callee, after_callee) = if let Some(rest) = trimmed.strip_prefix("block(") {
        ("block", rest)
    } else if let Some(rest) = trimmed.strip_prefix("box(") {
        ("box", rest)
    } else {
        return None;
    };
    // Find the matching closing paren for the arguments (we stripped `(`).
    let close_rel = find_balanced_closing_paren_for_open(after_callee)?;
    let args = &after_callee[..close_rel];
    let after_args = after_callee[close_rel + 1..].trim_start();
    let body_start = after_args.strip_prefix('[')?;
    let body_close = find_balanced_closing_bracket(body_start)?;
    let body = &body_start[..body_close];

    let named = named_args(args);
    let fill = named_value(&named, "fill")?;
    let (kind, start, mid, mid_pos, end, angle, rx, ry) = parse_paint(fill)?;
    let mut spec = BackgroundSpec::default();
    spec.kind = kind;
    match kind {
        | BackgroundKind::Solid => spec.solid = start,
        | BackgroundKind::LinearGradient | BackgroundKind::RadialGradient => {
            spec.grad_start = start;
            spec.grad_mid = mid;
            spec.grad_mid_pos = mid_pos;
            spec.grad_end = end;
            spec.angle_deg = angle;
            spec.radial_x = rx;
            spec.radial_y = ry;
        },
        | _ => {},
    }
    if let Some(v) = named_value(&named, "inset") {
        spec.inset_pt = parse_length_pt(v).unwrap_or(0.0);
    }
    if let Some(v) = named_value(&named, "radius") {
        spec.radius_pt = parse_length_pt(v).unwrap_or(0.0);
    }
    if let Some(v) = named_value(&named, "stroke") {
        let (w, color) = parse_stroke(v);
        spec.stroke_width_pt = w;
        if let Some(c) = color {
            spec.stroke = c;
        }
    }
    Some((
        spec,
        dedent_lines(body.trim_matches('\n')),
        callee.to_string(),
    ))
}

/// Wrap inner content in a `#block(...)[...]` background wrapper.
#[must_use]
pub fn wrap_block_background(
    inner: &str,
    spec: &BackgroundSpec,
    callee: &str,
) -> String {
    let Some(args) = spec.block_args_typst() else {
        return inner.to_string();
    };
    let callee = if callee == "box" {
        "box"
    } else {
        "block"
    };
    let body = indent_lines(inner.trim_matches('\n'), 2);
    let arg_parts: Vec<&str> = split_args(&args);
    if arg_parts.len() <= 2 && args.len() <= 42 {
        format!("#{callee}({args})[\n{body}\n]")
    } else {
        let mut lines = String::new();
        for part in arg_parts {
            lines.push_str("  ");
            lines.push_str(part.trim());
            lines.push_str(",\n");
        }
        format!("#{callee}(\n{lines})[\n{body}\n]")
    }
}

fn find_balanced_closing_paren_for_open(s: &str) -> Option<usize> {
    // `s` starts right after `(`; find the matching `)` at depth 0.
    let mut depth = 0usize;
    let mut in_quote = false;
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
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }
        match c {
            | '(' => depth += 1,
            | ')' => {
                if depth == 0 {
                    return Some(i);
                }
                depth -= 1;
            },
            | _ => {},
        }
    }
    None
}

/// Parse a Typst stroke expression into `(width_pt, color)`.
#[must_use]
pub fn parse_stroke_typst(value: &str) -> (f32, Option<BackgroundColor>) {
    parse_stroke(value)
}

/// Build a Typst stroke expression from width and color.
#[must_use]
pub fn stroke_typst(
    width_pt: f32,
    color: &BackgroundColor,
) -> String {
    format!("{}pt + {}", format_num(width_pt.max(0.0)), color.to_typst())
}

/// Format a point value for Typst snippets.
#[must_use]
pub fn format_pt(value: f32) -> String {
    format_num(value)
}

/// Strip a `#text(fill: ...)[...]` color wrapper, returning `(color, inner)`.
#[must_use]
pub fn strip_text_color_wrapper(raw: &str) -> Option<(BackgroundColor, String)> {
    let trimmed = raw.trim();
    let trimmed = trimmed.strip_prefix('#').unwrap_or(trimmed).trim_start();
    let after = trimmed.strip_prefix("text(")?;
    let close = find_balanced_closing_paren_for_open(after)?;
    let args = &after[..close];
    let after_args = after[close + 1..].trim_start();
    let body_start = after_args.strip_prefix('[')?;
    let body_close = find_balanced_closing_bracket(body_start)?;
    let body = &body_start[..body_close];
    let named = named_args(args);
    let fill = named_value(&named, "fill")?;
    let color = BackgroundColor::from_typst(fill)?;
    Some((color, dedent_lines(body.trim_matches('\n'))))
}

/// Wrap raw block markup in a `#text(fill: ...)[...]` color wrapper.
#[must_use]
pub fn wrap_text_color(
    raw: &str,
    color: &BackgroundColor,
) -> String {
    let inner = strip_text_color_wrapper(raw).map_or_else(|| raw.to_string(), |(_, inner)| inner);
    let body = indent_lines(inner.trim_matches('\n'), 2);
    format!("#text(fill: {})[\n{body}\n]", color.to_typst())
}

/// Apply (or remove) a text color wrapper around raw block markup.
#[must_use]
pub fn apply_text_color(
    raw: &str,
    color: Option<&BackgroundColor>,
) -> String {
    if let Some(c) = color {
        wrap_text_color(raw, c)
    } else if let Some((_, inner)) = strip_text_color_wrapper(raw) {
        inner
    } else {
        raw.to_string()
    }
}

fn rgb_to_hsv(
    r: u8,
    g: u8,
    b: u8,
) -> (f32, f32, f32) {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let hue = if delta.abs() < f32::EPSILON {
        0.0
    } else if (max - rf).abs() < f32::EPSILON {
        60.0 * (((gf - bf) / delta) % 6.0)
    } else if (max - gf).abs() < f32::EPSILON {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };
    let hue = if hue < 0.0 {
        hue + 360.0
    } else {
        hue
    };
    let sat = if max.abs() < f32::EPSILON {
        0.0
    } else {
        delta / max
    };
    (hue, sat, max)
}

fn hsv_to_rgb(
    hue: f32,
    sat: f32,
    val: f32,
) -> (u8, u8, u8) {
    let h = hue.rem_euclid(360.0) / 60.0;
    let s = sat.clamp(0.0, 1.0);
    let v = val.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r1, g1, b1) = if h < 1.0 {
        (c, x, 0.0)
    } else if h < 2.0 {
        (x, c, 0.0)
    } else if h < 3.0 {
        (0.0, c, x)
    } else if h < 4.0 {
        (0.0, x, c)
    } else if h < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = v - c;
    let to_u8 = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to_u8(r1), to_u8(g1), to_u8(b1))
}

// -------------------------------------------------------------------------
// Small parsing / formatting helpers
// -------------------------------------------------------------------------

fn named_args(args: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in split_args(args) {
        if let Some((k, v)) = split_named(part.trim()) {
            out.push((k.to_string(), v.to_string()));
        }
    }
    out
}

fn named_value<'a>(
    named: &'a [(String, String)],
    key: &str,
) -> Option<&'a str> {
    named
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn split_named(part: &str) -> Option<(&str, &str)> {
    // Split on the first top-level `:`.
    let mut depth = 0usize;
    let mut in_quote = false;
    for (i, c) in part.char_indices() {
        match c {
            | '"' => in_quote = !in_quote,
            | '(' | '[' | '{' if !in_quote => depth += 1,
            | ')' | ']' | '}' if !in_quote => depth = depth.saturating_sub(1),
            | ':' if depth == 0 && !in_quote => {
                let key = part[..i].trim();
                if !key.is_empty()
                    && key
                        .chars()
                        .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '-')
                {
                    return Some((key, part[i + 1..].trim()));
                }
            },
            | _ => {},
        }
    }
    None
}

fn is_named_arg(part: &str) -> bool {
    split_named(part).is_some()
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let cleaned = hex.trim().trim_start_matches('#').trim();
    match cleaned.len() {
        | 3 => {
            let r = u8::from_str_radix(&cleaned[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&cleaned[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&cleaned[2..3], 16).ok()? * 17;
            Some((r, g, b))
        },
        | 6 => {
            let r = u8::from_str_radix(&cleaned[0..2], 16).ok()?;
            let g = u8::from_str_radix(&cleaned[2..4], 16).ok()?;
            let b = u8::from_str_radix(&cleaned[4..6], 16).ok()?;
            Some((r, g, b))
        },
        | _ => None,
    }
}

fn parse_percent(value: &str) -> Option<u8> {
    let v = value.trim().trim_end_matches('%').trim();
    let num: f32 = v.parse().ok()?;
    Some(num.round().clamp(0.0, 100.0) as u8)
}

fn parse_length_pt(value: &str) -> Option<f32> {
    let v = value.trim();
    if let Some(n) = v.strip_suffix("pt") {
        return n.trim().parse::<f32>().ok();
    }
    if let Some(n) = v.strip_suffix("cm") {
        return n.trim().parse::<f32>().ok().map(|x| x * 28.3465);
    }
    if let Some(n) = v.strip_suffix("mm") {
        return n.trim().parse::<f32>().ok().map(|x| x * 2.834_65);
    }
    if let Some(n) = v.strip_suffix("in") {
        return n.trim().parse::<f32>().ok().map(|x| x * 72.0);
    }
    v.parse::<f32>().ok()
}

fn parse_stroke(value: &str) -> (f32, Option<BackgroundColor>) {
    let mut width = 0.0_f32;
    let mut has_width = false;
    let mut color = None;
    for part in split_top_level_plus(value) {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if let Some(w) = parse_length_pt(p) {
            if w >= 0.0 {
                width = w;
                has_width = true;
                continue;
            }
        }
        if let Some(c) = BackgroundColor::from_typst(p) {
            color = Some(c);
        }
    }
    if !has_width && color.is_some() {
        width = 1.0;
    }
    (width, color)
}

fn split_top_level_plus(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut in_quote = false;
    let mut start = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            | '"' => in_quote = !in_quote,
            | '(' | '[' | '{' if !in_quote => depth += 1,
            | ')' | ']' | '}' if !in_quote => depth = depth.saturating_sub(1),
            | '+' if depth == 0 && !in_quote => {
                parts.push(&s[start..i]);
                start = i + 1;
            },
            | _ => {},
        }
    }
    parts.push(&s[start..]);
    parts
}

fn unquote(s: &str) -> &str {
    let t = s.trim();
    t.trim_matches('"').trim_matches('\'').trim()
}

fn escape_typst_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn format_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.005 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn indent_lines(
    text: &str,
    spaces: usize,
) -> String {
    let pad = " ".repeat(spaces);
    text.lines()
        .map(|line| {
            if line.trim().is_empty() {
                String::new()
            } else {
                format!("{pad}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn dedent_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let min_indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    if min_indent == 0 {
        return text.to_string();
    }
    lines
        .iter()
        .map(|l| {
            if l.len() >= min_indent {
                &l[min_indent..]
            } else {
                l.trim_start()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WysiwygBlock;
    use crate::model::ast_engine::TypstDocumentEngine;

    #[test]
    fn slide_background_round_trip_preserves_preamble() {
        let chunk = "// Cargo Slide Presentation\n#set page(width: 16cm, height: 9cm)\n#import \"slide.typ\": *\n\n= One\nHello world\n";
        let mut spec = BackgroundSpec::default();
        spec.kind = BackgroundKind::Solid;
        spec.solid = BackgroundColor::new("#1e293b");
        let wrapped = apply_slide_background(chunk, Some(&spec));
        assert!(wrapped.contains("#set page(width: 16cm, height: 9cm)"));
        assert!(wrapped.contains("#[\n  #set page(fill: rgb(\"#1e293b\"))"));
        let wrapper_pos = wrapped.find("#[").expect("wrapper present");
        let import_pos = wrapped.find("#import").expect("import present");
        assert!(import_pos < wrapper_pos);

        let (parsed, core) = strip_slide_background_wrapper(&wrapped);
        let parsed = parsed.expect("spec parsed");
        assert_eq!(parsed.kind, BackgroundKind::Solid);
        assert_eq!(parsed.solid.css_hex(), "#1e293b");
        assert!(core.contains("= One"));
        assert!(!core.contains("#set page(fill:"));
    }

    #[test]
    fn gradient_frame_round_trip() {
        let mut spec = BackgroundSpec::default();
        spec.kind = BackgroundKind::LinearGradient;
        spec.grad_start = BackgroundColor::new("#0ea5e9");
        spec.grad_mid = Some(BackgroundColor::with_alpha("#6366f1", 80));
        spec.grad_mid_pos = 45;
        spec.grad_end = BackgroundColor::new("#4f46e5");
        spec.angle_deg = 120.0;
        spec.inset_pt = 12.0;
        spec.radius_pt = 18.0;
        spec.stroke_width_pt = 2.0;
        spec.stroke = BackgroundColor::with_alpha("#ffffff", 40);
        let wrapped = apply_slide_background("= Two\nContent\n", Some(&spec));
        let (parsed, core) = strip_slide_background_wrapper(&wrapped);
        let parsed = parsed.expect("spec parsed");
        assert_eq!(parsed.kind, BackgroundKind::LinearGradient);
        assert_eq!(parsed.grad_start.css_hex(), "#0ea5e9");
        assert_eq!(
            parsed.grad_mid.as_ref().map(BackgroundColor::css_hex),
            Some("#6366f1".to_string())
        );
        assert_eq!(parsed.grad_mid_pos, 45);
        assert_eq!(parsed.grad_end.css_hex(), "#4f46e5");
        assert!((parsed.angle_deg - 120.0).abs() < 0.01);
        assert!((parsed.inset_pt - 12.0).abs() < 0.01);
        assert!((parsed.radius_pt - 18.0).abs() < 0.01);
        assert!((parsed.stroke_width_pt - 2.0).abs() < 0.01);
        assert_eq!(parsed.stroke.alpha, 40);
        assert!(core.contains("= Two"));
    }

    #[test]
    fn radial_and_image_parse() {
        let mut spec = BackgroundSpec::default();
        spec.kind = BackgroundKind::RadialGradient;
        spec.radial_x = 30;
        spec.radial_y = 40;
        spec.grad_start = BackgroundColor::new("#7c3aed");
        spec.grad_end = BackgroundColor::new("#0f172a");
        let wrapped = apply_slide_background("= Three\n", Some(&spec));
        let (parsed, _) = strip_slide_background_wrapper(&wrapped);
        let parsed = parsed.expect("radial parsed");
        assert_eq!(parsed.kind, BackgroundKind::RadialGradient);
        assert_eq!(parsed.radial_x, 30);
        assert_eq!(parsed.radial_y, 40);

        let mut img = BackgroundSpec::default();
        img.kind = BackgroundKind::Image;
        img.image_path = "assets/bg.png".to_string();
        img.image_fit = "contain".to_string();
        img.radius_pt = 12.0;
        let wrapped = apply_slide_background("= Four\n", Some(&img));
        let (parsed, _) = strip_slide_background_wrapper(&wrapped);
        let parsed = parsed.expect("image parsed");
        assert_eq!(parsed.kind, BackgroundKind::Image);
        assert_eq!(parsed.image_path, "assets/bg.png");
        assert_eq!(parsed.image_fit, "contain");
        assert!((parsed.radius_pt - 12.0).abs() < 0.01);
    }

    #[test]
    fn block_wrapper_round_trip() {
        let mut spec = BackgroundSpec::default();
        spec.kind = BackgroundKind::Solid;
        spec.solid = BackgroundColor::new("#eef2ff");
        spec.inset_pt = 8.0;
        spec.radius_pt = 8.0;
        spec.stroke_width_pt = 1.0;
        spec.stroke = BackgroundColor::with_alpha("#4f46e5", 25);
        let wrapped = wrap_block_background("= Hello\n", &spec, "block");
        assert!(wrapped.starts_with("#block("));
        let (parsed, inner, callee) =
            strip_block_background_wrapper(&wrapped).expect("block parsed");
        assert_eq!(callee, "block");
        assert_eq!(parsed.kind, BackgroundKind::Solid);
        assert_eq!(parsed.solid.css_hex(), "#eef2ff");
        assert!((parsed.inset_pt - 8.0).abs() < 0.01);
        assert_eq!(parsed.stroke.alpha, 25);
        assert!(inner.contains("= Hello"));
    }

    #[test]
    fn engine_parses_wrapped_slide_and_preserves_title_and_blocks() {
        let src = "#set page(width: 16cm, height: 9cm)\n\n= One\nHello world\n\n#pagebreak()\n\n= Two\nSecond slide\n";
        let mut engine = TypstDocumentEngine::from_source(src.to_string());
        let range = engine.slides[0].range.clone();
        let chunk = engine.source_text.get(range.clone()).unwrap();
        let mut spec = BackgroundSpec::default();
        spec.kind = BackgroundKind::Solid;
        spec.solid = BackgroundColor::new("#1e293b");
        let wrapped = apply_slide_background(chunk, Some(&spec));
        let new_src = format!(
            "{}{}{}",
            &engine.source_text[..range.start],
            wrapped,
            &engine.source_text[range.end..]
        );
        engine = TypstDocumentEngine::from_source(new_src);
        assert_eq!(engine.slides.len(), 2);
        assert_eq!(engine.slides[0].title, "One");
        assert!(engine.slides[0].blocks.iter().any(|b| {
            matches!(b, WysiwygBlock::Heading { title, .. } if title.contains("One"))
        }));
        assert_eq!(engine.slides[1].title, "Two");
        let (parsed, _) = strip_slide_background_wrapper(
            engine
                .source_text
                .get(engine.slides[0].range.clone())
                .unwrap(),
        );
        assert!(parsed.is_some());
    }

    #[test]
    fn slide_text_color_round_trip_and_preserves_background() {
        let mut spec = BackgroundSpec::default();
        spec.kind = BackgroundKind::Solid;
        spec.solid = BackgroundColor::new("#1a78d6");
        spec.text_color = Some(BackgroundColor::new("#ffffff"));
        let wrapped = apply_slide_background(
            "= Title
Body
",
            Some(&spec),
        );
        assert!(wrapped.contains("#set page(fill: rgb(\"#1a78d6\"))"));
        assert!(wrapped.contains("#set text(fill: rgb(\"#ffffff\"))"));
        let (parsed, core) = strip_slide_background_wrapper(&wrapped);
        let parsed = parsed.expect("parsed");
        assert_eq!(parsed.kind, BackgroundKind::Solid);
        assert_eq!(
            parsed.text_color.as_ref().map(BackgroundColor::css_hex),
            Some("#ffffff".to_string())
        );
        assert!(core.contains("= Title"));

        // Text-color-only wrapper
        let mut only_text = BackgroundSpec::default();
        only_text.kind = BackgroundKind::None;
        only_text.text_color = Some(BackgroundColor::new("#e11d48"));
        let wrapped = apply_slide_background(
            "= Title
",
            Some(&only_text),
        );
        assert!(wrapped.contains("#set text(fill: rgb(\"#e11d48\"))"));
        assert!(!wrapped.contains("#set page("));
        let (parsed, core) = strip_slide_background_wrapper(&wrapped);
        let parsed = parsed.expect("text parsed");
        assert_eq!(parsed.kind, BackgroundKind::None);
        assert_eq!(
            parsed.text_color.as_ref().map(BackgroundColor::css_hex),
            Some("#e11d48".to_string())
        );
        assert!(core.contains("= Title"));
    }

    #[test]
    fn element_text_color_wrapper_round_trip() {
        let color = BackgroundColor::new("#e11d48");
        let wrapped = wrap_text_color(
            "= Heading
",
            &color,
        );
        assert!(wrapped.starts_with("#text(fill: rgb(\"#e11d48\"))["));
        let (parsed, inner) = strip_text_color_wrapper(&wrapped).expect("parsed");
        assert_eq!(parsed.css_hex(), "#e11d48");
        assert!(inner.contains("= Heading"));
        let cleared = apply_text_color(&wrapped, None);
        assert!(cleared.contains("= Heading"));
        assert!(!cleared.contains("#text("));
    }

    #[test]
    fn hsv_color_round_trip() {
        let c = BackgroundColor::from_hsv(210.0, 0.8, 0.7, 80);
        let (h, s, v) = c.hsv();
        assert!((h - 210.0).abs() < 1.5);
        assert!((s - 0.8).abs() < 0.02);
        assert!((v - 0.7).abs() < 0.02);
        assert_eq!(c.alpha, 80);
    }

    #[test]
    fn engine_keeps_title_when_heading_is_wrapped_in_block() {
        let src = "= One\nHello world\n";
        let mut spec = BackgroundSpec::default();
        spec.kind = BackgroundKind::Solid;
        spec.solid = BackgroundColor::new("#eef2ff");
        let wrapped = wrap_block_background("= One\n", &spec, "block");
        let new_src = format!("{wrapped}\nHello world\n");
        let engine = TypstDocumentEngine::from_source(new_src);
        assert_eq!(engine.slides.len(), 1);
        assert_eq!(engine.slides[0].title, "One");
        assert!(!engine.slides[0].blocks.is_empty());
    }
}
