use crate::editor::Editor;
use std::ops::Range;

pub(super) struct Search {
    pub query: Editor,
    pub replacement: Editor,
    pub exact_case: bool,
    pub hits: Vec<Range<usize>>,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            query: Editor::new(""),
            replacement: Editor::new(""),
            exact_case: false,
            hits: Vec::new(),
        }
    }
}

impl Search {
    pub fn refresh(&mut self, source: &str) {
        self.hits.clear();
        let query = self.query.text();
        if query.is_empty() {
            return;
        }
        if self.exact_case || (query.is_ascii() && source.is_ascii()) {
            if self.exact_case {
                self.hits
                    .extend(source.match_indices(query).map(|(i, s)| i..i + s.len()));
            } else {
                self.hits.extend(
                    source
                        .to_ascii_lowercase()
                        .match_indices(&query.to_ascii_lowercase())
                        .map(|(i, s)| i..i + s.len()),
                );
            }
            return;
        }
        // Unicode lowercasing can change the byte length of a scalar (e.g. İ).
        let mut folded = String::new();
        let mut boundaries = Vec::new();
        for (byte, ch) in source.char_indices() {
            boundaries.push((folded.len(), byte));
            folded.extend(ch.to_lowercase());
        }
        boundaries.push((folded.len(), source.len()));
        for (i, s) in folded.match_indices(&query.to_lowercase()) {
            let original = |at| {
                boundaries
                    .binary_search_by_key(&at, |&(f, _)| f)
                    .ok()
                    .map(|n| boundaries[n].1)
            };
            if let (Some(start), Some(end)) = (original(i), original(i + s.len())) {
                self.hits.push(start..end);
            }
        }
    }

    pub fn index(&self, selected: &Range<usize>) -> Option<usize> {
        self.hits
            .binary_search_by_key(&selected.start, |r| r.start)
            .ok()
            .filter(|&i| self.hits[i] == *selected)
    }

    pub fn choose(&self, selection: Range<usize>, direction: i8) -> Option<Range<usize>> {
        let n = self.hits.len();
        if n == 0 {
            return None;
        }
        let i = if let Some(i) = self.index(&selection) {
            (i as isize + direction as isize).rem_euclid(n as isize) as usize
        } else if direction < 0 {
            (self.hits.partition_point(|r| r.end <= selection.start) + n - 1) % n
        } else {
            self.hits.partition_point(|r| r.start < selection.start) % n
        };
        Some(self.hits[i].clone())
    }
}
