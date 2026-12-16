//! Lightweight editable text buffer replacing `iced::widget::text_editor::Content`.
//!
//! The editor's document logic and the headless test-suite operate on this buffer.
//! The GPUI runtime mirrors user input into it (see [`TextAction::ReplaceAll`]).

use std::sync::Arc;

/// A line/column position (column is measured in characters).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// Cursor with an optional selection anchor (stored in `selection`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cursor {
    pub position: Position,
    pub selection: Option<Position>,
}

/// Logical movement granularity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    DocumentStart,
    DocumentEnd,
    LineStart,
    LineEnd,
    Left,
    Right,
    Up,
    Down,
}

/// Text mutation kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextEdit {
    Insert(char),
    Paste(Arc<String>),
    Backspace,
    Delete,
    Enter,
}

/// Action performed on a [`TextContent`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextAction {
    Edit(TextEdit),
    Move(Motion),
    Select(Motion),
    /// Replace the entire buffer (used when the GPUI input changes).
    ReplaceAll(String),
}

impl TextAction {
    /// Whether this action mutates the text content.
    #[must_use]
    pub const fn is_edit(&self) -> bool {
        matches!(self, Self::Edit(_) | Self::ReplaceAll(_))
    }
}

/// Simple editable text buffer with line/column cursor semantics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextContent {
    text: String,
    cursor: Cursor,
}

impl TextContent {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a buffer whose cursor sits at the end of the text.
    #[must_use]
    pub fn with_text(text: &str) -> Self {
        let mut content = Self {
            text: text.to_string(),
            cursor: Cursor::default(),
        };
        let lines = content.line_count();
        let last_line = lines.saturating_sub(1);
        let column = content.line_char_len(last_line);
        content.cursor.position = Position {
            line: last_line,
            column,
        };
        content
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.text.clone()
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Byte length of the buffer (matches iced `Content::len`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.text.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.text.lines().count().max(1)
    }

    #[must_use]
    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// Move the cursor (or set an explicit selection) directly.
    pub fn move_to(
        &mut self,
        cursor: Cursor,
    ) {
        self.cursor = cursor;
    }

    /// Return the selected text, if any.
    #[must_use]
    pub fn selection(&self) -> Option<String> {
        let anchor = self.cursor.selection?;
        let a = self.pos_to_offset(self.cursor.position);
        let b = self.pos_to_offset(anchor);
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        self.text.get(start..end).map(str::to_string)
    }

    /// Apply an action to the buffer.
    pub fn perform(
        &mut self,
        action: TextAction,
    ) {
        match action {
            | TextAction::ReplaceAll(new_text) => {
                *self = Self::with_text(&new_text);
            },
            | TextAction::Move(motion) => {
                let mut pos = self.cursor.position;
                pos = self.apply_motion(pos, motion);
                self.cursor = Cursor {
                    position: pos,
                    selection: None,
                };
            },
            | TextAction::Select(motion) => {
                let from = self.cursor.selection.unwrap_or(self.cursor.position);
                let to = self.apply_motion(from, motion);
                self.cursor.selection = Some(to);
            },
            | TextAction::Edit(edit) => self.apply_edit(edit),
        }
    }

    fn apply_edit(
        &mut self,
        edit: TextEdit,
    ) {
        // Replace the selection first for insert-like edits.
        match edit {
            | TextEdit::Insert(ch) => {
                self.delete_selection();
                let offset = self.pos_to_offset(self.cursor.position);
                self.text.insert(offset, ch);
                self.cursor.position = self.offset_to_pos(offset + ch.len_utf8());
                self.cursor.selection = None;
            },
            | TextEdit::Paste(text) => {
                self.delete_selection();
                let offset = self.pos_to_offset(self.cursor.position);
                self.text.insert_str(offset, &text);
                self.cursor.position = self.offset_to_pos(offset + text.len());
                self.cursor.selection = None;
            },
            | TextEdit::Enter => {
                self.delete_selection();
                let offset = self.pos_to_offset(self.cursor.position);
                self.text.insert(offset, '\n');
                self.cursor.position = self.offset_to_pos(offset + 1);
                self.cursor.selection = None;
            },
            | TextEdit::Backspace => {
                if self.cursor.selection.is_some() {
                    self.delete_selection();
                    return;
                }
                let offset = self.pos_to_offset(self.cursor.position);
                if offset > 0 {
                    let prev = self.text[..offset]
                        .char_indices()
                        .next_back()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    self.text.replace_range(prev..offset, "");
                    self.cursor.position = self.offset_to_pos(prev);
                }
            },
            | TextEdit::Delete => {
                if self.cursor.selection.is_some() {
                    self.delete_selection();
                    return;
                }
                let offset = self.pos_to_offset(self.cursor.position);
                if offset < self.text.len() {
                    let next = self.text[offset..]
                        .char_indices()
                        .nth(1)
                        .map(|(i, _)| offset + i)
                        .unwrap_or(self.text.len());
                    self.text.replace_range(offset..next, "");
                }
            },
        }
    }

    fn delete_selection(&mut self) {
        if let Some(anchor) = self.cursor.selection.take() {
            let a = self.pos_to_offset(self.cursor.position);
            let b = self.pos_to_offset(anchor);
            let (start, end) = if a <= b { (a, b) } else { (b, a) };
            if start < end && end <= self.text.len() {
                self.text.replace_range(start..end, "");
            }
            self.cursor.position = self.offset_to_pos(start);
        }
    }

    fn apply_motion(
        &self,
        pos: Position,
        motion: Motion,
    ) -> Position {
        let lines: Vec<&str> = self.text.split('\n').collect();
        let line_count = lines.len().max(1);
        let line = pos.line.min(line_count.saturating_sub(1));
        let line_chars = lines.get(line).map_or(0, |l| l.chars().count());
        let column = pos.column.min(line_chars);

        match motion {
            | Motion::DocumentStart => Position { line: 0, column: 0 },
            | Motion::DocumentEnd => {
                let last = line_count.saturating_sub(1);
                Position {
                    line: last,
                    column: lines.get(last).map_or(0, |l| l.chars().count()),
                }
            },
            | Motion::LineStart => Position { line, column: 0 },
            | Motion::LineEnd => {
                Position {
                    line,
                    column: line_chars,
                }
            },
            | Motion::Left => {
                if column > 0 {
                    Position {
                        line,
                        column: column - 1,
                    }
                } else if line > 0 {
                    let prev = line - 1;
                    Position {
                        line: prev,
                        column: lines.get(prev).map_or(0, |l| l.chars().count()),
                    }
                } else {
                    Position { line, column: 0 }
                }
            },
            | Motion::Right => {
                if column < line_chars {
                    Position {
                        line,
                        column: column + 1,
                    }
                } else if line + 1 < line_count {
                    Position {
                        line: line + 1,
                        column: 0,
                    }
                } else {
                    Position {
                        line,
                        column: line_chars,
                    }
                }
            },
            | Motion::Up => {
                let target = line.saturating_sub(1);
                let max_col = lines.get(target).map_or(0, |l| l.chars().count());
                Position {
                    line: target,
                    column: column.min(max_col),
                }
            },
            | Motion::Down => {
                let target = (line + 1).min(line_count.saturating_sub(1));
                let max_col = lines.get(target).map_or(0, |l| l.chars().count());
                Position {
                    line: target,
                    column: column.min(max_col),
                }
            },
        }
    }

    fn line_char_len(
        &self,
        line: usize,
    ) -> usize {
        self.text
            .split('\n')
            .nth(line)
            .map_or(0, |l| l.chars().count())
    }

    /// Convert a logical position into a byte offset (clamped).
    fn pos_to_offset(
        &self,
        pos: Position,
    ) -> usize {
        let mut line_start = 0usize;
        for (idx, line) in self.text.split('\n').enumerate() {
            let line_end = line_start + line.len();
            if idx == pos.line {
                return self.clamp_column_offset(line_start, line_end, pos.column);
            }
            if line_end >= self.text.len() {
                break;
            }
            line_start = line_end + 1;
        }
        self.text.len()
    }

    fn clamp_column_offset(
        &self,
        line_start: usize,
        line_end: usize,
        column: usize,
    ) -> usize {
        if column == usize::MAX {
            return line_end;
        }
        let slice = self.text.get(line_start..line_end).unwrap_or("");
        slice
            .char_indices()
            .nth(column)
            .map_or(line_end, |(i, _)| line_start + i)
    }

    /// Convert a byte offset into a logical position.
    fn offset_to_pos(
        &self,
        offset: usize,
    ) -> Position {
        let clamped = offset.min(self.text.len());
        let mut line = 0usize;
        let mut column = 0usize;
        for (idx, ch) in self.text.char_indices() {
            if idx >= clamped {
                break;
            }
            if ch == '\n' {
                line += 1;
                column = 0;
            } else {
                column += 1;
            }
        }
        Position { line, column }
    }
}

/// Backwards-compatible aliases mirroring the former iced text editor names.
pub type Content = TextContent;
/// Action alias.
pub type Action = TextAction;
/// Edit alias.
pub type Edit = TextEdit;
