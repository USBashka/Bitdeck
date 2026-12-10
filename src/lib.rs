mod actions;
pub mod demos;
pub mod display;
pub mod editor;
mod files;
mod guide;
#[cfg(windows)]
mod icon_install;
mod icons;
mod layout;
mod library;
mod search;
pub mod session;
mod tape_motion;
mod ui;
pub mod vm;

use editor::Editor;
use layout::{Control, Layout, ScrollArea, ScrollBar};
use rusterize::native::{Cursor, FileDialog, NativeResponse, RequestId};
use rusterize::*;
use session::Session;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Code,
    Input,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Overlay {
    None,
    Map,
    Exit,
}
#[derive(Clone, Copy)]
enum Pending {
    ToolPaste(u64, actions::Action),
    Open,
    Save,
    Paste(Focus),
    Support,
}

pub struct App {
    actions: actions::Actions,
    session: Session,
    screen: display::Display,
    layout: Layout,
    monitor_width: Option<f32>,
    tape_height: f32,
    split_grab: f32,
    ctrl_down: bool,
    zoom_remainder: f32,
    tape_motion: tape_motion::TapeMotion,
    focus: Focus,
    input: Editor,
    first_row: usize,
    first_col: usize,
    library_scroll: f32,
    scroll_grab: f32,
    guide_open: bool,
    guide: guide::Guide,
    follow_code: bool,
    memory: Option<i16>,
    hex: bool,
    hover: Option<Control>,
    down: Option<(u64, Control)>,
    popup: Overlay,
    pending: Vec<(RequestId, Pending)>,
    cursor: Cursor,
    allow_exit: bool,
    exit_down: Option<bool>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            actions: Default::default(),
            session: Session::default(),
            screen: display::Display::default(),
            layout: Layout::new(Viewport::new(1220.0, 750.0, 1.0), None, 138.0, 15.0),
            monitor_width: None,
            tape_height: 138.0,
            split_grab: 0.0,
            ctrl_down: false,
            zoom_remainder: 0.0,
            tape_motion: Default::default(),
            focus: Focus::Code,
            input: Editor::new(""),
            first_row: 0,
            first_col: 0,
            library_scroll: 0.0,
            scroll_grab: 0.5,
            guide_open: false,
            guide: guide::Guide::default(),
            follow_code: true,
            memory: None,
            hex: false,
            hover: None,
            down: None,
            popup: Overlay::None,
            pending: Vec::new(),
            cursor: Cursor::Arrow,
            allow_exit: false,
            exit_down: None,
        }
    }
}

impl App {
    fn editing(&mut self) -> &mut Editor {
        match self.focus {
            Focus::Code => &mut self.session.editor,
            Focus::Input => &mut self.input,
        }
    }
    fn follow_position(&mut self, (row, col): (usize, usize)) {
        let rows = self.layout.rows();
        let cols = self.layout.cols();
        self.first_row = self
            .first_row
            .clamp((row + 1).saturating_sub(rows), row)
            .min(self.session.editor.line_count().saturating_sub(rows));
        self.first_col = self.first_col.clamp((col + 1).saturating_sub(cols), col);
    }
    fn after_edit(&mut self, changed: bool) {
        if self.focus == Focus::Code {
            if changed {
                self.session.changed();
            }
            self.follow_position(self.session.editor.cursor());
        }
    }
    fn new_view(&mut self) {
        self.actions.close();
        self.popup = Overlay::None;
        self.guide_open = false;
        self.follow_code = true;
        self.first_row = 0;
        self.first_col = 0;
        self.memory = None;
        self.snap_tape();
        self.input.set_text("");
        self.focus = if self.session.vm.status() == vm::Status::Waiting {
            Focus::Input
        } else {
            Focus::Code
        };
    }
    fn open_from_path(&mut self, path: &Path) {
        let opened = std::path::absolute(path).and_then(|path| {
            if self.session.restore_file_draft(&path) {
                match path.try_exists() {
                    Ok(false) => {
                        self.session.notice =
                            format!("Файл «{}» отсутствует. Черновик открыт", self.session.name)
                    }
                    Err(error) => {
                        self.session.notice =
                            format!("Черновик открыт. Не удалось проверить файл · {error}")
                    }
                    Ok(true) => {}
                }
            } else {
                let text = std::fs::read_to_string(&path)?;
                self.session
                    .open_text(path, text.trim_start_matches('\u{feff}'));
            }
            Ok(())
        });
        match opened {
            Ok(()) => {
                self.reveal_new_program();
                self.new_view();
            }
            Err(error) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.session.notice = if error.kind() == std::io::ErrorKind::NotFound {
                    format!("Файл «{name}» отсутствует")
                } else {
                    format!("Не удалось открыть «{name}» · {error}")
                };
            }
        }
    }
    pub fn from_path(path: &Path) -> Self {
        let mut app = Self::default();
        app.open_from_path(path);
        app
    }
    fn save_to_path(&mut self, path: &Path) {
        match files::write_program(path, self.session.editor.text()) {
            Ok(path) => {
                self.session.saved(path);
                self.reveal_new_program();
            }
            Err(error) => self.session.notice = format!("Не удалось сохранить файл · {error}"),
        }
    }
    fn reveal_new_program(&mut self) {
        if self
            .session
            .library_paths()
            .first()
            .is_some_and(|path| self.session.is_open_path(path))
        {
            self.library_scroll = 0.0;
        }
    }
    fn file_dialog(&mut self, save: bool, ctx: &mut Context) {
        let dialog = FileDialog {
            save,
            directory: false,
            title: if save {
                "Сохранить программу"
            } else {
                "Открыть программу"
            }
            .into(),
            suggested_name: if save {
                self.session.name.clone()
            } else {
                String::new()
            },
        };
        self.pending.push((
            ctx.file_dialog(dialog),
            if save { Pending::Save } else { Pending::Open },
        ));
    }
    fn result(&mut self, id: RequestId, result: Result<NativeResponse, Error>) {
        let Some(index) = self.pending.iter().position(|(key, _)| *key == id) else {
            return;
        };
        let (_, action) = self.pending.remove(index);
        match (action, result) {
            (Pending::ToolPaste(id, field), Ok(NativeResponse::Text(s)))
                if self.actions.generation == id && self.actions.field == Some(field) =>
            {
                self.tool_text(&s)
            }
            (Pending::Open, Ok(NativeResponse::Paths(paths))) => {
                if let Some(path) = paths.first() {
                    self.open_from_path(path);
                }
            }
            (Pending::Save, Ok(NativeResponse::Paths(paths))) => {
                if let Some(path) = paths.first() {
                    self.save_to_path(path);
                }
            }
            (Pending::Paste(focus), Ok(NativeResponse::Text(text)))
                if self.focus == focus && self.actions.dialog.is_none() =>
            {
                let text = if focus == Focus::Input {
                    text.trim_end_matches(['\n', '\r'])
                        .replace(['\n', '\r'], " ")
                } else {
                    text
                };
                let changed = self.editing().insert(&text);
                self.after_edit(changed);
            }
            (_, Err(error)) => self.session.notice = error.to_string(),
            _ => {}
        }
    }
    fn memory_start(&self) -> i16 {
        self.memory.unwrap_or_else(|| {
            self.session
                .vm
                .ptr
                .wrapping_sub((self.layout.tiles() / 2) as i16)
        })
    }
    fn snap_tape(&mut self) {
        self.tape_motion
            .snap(self.memory_start(), self.session.vm.ptr);
    }
    fn arrange(&mut self, viewport: Viewport, font: f32) {
        self.layout = Layout::new(viewport, self.monitor_width, self.tape_height, font);
        self.first_row = self.first_row.min(
            self.session
                .editor
                .line_count()
                .saturating_sub(self.layout.rows()),
        );
        self.set_scroll(ScrollArea::Library, self.library_scroll);
        if self.guide_open {
            self.guide.arrange(self.layout.article());
        }
    }
    fn zoom_code(&mut self, font: f32, position: Point) {
        let old = self.layout;
        let font = font.clamp(9.0, 30.0);
        if font == old.font {
            return;
        }
        let local = |layout: Layout| {
            (
                ((position.y - layout.code.y - 6.0) / layout.row_height)
                    .floor()
                    .max(0.0) as usize,
                ((position.x - layout.code.x - layout.gutter) / layout.char_width)
                    .round()
                    .max(0.0) as usize,
            )
        };
        let (row, col) = local(old);
        let anchor = (self.first_row + row, self.first_col + col);
        self.arrange(old.viewport, font);
        let (row, col) = local(self.layout);
        self.set_scroll(ScrollArea::Editor, anchor.0.saturating_sub(row) as f32);
        let line = anchor
            .0
            .min(self.session.editor.line_count().saturating_sub(1));
        self.first_col = anchor
            .1
            .saturating_sub(col)
            .min(self.session.editor.line(line).chars().count());
    }
    fn show_command(&mut self) {
        let error = self.session.fault.as_ref().map(|error| error.offset);
        if let Some(offset) =
            error.or_else(|| self.session.vm.current_instruction().map(|op| op.offset))
        {
            let pos = self.session.editor.position_at(offset);
            self.follow_position(pos);
            if error.is_some() {
                self.session.editor.set_cursor(pos.0, pos.1, false);
            }
        }
    }
    fn activate(&mut self, c: Control, ctx: &mut Context) {
        use Control::*;
        match c {
            Workspace => {
                self.guide_open = false;
                self.popup = Overlay::None;
            }
            Guide => {
                self.popup = Overlay::None;
                self.guide_open = true;
                self.guide.arrange(self.layout.article());
            }
            Topic(i) => {
                self.guide.select(i);
                self.guide.arrange(self.layout.article());
            }
            Support => self
                .pending
                .push((ctx.open_uri("https://boosty.to/usbashka"), Pending::Support)),
            Speed | Scroll(_) | SplitWidth | SplitHeight => {}
            Open => self.file_dialog(false, ctx),
            Save => match self.session.path.clone() {
                Some(path) => self.save_to_path(&path),
                None => self.file_dialog(true, ctx),
            },
            New => {
                self.session.new_file();
                self.new_view();
            }
            Demo(i) => {
                self.session.load_demo(i);
                self.new_view();
            }
            UserScript(i) => {
                if let Some(path) = self.session.library_paths().get(i).cloned() {
                    if !self.session.is_open_path(&path) {
                        self.open_from_path(&path);
                    }
                }
            }
            Draft => {
                self.session.restore_draft();
                self.new_view();
            }
            Map => self.popup = Overlay::Map,
            Run => {
                self.follow_code = true;
                self.session.run_pause();
                self.show_command();
            }
            Step => {
                self.follow_code = true;
                self.session.step();
                self.show_command();
            }
            Reset => {
                self.follow_code = true;
                self.session.reset();
                self.first_row = 0;
                self.first_col = 0;
                self.memory = None;
                self.snap_tape();
            }
            Input => self.focus = Focus::Input,
            Code => self.focus = Focus::Code,
            Send => {
                self.session.input = self.input.text().to_owned();
                self.session.send_input();
                self.input.set_text("");
                self.focus = Focus::Input;
            }
            MemoryLeft => {
                self.memory = Some(self.memory_start().wrapping_sub(self.layout.tiles() as i16))
            }
            MemoryRight => {
                self.memory = Some(self.memory_start().wrapping_add(self.layout.tiles() as i16))
            }
            Follow => self.memory = None,
            Base => self.hex = !self.hex,
        }
        if matches!(c, Run | Step) && self.session.vm.status() == vm::Status::Waiting {
            self.focus = Focus::Input;
        }
    }
    fn scroll_bar(&self, area: ScrollArea) -> Option<ScrollBar> {
        let drafts = self.session.draft_count() > 0;
        let (track, visible, total, offset) = match area {
            ScrollArea::Editor => (
                self.layout.code,
                self.layout.rows() as f32,
                self.session.editor.line_count() as f32,
                self.first_row as f32,
            ),
            ScrollArea::Library => {
                let r = self.layout.library(drafts);
                (
                    r,
                    r.height,
                    self.layout
                        .library_height(self.session.library_paths().len()),
                    self.library_scroll,
                )
            }
            ScrollArea::Guide => {
                let r = self.layout.article();
                (r, r.height, self.guide.height, self.guide.offset)
            }
        };
        ScrollBar::new(Layout::scroll_track(track), visible, total, offset)
    }
    fn set_scroll(&mut self, area: ScrollArea, offset: f32) {
        let offset = offset.clamp(0.0, self.scroll_bar(area).map_or(0.0, |bar| bar.max));
        match area {
            ScrollArea::Editor => {
                self.first_row = offset.round() as usize;
                self.follow_code = false;
            }
            ScrollArea::Library => self.library_scroll = offset,
            ScrollArea::Guide => self.guide.offset = offset,
        }
    }
    fn drag_scroll(&mut self, area: ScrollArea, y: f32) {
        if let Some(bar) = self.scroll_bar(area) {
            self.set_scroll(area, bar.offset_at(y, self.scroll_grab));
        }
    }
    fn point_speed(&mut self, x: f32) {
        let r = self.layout.rect(Control::Speed);
        let f = ((x - r.x - 6.0) / (r.width - 12.0)).clamp(0.0, 1.0);
        self.session
            .set_speed((f * (session::SPEED_LABELS.len() - 1) as f32).round() as usize);
    }
    fn hit(&self, p: Point) -> Option<Control> {
        if self.popup == Overlay::None {
            for area in [ScrollArea::Editor, ScrollArea::Library, ScrollArea::Guide] {
                if (area == ScrollArea::Guide) == self.guide_open
                    && self.scroll_bar(area).is_some_and(|s| s.track.contains(p))
                {
                    return Some(Control::Scroll(area));
                }
            }
        }
        self.layout.control(
            p,
            self.session.draft_count() > 0,
            self.popup == Overlay::Map,
            self.guide_open,
            self.library_scroll,
            self.session.library_paths().len(),
        )
    }
    fn point_cursor(&mut self, p: Point, extend: bool) {
        if self.focus == Focus::Input {
            let col = self
                .screen
                .input_index(self.layout.screen, p, &self.session.vm, &self.input);
            self.input.set_cursor(0, col, extend);
            return;
        }
        let r = self.layout.code;
        let row = (self.first_row as isize
            + ((p.y - r.y - 6.0) / self.layout.row_height).floor() as isize)
            .max(0) as usize;
        let col = (self.first_col as isize
            + ((p.x - r.x - self.layout.gutter) / self.layout.char_width).round() as isize)
            .max(0) as usize;
        self.session.editor.set_cursor(row, col, extend);
        if extend {
            self.follow_position(self.session.editor.cursor());
        }
    }
    fn pointer(&mut self, id: u64, phase: PointerPhase, p: Point, buttons: u32, ctx: &mut Context) {
        use PointerPhase::*;
        if self.tools_pointer(phase, p, buttons, ctx) {
            return;
        }
        if self.popup == Overlay::Exit {
            let choice = self.exit_choice(p);
            if phase == Down {
                self.exit_down = choice;
            }
            if phase == Up && choice.is_some() && self.exit_down.take() == choice {
                if choice == Some(true) {
                    self.allow_exit = true;
                    ctx.exit();
                } else {
                    self.popup = Overlay::None;
                }
            }
            return;
        }
        let hit = self.hit(p);
        self.hover = hit;
        let drag = self
            .down
            .map(|(_, c)| c)
            .filter(|c| matches!(c, Control::SplitWidth | Control::SplitHeight) && phase == Move);
        let cursor = match drag.or(hit) {
            Some(Control::SplitWidth) => Cursor::ResizeHorizontal,
            Some(Control::SplitHeight) => Cursor::ResizeVertical,
            Some(Control::Code | Control::Input) => Cursor::Text,
            Some(_) => Cursor::Hand,
            None => Cursor::Arrow,
        };
        if cursor != self.cursor {
            self.cursor = cursor;
            ctx.set_cursor(cursor);
        }
        match phase {
            Down if buttons & 1 != 0 => {
                self.down = hit.map(|target| (id, target));
                if let Some(Control::Scroll(area)) = hit {
                    if let Some(bar) = self.scroll_bar(area) {
                        self.scroll_grab = if bar.thumb.contains(p) {
                            (p.y - bar.thumb.y) / bar.thumb.height
                        } else {
                            0.5
                        };
                        self.drag_scroll(area, p.y);
                    }
                } else if hit == Some(Control::SplitWidth) {
                    self.split_grab = p.x - self.layout.monitor.x;
                } else if hit == Some(Control::SplitHeight) {
                    self.split_grab = p.y - self.layout.tape.y;
                } else if hit == Some(Control::Speed) {
                    self.point_speed(p.x);
                } else if let Some(target @ (Control::Code | Control::Input)) = hit {
                    self.activate(target, ctx);
                    self.point_cursor(p, false);
                }
            }
            Move if self.down.is_some_and(|(contact, _)| contact == id) => {
                match self.down.map(|(_, target)| target) {
                    Some(Control::Scroll(area)) => self.drag_scroll(area, p.y),
                    Some(Control::Speed) => self.point_speed(p.x),
                    Some(Control::SplitWidth) => {
                        self.monitor_width =
                            Some(self.layout.size.width - layout::PAD - p.x + self.split_grab);
                        self.arrange(self.layout.viewport, self.layout.font);
                        self.monitor_width = Some(self.layout.monitor.width);
                    }
                    Some(Control::SplitHeight) => {
                        self.tape_height =
                            self.layout.size.height - layout::PAD - p.y + self.split_grab;
                        self.arrange(self.layout.viewport, self.layout.font);
                        self.tape_height = self.layout.tape.height;
                    }
                    Some(Control::Code | Control::Input) => self.point_cursor(p, true),
                    _ => {}
                }
            }
            Up => {
                if let Some((contact, target)) = self.down.take() {
                    if contact == id
                        && Some(target) == hit
                        && !matches!(
                            target,
                            Control::Code
                                | Control::Input
                                | Control::Scroll(_)
                                | Control::Speed
                                | Control::SplitWidth
                                | Control::SplitHeight
                        )
                    {
                        self.activate(target, ctx);
                    }
                }
            }
            Cancel => self.down = None,
            _ => {}
        }
    }
    fn exit_choice(&self, p: Point) -> Option<bool> {
        let x = self.layout.size.width / 2.0;
        let y = self.layout.size.height / 2.0;
        if Rect::new(x - 171.0, y + 11.0, 172.0, 36.0).contains(p) {
            Some(false)
        } else if Rect::new(x + 10.0, y + 11.0, 161.0, 36.0).contains(p) {
            Some(true)
        } else {
            None
        }
    }
    fn key(&mut self, k: Key, m: Modifiers, repeat: bool, ctx: &mut Context) {
        use Control::*;
        if self.tool_key(k, m, ctx) {
            return;
        }
        if self.popup == Overlay::Exit
            || (self.popup == Overlay::Map && !(m.control && matches!(k, Key::Unknown(49 | 50))))
        {
            if k == Key::Escape || (self.popup == Overlay::Map && k == Key::Unknown(112)) {
                self.popup = Overlay::None;
            }
            return;
        }
        if m.control && matches!(k, Key::Unknown(49 | 50)) {
            self.activate(
                if k == Key::Unknown(49) {
                    Workspace
                } else {
                    Guide
                },
                ctx,
            );
            return;
        }
        if self.guide_open {
            let page = self.layout.article().height - 45.0;
            match k {
                Key::Escape => self.activate(Workspace, ctx),
                Key::Left => self.activate(Topic(self.guide.chapter.saturating_sub(1)), ctx),
                Key::Right => self.activate(Topic(self.guide.chapter + 1), ctx),
                Key::Up => self.set_scroll(ScrollArea::Guide, self.guide.offset - 32.0),
                Key::Down => self.set_scroll(ScrollArea::Guide, self.guide.offset + 32.0),
                Key::Unknown(33) => self.set_scroll(ScrollArea::Guide, self.guide.offset - page),
                Key::Unknown(34) | Key::Space => {
                    self.set_scroll(ScrollArea::Guide, self.guide.offset + page)
                }
                Key::Home => self.set_scroll(ScrollArea::Guide, 0.0),
                Key::End => self.set_scroll(ScrollArea::Guide, self.guide.height),
                Key::Unknown(112) => self.activate(Map, ctx),
                Key::Unknown(78) if m.control => self.activate(New, ctx),
                Key::Unknown(79) if m.control => self.activate(Open, ctx),
                Key::Unknown(83) if m.control && m.shift => self.file_dialog(true, ctx),
                Key::Unknown(83) if m.control => self.activate(Save, ctx),
                _ => {}
            }
            return;
        }
        if k == Key::Unknown(83) && m.control && m.shift {
            if !repeat {
                self.file_dialog(true, ctx);
            }
            return;
        }
        let shortcuts = match k {
            Key::Unknown(116) => Some(Run),
            Key::Unknown(121) => Some(Step),
            Key::Unknown(78) if m.control => Some(New),
            Key::Unknown(79) if m.control => Some(Open),
            Key::Unknown(83) if m.control => Some(Save),
            Key::Unknown(112) => Some(Map),
            _ => None,
        };
        if let Some(action) = shortcuts {
            if !repeat || action == Step {
                self.activate(action, ctx);
            }
            return;
        }
        if k == Key::Tab && (m.control || self.focus == Focus::Input) {
            self.focus = if self.focus == Focus::Input {
                Focus::Code
            } else {
                Focus::Input
            };
            return;
        }
        if m.control && k == Key::Unknown(48) && self.focus == Focus::Code {
            let r = self.layout.code;
            self.zoom_code(15.0, Point::new(r.x + self.layout.gutter, r.y + 6.0));
            self.zoom_remainder = 0.0;
            return;
        }
        if m.control {
            let mut changed = false;
            match k {
                Key::Unknown(65) => self.editing().select_all(),
                Key::Unknown(67 | 88) => {
                    let selection = self.editing().selected_text().to_owned();
                    if !selection.is_empty() {
                        ctx.write_clipboard(selection);
                        if k == Key::Unknown(88) {
                            changed = self.editing().delete();
                        }
                    }
                }
                Key::Unknown(86) => self
                    .pending
                    .push((ctx.read_clipboard(), Pending::Paste(self.focus))),
                Key::Unknown(89) => changed = self.editing().redo(),
                Key::Unknown(90) => {
                    changed = if m.shift {
                        self.editing().redo()
                    } else {
                        self.editing().undo()
                    }
                }
                Key::Home => self.editing().set_cursor(0, 0, m.shift),
                Key::End => self.editing().set_cursor(usize::MAX, usize::MAX, m.shift),
                _ => {}
            }
            self.after_edit(changed);
            return;
        }
        if k == Key::Enter && self.focus == Focus::Input {
            self.activate(Send, ctx);
            return;
        }
        let page = self.layout.rows();
        let edit = self.editing();
        let changed = match k {
            Key::Enter => edit.insert("\n"),
            Key::Tab => edit.insert("  "),
            Key::Backspace => edit.backspace(),
            Key::Delete => edit.delete(),
            Key::Left => {
                edit.left(m.shift);
                false
            }
            Key::Right => {
                edit.right(m.shift);
                false
            }
            Key::Up => {
                edit.up(m.shift);
                false
            }
            Key::Down => {
                edit.down(m.shift);
                false
            }
            Key::Home => {
                edit.home(m.shift);
                false
            }
            Key::End => {
                edit.end(m.shift);
                false
            }
            Key::Unknown(33 | 34) => {
                let (r, col) = edit.cursor();
                edit.set_cursor(
                    if k == Key::Unknown(33) {
                        r.saturating_sub(page)
                    } else {
                        r + page
                    },
                    col,
                    m.shift,
                );
                false
            }
            _ => return,
        };
        self.after_edit(changed);
    }
}

impl Application for App {
    fn window_options(&self) -> WindowOptions {
        WindowOptions {
            min_size: Size::new(820.0, 570.0),
            ..WindowOptions::default()
                .with_title("Bitdeck · Brainfuck IDE")
                .with_size(1220.0, 750.0)
                .with_title_bar(TitleBarStyle::colors(
                    Color::hex(0x1d1d23),
                    Color::hex(0xdcd9d6),
                ))
        }
    }
    fn event(&mut self, event: Event, ctx: &mut Context) {
        match event {
            Event::Resize(v) => {
                self.arrange(v, self.layout.font);
            }
            Event::Pointer {
                id,
                phase,
                position,
                buttons,
            } => self.pointer(id, phase, position, buttons, ctx),
            Event::Key {
                key,
                modifiers,
                repeat,
                pressed,
            } => {
                self.ctrl_down = if matches!(key, Key::Unknown(17 | 162 | 163)) {
                    pressed
                } else {
                    modifiers.control
                };
                if !self.ctrl_down {
                    self.zoom_remainder = 0.0;
                }
                if pressed {
                    self.key(key, modifiers, repeat, ctx);
                }
            }
            Event::Text(text)
                if self.popup == Overlay::None
                    && !self.guide_open
                    && self.actions.dialog.is_some() =>
            {
                self.tool_text(&text)
            }
            Event::Text(text)
                if self.popup == Overlay::None
                    && !self.guide_open
                    && self.actions.menu.is_none() =>
            {
                let changed = self.editing().insert(&text);
                self.after_edit(changed);
            }
            Event::Scroll { position, delta }
                if self.popup == Overlay::None
                    && self.guide_open
                    && self.layout.article().contains(position) =>
            {
                self.set_scroll(ScrollArea::Guide, self.guide.offset + delta.y);
            }
            Event::Scroll { position, delta }
                if self.popup == Overlay::None
                    && !self.guide_open
                    && self
                        .layout
                        .library(self.session.draft_count() > 0)
                        .contains(position) =>
            {
                self.set_scroll(ScrollArea::Library, self.library_scroll + delta.y);
            }
            Event::Scroll { position, delta }
                if self.popup == Overlay::None
                    && !self.guide_open
                    && self.layout.code.contains(position) =>
            {
                if self.ctrl_down {
                    self.zoom_remainder -= delta.y / 40.0;
                    let steps = self.zoom_remainder.trunc();
                    self.zoom_remainder -= steps;
                    self.zoom_code(self.layout.font + steps, position);
                } else {
                    let rows = (delta.y / 13.0).round() as isize;
                    let cols = (delta.x / 10.0).round() as isize;
                    self.set_scroll(ScrollArea::Editor, self.first_row as f32 + rows as f32);
                    if cols != 0 {
                        let end = self.session.editor.line(self.first_row).chars().count();
                        self.first_col = self.first_col.saturating_add_signed(cols).min(end);
                    }
                }
            }
            Event::NativeResult { id, result } => self.result(id, result),
            Event::Frame { delta, .. } if !self.guide_open && self.popup == Overlay::None => {
                if self.session.running {
                    self.session.tick_elapsed(delta);
                    if self.follow_code && self.session.vm.status() != vm::Status::Halted {
                        self.show_command();
                    }
                    if self.session.vm.status() == vm::Status::Waiting {
                        self.focus = Focus::Input;
                        self.show_command();
                    }
                }
                self.tape_motion
                    .sync(self.memory_start(), self.session.vm.ptr);
                self.tape_motion.tick(delta);
            }
            Event::Focus(false) | Event::Suspend => {
                self.actions.menu = None;
                self.actions.drag_field = false;
                self.down = None;
                self.hover = None;
                self.exit_down = None;
                self.ctrl_down = false;
                self.zoom_remainder = 0.0;
            }
            _ => return,
        }
        self.tape_motion
            .sync(self.memory_start(), self.session.vm.ptr);
        ctx.set_animation(
            (self.session.running || self.tape_motion.active())
                && self.popup == Overlay::None
                && !self.guide_open,
        );
        ctx.request_redraw();
    }
    fn draw(&mut self, c: &mut Canvas<'_>, v: Viewport) {
        if self.layout.viewport != v {
            self.arrange(v, self.layout.font);
        }
        self.tape_motion
            .sync(self.memory_start(), self.session.vm.ptr);
        self.draw_ui(c, v.scale);
    }
    #[cfg(windows)]
    fn native_event(
        &mut self,
        msg: windows::WindowMessage,
    ) -> Option<windows::api::Win32::Foundation::LRESULT> {
        crate::icon_install::on_message(&msg);
        use windows::api::Win32::{
            Foundation::LRESULT,
            Graphics::Gdi::InvalidateRect,
            UI::WindowsAndMessaging::{WM_CLOSE, WM_MOUSEWHEEL},
        };
        if msg.message == WM_MOUSEWHEEL {
            // MK_CONTROL comes with the wheel message, even if Ctrl was pressed in another window.
            self.ctrl_down = msg.wparam.0 & 0x0008 != 0;
            if !self.ctrl_down {
                self.zoom_remainder = 0.0;
            }
        }
        if msg.message == WM_CLOSE
            && !self.allow_exit
            && (self.session.dirty || self.session.draft_count() > 0)
        {
            self.popup = Overlay::Exit;
            self.exit_down = None;
            self.down = None;
            unsafe {
                let _ = InvalidateRect(Some(msg.hwnd), None, false);
            }
            return Some(LRESULT(0));
        }
        None
    }
}

#[cfg(test)]
mod file_tests {
    use super::*;
    use std::{fs, path::PathBuf, time::SystemTime};

    fn test_directory() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bitdeck-test-{}-{nonce}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir
    }

    fn ctrl_s(app: &mut App, ctx: &mut Context, shift: bool) {
        app.event(
            Event::Key {
                key: Key::Unknown(83),
                pressed: true,
                repeat: false,
                modifiers: Modifiers {
                    control: true,
                    shift,
                    ..Modifiers::default()
                },
            },
            ctx,
        );
    }

    fn app_with_library(directory: &Path) -> App {
        App {
            session: Session::with_library(library::Library::load(directory.to_owned())),
            ..App::default()
        }
    }

    fn key(app: &mut App, ctx: &mut Context, k: Key, control: bool, shift: bool) {
        app.event(
            Event::Key {
                key: k,
                pressed: true,
                repeat: false,
                modifiers: Modifiers {
                    control,
                    shift,
                    ..Default::default()
                },
            },
            ctx,
        );
    }

    #[test]
    fn literal_unicode_find_wraps_and_replace_all_is_one_undo() {
        let mut app = App::default();
        let mut ctx = Context::default();
        key(&mut app, &mut ctx, Key::Unknown(78), true, false);
        let source = "Ёж [+]\nёж [+]\nЁЖ [+]";
        app.event(Event::Text(source.into()), &mut ctx);
        key(&mut app, &mut ctx, Key::Home, true, false);
        key(&mut app, &mut ctx, Key::Unknown(70), true, false);
        app.event(Event::Text("ёж".into()), &mut ctx);
        assert_eq!(app.actions.search.hits.len(), 3);
        assert_eq!(app.session.editor.selected_text(), "Ёж");
        key(&mut app, &mut ctx, Key::Unknown(114), false, true);
        assert_eq!(app.session.editor.cursor().0, 2);
        key(&mut app, &mut ctx, Key::Enter, false, false);
        assert_eq!(app.session.editor.cursor().0, 0);
        key(&mut app, &mut ctx, Key::Unknown(72), true, false);
        app.event(Event::Text("[+]".into()), &mut ctx);
        key(&mut app, &mut ctx, Key::Tab, false, false);
        app.event(Event::Text("🙂".into()), &mut ctx);
        key(&mut app, &mut ctx, Key::Enter, true, false);
        assert_eq!(app.session.editor.text(), "Ёж 🙂\nёж 🙂\nЁЖ 🙂");
        key(&mut app, &mut ctx, Key::Escape, false, false);
        key(&mut app, &mut ctx, Key::Unknown(90), true, false);
        assert_eq!(app.session.editor.text(), source);
    }

    #[test]
    fn library_context_rename_preserves_draft_and_delete_can_be_cancelled() {
        use actions::{Action, Dialog};
        let dir = test_directory();
        let library = dir.join("catalog");
        let old = dir.join("До.bf");
        let new = dir.join("После.bf");
        fs::write(&old, "++").unwrap();
        let mut app = app_with_library(&library);
        let mut ctx = Context::default();
        app.open_from_path(&old);
        app.event(Event::Text("ё".into()), &mut ctx);
        let row = app.layout.library_entry(0, 1, 0.0);
        let p = Point::new(row.x + 10.0, row.y + 10.0);
        let select = |app: &mut App, ctx: &mut Context, a: Action| {
            app.pointer(0, PointerPhase::Down, p, 2, ctx);
            app.pointer(0, PointerPhase::Up, p, 0, ctx);
            let menu = app.actions.menu.as_ref().unwrap();
            let i = menu.items().iter().position(|v| *v == a).unwrap();
            let r = menu.item(app.layout.size, i);
            let pos = Point::new(r.x + 8.0, r.y + 12.0);
            app.pointer(0, PointerPhase::Down, pos, 1, ctx);
            app.pointer(0, PointerPhase::Up, pos, 0, ctx);
        };
        select(&mut app, &mut ctx, Action::Rename);
        app.event(Event::Text("После".into()), &mut ctx);
        key(&mut app, &mut ctx, Key::Enter, false, false);
        assert!(app.actions.dialog.is_none());
        assert!(app.session.is_open_path(&new) && app.session.dirty && !old.exists());
        assert_eq!(app.session.editor.text(), "ё++");
        assert_eq!(
            app_with_library(&library).session.library_paths(),
            std::slice::from_ref(&new)
        );
        select(&mut app, &mut ctx, Action::Delete);
        assert!(matches!(
            app.actions.dialog,
            Some(Dialog::Delete { missing: false, .. })
        ));
        key(&mut app, &mut ctx, Key::Escape, false, false);
        assert!(new.exists());
        fs::remove_file(&new).unwrap();
        select(&mut app, &mut ctx, Action::Delete);
        assert!(matches!(
            app.actions.dialog,
            Some(Dialog::Delete { missing: true, .. })
        ));
        fs::write(&new, "снова на диске").unwrap();
        key(&mut app, &mut ctx, Key::Enter, false, false);
        assert_eq!(fs::read_to_string(&new).unwrap(), "снова на диске");
        assert!(app_with_library(&library)
            .session
            .library_paths()
            .is_empty());
        assert!(app.session.path.is_none() && app.session.dirty);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn renaming_cannot_escape_a_folder_or_replace_an_existing_file() {
        let dir = test_directory();
        let old = dir.join("test.bf");
        fs::write(&old, "+++").unwrap();
        fs::write(dir.join("other.bf"), "---").unwrap();
        for invalid in ["other.bf", "../escape.bf", "x:y.bf", "NUL.bf", "test."] {
            assert!(files::rename_program(&old, invalid).is_err());
        }
        assert_eq!(fs::read_to_string(dir.join("other.bf")).unwrap(), "---");
        assert_eq!(fs::read_to_string(&old).unwrap(), "+++");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn new_save_as_and_open_remain_in_library_after_restart() {
        let dir = test_directory();
        let catalog = dir.join("Библиотека");
        let first = dir.join("Файл с ё.bf");
        let copy = dir.join("Копия.bf");
        let imported = dir.join("Готовая.bf");
        fs::write(&imported, "\u{feff}+++.").unwrap();
        let mut ctx = Context::default();
        let mut app = app_with_library(&catalog);
        app.activate(Control::New, &mut ctx);
        app.event(Event::Text("+.".into()), &mut ctx);
        assert!(app.session.library_paths().is_empty());
        app.save_to_path(&first);
        app.save_to_path(&copy);
        app.library_scroll = 90.0;
        app.open_from_path(&imported);
        assert_eq!(app.library_scroll, 0.0);
        assert_eq!(app.session.editor.text(), "+++.");
        app.save_to_path(&imported);
        let expected = [imported.clone(), copy, first.clone()];
        assert_eq!(app.session.library_paths(), &expected);

        let mut reopened = app_with_library(&catalog);
        assert_eq!(reopened.session.library_paths(), &expected);
        reopened.open_from_path(&first);
        assert_eq!(reopened.session.editor.text(), "+.");
        #[cfg(windows)]
        {
            reopened.open_from_path(&dir.join("ФАЙЛ С Ё.BF"));
            assert!(reopened.session.is_open_path(&first));
            assert_eq!(reopened.session.library_paths(), &expected);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_file_keeps_library_link_and_drafts_with_their_undo_history() {
        let dir = test_directory();
        let catalog = dir.join("library");
        let path = dir.join("Черновик.bf");
        fs::write(&path, ".").unwrap();
        let mut app = app_with_library(&catalog);
        let mut ctx = Context::default();
        app.open_from_path(&path);
        app.event(Event::Text("+".into()), &mut ctx);
        app.open_from_path(&path);
        assert_eq!(app.session.editor.text(), "+.");
        app.activate(Control::New, &mut ctx);
        fs::remove_file(&path).unwrap();
        app.open_from_path(&path);
        assert!(app.session.dirty && app.session.notice.contains("отсутствует"));
        assert!(app.session.editor.undo());
        assert_eq!(app.session.editor.text(), ".");
        assert_eq!(app.session.draft_count(), 0);

        let mut reopened = app_with_library(&catalog);
        reopened.activate(Control::New, &mut ctx);
        reopened.event(Event::Text("keep".into()), &mut ctx);
        reopened.open_from_path(&path);
        assert!(reopened.session.notice.contains("отсутствует"));
        assert_eq!(reopened.session.editor.text(), "keep");
        assert!(reopened.session.dirty);
        assert_eq!(reopened.session.library_paths(), &[path]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn two_instances_preserve_both_additions_and_catalog_error_does_not_undo_save() {
        let dir = test_directory();
        let catalog = dir.join("library");
        let a = dir.join("a.bf");
        let b = dir.join("b.bf");
        fs::write(&catalog, "occupied").unwrap();
        let mut first = app_with_library(&catalog);
        let mut ctx = Context::default();
        first.activate(Control::New, &mut ctx);
        first.event(Event::Text("++".into()), &mut ctx);
        first.save_to_path(&a);
        assert!(first
            .session
            .notice
            .contains("Не удалось сохранить библиотеку"));
        assert!(!first.session.dirty);
        assert_eq!(fs::read_to_string(&a).unwrap(), "++");
        assert_eq!(first.session.library_paths(), std::slice::from_ref(&a));
        fs::remove_file(&catalog).unwrap();
        let mut second = app_with_library(&catalog);
        first.save_to_path(&a);
        second.save_to_path(&b);
        second.open_from_path(&a);
        let restarted = app_with_library(&catalog);
        assert_eq!(restarted.session.library_paths().len(), 2);
        assert!(restarted.session.library_paths().contains(&a));
        assert!(restarted.session.library_paths().contains(&b));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_and_save_as_keep_the_path_across_drafts() {
        let dir = test_directory();
        let source = dir.join("Программа.bf");
        let copy = dir.join("Копия.bf");
        fs::write(&source, ".").unwrap();
        let mut app = App::from_path(&source);
        let mut ctx = Context::default();
        app.event(Event::Text("+".into()), &mut ctx);
        ctrl_s(&mut app, &mut ctx, false);
        assert!(app.pending.is_empty() && !app.session.dirty);
        assert_eq!(fs::read_to_string(&source).unwrap(), "+.");

        app.event(Event::Text("-".into()), &mut ctx);
        app.activate(Control::New, &mut ctx);
        assert!(app.session.path.is_none());
        app.activate(Control::Draft, &mut ctx);
        assert!(app.session.dirty);
        ctrl_s(&mut app, &mut ctx, false);
        assert!(app.pending.is_empty());
        assert_eq!(fs::read_to_string(&source).unwrap(), "+-.");

        ctrl_s(&mut app, &mut ctx, true);
        let id = app.pending[0].0;
        app.event(
            Event::NativeResult {
                id,
                result: Ok(NativeResponse::Paths(vec![copy.clone()])),
            },
            &mut ctx,
        );
        app.event(Event::Text("ё".into()), &mut ctx);
        ctrl_s(&mut app, &mut ctx, false);
        assert_eq!(fs::read_to_string(&copy).unwrap(), "+-ё.");
        assert_eq!(fs::read_to_string(&source).unwrap(), "+-.");
        app.activate(Control::Demo(1), &mut ctx);
        ctrl_s(&mut app, &mut ctx, false);
        assert!(matches!(app.pending.as_slice(), [(_, Pending::Save)]));

        fs::remove_file(copy).unwrap();
        fs::remove_file(source).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn failed_replacement_keeps_original_and_dirty_buffer() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = test_directory();
        let path = dir.join("locked.bf");
        fs::write(&path, "original").unwrap();
        let mut app = App::from_path(&path);
        let mut ctx = Context::default();
        app.event(Event::Text("changes ".into()), &mut ctx);
        // Allow reads and writes but refuse replacement of this file while the handle is held.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(3)
            .open(&path)
            .unwrap();
        ctrl_s(&mut app, &mut ctx, false);
        assert!(app.session.dirty && app.session.notice.contains("Не удалось сохранить"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        drop(held);
        ctrl_s(&mut app, &mut ctx, false);
        assert_eq!(fs::read_to_string(&path).unwrap(), "changes original");
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
