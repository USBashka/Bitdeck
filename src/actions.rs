use crate::{editor::Editor, files, layout::Control, search::Search, App, Focus, Overlay, Pending};
use rusterize::*;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Open,
    CopyDemo,
    Rename,
    Delete,
    Reveal,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Select,
    Find,
    Replace,
    Previous,
    Next,
    ReplaceOne,
    ReplaceAll,
    Case,
    Query,
    Value,
    Name,
    Confirm,
    Cancel,
}
use Action::*;

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Open => "Открыть",
            CopyDemo => "Сохранить копию…",
            Rename => "Переименовать…",
            Delete => "Удалить…",
            Reveal => "Показать в Проводнике",
            Undo => "Отменить",
            Redo => "Повторить",
            Cut => "Вырезать",
            Copy => "Копировать",
            Paste => "Вставить",
            Select => "Выделить всё",
            Find => "Найти…",
            Replace => "Заменить…",
            Previous => "Назад",
            Next => "Далее",
            Case => "Аа",
            ReplaceOne => "Заменить",
            ReplaceAll => "Заменить всё",
            Cancel => "Отмена",
            _ => "",
        }
    }
}

pub(super) struct Menu {
    pub target: Control,
    pub origin: Point,
    pub selected: Option<usize>,
}

impl Menu {
    pub fn items(&self) -> &'static [Action] {
        match self.target {
            Control::UserScript(_) => &[Open, Rename, Reveal, Delete],
            Control::Demo(_) => &[Open, CopyDemo],
            _ => &[Undo, Redo, Cut, Copy, Paste, Select, Find, Replace],
        }
    }
    pub fn rect(&self, size: Size) -> Rect {
        let w = 223.0;
        let h = self.items().len() as f32 * 30.0 + 8.0;
        Rect::new(
            self.origin.x.clamp(3.0, size.width - w - 3.0),
            self.origin.y.clamp(3.0, size.height - h - 3.0),
            w,
            h,
        )
    }
    pub fn item(&self, size: Size, i: usize) -> Rect {
        let r = self.rect(size);
        Rect::new(r.x + 4.0, r.y + 4.0 + 30.0 * i as f32, r.width - 8.0, 30.0)
    }
}

pub(super) enum Dialog {
    Search(bool),
    Rename(PathBuf),
    Delete { path: PathBuf, missing: bool },
}

#[derive(Default)]
pub(super) struct Actions {
    pub menu: Option<Menu>,
    pub dialog: Option<Dialog>,
    pub field: Option<Action>,
    pub search: Search,
    pub filename: Option<Editor>,
    pub message: String,
    pub drag_field: bool,
    pub generation: u64,
}

impl Actions {
    pub fn close(&mut self) {
        self.menu = None;
        self.dialog = None;
        self.field = None;
        self.filename = None;
        self.message.clear();
        self.drag_field = false;
        self.generation = self.generation.wrapping_add(1);
    }
    pub fn editor(&self, field: Action) -> Option<&Editor> {
        match field {
            Query => Some(&self.search.query),
            Value => Some(&self.search.replacement),
            Name => self.filename.as_ref(),
            _ => None,
        }
    }
    fn editor_mut(&mut self) -> Option<&mut Editor> {
        match self.field? {
            Query => Some(&mut self.search.query),
            Value => Some(&mut self.search.replacement),
            Name => self.filename.as_mut(),
            _ => None,
        }
    }
    pub fn box_rect(&self, app: &App) -> Rect {
        let size = app.layout.size;
        let h = match self.dialog {
            Some(Dialog::Search(true)) => 198.0,
            Some(Dialog::Search(false)) => 123.0,
            _ => 168.0,
        };
        let w = 360.0;
        if matches!(self.dialog, Some(Dialog::Search(_))) {
            Rect::new(size.width - w - 22.0, app.layout.monitor.y + 5.0, w, h)
        } else {
            Rect::new((size.width - w) * 0.5, (size.height - h) * 0.5, w, h)
        }
    }
    pub fn controls(&self, frame: Rect) -> Vec<(Action, Rect)> {
        let at = |x, y, w| Rect::new(frame.x + x, frame.y + y, w, 30.0);
        match self.dialog {
            Some(Dialog::Search(replace)) => {
                let mut c = vec![
                    (Query, at(12.0, 40.0, 285.0)),
                    (Case, at(304.0, 40.0, 44.0)),
                    (Previous, at(166.0, 80.0, 84.0)),
                    (Next, at(256.0, 80.0, 92.0)),
                    (Cancel, at(317.0, 5.0, 31.0)),
                ];
                if replace {
                    c.extend([
                        (Value, at(12.0, 117.0, 336.0)),
                        (ReplaceOne, at(113.0, 155.0, 103.0)),
                        (ReplaceAll, at(222.0, 155.0, 126.0)),
                    ]);
                }
                c
            }
            Some(Dialog::Rename(_)) => vec![
                (Name, at(12.0, 54.0, 336.0)),
                (Cancel, at(118.0, 124.0, 91.0)),
                (Confirm, at(215.0, 124.0, 133.0)),
            ],
            Some(Dialog::Delete { .. }) => vec![
                (Cancel, at(118.0, 124.0, 91.0)),
                (Confirm, at(215.0, 124.0, 133.0)),
            ],
            None => Vec::new(),
        }
    }
}

impl App {
    fn menu_command(&mut self, a: Action, target: Control, ctx: &mut Context) {
        match a {
            Open => self.activate(target, ctx),
            CopyDemo => {
                self.activate(target, ctx);
                self.file_dialog(true, ctx);
            }
            Rename | Delete | Reveal => {
                let Control::UserScript(i) = target else {
                    return;
                };
                let Some(path) = self.session.library_paths().get(i).cloned() else {
                    return;
                };
                if a == Reveal {
                    if let Err(e) = files::reveal_program(&path) {
                        self.session.notice = format!("Не удалось показать файл · {e}");
                    }
                } else if a == Rename {
                    let mut e =
                        Editor::new(&path.file_name().unwrap_or_default().to_string_lossy());
                    e.select_bytes(0..path.file_stem().unwrap_or_default().to_string_lossy().len());
                    self.actions.filename = Some(e);
                    self.actions.field = Some(Name);
                    self.actions.dialog = Some(Dialog::Rename(path));
                } else {
                    let missing = matches!(std::fs::symlink_metadata(&path), Err(e) if e.kind()==std::io::ErrorKind::NotFound);
                    self.actions.dialog = Some(Dialog::Delete { path, missing });
                }
            }
            Find | Replace => self.open_search(a == Replace),
            Undo | Redo | Copy | Cut | Paste | Select => {
                let key = match a {
                    Undo => 90,
                    Redo => 89,
                    Copy => 67,
                    Cut => 88,
                    Paste => 86,
                    _ => 65,
                };
                self.key(
                    Key::Unknown(key),
                    Modifiers {
                        control: true,
                        ..Default::default()
                    },
                    false,
                    ctx,
                );
            }
            _ => {}
        }
    }
    fn open_search(&mut self, replace: bool) {
        self.actions.close();
        self.focus = Focus::Code;
        let selection = self.session.editor.selected_text();
        if !selection.is_empty() && !selection.contains('\n') {
            self.actions.search.query.set_text(selection);
        }
        self.actions.search.query.select_all();
        self.actions.field = Some(Query);
        self.actions.dialog = Some(Dialog::Search(replace));
        self.refresh_search();
    }
    fn refresh_search(&mut self) {
        self.actions.search.refresh(self.session.editor.text());
        self.actions.message.clear();
        self.select_hit(0);
    }
    fn select_hit(&mut self, direction: i8) {
        if let Some(hit) = self
            .actions
            .search
            .choose(self.session.editor.range(), direction)
        {
            self.session.editor.select_bytes(hit);
            self.follow_code = false;
            self.follow_position(self.session.editor.cursor());
        }
    }
    fn dialog_command(&mut self, a: Action) {
        match a {
            Cancel => self.actions.close(),
            Previous | Next => {
                self.actions.message.clear();
                self.select_hit(if a == Previous { -1 } else { 1 });
            }
            Case => {
                self.actions.search.exact_case = !self.actions.search.exact_case;
                self.refresh_search();
            }
            ReplaceOne | ReplaceAll => {
                let search = &self.actions.search;
                let n = search.hits.len();
                if n == 0 {
                    return;
                }
                let r = self.session.editor.range();
                let changed = if a == ReplaceAll {
                    self.session
                        .editor
                        .replace_matches(&search.hits, search.replacement.text())
                } else if search.index(&r).is_some() {
                    self.session.editor.insert(search.replacement.text())
                } else {
                    self.select_hit(0);
                    return;
                };
                if changed {
                    self.session.changed();
                }
                self.refresh_search();
                if a == ReplaceAll {
                    self.actions.message = format!("Заменено: {n}");
                }
            }
            Confirm => {
                let result = match &self.actions.dialog {
                    Some(Dialog::Rename(path)) => {
                        files::rename_program(path, self.actions.filename.as_ref().unwrap().text())
                            .map(|next| self.session.file_moved(path, Some(&next)))
                    }
                    Some(Dialog::Delete {
                        path,
                        missing: true,
                    }) => {
                        self.session.file_moved(path, None);
                        Ok(())
                    }
                    Some(Dialog::Delete {
                        path,
                        missing: false,
                    }) => match files::recycle_program(path) {
                        Ok(()) => {
                            self.session.file_moved(path, None);
                            Ok(())
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                            self.session.file_moved(path, None);
                            Ok(())
                        }
                        Err(e) => Err(e),
                    },
                    _ => return,
                };
                match result {
                    Ok(()) => {
                        self.actions.close();
                        self.set_scroll(crate::layout::ScrollArea::Library, self.library_scroll);
                    }
                    Err(e) => self.actions.message = e.to_string(),
                }
            }
            _ => {}
        }
    }
    pub(super) fn tool_text(&mut self, text: &str) {
        let field = self.actions.field;
        if let Some(edit) = self.actions.editor_mut() {
            let single = text.replace(['\n', '\r'], " ");
            if edit.insert(&single) && field == Some(Query) {
                self.refresh_search();
            }
        }
    }
    pub(super) fn tool_key(&mut self, k: Key, m: Modifiers, ctx: &mut Context) -> bool {
        if self.popup != Overlay::None || self.guide_open {
            return false;
        }
        if let Some(menu) = &mut self.actions.menu {
            let n = menu.items().len();
            match k {
                Key::Escape => self.actions.close(),
                Key::Down => menu.selected = Some(menu.selected.map_or(0, |i| (i + 1) % n)),
                Key::Up => menu.selected = Some(menu.selected.map_or(n - 1, |i| (i + n - 1) % n)),
                Key::Enter => {
                    if let Some(i) = menu.selected {
                        let (a, t) = (menu.items()[i], menu.target);
                        self.actions.close();
                        self.menu_command(a, t, ctx);
                    }
                }
                _ => {}
            }
            return true;
        }
        let searching = matches!(self.actions.dialog, Some(Dialog::Search(_)));
        if (self.actions.dialog.is_none() || searching)
            && m.control
            && matches!(k, Key::Unknown(70 | 72))
        {
            self.open_search(k == Key::Unknown(72));
            return true;
        }
        if (self.actions.dialog.is_none() || searching) && k == Key::Unknown(114) {
            if self.actions.search.query.text().is_empty() {
                self.open_search(false);
            } else {
                self.actions.search.refresh(self.session.editor.text());
                self.select_hit(if m.shift { -1 } else { 1 });
            }
            return true;
        }
        if self.actions.dialog.is_none() {
            return false;
        }
        if k == Key::Escape {
            self.actions.close();
            return true;
        }
        if k == Key::Tab && matches!(self.actions.dialog, Some(Dialog::Search(true))) {
            self.actions.field = Some(if self.actions.field == Some(Query) {
                Value
            } else {
                Query
            });
            self.actions.editor_mut().unwrap().select_all();
            return true;
        }
        if k == Key::Enter {
            let a = if !searching {
                Confirm
            } else if m.control && matches!(self.actions.dialog, Some(Dialog::Search(true))) {
                ReplaceAll
            } else if self.actions.field == Some(Value) {
                ReplaceOne
            } else if m.shift {
                Previous
            } else {
                Next
            };
            self.dialog_command(a);
            return true;
        }
        let field = self.actions.field;
        let Some(e) = self.actions.editor_mut() else {
            return true;
        };
        let changed = match k {
            Key::Unknown(65) if m.control => {
                e.select_all();
                false
            }
            Key::Unknown(67 | 88) if m.control => {
                if !e.selected_text().is_empty() {
                    ctx.write_clipboard(e.selected_text().to_owned());
                    k == Key::Unknown(88) && e.delete()
                } else {
                    false
                }
            }
            Key::Unknown(86) if m.control => {
                self.pending.push((
                    ctx.read_clipboard(),
                    Pending::ToolPaste(self.actions.generation, field.unwrap()),
                ));
                false
            }
            Key::Unknown(90) if m.control => {
                if m.shift {
                    e.redo()
                } else {
                    e.undo()
                }
            }
            Key::Unknown(89) if m.control => e.redo(),
            Key::Left => {
                e.left(m.shift);
                false
            }
            Key::Right => {
                e.right(m.shift);
                false
            }
            Key::End => {
                e.end(m.shift);
                false
            }
            Key::Home => {
                e.home(m.shift);
                false
            }
            Key::Backspace => e.backspace(),
            Key::Delete => e.delete(),
            _ => false,
        };
        if changed && field == Some(Query) {
            self.refresh_search();
        }
        true
    }
    pub(super) fn tools_pointer(
        &mut self,
        phase: PointerPhase,
        p: Point,
        buttons: u32,
        ctx: &mut Context,
    ) -> bool {
        use PointerPhase::*;
        if self.popup != Overlay::None || self.guide_open {
            return false;
        }
        if let Some(menu) = &mut self.actions.menu {
            let row = (0..menu.items().len()).find(|&i| menu.item(self.layout.size, i).contains(p));
            if phase == Move {
                menu.selected = row;
            }
            if phase == Down {
                let chosen = row
                    .filter(|_| buttons & 1 != 0)
                    .map(|i| (menu.items()[i], menu.target));
                self.actions.close();
                if let Some((a, t)) = chosen {
                    self.menu_command(a, t, ctx);
                }
            }
            return true;
        }
        if self.actions.dialog.is_some() {
            let frame = self.actions.box_rect(self);
            let controls = self.actions.controls(frame);
            if phase == Up || phase == Cancel {
                self.actions.drag_field = false;
                return true;
            }
            let hit = controls
                .iter()
                .find(|(_, r)| r.contains(p))
                .map(|(a, _)| *a);
            if phase == Move && !self.actions.drag_field {
                return true;
            }
            if phase == Down
                && !frame.contains(p)
                && matches!(self.actions.dialog, Some(Dialog::Search(_)))
            {
                self.actions.close();
            } else {
                let field = if phase == Move {
                    self.actions.field
                } else {
                    hit
                };
                if let Some(f @ (Query | Value | Name)) = field {
                    self.actions.field = Some(f);
                    let rect = controls.iter().find(|(a, _)| *a == f).unwrap().1;
                    let e = self.actions.editor_mut().unwrap();
                    let first = field_start(e, rect);
                    let col = (first as isize + ((p.x - rect.x - 8.0) / 7.7).round() as isize)
                        .max(0) as usize;
                    e.set_cursor(0, col, phase == Move);
                    self.actions.drag_field = true;
                } else if phase == Down && buttons & 1 != 0 {
                    if let Some(a) = hit {
                        self.dialog_command(a);
                    }
                }
                return true;
            }
        }
        if phase == Down && buttons & 2 != 0 {
            if let Some(target @ (Control::UserScript(_) | Control::Demo(_) | Control::Code)) =
                self.hit(p)
            {
                if target == Control::Code {
                    self.focus = Focus::Code;
                    let sel = self.session.editor.range();
                    self.point_cursor(p, false);
                    if sel.contains(&self.session.editor.range().start) {
                        self.session.editor.select_bytes(sel);
                    }
                }
                self.down = None;
                self.actions.menu = Some(Menu {
                    target,
                    origin: p,
                    selected: None,
                });
            }
            return true;
        }
        false
    }
}

pub(super) fn field_start(e: &Editor, r: Rect) -> usize {
    e.cursor()
        .1
        .saturating_sub(((r.width - 18.0) / 7.7) as usize)
}
