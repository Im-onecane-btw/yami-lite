//! The query line: text plus a caret, with readline-style editing and a selection.
//! Positions are byte offsets that always sit on char boundaries.

#[derive(Default, Debug, Clone)]
pub struct LineEditor {
    text: String,
    cursor: usize,
    /// The other end of the selection; the caret is one end, this is the other.
    anchor: Option<usize>,
}

impl LineEditor {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The selected byte range, if it is not empty.
    pub fn selection(&self) -> Option<std::ops::Range<usize>> {
        let a = self.anchor?;
        (a != self.cursor).then(|| a.min(self.cursor)..a.max(self.cursor))
    }

    pub fn selected_text(&self) -> Option<&str> {
        self.selection().map(|r| &self.text[r])
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.cursor = self.text.len();
    }

    /// Before a caret move: with `extend` the move grows the selection, without it the
    /// selection goes.
    pub fn select(&mut self, extend: bool) {
        if !extend {
            self.anchor = None;
        } else if self.anchor.is_none() {
            self.anchor = Some(self.cursor);
        }
    }

    /// Removes the selected text; false when nothing was selected.
    pub fn delete_selection(&mut self) -> bool {
        let sel = self.selection();
        self.anchor = None;
        let Some(r) = sel else { return false };
        self.text.replace_range(r.clone(), "");
        self.cursor = r.start;
        true
    }

    /// Types `s` over the selection, if any.
    pub fn insert(&mut self, s: &str) {
        self.delete_selection();
        self.text.insert_str(self.cursor, s);
        self.cursor += s.len();
    }

    pub fn backspace(&mut self) {
        if self.delete_selection() {
            return;
        }
        let start = self.prev_char(self.cursor);
        self.text.replace_range(start..self.cursor, "");
        self.cursor = start;
    }

    pub fn delete(&mut self) {
        if self.delete_selection() {
            return;
        }
        let end = self.next_char(self.cursor);
        self.text.replace_range(self.cursor..end, "");
    }

    pub fn delete_word_back(&mut self) {
        if self.delete_selection() {
            return;
        }
        let start = self.word_start(self.cursor);
        self.text.replace_range(start..self.cursor, "");
        self.cursor = start;
    }

    pub fn delete_to_start(&mut self) {
        self.anchor = None;
        self.text.replace_range(..self.cursor, "");
        self.cursor = 0;
    }

    pub fn delete_to_end(&mut self) {
        self.anchor = None;
        self.text.truncate(self.cursor);
    }

    /// One char left; a selection without `extend` collapses to its start instead.
    pub fn left(&mut self, extend: bool) {
        if let (false, Some(r)) = (extend, self.selection()) {
            self.anchor = None;
            self.cursor = r.start;
            return;
        }
        self.select(extend);
        self.cursor = self.prev_char(self.cursor);
    }

    pub fn right(&mut self, extend: bool) {
        if let (false, Some(r)) = (extend, self.selection()) {
            self.anchor = None;
            self.cursor = r.end;
            return;
        }
        self.select(extend);
        self.cursor = self.next_char(self.cursor);
    }

    pub fn word_left(&mut self, extend: bool) {
        self.select(extend);
        self.cursor = self.word_start(self.cursor);
    }

    pub fn word_right(&mut self, extend: bool) {
        self.select(extend);
        let rest = &self.text[self.cursor..];
        let skip_space = rest.len() - rest.trim_start().len();
        let word = rest[skip_space..]
            .find(char::is_whitespace)
            .unwrap_or(rest.len() - skip_space);
        self.cursor += skip_space + word;
    }

    pub fn home(&mut self, extend: bool) {
        self.select(extend);
        self.cursor = 0;
    }

    pub fn end(&mut self, extend: bool) {
        self.select(extend);
        self.cursor = self.text.len();
    }

    fn prev_char(&self, at: usize) -> usize {
        self.text[..at]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn next_char(&self, at: usize) -> usize {
        self.text[at..]
            .chars()
            .next()
            .map_or(at, |c| at + c.len_utf8())
    }

    /// Start of the word before `at`, skipping the spaces right before it.
    fn word_start(&self, at: usize) -> usize {
        let before = self.text[..at].trim_end();
        before.rfind(char::is_whitespace).map_or(0, |i| {
            i + before[i..].chars().next().map_or(1, char::len_utf8)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ed(text: &str) -> LineEditor {
        let mut e = LineEditor::default();
        e.insert(text);
        e
    }

    #[test]
    fn insert_and_backspace_multibyte() {
        let mut e = ed("привет");
        e.backspace();
        assert_eq!(e.text(), "приве");
        e.left(false);
        e.left(false);
        e.insert("ё");
        assert_eq!(e.text(), "приёве");
        assert_eq!(e.cursor(), "приё".len());
        e.delete();
        assert_eq!(e.text(), "приёе");
    }

    #[test]
    fn word_ops() {
        let mut e = ed("100 usd  в eur");
        e.delete_word_back();
        assert_eq!(e.text(), "100 usd  в ");
        e.delete_word_back();
        assert_eq!(e.text(), "100 usd  ");
        e.word_left(false);
        assert_eq!(e.cursor(), 4);
        e.word_right(false);
        assert_eq!(e.cursor(), 7);
        e.home(false);
        e.word_right(false);
        assert_eq!(e.cursor(), 3);
    }

    #[test]
    fn kill_lines() {
        let mut e = ed("hello world");
        e.word_left(false);
        e.delete_to_end();
        assert_eq!(e.text(), "hello ");
        e.left(false);
        e.delete_to_start();
        assert_eq!(e.text(), " ");
        assert_eq!(e.cursor(), 0);
    }

    #[test]
    fn edges_are_noops() {
        let mut e = LineEditor::default();
        e.backspace();
        e.delete();
        e.left(false);
        e.right(false);
        e.delete_word_back();
        e.word_right(false);
        assert_eq!((e.text(), e.cursor()), ("", 0));
    }

    #[test]
    fn selection() {
        let mut e = ed("100 usd в eur");
        e.select_all();
        assert_eq!(e.selected_text(), Some("100 usd в eur"));
        e.insert("5");
        assert_eq!((e.text(), e.selected_text()), ("5", None));

        let mut e = ed("hello world");
        e.word_left(true);
        assert_eq!(e.selected_text(), Some("world"));
        e.left(true);
        assert_eq!(e.selected_text(), Some(" world"));
        e.backspace();
        assert_eq!((e.text(), e.cursor()), ("hello", 5));

        let mut e = ed("abc");
        e.home(true);
        e.right(false);
        assert_eq!(
            (e.cursor(), e.selection()),
            (3, None),
            "a move without shift goes to the selection's end"
        );
        e.home(true);
        e.left(false);
        assert_eq!((e.cursor(), e.selection()), (0, None));
        e.end(true);
        e.end(true);
        assert_eq!(e.selected_text(), Some("abc"));
        e.delete();
        assert_eq!(e.text(), "");
        assert!(!e.delete_selection());
    }
}
