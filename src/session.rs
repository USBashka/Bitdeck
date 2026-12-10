use crate::demos::DEMOS;
use crate::editor::Editor;
use crate::library::{same_path, Library};
use crate::vm::{CompileError, Machine, Status};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

const TICK_BUDGET: usize = 96_000;
const PREVIEW_BUDGET: usize = 5_000_000;
pub const SPEED_LABELS: [&str; 7] = ["1", "10", "100", "1 тыс.", "10 тыс.", "100 тыс.", "Макс."];
const RATES: [u32; 6] = [1, 10, 100, 1_000, 10_000, 100_000];

struct Document {
    detached: bool,
    name: String,
    path: Option<PathBuf>,
    editor: Editor,
    baseline: String,
    selected: Option<usize>,
}

impl Document {
    fn new(name: String, text: &str, selected: Option<usize>) -> Self {
        let editor = Editor::new(text);
        let baseline = editor.text().to_owned();
        Self {
            name,
            path: None,
            editor,
            detached: false,
            baseline,
            selected,
        }
    }
}

pub struct Session {
    detached: bool,
    pub editor: Editor,
    pub vm: Machine,
    pub name: String,
    pub path: Option<PathBuf>,
    pub selected: Option<usize>,
    pub running: bool,
    pub dirty: bool,
    pub fault: Option<CompileError>,
    pub notice: String,
    pub input: String,
    baseline: String,
    drafts: VecDeque<Document>,
    library: Library,
    resume_on_input: bool,
    speed: usize,
    fractional_steps: f64,
    first_tick: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        Self::with_library(Library::system())
    }

    pub(crate) fn with_library((library, issue): (Library, Option<std::io::Error>)) -> Self {
        let mut session = Self {
            detached: false,
            editor: Editor::new(""),
            vm: Machine::new("").expect("empty source is valid"),
            name: String::new(),
            path: None,
            selected: None,
            running: false,
            dirty: false,
            fault: None,
            notice: String::new(),
            input: String::new(),
            baseline: String::new(),
            drafts: VecDeque::new(),
            library,
            resume_on_input: false,
            speed: SPEED_LABELS.len() - 1,
            fractional_steps: 0.0,
            first_tick: true,
        };
        session.load_demo(0);
        if let Some(error) = issue {
            session.notice = format!("Не удалось прочитать библиотеку · {error}");
        }
        session
    }

    pub fn reset(&mut self) {
        self.restart_clock();
        self.running = false;
        self.resume_on_input = false;
        self.fault = None;
        self.vm = Machine::new(self.editor.text()).unwrap_or_else(|error| {
            self.fault = Some(error);
            Machine::new("").expect("empty source is valid")
        });
    }

    fn execute(&mut self, budget: usize) {
        match self.vm.run(budget) {
            Status::Halted => self.running = false,
            Status::Waiting => {
                self.resume_on_input = self.running;
                self.running = false;
            }
            Status::Ready => {}
        }
    }

    fn restart_clock(&mut self) {
        self.first_tick = true;
        self.fractional_steps = 0.0;
    }

    pub fn speed_index(&self) -> usize {
        self.speed
    }

    pub fn set_speed(&mut self, index: usize) {
        let next = index.min(SPEED_LABELS.len() - 1);
        if self.speed != next {
            self.speed = next;
            self.fractional_steps = 0.0;
        }
    }

    pub fn tick_elapsed(&mut self, delta: f64) {
        if !self.running {
            return;
        }
        let first = std::mem::replace(&mut self.first_tick, false);
        let budget = match RATES.get(self.speed) {
            None => TICK_BUDGET,
            Some(_) if first => 1,
            Some(rate) => {
                let elapsed = if delta.is_finite() {
                    delta.clamp(0.0, 0.1)
                } else {
                    0.0
                };
                let credit = self.fractional_steps + elapsed * f64::from(*rate);
                let steps = (credit + 1e-10).floor();
                self.fractional_steps = (credit - steps).max(0.0);
                steps as usize
            }
        };
        if budget > 0 {
            self.execute(budget);
        }
    }

    pub fn run_pause(&mut self) {
        if self.fault.is_some() {
            return;
        }
        if self.running {
            self.running = false;
            return;
        }
        match self.vm.status() {
            Status::Halted => self.reset(),
            Status::Waiting => {
                self.resume_on_input = true;
                return;
            }
            Status::Ready => {}
        }
        self.restart_clock();
        self.running = self.vm.status() == Status::Ready;
    }

    pub fn step(&mut self) {
        if self.fault.is_some() {
            return;
        }
        if self.vm.status() == Status::Halted {
            self.reset();
        }
        self.running = false;
        self.resume_on_input = false;
        self.vm.step();
    }

    pub fn send_input(&mut self) {
        if self.fault.is_some() {
            return;
        }
        if self.vm.status() == Status::Halted {
            self.reset();
        }
        self.input.push('\n');
        self.vm.push_input(&self.input);
        self.input.clear();
        if self.resume_on_input {
            self.restart_clock();
            self.running = true;
            self.resume_on_input = false;
        }
    }

    pub fn changed(&mut self) {
        self.dirty = self.detached || self.editor.text() != self.baseline;
        self.notice.clear();
        self.reset();
    }

    pub fn load_demo(&mut self, idx: usize) {
        let Some(demo) = DEMOS.get(idx) else { return };
        if self.selected == Some(idx) && self.dirty {
            return;
        }
        if let Some(position) = self.drafts.iter().position(|doc| doc.selected == Some(idx)) {
            let draft = self.drafts.remove(position).expect("existing draft index");
            self.switch(draft, false);
            return;
        }
        self.switch(
            Document::new(demo.file.to_owned(), demo.source, Some(idx)),
            false,
        );
        if self.fault.is_none() {
            self.running = true;
            self.execute(PREVIEW_BUDGET);
        }
    }

    pub fn new_file(&mut self) {
        self.switch(Document::new("Без имени.bf".to_owned(), "", None), false);
    }

    pub fn open_text(&mut self, path: PathBuf, text: &str) {
        let path = std::path::absolute(&path).unwrap_or(path);
        if self.restore_file_draft(&path) {
            return;
        }
        let mut document = Document::new(file_name(&path), text, None);
        document.path = Some(path.clone());
        self.switch(document, false);
        self.remember_file(&path, "Файл открыт");
    }

    pub fn saved(&mut self, path: PathBuf) {
        self.detached = false;
        let path = std::path::absolute(&path).unwrap_or(path);
        for draft in &mut self.drafts {
            if draft.path.as_deref().is_some_and(|p| same_path(p, &path)) {
                // Save As replaced the backing file. Keep its other edited buffer as a separate draft.
                draft.path = None;
            }
        }
        self.name = file_name(&path);
        self.path = Some(path.clone());
        self.selected = None;
        self.editor.text().clone_into(&mut self.baseline);
        self.dirty = false;
        self.notice = "Файл сохранён".to_owned();
        self.remember_file(&path, "Файл сохранён");
    }

    pub fn library_paths(&self) -> &[PathBuf] {
        self.library.paths()
    }

    pub(crate) fn file_moved(&mut self, old: &Path, new: Option<&Path>) {
        let notice = if new.is_some() {
            "Файл переименован"
        } else {
            "Запись удалена из библиотеки"
        };
        if self.is_open_path(old) {
            self.path = new.map(Path::to_owned);
            if let Some(new) = new {
                self.name = file_name(new);
            } else {
                self.dirty = true;
                self.detached = true;
            }
        }
        for draft in &mut self.drafts {
            if draft.path.as_deref().is_some_and(|p| same_path(p, old)) {
                draft.path = new.map(Path::to_owned);
                draft.detached = new.is_none();
                if let Some(new) = new {
                    draft.name = file_name(new);
                }
            }
        }
        let removed = self.library.forget(old);
        let added = new.map_or(Ok(()), |path| self.library.remember(path));
        self.notice = match removed.and(added) {
            Ok(()) => notice.to_owned(),
            Err(error) => format!("{notice}. Ошибка записи библиотеки · {error}"),
        };
    }

    pub fn is_open_path(&self, path: &Path) -> bool {
        self.path
            .as_deref()
            .is_some_and(|current| same_path(current, path))
    }

    fn remember_file(&mut self, path: &Path, action: &str) {
        if let Err(error) = self.library.remember(path) {
            self.notice = format!("{action}. Не удалось сохранить библиотеку · {error}");
        }
    }

    pub(crate) fn restore_file_draft(&mut self, path: &Path) -> bool {
        if self.dirty && self.is_open_path(path) {
            return true;
        }
        let Some(position) = self
            .drafts
            .iter()
            .position(|doc| doc.path.as_deref().is_some_and(|p| same_path(p, path)))
        else {
            return false;
        };
        let draft = self.drafts.remove(position).expect("existing draft index");
        self.switch(draft, false);
        self.remember_file(path, "Черновик открыт");
        true
    }

    pub fn draft_count(&self) -> usize {
        self.drafts.len()
    }

    pub fn restore_draft(&mut self) {
        if let Some(draft) = self.drafts.pop_back() {
            self.switch(draft, true);
        }
    }

    fn switch(&mut self, next: Document, rotate_drafts: bool) {
        let old = Document {
            detached: std::mem::replace(&mut self.detached, next.detached),
            name: std::mem::replace(&mut self.name, next.name),
            path: std::mem::replace(&mut self.path, next.path),
            editor: std::mem::replace(&mut self.editor, next.editor),
            baseline: std::mem::replace(&mut self.baseline, next.baseline),
            selected: std::mem::replace(&mut self.selected, next.selected),
        };
        if self.dirty {
            if rotate_drafts {
                self.drafts.push_front(old);
            } else {
                self.drafts.push_back(old);
            }
        }
        self.input.clear();
        self.changed();
    }

    pub fn status_label(&self) -> &'static str {
        if self.fault.is_some() {
            return "Ошибка";
        }
        if self.running {
            return "Выполняется";
        }
        match self.vm.status() {
            Status::Waiting => "Ожидание ввода",
            Status::Halted if self.vm.steps > 0 => "Завершено",
            Status::Ready if self.vm.steps > 0 => "Пауза",
            _ => "Готово",
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn execution_rate_uses_elapsed_time_and_never_charges_paused_time() {
        let mut s = Session::new();
        s.open_text("rate.bf".into(), "+[]");
        s.set_speed(1);
        s.run_pause();
        s.tick_elapsed(0.0);
        assert_eq!(s.vm.steps, 1);
        for _ in 0..60 {
            s.tick_elapsed(1.0 / 60.0);
        }
        assert_eq!(s.vm.steps, 11);
        s.run_pause();
        s.tick_elapsed(50.0);
        s.run_pause();
        s.tick_elapsed(50.0);
        assert_eq!(s.vm.steps, 12);
        s.set_speed(0);
        for _ in 0..10 {
            s.tick_elapsed(0.1);
        }
        assert_eq!(s.vm.steps, 13);
        s.set_speed(usize::MAX);
        assert_eq!(s.speed_index(), SPEED_LABELS.len() - 1);
        s.tick_elapsed(0.0);
        assert_eq!(s.vm.steps, 13 + TICK_BUDGET as u64);
    }

    #[test]
    fn step_pause_reset_and_restart_at_eof() {
        let mut s = Session::new();
        s.open_text("test.bf".into(), "++.");
        s.step();
        assert_eq!((s.vm.cell(0), s.vm.steps), (1, 1));
        s.run_pause();
        s.run_pause();
        s.tick_elapsed(1.0 / 60.0);
        assert_eq!(s.vm.steps, 1);
        s.run_pause();
        s.tick_elapsed(1.0 / 60.0);
        assert_eq!(s.vm.status(), Status::Halted);
        s.step();
        assert_eq!((s.vm.cell(0), s.vm.steps), (1, 1));
        s.reset();
        assert_eq!((s.vm.cell(0), s.vm.steps), (0, 0));
        s.run_pause();
        s.tick_elapsed(1.0 / 60.0);
        s.run_pause();
        s.tick_elapsed(1.0 / 60.0);
        assert_eq!((s.vm.output.as_str(), s.vm.steps), ("\u{2}", 3));
    }

    #[test]
    fn waiting_preserves_run_or_step_mode() {
        let mut s = Session::new();
        s.open_text("echo.bf".into(), ",.,.,.");
        s.run_pause();
        s.tick_elapsed(1.0 / 60.0);
        assert!(!s.running && s.vm.status() == Status::Waiting);
        s.input = "Ё".into();
        s.send_input();
        assert!(s.running);
        s.tick_elapsed(1.0 / 60.0);
        assert_eq!(s.vm.output, "Ё\n");
        s.step();
        assert_eq!(s.vm.status(), Status::Waiting);
        s.input = "Å".into();
        s.send_input();
        assert!(!s.running);
        s.tick_elapsed(1.0 / 60.0);
        assert_eq!(s.vm.steps, 0);
        s.step();
        assert_eq!(s.vm.steps, 1);
    }

    #[test]
    fn dirty_drafts_round_trip_without_losing_undo_or_other_buffers() {
        let mut s = Session::new();
        s.open_text("A.bf".into(), "+");
        s.editor.insert("Ё");
        s.changed();
        s.new_file();
        s.editor.insert("B");
        s.changed();
        s.new_file();
        s.editor.insert("C");
        s.changed();
        assert_eq!(s.draft_count(), 2);
        s.restore_draft();
        assert_eq!(s.editor.text(), "B");
        s.restore_draft();
        assert_eq!(s.editor.text(), "Ё+");
        assert!(s.dirty && s.editor.undo());
        s.changed();
        assert!(!s.dirty);
        assert_eq!(s.editor.text(), "+");
        s.restore_draft();
        assert_eq!(s.editor.text(), "C");
        s.saved("C.bf".into());
        assert!(!s.dirty);
    }

    #[test]
    fn errors_and_demo_drafts_follow_current_source() {
        let mut s = Session::new();
        s.editor.select_all();
        s.editor.insert("Ё[");
        s.changed();
        assert_eq!(s.fault.as_ref().unwrap().offset, 2);
        s.run_pause();
        assert!(!s.running);
        s.new_file();
        assert!(s.fault.is_none());
        s.load_demo(0);
        assert!(s.dirty);
        assert_eq!(s.editor.text(), "Ё[");
        assert_eq!(s.fault.as_ref().unwrap().offset, 2);
    }
}
