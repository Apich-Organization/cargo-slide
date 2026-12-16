//! Presentation (deck) theme settings: `slide-theme` dark/light + aspect ratio
//! parsing and source updates, with a document-level fallback for decks that
//! do not use `slide-theme`.

use crate::model::background::split_slide_preamble;
use crate::model::typst_utils::find_balanced_closing_paren;

const MARKER_PREFIX: &str = "// @cargo-slide-deck-theme:";
const DARK_FILL: &str = "rgb(\"#0f111a\")";
const DARK_TEXT: &str = "rgb(\"#e6edf3\")";

/// Extracted deck theme configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckThemeConfig {
    /// `"dark"` or `"light"`.
    pub theme: String,
    /// `"16-9"`, `"16-10"`, `"4-3"`, `"3-2"`.
    pub aspect_ratio: String,
    /// True when the deck uses `#show: slide-theme.with(...)`.
    pub uses_slide_theme: bool,
}

impl Default for DeckThemeConfig {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            aspect_ratio: "16-9".to_string(),
            uses_slide_theme: false,
        }
    }
}

/// Extract the current deck theme from Typst source.
#[must_use]
pub fn extract_deck_theme(source: &str) -> DeckThemeConfig {
    if let Some(args) = find_slide_theme_args(source) {
        let mut cfg = DeckThemeConfig {
            theme: "dark".to_string(),
            aspect_ratio: "16-9".to_string(),
            uses_slide_theme: true,
        };
        for part in split_top_args(&args) {
            if let Some((key, value)) = split_key_value(&part) {
                match key.as_str() {
                    | "theme" => cfg.theme = unquote(&value),
                    | "aspect-ratio" => cfg.aspect_ratio = unquote(&value),
                    | _ => {},
                }
            }
        }
        if cfg.theme != "light" && cfg.theme != "dark" {
            cfg.theme = "dark".to_string();
        }
        return cfg;
    }
    if let Some(theme) = marker_theme(source) {
        return DeckThemeConfig {
            theme,
            aspect_ratio: "16-9".to_string(),
            uses_slide_theme: false,
        };
    }
    DeckThemeConfig::default()
}

/// Update the deck theme (and optionally aspect ratio) in Typst source.
#[must_use]
pub fn update_deck_theme(
    source: &str,
    theme: &str,
    aspect_ratio: Option<&str>,
) -> String {
    let theme = if theme == "light" {
        "light"
    } else {
        "dark"
    };
    if let Some((start, end, args)) = find_slide_theme_call(source) {
        let mut parts: Vec<String> = Vec::new();
        let mut has_theme = false;
        let mut has_aspect = false;
        for part in split_top_args(&args) {
            if let Some((key, _value)) = split_key_value(&part) {
                if key == "theme" {
                    parts.push(format!("theme: \"{theme}\""));
                    has_theme = true;
                    continue;
                }
                if key == "aspect-ratio" && aspect_ratio.is_some() {
                    parts.push(format!(
                        "aspect-ratio: \"{}\"",
                        aspect_ratio.unwrap_or("16-9")
                    ));
                    has_aspect = true;
                    continue;
                }
            }
            parts.push(part);
        }
        if !has_theme {
            parts.insert(0, format!("theme: \"{theme}\""));
        }
        if let Some(ratio) = aspect_ratio
            && !has_aspect
        {
            parts.push(format!("aspect-ratio: \"{ratio}\""));
        }
        let new_call = format!("slide-theme.with({})", parts.join(", "));
        let mut out = source.to_string();
        out.replace_range(start..end, &new_call);
        return out;
    }

    if theme == "dark" {
        let block = format!(
            "{MARKER_PREFIX} dark\n#set page(fill: {DARK_FILL})\n#set text(fill: {DARK_TEXT})\n"
        );
        if let Some((start, end)) = find_marker_block(source) {
            let mut out = source.to_string();
            out.replace_range(start..end, &block);
            return out;
        }
        let (prefix, rest) = split_slide_preamble(source);
        let mut out = String::new();
        out.push_str(prefix);
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&block);
        if !rest.is_empty() {
            out.push('\n');
            out.push_str(rest);
        }
        out
    } else {
        if let Some((start, end)) = find_marker_block(source) {
            let mut out = source.to_string();
            out.replace_range(start..end, "");
            return out;
        }
        source.to_string()
    }
}

fn find_slide_theme_args(source: &str) -> Option<String> {
    find_slide_theme_call(source).map(|(_, _, args)| args)
}

/// Returns `(start, end, args)` of `slide-theme.with(...)`.
fn find_slide_theme_call(source: &str) -> Option<(usize, usize, String)> {
    let pos = source.find("slide-theme.with(")?;
    let after_open = pos + "slide-theme.with(".len();
    let after = source.get(after_open..)?;
    let close = find_balanced_closing_paren(after)?;
    let end = after_open + close + 1;
    Some((pos, end, after[..close].to_string()))
}

fn marker_theme(source: &str) -> Option<String> {
    for line in source.lines() {
        if let Some(rest) = line.trim().strip_prefix(MARKER_PREFIX) {
            let t = rest.trim();
            if t == "dark" || t == "light" {
                return Some(t.to_string());
            }
        }
    }
    None
}

/// Find our document-level deck theme block: marker line plus the `#set`
/// lines immediately following it.
fn find_marker_block(source: &str) -> Option<(usize, usize)> {
    let mut offset = 0usize;
    let mut start: Option<usize> = None;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim();
        if start.is_none() {
            if trimmed.starts_with(MARKER_PREFIX) {
                start = Some(offset);
            }
        } else {
            let is_our_set =
                trimmed.starts_with("#set page(fill:") || trimmed.starts_with("#set text(fill:");
            if !is_our_set {
                let mut end = offset;
                // Consume one trailing blank line that belongs to the block.
                if trimmed.is_empty() {
                    end = offset + line.len();
                }
                return Some((start.unwrap_or(offset), end));
            }
        }
        offset += line.len();
    }
    start.map(|s| (s, source.len()))
}

fn split_top_args(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut in_quote = false;
    let mut escaped = false;
    let mut start = 0usize;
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
            | '(' | '[' | '{' => depth += 1,
            | ')' | ']' | '}' => depth = depth.saturating_sub(1),
            | ',' if depth == 0 => {
                let part = s[start..i].trim();
                if !part.is_empty() {
                    parts.push(part.to_string());
                }
                start = i + 1;
            },
            | _ => {},
        }
    }
    let part = s[start..].trim();
    if !part.is_empty() {
        parts.push(part.to_string());
    }
    parts
}

fn split_key_value(part: &str) -> Option<(String, String)> {
    let mut depth = 0usize;
    let mut in_quote = false;
    for (i, c) in part.char_indices() {
        match c {
            | '"' => in_quote = !in_quote,
            | '(' | '[' | '{' if !in_quote => depth += 1,
            | ')' | ']' | '}' if !in_quote => depth = depth.saturating_sub(1),
            | ':' if depth == 0 && !in_quote => {
                let key = part[..i].trim();
                if key.is_empty()
                    || !key
                        .chars()
                        .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '-')
                {
                    return None;
                }
                return Some((key.to_string(), part[i + 1..].trim().to_string()));
            },
            | _ => {},
        }
    }
    None
}

fn unquote(s: &str) -> String {
    s.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_and_updates_slide_theme_preserving_other_args() {
        let src = "#import \"theme.typ\": *\n#show: slide-theme.with(aspect-ratio: \"16-9\", theme: \"dark\", footer: \"My, deck\")\n\n#slide(title: \"A\")[Hi]\n";
        let cfg = extract_deck_theme(src);
        assert!(cfg.uses_slide_theme);
        assert_eq!(cfg.theme, "dark");
        assert_eq!(cfg.aspect_ratio, "16-9");

        let updated = update_deck_theme(src, "light", Some("4-3"));
        let cfg = extract_deck_theme(&updated);
        assert_eq!(cfg.theme, "light");
        assert_eq!(cfg.aspect_ratio, "4-3");
        assert!(updated.contains("footer: \"My, deck\""));
        assert!(updated.contains("#slide(title: \"A\")"));
    }

    #[test]
    fn document_fallback_inserts_and_removes_dark_block() {
        let src = "// Cargo Slide Presentation\n#set page(width: 16cm, height: 9cm, margin: (x: 1.2cm, y: 1cm))\n#import \"slide.typ\": *\n#set text(font: \"Arial\", size: 14pt, fill: rgb(\"1e293b\"))\n\n= One\nHello\n";
        let cfg = extract_deck_theme(src);
        assert!(!cfg.uses_slide_theme);
        assert_eq!(cfg.theme, "light");

        let dark = update_deck_theme(src, "dark", None);
        assert!(dark.contains("// @cargo-slide-deck-theme: dark"));
        assert!(dark.contains("#set page(fill: rgb(\"#0f111a\"))"));
        assert!(dark.contains("#set text(fill: rgb(\"#e6edf3\"))"));
        // Inserted before slide content, after the original #set text line.
        let marker_pos = dark.find("// @cargo-slide-deck-theme: dark").unwrap();
        let original_text_pos = dark.find("#set text(font: \"Arial\"").unwrap();
        assert!(original_text_pos < marker_pos);
        assert!(dark.find("= One").unwrap() > marker_pos);
        let cfg = extract_deck_theme(&dark);
        assert_eq!(cfg.theme, "dark");

        let light = update_deck_theme(&dark, "light", None);
        assert_eq!(extract_deck_theme(&light).theme, "light");
        assert!(!light.contains("@cargo-slide-deck-theme"));
        assert!(light.contains("= One"));
    }
}
