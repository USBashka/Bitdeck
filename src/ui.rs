use crate::demos::DEMOS;
use crate::icons::{brand, demo, icon};
use crate::layout::{Control, ScrollArea, PAD};
use crate::{vm, App, Focus, Overlay};
use rusterize::*;

const BG: Color = Color::hex(0x17171c);
const PANEL: Color = Color::hex(0x222228);
const WELL: Color = Color::hex(0x19191f);
const LINE: Color = Color::hex(0x39393f);
const TEXT: Color = Color::hex(0xf1ebe3);
const DIM: Color = Color::hex(0xaba7a8);
const MUTE: Color = Color::hex(0x817e86);
const ORANGE: Color = Color::hex(0xffa06b);
const DARK: Color = Color::hex(0x322118);
const LIME: Color = Color::hex(0xb9d68b);
const BLUE: Color = Color::hex(0x87c9d4);
const LILAC: Color = Color::hex(0xc0a1e4);
const RED: Color = Color::hex(0xff8a82);

fn text(
    c: &mut Canvas<'_>,
    s: impl Into<String>,
    x: f32,
    y: f32,
    size: f32,
    col: Color,
    bold: bool,
) {
    let style = TextStyle::new(size, col);
    c.text(s, (x, y), if bold { style.bold() } else { style });
}
fn mono(c: &mut Canvas<'_>, s: impl Into<String>, x: f32, y: f32, size: f32, col: Color) {
    c.text(
        s,
        (x, y),
        TextStyle::new(size, col).family(FontFamily::Monospace),
    );
}
fn rule(c: &mut Canvas<'_>, x: f32, y: f32, w: f32, col: Color) {
    c.fill_rect(Rect::new(x, y, w, 1.0), col);
}
fn panel(c: &mut Canvas<'_>, r: Rect) {
    c.rounded_rect(
        Rect::new(r.x, r.y + 2.0, r.width, r.height),
        8.0,
        Color::hex(0x101013),
    );
    c.rounded_rect(r, 8.0, LINE);
    c.rounded_rect(r.inset(1.0), 7.0, PANEL);
}
fn screw(c: &mut Canvas<'_>, x: f32, y: f32) {
    c.circle((x, y + 0.6), 3.0, Color::hex(0x55515a));
    c.circle((x, y), 2.7, Color::hex(0x131318));
    c.line(
        (x - 1.0, y + 1.0),
        (x + 1.0, y - 1.0),
        Color::hex(0x57545d),
        0.8,
    );
}
fn kind(ch: char) -> Color {
    match ch {
        '+' | '-' => ORANGE,
        '<' | '>' => BLUE,
        '[' | ']' => LILAC,
        '.' | ',' => LIME,
        _ => Color::hex(0xa6a0a9),
    }
}
fn separate(n: u64) -> String {
    let digits = n.to_string();
    let mut result = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            result.push(' ');
        }
        result.push(d);
    }
    result
}

impl App {
    fn surface(&self, c: &mut Canvas<'_>, control: Control, accent: bool) {
        let r = self.layout.rect(control);
        let hot = self.hover == Some(control);
        let pressed = self.down.is_some_and(|(_, id)| id == control);
        let fill = if accent {
            if pressed {
                Color::hex(0xe38b55)
            } else if hot {
                Color::hex(0xffb486)
            } else {
                ORANGE
            }
        } else if pressed {
            WELL
        } else if hot {
            Color::hex(0x3e3b42)
        } else {
            Color::hex(0x2d2c32)
        };
        c.rounded_rect(r, 4.0, if accent { fill } else { Color::hex(0x46444c) });
        c.rounded_rect(r.inset(1.0), 3.0, fill);
    }
    fn small_button(&self, c: &mut Canvas<'_>, control: Control, name: &str) {
        self.surface(c, control, false);
        let r = self.layout.rect(control);
        icon(
            c,
            name,
            r.x + (r.width - 15.0) / 2.0,
            r.y + (r.height - 15.0) / 2.0,
            15.0,
            TEXT,
        );
    }
    pub(super) fn draw_ui(&mut self, c: &mut Canvas<'_>, scale: f32) {
        c.clear(BG);
        self.header(c);
        if self.popup == Overlay::Map {
            self.map(c);
        } else if self.guide_open {
            self.documentation(c);
        } else {
            self.sidebar(c);
            self.source(c);
            self.monitor(c, scale);
            self.tape(c);
            self.split_handles(c);
            if self.popup == Overlay::None {
                self.action_overlays(c);
            }
        }
        if self.popup == Overlay::Exit {
            self.exit_box(c);
        }
    }
    fn action_overlays(&self, c: &mut Canvas<'_>) {
        use crate::actions::{field_start, Action::*, Dialog};
        if let Some(menu) = &self.actions.menu {
            let frame = menu.rect(self.layout.size);
            panel(c, frame);
            for (i, &action) in menu.items().iter().enumerate() {
                let r = menu.item(self.layout.size, i);
                if menu.selected == Some(i) {
                    c.rounded_rect(r, 4.0, Color::hex(0x413840));
                }
                text(
                    c,
                    action.label(),
                    r.x + 10.0,
                    r.y + 20.0,
                    13.4,
                    if action == Delete { RED } else { TEXT },
                    false,
                );
                let hint = match action {
                    Find => "Ctrl+F",
                    Replace => "Ctrl+H",
                    Cut => "Ctrl+X",
                    Copy => "Ctrl+C",
                    Paste => "Ctrl+V",
                    Select => "Ctrl+A",
                    Undo => "Ctrl+Z",
                    Redo => "Ctrl+Y",
                    _ => "",
                };
                mono(c, hint, r.x + r.width - 53.0, r.y + 19.5, 10.5, MUTE);
            }
        }
        let Some(dialog) = &self.actions.dialog else {
            return;
        };
        let search = matches!(dialog, Dialog::Search(_));
        if !search {
            c.fill_rect(
                Rect::new(0.0, 0.0, self.layout.size.width, self.layout.size.height),
                Color::rgba(7, 7, 10, 160),
            );
        }
        let frame = self.actions.box_rect(self);
        panel(c, frame);
        let title = match dialog {
            Dialog::Search(false) => "Поиск",
            Dialog::Search(true) => "Поиск и замена",
            Dialog::Rename(_) => "Переименовать файл",
            Dialog::Delete { missing: true, .. } => "Удалить запись?",
            Dialog::Delete { .. } => "Удалить файл?",
        };
        text(c, title, frame.x + 15.0, frame.y + 25.0, 16.0, TEXT, true);
        if let Dialog::Delete { path, missing } = dialog {
            c.with_save(|c| {
                c.clip(Rect::new(
                    frame.x + 13.0,
                    frame.y + 36.0,
                    frame.width - 26.0,
                    52.0,
                ));
                text(
                    c,
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    frame.x + 15.0,
                    frame.y + 57.0,
                    14.0,
                    TEXT,
                    true,
                );
                text(
                    c,
                    if *missing {
                        "Файл отсутствует. Убрать его из библиотеки?"
                    } else {
                        "Файл будет перемещён в корзину."
                    },
                    frame.x + 15.0,
                    frame.y + 82.0,
                    13.0,
                    DIM,
                    false,
                );
            });
        }
        if search {
            let s = &self.actions.search;
            let status = if !self.actions.message.is_empty() {
                self.actions.message.clone()
            } else if s.query.text().is_empty() {
                String::new()
            } else if s.hits.is_empty() {
                "Совпадений нет".into()
            } else {
                format!(
                    "{} из {}",
                    s.index(&self.session.editor.range()).map_or(0, |i| i + 1),
                    s.hits.len()
                )
            };
            text(c, status, frame.x + 14.0, frame.y + 100.0, 12.0, DIM, false);
        } else if !self.actions.message.is_empty() {
            c.with_save(|c| {
                c.clip(Rect::new(
                    frame.x + 12.0,
                    frame.y + 87.0,
                    frame.width - 24.0,
                    33.0,
                ));
                text(
                    c,
                    &self.actions.message,
                    frame.x + 13.0,
                    frame.y + 107.0,
                    12.4,
                    RED,
                    false,
                );
            });
        }
        for (a, r) in self.actions.controls(frame) {
            if let Some(edit) = self.actions.editor(a) {
                let focused = self.actions.field == Some(a);
                c.rounded_rect(r, 4.0, if focused { ORANGE } else { LINE });
                c.rounded_rect(r.inset(1.0), 3.0, WELL);
                let first = field_start(edit, r);
                c.with_save(|c| {
                    c.clip(r.inset(3.0));
                    if let Some(((.., s), (.., e))) = edit.selection().filter(|_| focused) {
                        c.fill_rect(
                            Rect::new(
                                r.x + 8.0 + s.saturating_sub(first) as f32 * 7.7,
                                r.y + 4.0,
                                (e.saturating_sub(first) - s.saturating_sub(first)) as f32 * 7.7,
                                21.0,
                            ),
                            Color::hex(0x55474d),
                        );
                    }
                    let value = edit.text().chars().skip(first).collect::<String>();
                    if value.is_empty() && a != Name {
                        text(
                            c,
                            if a == Query {
                                "Что найти"
                            } else {
                                "Чем заменить"
                            },
                            r.x + 9.0,
                            r.y + 20.0,
                            13.0,
                            MUTE,
                            false,
                        );
                    } else {
                        mono(c, value, r.x + 8.0, r.y + 20.0, 14.0, TEXT);
                    }
                    if focused && edit.selection().is_none() {
                        c.fill_rect(
                            Rect::new(
                                r.x + 8.0 + edit.cursor().1.saturating_sub(first) as f32 * 7.7,
                                r.y + 6.0,
                                1.3,
                                18.0,
                            ),
                            ORANGE,
                        );
                    }
                });
            } else {
                let accent = a == Confirm || a == Case && self.actions.search.exact_case;
                c.rounded_rect(r, 4.0, if accent { ORANGE } else { LINE });
                let label = match a {
                    Cancel if search => "×",
                    Confirm if matches!(dialog, Dialog::Delete { .. }) => "Удалить",
                    Confirm => "Переименовать",
                    _ => a.label(),
                };
                text(
                    c,
                    label,
                    r.x + 10.0,
                    r.y + 20.0,
                    13.0,
                    if accent { DARK } else { TEXT },
                    true,
                );
            }
        }
    }
    fn split_handles(&self, c: &mut Canvas<'_>) {
        for id in [Control::SplitWidth, Control::SplitHeight] {
            let r = self.layout.rect(id);
            let mid = Point::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
            let color =
                if self.hover == Some(id) || self.down.is_some_and(|(_, control)| control == id) {
                    ORANGE
                } else {
                    Color::hex(0x514d54)
                };
            let grip = if id == Control::SplitWidth {
                Rect::new(mid.x - 1.0, mid.y - 15.0, 2.0, 30.0)
            } else {
                Rect::new(mid.x - 15.0, mid.y - 1.0, 30.0, 2.0)
            };
            c.rounded_rect(grip, 1.0, color);
        }
    }
    fn header(&self, c: &mut Canvas<'_>) {
        let w = self.layout.size.width;
        c.fill_rect(Rect::new(0.0, 0.0, w, 70.0), Color::hex(0x202026));
        rule(c, 0.0, 69.0, w, Color::hex(0x414047));
        brand(c, PAD, 14.0);
        c.text(
            "BITDECK",
            (PAD + 53.0, 43.0),
            TextStyle::new(31.0, TEXT).font("Bahnschrift").bold(),
        );
        if w >= 1140.0 {
            c.fill_rect(Rect::new(PAD + 184.0, 24.0, 1.0, 23.0), LINE);
            mono(c, "B R A I N F U C K", PAD + 199.0, 33.0, 10.5, DIM);
            mono(c, "I D E", PAD + 199.0, 47.0, 10.5, MUTE);
        }
        for (id, label, glyph) in [
            (Control::Workspace, "Редактор", "code"),
            (Control::Guide, "Документация", "map"),
            (Control::Map, "Карта портов", "chip"),
            (Control::Support, "Поддержать", "heart"),
        ] {
            let r = self.layout.rect(id);
            let active = match id {
                Control::Map => self.popup == Overlay::Map,
                Control::Guide => self.guide_open && self.popup != Overlay::Map,
                Control::Workspace => !self.guide_open && self.popup != Overlay::Map,
                _ => false,
            };
            if active || self.hover == Some(id) {
                c.rounded_rect(
                    r,
                    5.0,
                    if active {
                        Color::hex(0x322c2c)
                    } else {
                        Color::hex(0x2a292f)
                    },
                );
            }
            if id == Control::Support {
                text(c, "♥", r.x + 10.0, r.y + 27.0, 17.0, ORANGE, false);
            } else {
                icon(
                    c,
                    glyph,
                    r.x + 10.0,
                    r.y + 13.0,
                    16.0,
                    if active { ORANGE } else { DIM },
                );
            }
            text(
                c,
                label,
                r.x + 33.0,
                r.y + 26.0,
                13.2,
                if active { TEXT } else { DIM },
                true,
            );
            if active {
                rule(c, r.x + 12.0, 58.0, r.width - 24.0, ORANGE);
            }
        }
        for (id, name, label) in [
            (Control::Open, "open", "Открыть"),
            (Control::Save, "save", "Сохранить"),
        ] {
            let r = self.layout.rect(id);
            self.surface(c, id, false);
            icon(c, name, r.x + 10.0, r.y + 9.0, 16.0, DIM);
            if r.width > 40.0 {
                text(c, label, r.x + 34.0, r.y + 22.0, 13.0, TEXT, true);
            }
        }
    }
    fn sidebar(&self, c: &mut Canvas<'_>) {
        let r = self.layout.side;
        panel(c, r);
        text(c, "Библиотека", r.x + 15.0, r.y + 32.0, 18.0, TEXT, true);
        self.small_button(c, Control::New, "plus");
        rule(c, r.x + 1.0, r.y + 50.0, r.width - 2.0, LINE);
        let list = self.layout.library(self.session.draft_count() > 0);
        c.with_save(|c| {
            c.clip(list);
            let paths = self.session.library_paths();
            let count = paths.len();
            if count > 0 {
                for (i, label) in [(0, "Мои программы"), (count, "Демонстрации")]
                {
                    let row = self.layout.library_entry(i, count, self.library_scroll);
                    text(c, label, row.x + 7.0, row.y - 7.0, 11.5, MUTE, true);
                }
            }
            for i in 0..count + DEMOS.len() {
                let id = if i < count {
                    Control::UserScript(i)
                } else {
                    Control::Demo(i - count)
                };
                let row = self.layout.library_entry(i, count, self.library_scroll);
                if row.y + row.height <= list.y || row.y >= list.y + list.height {
                    continue;
                }
                let selected = match id {
                    Control::UserScript(i) => self.session.is_open_path(&paths[i]),
                    Control::Demo(i) => self.session.selected == Some(i),
                    _ => false,
                };
                if selected || self.hover == Some(id) {
                    c.rounded_rect(
                        row,
                        5.0,
                        if selected {
                            Color::hex(0x383139)
                        } else {
                            Color::hex(0x2d2c33)
                        },
                    );
                    if selected {
                        c.rounded_rect(
                            Rect::new(row.x, row.y + 10.0, 2.5, row.height - 20.0),
                            1.0,
                            ORANGE,
                        );
                    }
                }
                let (name, subtitle) = if i < count {
                    let path = &paths[i];
                    c.rounded_rect(
                        Rect::new(row.x + 7.0, row.y + 5.0, 32.0, 32.0),
                        5.0,
                        Color::hex(0x30333a),
                    );
                    icon(c, "code", row.x + 13.0, row.y + 12.0, 20.0, BLUE);
                    (
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        path.parent().unwrap_or(path).to_string_lossy(),
                    )
                } else {
                    let index = i - count;
                    demo(c, index, Rect::new(row.x + 7.0, row.y + 5.0, 32.0, 32.0));
                    (DEMOS[index].name.into(), DEMOS[index].file.into())
                };
                let x = row.x + 51.0;
                c.with_save(|c| {
                    c.clip(Rect::new(x, row.y, row.width - 52.0, row.height));
                    text(
                        c,
                        name,
                        x,
                        row.y + 21.0,
                        if r.width < 180.0 { 12.2 } else { 14.0 },
                        if selected { TEXT } else { DIM },
                        true,
                    );
                    mono(c, subtitle, x, row.y + 37.0, 11.0, MUTE);
                });
            }
        });
        self.paint_scroll(c, ScrollArea::Library);
        if self.session.draft_count() > 0 {
            let row = self.layout.rect(Control::Draft);
            self.surface(c, Control::Draft, false);
            icon(c, "draft", row.x + 8.0, row.y + 7.0, 14.0, LILAC);
            text(
                c,
                format!("Черновики · {}", self.session.draft_count()),
                row.x + 29.0,
                row.y + 18.0,
                12.0,
                TEXT,
                false,
            );
        }
    }
    fn speed_control(&self, c: &mut Canvas<'_>) {
        let r = self.layout.rect(Control::Speed);
        if r.width >= 120.0 {
            text(c, "Скорость", r.x, r.y + 11.0, 11.0, DIM, false);
        }
        let index = self.session.speed_index();
        let levels = &crate::session::SPEED_LABELS;
        let label = if index == levels.len() - 1 {
            levels[index].to_owned()
        } else {
            format!("{}/с", levels[index])
        };
        mono(
            c,
            &label,
            r.x + r.width - label.chars().count() as f32 * 6.8,
            r.y + 11.0,
            11.0,
            ORANGE,
        );
        let x = r.x + 6.0;
        let w = r.width - 12.0;
        let y = r.y + 24.0;
        let pos = x + w * index as f32 / (levels.len() - 1) as f32;
        c.rounded_rect(Rect::new(x, y - 2.0, w, 4.0), 2.0, WELL);
        if index > 0 {
            c.rounded_rect(Rect::new(x, y - 2.0, pos - x, 4.0), 2.0, ORANGE);
        }
        for i in 0..levels.len() {
            let tick = x + w * i as f32 / (levels.len() - 1) as f32;
            c.fill_rect(Rect::new(tick.round(), y + 7.0, 1.0, 3.0), MUTE);
        }
        c.rounded_rect(Rect::new(pos - 5.0, y - 7.0, 10.0, 14.0), 2.0, ORANGE);
        c.fill_rect(Rect::new(pos.round(), y - 4.0, 1.0, 8.0), DARK);
    }
    fn paint_scroll(&self, c: &mut Canvas<'_>, area: ScrollArea) {
        if let Some(b) = self.scroll_bar(area) {
            let control = Control::Scroll(area);
            let active =
                self.hover == Some(control) || self.down.is_some_and(|(_, id)| id == control);
            if active {
                c.rounded_rect(b.track.inset(1.0), 3.0, Color::hex(0x29282e));
            }
            c.rounded_rect(
                Rect::new(
                    b.thumb.x + 4.0,
                    b.thumb.y,
                    if active { 7.0 } else { 5.0 },
                    b.thumb.height,
                ),
                2.0,
                if active {
                    Color::hex(0xc38f70)
                } else {
                    Color::hex(0x69656d)
                },
            );
        }
    }
    fn documentation(&mut self, c: &mut Canvas<'_>) {
        let r = self.layout.side;
        panel(c, r);
        text(c, "Разделы", r.x + 15.0, r.y + 32.0, 18.0, TEXT, true);
        rule(c, r.x + 1.0, r.y + 50.0, r.width - 2.0, LINE);
        for (i, chapter) in crate::guide::CHAPTERS.iter().enumerate() {
            let id = Control::Topic(i);
            let row = self.layout.rect(id);
            let active = i == self.guide.chapter;
            if active || self.hover == Some(id) {
                c.rounded_rect(
                    row,
                    4.0,
                    if active {
                        Color::hex(0x383139)
                    } else {
                        Color::hex(0x2d2c33)
                    },
                );
            }
            if active {
                c.fill_rect(
                    Rect::new(row.x, row.y + 7.0, 2.0, row.height - 14.0),
                    ORANGE,
                );
            }
            text(
                c,
                chapter.title,
                row.x + 10.0,
                row.y + 23.0,
                if r.width < 180.0 { 12.2 } else { 13.4 },
                if active { TEXT } else { DIM },
                active,
            );
        }
        let article = self.layout.article();
        panel(
            c,
            Rect::new(
                article.x - 1.0,
                article.y - 1.0,
                article.width + 2.0,
                article.height + 2.0,
            ),
        );
        self.guide.arrange(article);
        self.guide.draw(c, article);
        self.paint_scroll(c, ScrollArea::Guide);
    }
    fn source(&self, c: &mut Canvas<'_>) {
        let r = self.layout.editor;
        panel(c, r);
        icon(c, "code", r.x + 13.0, r.y + 14.0, 22.0, ORANGE);
        let state = self.session.status_label();
        let state_width = state.chars().count() as f32 * 7.5 + 13.0;
        let status_x = r.x + r.width - 12.0 - state_width;
        c.with_save(|c| {
            c.clip(Rect::new(r.x + 44.0, r.y, status_x - r.x - 49.0, 29.0));
            text(
                c,
                format!(
                    "{}{}",
                    self.session.name,
                    if self.session.dirty { "  •" } else { "" }
                ),
                r.x + 44.0,
                r.y + 24.0,
                15.0,
                TEXT,
                true,
            );
        });
        let status_color = if self.session.fault.is_some() {
            RED
        } else if self.session.vm.status() == vm::Status::Waiting {
            ORANGE
        } else {
            LIME
        };
        c.circle((status_x + 3.0, r.y + 19.0), 2.7, status_color);
        text(c, state, status_x + 12.0, r.y + 24.0, 11.5, DIM, true);
        let (row, column) = self.session.editor.cursor();
        let detail = if !self.session.notice.is_empty() {
            self.session.notice.clone()
        } else if let Some(fault) = &self.session.fault {
            let (line, col) = self.session.editor.position_at(fault.offset);
            format!("{}:{}  {}", line + 1, col + 1, fault.message)
        } else {
            format!("Стр {}  Стлб {}", row + 1, column + 1)
        };
        c.with_save(|c| {
            c.clip(Rect::new(r.x + 12.0, r.y + 29.0, r.width - 23.0, 23.0));
            mono(
                c,
                &detail,
                r.x + 44.0,
                r.y + 43.0,
                11.0,
                if self.session.fault.is_some() {
                    RED
                } else {
                    DIM
                },
            );
            if self.session.vm.steps > 0
                && self.session.notice.is_empty()
                && self.session.fault.is_none()
                && r.width >= 380.0
            {
                let count = format!("{} тактов", separate(self.session.vm.steps));
                mono(
                    c,
                    &count,
                    r.x + r.width - 14.0 - count.chars().count() as f32 * 6.2,
                    r.y + 43.0,
                    11.0,
                    MUTE,
                );
            }
        });
        let zoom = self.layout.font / 15.0;
        let code = self.layout.code;
        c.fill_rect(code, WELL);
        rule(c, r.x + 1.0, code.y - 1.0, r.width - 2.0, LINE);
        c.fill_rect(
            Rect::new(code.x + self.layout.gutter - 9.0, code.y, 1.0, code.height),
            Color::hex(0x29282e),
        );
        let editor = &self.session.editor;
        let selection = editor.selection();
        let cursor = editor.cursor();
        let fault = self
            .session
            .fault
            .as_ref()
            .map(|e| editor.position_at(e.offset));
        let current = self.session.vm.current_instruction();
        let pc = current.map(|op| editor.position_at(op.offset));
        let focus = self.focus == Focus::Code && self.popup == Overlay::None;
        c.with_save(|c| {
            c.clip(code);
            for shown in 0..=self.layout.rows() {
                let row = self.first_row + shown;
                if row >= editor.line_count() {
                    break;
                }
                let y = code.y + 6.0 + shown as f32 * self.layout.row_height;
                let x = code.x + self.layout.gutter;
                let active = fault.or(pc).is_some_and(|pos| pos.0 == row);
                if active || row == cursor.0 && focus {
                    c.fill_rect(
                        Rect::new(code.x + 1.0, y, code.width - 2.0, self.layout.row_height),
                        if active {
                            Color::hex(0x36302a)
                        } else {
                            Color::hex(0x232229)
                        },
                    );
                }
                if active {
                    c.fill_rect(
                        Rect::new(code.x + 1.0, y, 2.5, self.layout.row_height),
                        if fault.is_some() { RED } else { ORANGE },
                    );
                }
                let number = (row + 1).to_string();
                mono(
                    c,
                    &number,
                    code.x + self.layout.gutter - 18.0 * zoom - number.len() as f32 * 6.6 * zoom,
                    y + 16.0 * zoom,
                    12.0 * zoom,
                    if active {
                        ORANGE
                    } else if row == cursor.0 {
                        DIM
                    } else {
                        MUTE
                    },
                );
                c.with_save(|c| {
                    let max_cols = self.layout.cols() + 2;
                    c.clip(Rect::new(
                        x - 1.0,
                        y,
                        code.width - self.layout.gutter - 8.0,
                        self.layout.row_height,
                    ));
                    if matches!(self.actions.dialog, Some(crate::actions::Dialog::Search(_))) {
                        let start = editor.byte_at(row, self.first_col);
                        let end = editor.byte_at(row, self.first_col + max_cols);
                        let hits = &self.actions.search.hits;
                        let first = hits.partition_point(|h| h.end <= start);
                        for hit in hits[first..].iter().take_while(|h| h.start < end) {
                            let left = editor.text()[start..hit.start.max(start)].chars().count();
                            let right = editor.text()[start..hit.end.min(end)].chars().count();
                            if right > left {
                                c.fill_rect(
                                    Rect::new(
                                        x + left as f32 * self.layout.char_width,
                                        y,
                                        (right - left) as f32 * self.layout.char_width,
                                        self.layout.row_height,
                                    ),
                                    Color::hex(0x483e30),
                                );
                            }
                        }
                    }
                    if let Some((a, b)) = selection {
                        if a.0 <= row && row <= b.0 {
                            let start = if row == a.0 { a.1 } else { 0 };
                            let end = if row == b.0 {
                                b.1
                            } else {
                                editor.line(row).chars().count() + 1
                            };
                            let s = start.saturating_sub(self.first_col).min(max_cols);
                            let e = end.saturating_sub(self.first_col).min(max_cols);
                            if e > s {
                                c.fill_rect(
                                    Rect::new(
                                        x + s as f32 * self.layout.char_width,
                                        y,
                                        (e - s) as f32 * self.layout.char_width,
                                        self.layout.row_height,
                                    ),
                                    Color::hex(0x494352),
                                );
                            }
                        }
                    }
                    if let Some((_, col)) = fault
                        .or(pc)
                        .filter(|pos| pos.0 == row && pos.1 >= self.first_col)
                    {
                        c.fill_rect(
                            Rect::new(
                                x + (col - self.first_col) as f32 * self.layout.char_width,
                                y + 2.0,
                                self.layout.char_width,
                                self.layout.row_height - 3.0,
                            ),
                            if fault.is_some() {
                                Color::hex(0x934846)
                            } else {
                                Color::hex(0x69543e)
                            },
                        );
                    }
                    let mut group = String::new();
                    let mut color = MUTE;
                    let mut start = 0;
                    for (n, ch) in editor
                        .line(row)
                        .chars()
                        .skip(self.first_col)
                        .take(max_cols)
                        .enumerate()
                    {
                        let col = kind(ch);
                        if color != col && !group.is_empty() {
                            mono(
                                c,
                                std::mem::take(&mut group),
                                x + start as f32 * self.layout.char_width,
                                y + 16.5 * zoom,
                                self.layout.font,
                                color,
                            );
                            start = n;
                        }
                        color = col;
                        group.push(ch);
                    }
                    if !group.is_empty() {
                        mono(
                            c,
                            group,
                            x + start as f32 * self.layout.char_width,
                            y + 16.5 * zoom,
                            self.layout.font,
                            color,
                        );
                    }
                    if focus && row == cursor.0 && cursor.1 >= self.first_col && selection.is_none()
                    {
                        c.fill_rect(
                            Rect::new(
                                x + (cursor.1 - self.first_col) as f32 * self.layout.char_width
                                    - 0.8,
                                y + 3.0,
                                1.4,
                                17.0 * zoom,
                            ),
                            ORANGE,
                        );
                    }
                });
            }
        });
        self.paint_scroll(c, ScrollArea::Editor);
        rule(c, r.x + 1.0, code.y + code.height, r.width - 2.0, LINE);
        let baseline = code.y + code.height + 21.0;
        let addr = self.session.vm.ptr;
        let value = self.session.vm.cell(addr);
        text(c, "Ячейка", r.x + 13.0, baseline, 12.0, DIM, false);
        mono(
            c,
            format!("[{addr}]  {value}"),
            r.x + 60.0,
            baseline,
            13.0,
            LILAC,
        );
        let x = r.x + if r.width > 415.0 { 180.0 } else { 163.0 };
        c.fill_rect(Rect::new(x - 8.0, baseline - 12.0, 1.0, 15.0), LINE);
        text(c, "Инструкция", x, baseline, 12.0, DIM, false);
        let instruction = current
            .map(|op| format!("#{}  {}", op.number, op.symbol))
            .unwrap_or_else(|| "—".into());
        mono(c, instruction, x + 73.0, baseline, 13.0, ORANGE);
        if r.width > 498.0 {
            if let Some((line, column)) = pc {
                let at = format!("{}:{}", line + 1, column + 1);
                mono(
                    c,
                    &at,
                    r.x + r.width - 15.0 - at.len() as f32 * 6.8,
                    baseline,
                    12.0,
                    MUTE,
                );
            }
        }
        rule(
            c,
            r.x + 1.0,
            code.y + code.height + 32.0,
            r.width - 2.0,
            LINE,
        );
        let run = self.layout.rect(Control::Run);
        self.surface(c, Control::Run, true);
        let (glyph, label) = if self.session.running {
            ("pause", "Пауза")
        } else {
            ("play", "Запуск")
        };
        icon(c, glyph, run.x + 9.0, run.y + 9.0, 14.0, DARK);
        text(c, label, run.x + 29.0, run.y + 21.0, 13.0, DARK, true);
        if r.width >= 465.0 {
            mono(
                c,
                "F5",
                run.x + run.width - 24.0,
                run.y + 21.0,
                10.5,
                Color::hex(0x70472e),
            );
        }
        let step = self.layout.rect(Control::Step);
        self.surface(c, Control::Step, false);
        icon(c, "step", step.x + 9.0, step.y + 9.0, 14.0, TEXT);
        text(c, "Шаг", step.x + 28.0, step.y + 21.0, 13.0, TEXT, true);
        if r.width >= 465.0 {
            mono(
                c,
                "F10",
                step.x + step.width - 26.0,
                step.y + 20.0,
                10.0,
                MUTE,
            );
        }
        self.small_button(c, Control::Reset, "reset");
        self.speed_control(c);
    }
    fn monitor(&mut self, c: &mut Canvas<'_>, scale: f32) {
        let r = self.layout.monitor;
        panel(c, r);
        icon(c, "display", r.x + 15.0, r.y + 15.0, 21.0, LIME);
        text(c, "Дисплей", r.x + 45.0, r.y + 32.0, 17.0, TEXT, true);
        let factor = (self.layout.screen.width * scale / 128.0).round() as u32;
        let label = if r.width >= 260.0 {
            format!("128 × 128  ·  {factor}×")
        } else {
            format!("{factor}×")
        };
        mono(
            c,
            &label,
            r.x + r.width - 14.0 - label.chars().count() as f32 * 6.7,
            r.y + 30.0,
            12.0,
            DIM,
        );
        rule(c, r.x + 1.0, r.y + 53.0, r.width - 2.0, LINE);
        let area = self.layout.screen;
        let bezel = Rect::new(
            area.x - 7.0,
            area.y - 7.0,
            area.width + 14.0,
            area.height + 14.0,
        );
        c.rounded_rect(bezel, 5.0, Color::hex(0x424048));
        c.rounded_rect(bezel.inset(1.0), 4.0, Color::hex(0x151519));
        c.rounded_rect(bezel.inset(4.0), 2.0, Color::hex(0x0a0a0d));
        let focus = self.focus == Focus::Input && self.popup == Overlay::None;
        if focus {
            c.rounded_rect(bezel.inset(3.0), 2.0, Color::hex(0x456367));
        }
        self.screen
            .draw(c, area, &self.session.vm, scale, &self.input, focus);
        for x in [r.x + 8.0, r.x + r.width - 8.0] {
            for y in [bezel.y + 4.0, bezel.y + bezel.height - 4.0] {
                screw(c, x, y);
            }
        }
    }
    fn tape(&self, c: &mut Canvas<'_>) {
        let r = self.layout.tape;
        panel(c, r);
        icon(c, "chip", r.x + 15.0, r.y + 15.0, 20.0, LILAC);
        text(c, "Лента памяти", r.x + 45.0, r.y + 31.0, 17.0, TEXT, true);
        let follow = self.layout.rect(Control::Follow);
        self.surface(c, Control::Follow, false);
        icon(
            c,
            "target",
            follow.x + 6.0,
            follow.y + 5.0,
            14.0,
            if self.memory.is_none() { ORANGE } else { DIM },
        );
        mono(
            c,
            format!("@ {}", self.session.vm.ptr),
            follow.x + 25.0,
            follow.y + 16.5,
            11.5,
            DIM,
        );
        let base = self.layout.rect(Control::Base);
        self.surface(c, Control::Base, false);
        mono(
            c,
            if self.hex { "HEX" } else { "DEC" },
            base.x + 5.0,
            base.y + 16.5,
            11.0,
            DIM,
        );
        self.small_button(c, Control::MemoryLeft, "left");
        self.small_button(c, Control::MemoryRight, "right");
        let count = self.layout.tiles();
        let strip = Rect::new(r.x + 15.0, r.y + 51.0, r.width - 30.0, 69.0);
        let pitch = strip.width / count as f32;
        let tile_at = |slot: f32| {
            Rect::new(
                (strip.x + slot * pitch).round(),
                strip.y,
                pitch.floor() - 5.0,
                strip.height,
            )
        };
        let view = self.tape_motion.view();
        c.with_save(|c| {
            c.clip(strip);
            for i in 0..count + usize::from(view.fraction > 0.0) {
                let addr = view.first.wrapping_add(i as i16);
                let value = self.session.vm.cell(addr);
                let tile = tile_at(i as f32 - view.fraction);
                let hue = if addr < 0 { LILAC } else { LIME };
                c.rounded_rect(tile, 4.0, LINE);
                c.rounded_rect(tile.inset(1.0), 3.0, Color::hex(0x1b1b20));
                mono(c, addr.to_string(), tile.x + 7.0, tile.y + 16.0, 10.5, MUTE);
                let label = if self.hex {
                    format!("{:02X}", value as u8)
                } else {
                    value.to_string()
                };
                mono(
                    c,
                    label,
                    tile.x + 7.0,
                    tile.y + 47.0,
                    23.0,
                    if value != 0 { hue } else { DIM },
                );
                c.rounded_rect(
                    Rect::new(tile.x + 7.0, tile.y + 58.0, tile.width - 14.0, 3.0),
                    1.0,
                    hue.with_alpha(if value != 0 { 160 } else { 60 }),
                );
            }
            if view.caret_slot > -1.0 && view.caret_slot < count as f32 {
                let caret = tile_at(view.caret_slot);
                c.rounded_rect(caret, 4.0, ORANGE.with_alpha(30));
                c.stroke(Shape::RoundedRect(caret.inset(0.75), 3.5), ORANGE, 1.5);
                c.rounded_rect(
                    Rect::new(caret.x + 7.0, caret.y + 58.0, caret.width - 14.0, 3.0),
                    1.0,
                    ORANGE,
                );
            }
        });
    }
    fn map(&self, c: &mut Canvas<'_>) {
        let page = self.layout.map_panel();
        let width = (page.width * 0.62).clamp(495.0, 760.0);
        let r = Rect::new(page.x, page.y, width, page.height);
        panel(c, r);
        icon(c, "chip", r.x + 18.0, r.y + 15.0, 24.0, ORANGE);
        text(c, "Карта портов", r.x + 56.0, r.y + 36.0, 21.0, TEXT, true);
        rule(c, r.x + 1.0, r.y + 55.0, r.width - 2.0, LINE);
        let ports = [
            ("−1 / −2", "Координаты X и Y", "0…127"),
            ("−3", "Цвет пикселя", "индекс 0…255"),
            ("−4", "Нарисовать пиксель", "записать 1"),
            ("−5", "Байт текста", "UTF-8"),
            ("−6", "Вывести байт из −5", "записать 1"),
            ("−7", "Принять байт в −5", "записать 1"),
            ("−8", "Байтов в очереди", "0…127"),
            ("−9", "Очистить", "1 графика · 2 текст · 3 всё"),
            ("−10", "Прочитать цвет в X, Y", "индекс цвета"),
            ("−11", "Показать кадр", "записать 1"),
        ];
        for (i, (addr, name, value)) in ports.into_iter().enumerate() {
            let y = r.y + 88.0 + i as f32 * 32.0;
            mono(c, addr, r.x + 22.0, y, 13.0, LILAC);
            text(c, name, r.x + 102.0, y, 14.0, TEXT, false);
            text(c, value, r.x + 324.0, y, 12.0, DIM, false);
            rule(c, r.x + 18.0, y + 10.0, r.width - 36.0, LINE);
        }
        let memory = Rect::new(
            r.x + r.width + 12.0,
            r.y,
            page.width - r.width - 12.0,
            r.height,
        );
        panel(c, memory);
        text(
            c,
            "Прямая видеопамять",
            memory.x + 18.0,
            memory.y + 35.0,
            17.0,
            TEXT,
            true,
        );
        rule(c, memory.x + 1.0, memory.y + 55.0, memory.width - 2.0, LINE);
        mono(
            c,
            "адрес = −256 − (y × 128 + x)",
            memory.x + 18.0,
            memory.y + 89.0,
            14.0,
            BLUE,
        );
        text(
            c,
            "Палитра",
            memory.x + 18.0,
            memory.y + 139.0,
            14.0,
            DIM,
            true,
        );
        for i in 0..16 {
            let [red, g, b] = vm::rgb(i);
            let x = memory.x + 18.0 + (i % 8) as f32 * 29.0;
            let y = memory.y + 157.0 + (i / 8) as f32 * 50.0;
            c.rounded_rect(Rect::new(x, y, 24.0, 22.0), 3.0, Color::rgb(red, g, b));
            mono(c, i.to_string(), x + 3.0, y + 37.0, 11.0, MUTE);
        }
    }
    fn exit_box(&self, c: &mut Canvas<'_>) {
        let x = self.layout.size.width / 2.0;
        let y = self.layout.size.height / 2.0;
        c.fill_rect(
            Rect::new(0.0, 0.0, self.layout.size.width, self.layout.size.height),
            Color::rgba(7, 7, 10, 190),
        );
        let r = Rect::new(x - 195.0, y - 73.0, 390.0, 144.0);
        panel(c, r);
        text(
            c,
            "Есть несохранённые программы",
            r.x + 24.0,
            r.y + 37.0,
            19.0,
            TEXT,
            true,
        );
        text(
            c,
            "При выходе их изменения будут потеряны.",
            r.x + 24.0,
            r.y + 61.0,
            13.0,
            DIM,
            false,
        );
        c.rounded_rect(Rect::new(x - 171.0, y + 11.0, 172.0, 36.0), 4.0, ORANGE);
        text(c, "Остаться в IDE", x - 139.0, y + 34.0, 13.0, DARK, true);
        c.rounded_rect(Rect::new(x + 10.0, y + 11.0, 161.0, 36.0), 4.0, LINE);
        text(c, "Выйти", x + 69.0, y + 34.0, 13.0, TEXT, true);
    }
}
