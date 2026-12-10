use std::collections::VecDeque;
use std::ops::Range;

const HISTORY_LIMIT: usize = 512;

#[derive(Clone, Copy, Default)]
struct Caret {
    anchor: usize,
    head: usize,
}

struct Edit {
    start: usize,
    removed: String,
    inserted: String,
    before: Caret,
    after: Caret,
}

pub struct Editor {
    source: String,
    starts: Vec<usize>,
    caret: Caret,
    preferred_column: Option<usize>,
    undo_stack: VecDeque<Edit>,
    redo_stack: Vec<Edit>,
}

impl Editor {
    pub fn new(source: &str) -> Self {
        let source = normalize(source);
        Self {
            starts: line_starts(&source),
            source,
            caret: Caret::default(),
            preferred_column: None,
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn text(&self) -> &str {
        &self.source
    }

    pub fn set_text(&mut self, source: &str) {
        *self = Self::new(source);
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.source.split('\n')
    }

    pub fn line(&self, row: usize) -> &str {
        let Some(&start) = self.starts.get(row) else {
            return "";
        };
        let end = self
            .starts
            .get(row + 1)
            .map_or(self.source.len(), |n| n - 1);
        &self.source[start..end]
    }

    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    pub fn position_at(&self, byte: usize) -> (usize, usize) {
        let mut byte = byte.min(self.source.len());
        while !self.source.is_char_boundary(byte) {
            byte -= 1;
        }
        let row = self.starts.partition_point(|&start| start <= byte) - 1;
        (row, self.source[self.starts[row]..byte].chars().count())
    }

    pub fn byte_at(&self, row: usize, column: usize) -> usize {
        let row = row.min(self.line_count() - 1);
        let line = self.line(row);
        self.starts[row]
            + line
                .char_indices()
                .nth(column)
                .map_or(line.len(), |(byte, _)| byte)
    }

    pub fn cursor(&self) -> (usize, usize) {
        self.position_at(self.caret.head)
    }

    pub fn selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let range = self.range();
        (!range.is_empty()).then(|| (self.position_at(range.start), self.position_at(range.end)))
    }

    pub fn selected_text(&self) -> &str {
        &self.source[self.range()]
    }

    pub fn select_all(&mut self) {
        self.caret = Caret {
            anchor: 0,
            head: self.source.len(),
        };
        self.preferred_column = None;
    }

    pub fn set_cursor(&mut self, row: usize, column: usize, extend: bool) {
        self.move_to(self.byte_at(row, column), extend);
    }

    pub fn left(&mut self, extend: bool) {
        let range = self.range();
        let byte = if !extend && !range.is_empty() {
            range.start
        } else {
            self.previous_byte()
        };
        self.move_to(byte, extend);
    }

    pub fn right(&mut self, extend: bool) {
        let range = self.range();
        let byte = if !extend && !range.is_empty() {
            range.end
        } else {
            self.next_byte()
        };
        self.move_to(byte, extend);
    }

    pub fn up(&mut self, extend: bool) {
        self.vertical(-1, extend);
    }

    pub fn down(&mut self, extend: bool) {
        self.vertical(1, extend);
    }

    pub fn home(&mut self, extend: bool) {
        self.move_to(self.starts[self.cursor().0], extend);
    }

    pub fn end(&mut self, extend: bool) {
        let row = self.cursor().0;
        self.move_to(self.starts[row] + self.line(row).len(), extend);
    }

    pub fn insert(&mut self, text: &str) -> bool {
        self.replace(self.range(), normalize(text))
    }

    pub fn backspace(&mut self) -> bool {
        let mut range = self.range();
        if range.is_empty() {
            range.start = self.previous_byte();
        }
        self.replace(range, String::new())
    }

    pub fn delete(&mut self) -> bool {
        let mut range = self.range();
        if range.is_empty() {
            range.end = self.next_byte();
        }
        self.replace(range, String::new())
    }

    pub fn undo(&mut self) -> bool {
        let Some(edit) = self.undo_stack.pop_back() else {
            return false;
        };
        self.source
            .replace_range(edit.start..edit.start + edit.inserted.len(), &edit.removed);
        self.finish_edit(edit.before);
        self.redo_stack.push(edit);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(edit) = self.redo_stack.pop() else {
            return false;
        };
        self.source
            .replace_range(edit.start..edit.start + edit.removed.len(), &edit.inserted);
        self.finish_edit(edit.after);
        self.undo_stack.push_back(edit);
        true
    }

    pub(crate) fn select_bytes(&mut self, range: Range<usize>) {
        self.move_to(range.start, false);
        self.move_to(range.end, true);
    }

    pub(crate) fn replace_matches(&mut self, ranges: &[Range<usize>], replacement: &str) -> bool {
        let (Some(first), Some(last)) = (ranges.first(), ranges.last()) else {
            return false;
        };
        let mut result = String::new();
        let mut offset = first.start;
        for r in ranges {
            result.push_str(&self.source[offset..r.start]);
            result.push_str(replacement);
            offset = r.end;
        }
        self.replace(first.start..last.end, result)
    }

    pub(crate) fn range(&self) -> Range<usize> {
        self.caret.anchor.min(self.caret.head)..self.caret.anchor.max(self.caret.head)
    }

    fn move_to(&mut self, byte: usize, extend: bool) {
        self.caret.head = byte;
        if !extend {
            self.caret.anchor = byte;
        }
        self.preferred_column = None;
    }

    fn vertical(&mut self, delta: isize, extend: bool) {
        let (row, column) = self.cursor();
        let column = self.preferred_column.unwrap_or(column);
        let row = row.saturating_add_signed(delta);
        self.set_cursor(row, column, extend);
        self.preferred_column = Some(column);
    }

    fn previous_byte(&self) -> usize {
        self.source[..self.caret.head]
            .char_indices()
            .next_back()
            .map_or(0, |(byte, _)| byte)
    }

    fn next_byte(&self) -> usize {
        self.caret.head
            + self.source[self.caret.head..]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }

    fn replace(&mut self, range: Range<usize>, text: String) -> bool {
        let start = range.start;
        let end = start + text.len();
        if self.source[range.clone()] == text {
            self.move_to(end, false);
            return false;
        }
        let edit = Edit {
            start,
            removed: self.source[range.clone()].to_owned(),
            inserted: text,
            before: self.caret,
            after: Caret {
                anchor: end,
                head: end,
            },
        };
        self.source.replace_range(range, &edit.inserted);
        self.finish_edit(edit.after);
        if self.undo_stack.len() == HISTORY_LIMIT {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(edit);
        self.redo_stack.clear();
        true
    }

    fn finish_edit(&mut self, caret: Caret) {
        self.starts = line_starts(&self.source);
        self.caret = caret;
        self.preferred_column = None;
    }
}

fn normalize(source: &str) -> String {
    if source.contains('\r') {
        source.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        source.to_owned()
    }
}

fn line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(source.match_indices('\n').map(|(byte, _)| byte + 1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_positions_and_trailing_line() {
        let e = Editor::new("Ёж\r\n🙂>\n");
        assert_eq!(e.lines().collect::<Vec<_>>(), ["Ёж", "🙂>", ""]);
        assert_eq!(e.line_count(), 3);
        assert_eq!(e.position_at(7), (1, 0));
        assert_eq!(e.byte_at(1, 1), e.text().find('>').unwrap());
        assert_eq!(e.position_at(e.byte_at(1, 1)), (1, 1));
        assert_eq!(e.position_at(999), (2, 0));
    }

    #[test]
    fn keyboard_and_mouse_selection_undo() {
        let mut e = Editor::new("Код\n🙂++");
        e.set_cursor(1, 1, false);
        e.set_cursor(0, 1, true);
        assert_eq!(e.selected_text(), "од\n🙂");
        assert!(e.insert("ё\r\n"));
        assert_eq!(e.text(), "Кё\n++");
        assert!(e.undo());
        assert_eq!(e.cursor(), (0, 1));
        assert_eq!(e.selected_text(), "од\n🙂");
        assert!(e.redo());
        assert_eq!(e.cursor(), (1, 0));
        assert!(e.backspace());
        assert_eq!(e.text(), "Кё++");
        assert!(e.undo());
        e.end(true);
        assert_eq!(e.selected_text(), "++");
        assert!(e.delete());
        assert!(!e.redo());
    }

    #[test]
    fn vertical_motion_preserves_column_and_deletion_preserves_scalars() {
        let mut e = Editor::new("1234\nx\n🙂абв");
        e.end(false);
        e.down(false);
        assert_eq!(e.cursor(), (1, 1));
        e.down(false);
        assert_eq!(e.cursor(), (2, 4));
        e.home(false);
        e.right(true);
        assert_eq!(e.selected_text(), "🙂");
        e.left(false);
        assert_eq!(e.cursor(), (2, 0));
        assert!(e.delete());
        assert_eq!(e.line(2), "абв");
        e.up(false);
        e.left(true);
        assert_eq!(e.selected_text(), "\n");
        e.select_all();
        e.insert("");
        assert_eq!(e.line_count(), 1);
        assert!(!e.backspace());
        e.set_text("новый");
        assert!(!e.undo());
    }
}
