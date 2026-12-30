// SPDX-License-Identifier: AGPL-3.0-only
//! UTF-8 safe single-line text selection and editing state for the address bar
//! and search bar.

/// Selection and caret state for a single-line UTF-8 text buffer.
///
/// Both `caret` and `anchor` are byte indices into the edited `&str` and are
/// always kept on valid UTF-8 character boundaries by every editing and
/// navigation method. When `caret == anchor`, the selection is collapsed to an
/// insertion cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextSelection {
    /// Active cursor byte offset in the text buffer.
    pub caret: usize,
    /// Fixed selection origin byte offset in the text buffer.
    pub anchor: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Word,
    Whitespace,
    Punctuation,
}

fn char_class(c: char) -> CharClass {
    if is_word_char(c) {
        CharClass::Word
    } else if c.is_whitespace() {
        CharClass::Whitespace
    } else {
        CharClass::Punctuation
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn snap_char_boundary(text: &str, pos: usize) -> usize {
    let mut idx = pos.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn prev_char_boundary(text: &str, pos: usize) -> usize {
    let clamped = snap_char_boundary(text, pos);
    text[..clamped]
        .char_indices()
        .next_back()
        .map_or(0, |(idx, _)| idx)
}

fn next_char_boundary(text: &str, pos: usize) -> usize {
    let clamped = snap_char_boundary(text, pos);
    text[clamped..]
        .chars()
        .next()
        .map_or(text.len(), |c| clamped + c.len_utf8())
}

fn prev_word_boundary(text: &str, pos: usize) -> usize {
    let clamped = snap_char_boundary(text, pos);
    let mut iter = text[..clamped].char_indices().rev().peekable();
    while let Some(&(_, c)) = iter.peek() {
        if is_word_char(c) {
            break;
        }
        iter.next();
    }
    let mut boundary = iter.peek().map_or(0, |&(idx, c)| idx + c.len_utf8());
    for (idx, c) in iter {
        if !is_word_char(c) {
            break;
        }
        boundary = idx;
    }
    boundary
}

fn next_word_boundary(text: &str, pos: usize) -> usize {
    let clamped = snap_char_boundary(text, pos);
    let mut iter = text[clamped..].char_indices().peekable();
    while let Some(&(_, c)) = iter.peek() {
        if is_word_char(c) {
            break;
        }
        iter.next();
    }
    let mut boundary = iter.peek().map_or(text.len(), |&(rel, _)| clamped + rel);
    for (rel, c) in iter {
        if !is_word_char(c) {
            break;
        }
        boundary = clamped + rel + c.len_utf8();
    }
    boundary
}

impl TextSelection {
    /// Create a collapsed selection (caret with no selected range) at `pos`.
    pub fn collapsed(pos: usize) -> Self {
        Self {
            caret: pos,
            anchor: pos,
        }
    }

    /// Return the ordered byte range `(start, end)` with `start <= end`.
    pub fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    /// Return `true` when a non-empty range is selected.
    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }

    /// Return the currently selected slice of `text`, clamping out-of-bounds or
    /// mid-codepoint offsets safely to valid UTF-8 boundaries.
    pub fn selected_str<'a>(&self, text: &'a str) -> &'a str {
        let (raw_start, raw_end) = self.range();
        let start = snap_char_boundary(text, raw_start);
        let end = snap_char_boundary(text, raw_end);
        &text[start..end]
    }

    /// Select the entire contents of `text`.
    pub fn select_all(&mut self, text: &str) {
        self.anchor = 0;
        self.caret = text.len();
    }

    /// Select the contiguous word, whitespace, or punctuation run containing
    /// `byte_pos` (intended for double-click selection).
    pub fn select_word_at(&mut self, text: &str, byte_pos: usize) {
        if text.is_empty() {
            self.anchor = 0;
            self.caret = 0;
            return;
        }

        let mut pos = snap_char_boundary(text, byte_pos);
        if pos == text.len() {
            pos = prev_char_boundary(text, pos);
        }

        let Some(pivot) = text[pos..].chars().next() else {
            self.anchor = 0;
            self.caret = 0;
            return;
        };
        let target_class = char_class(pivot);

        let mut start = pos;
        for (idx, c) in text[..pos].char_indices().rev() {
            if char_class(c) != target_class {
                break;
            }
            start = idx;
        }

        let mut end = pos + pivot.len_utf8();
        for (rel, c) in text[end..].char_indices() {
            if char_class(c) != target_class {
                break;
            }
            end = pos + pivot.len_utf8() + rel + c.len_utf8();
        }

        self.anchor = start;
        self.caret = end;
    }

    /// Move the caret one character (or one word when `ctrl` is `true`) to the
    /// left, extending the selection when `shift` is `true`.
    ///
    /// When `shift` and `ctrl` are both `false` and a selection is active, the
    /// selection collapses to its start.
    pub fn move_left(&mut self, text: &str, shift: bool, ctrl: bool) {
        self.clamp(text);
        if !shift && !ctrl && self.has_selection() {
            let (start, _) = self.range();
            self.caret = start;
            self.anchor = start;
            return;
        }
        let next = if ctrl {
            prev_word_boundary(text, self.caret)
        } else {
            prev_char_boundary(text, self.caret)
        };
        self.caret = next;
        if !shift {
            self.anchor = next;
        }
    }

    /// Move the caret one character (or one word when `ctrl` is `true`) to the
    /// right, extending the selection when `shift` is `true`.
    ///
    /// When `shift` and `ctrl` are both `false` and a selection is active, the
    /// selection collapses to its end.
    pub fn move_right(&mut self, text: &str, shift: bool, ctrl: bool) {
        self.clamp(text);
        if !shift && !ctrl && self.has_selection() {
            let (_, end) = self.range();
            self.caret = end;
            self.anchor = end;
            return;
        }
        let next = if ctrl {
            next_word_boundary(text, self.caret)
        } else {
            next_char_boundary(text, self.caret)
        };
        self.caret = next;
        if !shift {
            self.anchor = next;
        }
    }

    /// Move the caret to the start of the text, extending the selection when
    /// `shift` is `true`.
    pub fn move_home(&mut self, shift: bool) {
        self.caret = 0;
        if !shift {
            self.anchor = 0;
        }
    }

    /// Move the caret to the end of `text`, extending the selection when
    /// `shift` is `true`.
    pub fn move_end(&mut self, text: &str, shift: bool) {
        self.caret = text.len();
        if !shift {
            self.anchor = text.len();
        }
    }

    /// Insert `s` at the caret, replacing any active selection first.
    pub fn insert(&mut self, text: &mut String, s: &str) {
        self.clamp(text);
        let (start, end) = self.range();
        text.replace_range(start..end, s);
        let pos = start + s.len();
        self.caret = pos;
        self.anchor = pos;
    }

    /// Delete the active selection, or the character immediately preceding the
    /// caret when no selection is active.
    pub fn backspace(&mut self, text: &mut String) {
        self.clamp(text);
        if self.has_selection() {
            let (start, end) = self.range();
            text.replace_range(start..end, "");
            self.caret = start;
            self.anchor = start;
        } else if self.caret > 0 {
            let prev = prev_char_boundary(text, self.caret);
            text.replace_range(prev..self.caret, "");
            self.caret = prev;
            self.anchor = prev;
        }
    }

    /// Delete the active selection, or the character immediately following the
    /// caret when no selection is active.
    pub fn delete_forward(&mut self, text: &mut String) {
        self.clamp(text);
        if self.has_selection() {
            let (start, end) = self.range();
            text.replace_range(start..end, "");
            self.caret = start;
            self.anchor = start;
        } else if self.caret < text.len() {
            let next = next_char_boundary(text, self.caret);
            text.replace_range(self.caret..next, "");
            self.anchor = self.caret;
        }
    }

    /// Remove and return the currently selected text, or `None` when the
    /// selection is empty.
    pub fn cut(&mut self, text: &mut String) -> Option<String> {
        self.clamp(text);
        if !self.has_selection() {
            return None;
        }
        let (start, end) = self.range();
        let removed = text[start..end].to_owned();
        text.replace_range(start..end, "");
        self.caret = start;
        self.anchor = start;
        Some(removed)
    }

    /// Clamp both `caret` and `anchor` to valid UTF-8 character boundaries
    /// within `0..=text.len()`.
    pub fn clamp(&mut self, text: &str) {
        self.caret = snap_char_boundary(text, self.caret);
        self.anchor = snap_char_boundary(text, self.anchor);
    }
}

#[cfg(test)]
mod tests {
    use super::TextSelection;

    #[test]
    fn collapsed_and_range_basics() {
        let mut sel = TextSelection::collapsed(3);
        assert!(!sel.has_selection());
        assert_eq!(sel.range(), (3, 3));

        sel.anchor = 8;
        sel.caret = 2;
        assert!(sel.has_selection());
        assert_eq!(sel.range(), (2, 8));
    }

    #[test]
    fn utf8_multibyte_navigation_and_selection() {
        let text = "ñé🚀a";
        let mut sel = TextSelection::collapsed(0);

        sel.move_right(text, true, false);
        assert_eq!(sel.selected_str(text), "ñ");
        assert_eq!(sel.caret, "ñ".len());

        sel.move_right(text, true, false);
        assert_eq!(sel.selected_str(text), "ñé");

        sel.move_right(text, true, false);
        assert_eq!(sel.selected_str(text), "ñé🚀");

        sel.move_left(text, true, false);
        assert_eq!(sel.selected_str(text), "ñé");

        // Moving left without shift collapses to selection start.
        sel.move_left(text, false, false);
        assert!(!sel.has_selection());
        assert_eq!(sel.caret, 0);

        // Select all then move right without shift collapses to end.
        sel.select_all(text);
        assert_eq!(sel.selected_str(text), text);
        sel.move_right(text, false, false);
        assert!(!sel.has_selection());
        assert_eq!(sel.caret, text.len());
    }

    #[test]
    fn ctrl_word_movement_paths_and_unicode() {
        let text = "/home/niño/café_docs/🎉file";
        let mut sel = TextSelection::collapsed(0);

        sel.move_right(text, false, true);
        assert_eq!(&text[..sel.caret], "/home");

        sel.move_right(text, true, true);
        assert_eq!(sel.selected_str(text), "/niño");

        sel.move_right(text, false, true);
        assert!(!sel.has_selection());
        assert_eq!(&text[..sel.caret], "/home/niño/café_docs");

        sel.move_right(text, false, true);
        assert_eq!(sel.caret, text.len());

        sel.move_left(text, true, true);
        assert_eq!(sel.selected_str(text), "file");

        sel.move_left(text, true, true);
        assert_eq!(sel.selected_str(text), "café_docs/🎉file");

        sel.move_left(text, false, true);
        assert_eq!(&text[sel.caret..], "niño/café_docs/🎉file");
    }

    #[test]
    fn home_and_end_with_and_without_shift() {
        let text = "αβγδε";
        let mid = "αβ".len();
        let mut sel = TextSelection::collapsed(mid);

        sel.move_home(true);
        assert_eq!(sel.selected_str(text), "αβ");
        assert_eq!(sel.caret, 0);
        assert_eq!(sel.anchor, mid);

        sel.move_end(text, true);
        assert_eq!(sel.selected_str(text), "γδε");
        assert_eq!(sel.caret, text.len());

        sel.move_home(false);
        assert!(!sel.has_selection());
        assert_eq!(sel.caret, 0);

        sel.move_end(text, false);
        assert!(!sel.has_selection());
        assert_eq!(sel.caret, text.len());
    }

    #[test]
    fn double_click_select_word_at() {
        let text = "/home/café_ñandú/file.txt  🎉🎉";
        let mut sel = TextSelection::collapsed(0);

        // Inside multibyte word.
        let pos_cafe = text.find('é').unwrap();
        sel.select_word_at(text, pos_cafe);
        assert_eq!(sel.selected_str(text), "café_ñandú");

        // Mid-byte inside multibyte character still snaps cleanly.
        sel.select_word_at(text, pos_cafe + 1);
        assert_eq!(sel.selected_str(text), "café_ñandú");

        // On whitespace run.
        let pos_space = text.find("  ").unwrap();
        sel.select_word_at(text, pos_space);
        assert_eq!(sel.selected_str(text), "  ");

        // At end of string selects last token.
        sel.select_word_at(text, text.len());
        assert_eq!(sel.selected_str(text), "🎉🎉");

        // On empty string stays at (0, 0).
        sel.select_word_at("", 5);
        assert_eq!(sel, TextSelection::collapsed(0));
    }

    #[test]
    fn insert_replaces_selection_and_handles_unicode() {
        let mut text = String::from("hola 🌍 mundo");
        let start = text.find('🌍').unwrap();
        let end = start + '🌍'.len_utf8();
        let mut sel = TextSelection {
            anchor: start,
            caret: end,
        };

        sel.insert(&mut text, "español");
        assert_eq!(text, "hola español mundo");
        assert!(!sel.has_selection());
        assert_eq!(sel.caret, start + "español".len());

        // Insert at caret without selection.
        sel.insert(&mut text, "!");
        assert_eq!(text, "hola español! mundo");
    }

    #[test]
    fn backspace_and_delete_forward() {
        let mut text = String::from("a🚀ñé");
        let mut sel = TextSelection::collapsed(text.len());

        // Backspace single multibyte char.
        sel.backspace(&mut text);
        assert_eq!(text, "a🚀ñ");
        assert_eq!(sel.caret, text.len());

        // Backspace with selection removes entire selection.
        sel.move_left(&text, true, false);
        sel.move_left(&text, true, false);
        assert_eq!(sel.selected_str(&text), "🚀ñ");
        sel.backspace(&mut text);
        assert_eq!(text, "a");
        assert_eq!(sel, TextSelection::collapsed(1));

        // Backspace at start is a no-op.
        sel.move_home(false);
        sel.backspace(&mut text);
        assert_eq!(text, "a");

        // Delete forward single multibyte char.
        text = String::from("🎉ñx");
        sel = TextSelection::collapsed(0);
        sel.delete_forward(&mut text);
        assert_eq!(text, "ñx");
        assert_eq!(sel, TextSelection::collapsed(0));

        // Delete forward with selection removes entire selection.
        sel.select_all(&text);
        sel.delete_forward(&mut text);
        assert_eq!(text, "");
        assert_eq!(sel, TextSelection::collapsed(0));

        // Delete forward at end is a no-op.
        sel.delete_forward(&mut text);
        assert_eq!(text, "");
    }

    #[test]
    fn cut_returns_selection_or_none() {
        let mut text = String::from("uno dos tres");
        let mut sel = TextSelection::collapsed(4);
        assert_eq!(sel.cut(&mut text), None);
        assert_eq!(text, "uno dos tres");

        sel.select_word_at(&text, 4);
        assert_eq!(sel.cut(&mut text).as_deref(), Some("dos"));
        assert_eq!(text, "uno  tres");
        assert!(!sel.has_selection());
        assert_eq!(sel.caret, 4);
    }

    #[test]
    fn clamp_snaps_invalid_and_oob_offsets() {
        let text = "é🚀";
        let mut sel = TextSelection {
            anchor: 1,  // inside 'é' (2 bytes)
            caret: 999, // past end
        };
        sel.clamp(text);
        assert_eq!(sel.anchor, 0);
        assert_eq!(sel.caret, text.len());

        // Mid-emoji byte offset snaps back to emoji start.
        sel = TextSelection {
            anchor: 2,
            caret: 4, // inside '🚀' (bytes 2..6)
        };
        sel.clamp(text);
        assert_eq!(sel.anchor, 2);
        assert_eq!(sel.caret, 2);
        assert_eq!(sel.selected_str(text), "");
    }
}
