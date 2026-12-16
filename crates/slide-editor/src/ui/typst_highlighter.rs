//! Typst syntax highlighter powered by official `typst-syntax`.
//!
//! Provides both the legacy line-tokenizer API (used by unit tests) and a
//! `gpui-base` `InputHighlighter` adapter so the GPUI code editor gets real
//! syntax highlighting and line numbers.

use gpui::FontStyle;
use gpui::FontWeight;
use gpui::HighlightStyle;
use gpui::Hsla;
use gpui::rgb;
use gpui_component::Rope;
use gpui_component::input::EditorState;
use gpui_component::input::FoldRange;
use gpui_component::input::HighlightStyleResolver;
use gpui_component::input::InputEdit;
use gpui_component::input::InputHighlighter;
use std::ops::Range;
use typst_syntax::LinkedNode;
use typst_syntax::SyntaxKind;

/// Configuration settings for the Typst syntax highlighter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TypstHighlightSettings {
    pub is_dark: bool,
}

/// Token classification for Typst syntax highlighting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypstTokenType {
    Heading,
    Command,
    Keyword,
    Function,
    Math,
    ListMarker,
    String,
    Comment,
    RawCode,
    Number,
    Punctuation,
    Normal,
}

/// Tokenize a single line of Typst text using `typst_syntax`.
fn tokenize_line(line: &str) -> Vec<(Range<usize>, TypstTokenType)> {
    if line.trim().is_empty() {
        return Vec::new();
    }
    let root = typst_syntax::parse(line);
    let linked = LinkedNode::new(&root);
    let mut tokens = Vec::new();
    collect_tokens(&linked, &mut tokens);
    tokens
}

/// Tokenize an entire document, returning byte ranges relative to the source.
fn tokenize_source(source: &str) -> Vec<(Range<usize>, TypstTokenType)> {
    if source.trim().is_empty() {
        return Vec::new();
    }
    let root = typst_syntax::parse(source);
    let linked = LinkedNode::new(&root);
    let mut tokens = Vec::new();
    collect_tokens(&linked, &mut tokens);
    tokens.sort_by_key(|(range, _)| range.start);
    tokens
}

fn collect_tokens(
    node: &LinkedNode,
    tokens: &mut Vec<(Range<usize>, TypstTokenType)>,
) {
    let kind = node.kind();
    let range = node.range();
    if let Some(token_type) = classify_syntax_kind(kind, node) {
        if range.start < range.end {
            tokens.push((range, token_type));
        }
        return;
    }
    for child in node.children() {
        collect_tokens(&child, tokens);
    }
}

fn classify_syntax_kind(
    kind: SyntaxKind,
    node: &LinkedNode,
) -> Option<TypstTokenType> {
    match kind {
        | SyntaxKind::LineComment | SyntaxKind::BlockComment => Some(TypstTokenType::Comment),
        | SyntaxKind::Heading | SyntaxKind::HeadingMarker => Some(TypstTokenType::Heading),
        | SyntaxKind::Equation | SyntaxKind::Math | SyntaxKind::Dollar => {
            Some(TypstTokenType::Math)
        },
        | SyntaxKind::Raw | SyntaxKind::RawLang | SyntaxKind::RawDelim | SyntaxKind::RawTrimmed => {
            Some(TypstTokenType::RawCode)
        },
        | SyntaxKind::ListMarker | SyntaxKind::EnumMarker | SyntaxKind::TermMarker => {
            Some(TypstTokenType::ListMarker)
        },
        | SyntaxKind::Str => Some(TypstTokenType::String),
        | SyntaxKind::Int | SyntaxKind::Float | SyntaxKind::Numeric => Some(TypstTokenType::Number),
        | SyntaxKind::Let
        | SyntaxKind::Set
        | SyntaxKind::Show
        | SyntaxKind::Import
        | SyntaxKind::Include
        | SyntaxKind::If
        | SyntaxKind::Else
        | SyntaxKind::For
        | SyntaxKind::While
        | SyntaxKind::Return
        | SyntaxKind::Context
        | SyntaxKind::Break
        | SyntaxKind::Continue => Some(TypstTokenType::Keyword),
        | SyntaxKind::Hash => Some(TypstTokenType::Command),
        | SyntaxKind::Ident => {
            if let Some(prev) = node.prev_leaf()
                && prev.kind() == SyntaxKind::Hash
            {
                Some(TypstTokenType::Command)
            } else if let Some(parent) = node.parent()
                && (parent.kind() == SyntaxKind::FuncCall
                    || parent.kind() == SyntaxKind::FieldAccess)
            {
                Some(TypstTokenType::Function)
            } else {
                None
            }
        },
        | SyntaxKind::LeftBrace
        | SyntaxKind::RightBrace
        | SyntaxKind::LeftBracket
        | SyntaxKind::RightBracket
        | SyntaxKind::LeftParen
        | SyntaxKind::RightParen => Some(TypstTokenType::Punctuation),
        | _ => None,
    }
}

/// Line-oriented highlighter retained for the standalone tokenizer tests.
pub struct TypstHighlighter {
    settings: TypstHighlightSettings,
    current_line: usize,
}

impl TypstHighlighter {
    #[must_use]
    pub fn new(settings: &TypstHighlightSettings) -> Self {
        Self {
            settings: *settings,
            current_line: 0,
        }
    }

    pub fn update(
        &mut self,
        new_settings: &TypstHighlightSettings,
    ) {
        self.settings = *new_settings;
    }

    pub fn change_line(
        &mut self,
        line: usize,
    ) {
        self.current_line = line;
    }

    #[must_use]
    pub fn highlight_line(
        &mut self,
        line: &str,
    ) -> std::vec::IntoIter<(Range<usize>, TypstTokenType)> {
        tokenize_line(line).into_iter()
    }

    #[must_use]
    pub fn current_line(&self) -> usize {
        self.current_line
    }

    #[must_use]
    pub fn settings(&self) -> TypstHighlightSettings {
        self.settings
    }
}

/// Resolve the display style for a token type in the requested theme.
#[must_use]
pub fn token_style(
    token: TypstTokenType,
    is_dark: bool,
) -> HighlightStyle {
    let (color, weight, style): (Hsla, Option<FontWeight>, Option<FontStyle>) = match token {
        | TypstTokenType::Heading => {
            (
                if is_dark {
                    rgb(0x60a5fa).into()
                } else {
                    rgb(0x2563eb).into()
                },
                Some(FontWeight::BOLD),
                None,
            )
        },
        | TypstTokenType::Command => {
            (
                if is_dark {
                    rgb(0xc084fc).into()
                } else {
                    rgb(0x7c3aed).into()
                },
                None,
                None,
            )
        },
        | TypstTokenType::Keyword => {
            (
                if is_dark {
                    rgb(0xf472b6).into()
                } else {
                    rgb(0xdb2777).into()
                },
                Some(FontWeight::MEDIUM),
                None,
            )
        },
        | TypstTokenType::Function => {
            (
                if is_dark {
                    rgb(0x38bdf8).into()
                } else {
                    rgb(0x0284c7).into()
                },
                None,
                None,
            )
        },
        | TypstTokenType::Math => {
            (
                if is_dark {
                    rgb(0xfacc15).into()
                } else {
                    rgb(0xb45309).into()
                },
                None,
                Some(FontStyle::Italic),
            )
        },
        | TypstTokenType::ListMarker => {
            (
                if is_dark {
                    rgb(0xfb923c).into()
                } else {
                    rgb(0xea580c).into()
                },
                None,
                None,
            )
        },
        | TypstTokenType::String => {
            (
                if is_dark {
                    rgb(0x4ade80).into()
                } else {
                    rgb(0x16a34a).into()
                },
                None,
                None,
            )
        },
        | TypstTokenType::Comment => {
            (
                if is_dark {
                    rgb(0x64748b).into()
                } else {
                    rgb(0x94a3b8).into()
                },
                None,
                Some(FontStyle::Italic),
            )
        },
        | TypstTokenType::RawCode => {
            (
                if is_dark {
                    rgb(0x2dd4bf).into()
                } else {
                    rgb(0x0d9488).into()
                },
                None,
                None,
            )
        },
        | TypstTokenType::Number => {
            (
                if is_dark {
                    rgb(0xfb923c).into()
                } else {
                    rgb(0xc2410c).into()
                },
                None,
                None,
            )
        },
        | TypstTokenType::Punctuation => {
            (
                if is_dark {
                    rgb(0x94a3b8).into()
                } else {
                    rgb(0x64748b).into()
                },
                None,
                None,
            )
        },
        | TypstTokenType::Normal => {
            (
                if is_dark {
                    rgb(0xe2e8f0).into()
                } else {
                    rgb(0x1e293b).into()
                },
                None,
                None,
            )
        },
    };
    HighlightStyle {
        color: Some(color),
        font_weight: weight,
        font_style: style,
        ..Default::default()
    }
}

/// `gpui-base` editor highlighter for Typst source.
pub struct TypstInputHighlighter {
    is_dark: bool,
    styled: Vec<(Range<usize>, HighlightStyle)>,
}

impl TypstInputHighlighter {
    #[must_use]
    pub fn new(is_dark: bool) -> Self {
        Self {
            is_dark,
            styled: Vec::new(),
        }
    }

    fn rebuild(
        &mut self,
        source: &str,
    ) {
        let tokens = tokenize_source(source);
        let mut styled: Vec<(Range<usize>, HighlightStyle)> = tokens
            .into_iter()
            .map(|(range, ty)| (range, token_style(ty, self.is_dark)))
            .collect();
        styled.sort_by_key(|(range, _)| range.start);
        // Ensure strictly non-overlapping ranges.
        let mut merged: Vec<(Range<usize>, HighlightStyle)> = Vec::with_capacity(styled.len());
        for (range, style) in styled {
            if let Some(last) = merged.last() {
                if range.start < last.0.end {
                    continue;
                }
            }
            merged.push((range, style));
        }
        self.styled = merged;
    }
}

impl InputHighlighter for TypstInputHighlighter {
    fn language(&self) -> gpui::SharedString {
        "typst".into()
    }

    fn update(
        &mut self,
        _edit: Option<InputEdit>,
        text: &Rope,
        _folding: bool,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<EditorState>,
    ) {
        self.rebuild(&text.to_string());
    }

    fn styles(
        &self,
        range: &Range<usize>,
        _resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let mut out: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
        let mut cursor = range.start;
        for (r, style) in &self.styled {
            if r.end <= range.start {
                continue;
            }
            if r.start >= range.end {
                break;
            }
            let start = r.start.max(range.start);
            let end = r.end.min(range.end);
            if start > cursor {
                out.push((cursor..start, HighlightStyle::default()));
            }
            if start < end {
                out.push((start..end, *style));
                cursor = end;
            }
        }
        if cursor < range.end {
            out.push((cursor..range.end, HighlightStyle::default()));
        }
        out
    }

    fn fold_ranges(
        &self,
        _text: &Rope,
    ) -> Vec<FoldRange> {
        Vec::new()
    }
}

/// Build the highlighter factory used by GPUI code editors.
#[must_use]
pub fn typst_highlighter_factory(is_dark: bool) -> gpui_component::input::InputHighlighterFactory {
    std::rc::Rc::new(move |language| {
        if language.eq_ignore_ascii_case("typst") {
            Some(Box::new(TypstInputHighlighter::new(is_dark)))
        } else {
            None
        }
    })
}
