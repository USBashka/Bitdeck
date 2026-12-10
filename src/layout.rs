use rusterize::{Point, Rect, Size, Viewport};

pub const ROW_HEIGHT: f32 = 23.0;
pub const CHAR_WIDTH: f32 = 8.25;
pub const GUTTER: f32 = 50.0;
pub const PAD: f32 = 18.0;
pub const DEMO_HEIGHT: f32 = 46.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ScrollArea {
    Editor,
    Library,
    Guide,
}

#[derive(Clone, Copy)]
pub struct ScrollBar {
    pub track: Rect,
    pub thumb: Rect,
    pub max: f32,
}

impl ScrollBar {
    pub fn new(track: Rect, visible: f32, total: f32, offset: f32) -> Option<Self> {
        let max = total - visible;
        if max <= 0.0 {
            return None;
        }
        let height = (track.height * visible / total).clamp(24.0, track.height);
        let y = track.y + offset.clamp(0.0, max) / max * (track.height - height);
        Some(Self {
            track,
            thumb: Rect::new(track.x, y, track.width, height),
            max,
        })
    }

    pub fn offset_at(self, y: f32, grab: f32) -> f32 {
        let travel = self.track.height - self.thumb.height;
        if travel <= 0.0 {
            return 0.0;
        }
        ((y - self.track.y - grab * self.thumb.height) / travel).clamp(0.0, 1.0) * self.max
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Open,
    Save,
    New,
    Workspace,
    Guide,
    Topic(usize),
    Support,
    Speed,
    Scroll(ScrollArea),
    Demo(usize),
    Draft,
    Map,
    UserScript(usize),
    SplitWidth,
    SplitHeight,
    Run,
    Step,
    Reset,
    Code,
    Input,
    Send,
    MemoryLeft,
    MemoryRight,
    Follow,
    Base,
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub size: Size,
    pub viewport: Viewport,
    pub font: f32,
    pub row_height: f32,
    pub char_width: f32,
    pub gutter: f32,
    pub side: Rect,
    pub editor: Rect,
    pub monitor: Rect,
    pub tape: Rect,
    pub code: Rect,
    pub screen: Rect,
}

impl Layout {
    pub fn new(viewport: Viewport, width: Option<f32>, tape_height: f32, font: f32) -> Self {
        let size = viewport.size;
        let dpi = viewport.scale;
        let zoom = font / 15.0;
        let w = size.width.max(820.0);
        let h = size.height.max(570.0);
        let gap = 12.0;
        let side_w = (w * 0.172).clamp(162.0, 224.0);
        let y = 87.0;
        let tape_y = h - PAD - tape_height.clamp(126.0, h - y - 245.0);
        let side = Rect::new(PAD, y, side_w, h - PAD - y);
        let x = PAD + side_w + gap;
        let total = w - x - PAD;
        let monitor_w = width
            .unwrap_or(total * 0.445)
            .clamp(180.0_f32.max(128.0 / dpi + 28.0), total - gap - 302.0);
        let editor = Rect::new(x, y, total - monitor_w - gap, tape_y - gap - y);
        let monitor = Rect::new(w - PAD - monitor_w, y, monitor_w, editor.height);
        let tape = Rect::new(x, tape_y, total, h - PAD - tape_y);
        let code = Rect::new(
            editor.x + 1.0,
            y + 54.0,
            editor.width - 2.0,
            editor.height - 145.0,
        );
        let available = (monitor.width - 28.0).min(monitor.height - 77.0);
        let k = (available * dpi / 128.0).floor().max(1.0);
        let screen_w = k * 128.0 / dpi;
        let snap = |v: f32| (v * dpi).round() / dpi;
        let screen = Rect::new(
            snap(monitor.x + (monitor.width - screen_w) * 0.5),
            snap(monitor.y + 53.0 + (monitor.height - 53.0 - screen_w) * 0.5),
            screen_w,
            screen_w,
        );
        Self {
            viewport,
            font,
            row_height: ROW_HEIGHT * zoom,
            char_width: CHAR_WIDTH * zoom,
            gutter: GUTTER * zoom,
            size: Size::new(w, h),
            side,
            editor,
            monitor,
            tape,
            code,
            screen,
        }
    }

    pub fn map_panel(&self) -> Rect {
        Rect::new(
            PAD,
            self.side.y,
            self.size.width - 2.0 * PAD,
            self.side.height,
        )
    }

    pub fn rect(&self, control: Control) -> Rect {
        use Control::*;
        let e = self.editor;
        let s = self.side;
        let t = self.tape;
        let w = self.size.width;
        match control {
            Workspace | Guide | Map | Support => {
                let start = if w >= 1140.0 { 335.0 } else { 190.0 };
                let (offset, width) = match control {
                    Workspace => (0.0, 102.0),
                    Guide => (104.0, 141.0),
                    Map => (247.0, 127.0),
                    _ => (376.0, 129.0),
                };
                Rect::new(start + offset, 14.0, width, 42.0)
            }
            Topic(i) => Rect::new(
                s.x + 8.0,
                s.y + 58.0 + 42.0 * i as f32,
                s.width - 16.0,
                38.0,
            ),
            Speed => {
                let reset = self.rect(Reset);
                let right = e.x + e.width - 14.0;
                let width = (right - reset.x - reset.width - 12.0).min(260.0);
                Rect::new(reset.x + reset.width + 12.0, reset.y - 2.0, width, 37.0)
            }
            SplitWidth => Rect::new(e.x + e.width, e.y, self.monitor.x - e.x - e.width, e.height),
            SplitHeight => Rect::new(e.x, e.y + e.height, t.width, t.y - e.y - e.height),
            Scroll(ScrollArea::Editor) => Self::scroll_track(self.code),
            Scroll(ScrollArea::Guide) => Self::scroll_track(self.article()),
            Scroll(ScrollArea::Library) => Self::scroll_track(self.library(false)),
            Open if w < 940.0 => Rect::new(w - PAD - 82.0, 20.0, 37.0, 34.0),
            Save if w < 940.0 => Rect::new(w - PAD - 37.0, 20.0, 37.0, 34.0),
            Open => Rect::new(w - PAD - 224.0, 20.0, 100.0, 34.0),
            Save => Rect::new(w - PAD - 115.0, 20.0, 115.0, 34.0),
            New => Rect::new(s.x + s.width - 39.0, s.y + 13.0, 26.0, 26.0),
            Demo(_) | UserScript(_) => unreachable!("library rows depend on scroll offset"),
            Draft => Rect::new(s.x + 12.0, s.y + s.height - 38.0, s.width - 24.0, 27.0),
            Run => Rect::new(
                e.x + 13.0,
                e.y + e.height - 44.0,
                if e.width < 465.0 { 77.0 } else { 109.0 },
                32.0,
            ),
            Step => {
                let run = self.rect(Run);
                Rect::new(
                    run.x + run.width + 7.0,
                    run.y,
                    if e.width < 465.0 { 58.0 } else { 84.0 },
                    32.0,
                )
            }
            Reset => {
                let step = self.rect(Step);
                Rect::new(step.x + step.width + 7.0, step.y, 33.0, 32.0)
            }
            Code => self.code,
            Input | Send => self.screen,
            MemoryLeft => Rect::new(t.x + t.width - 74.0, t.y + 12.0, 25.0, 25.0),
            MemoryRight => Rect::new(t.x + t.width - 43.0, t.y + 12.0, 25.0, 25.0),
            Follow => Rect::new(t.x + t.width - 204.0, t.y + 12.0, 88.0, 25.0),
            Base => Rect::new(t.x + t.width - 111.0, t.y + 12.0, 31.0, 25.0),
        }
    }

    pub fn library_row(&self, i: usize, offset: f32, section_space: f32) -> Rect {
        Rect::new(
            self.side.x + 8.0,
            self.side.y + 56.0 + i as f32 * DEMO_HEIGHT + section_space - offset,
            self.side.width - 18.0,
            DEMO_HEIGHT - 3.0,
        )
    }
    pub fn library_entry(&self, i: usize, custom: usize, offset: f32) -> Rect {
        let headers = if custom == 0 {
            0.0
        } else if i < custom {
            24.0
        } else {
            48.0
        };
        self.library_row(i, offset, headers)
    }
    pub fn library_height(&self, custom: usize) -> f32 {
        4.0 + (custom + crate::demos::DEMOS.len()) as f32 * DEMO_HEIGHT
            + if custom > 0 { 48.0 } else { 0.0 }
    }
    pub fn library(&self, drafts: bool) -> Rect {
        Rect::new(
            self.side.x + 1.0,
            self.side.y + 54.0,
            self.side.width - 2.0,
            self.side.height - 54.0 - if drafts { 48.0 } else { 6.0 },
        )
    }
    pub fn article(&self) -> Rect {
        Rect::new(
            self.editor.x + 1.0,
            self.side.y + 1.0,
            self.tape.width - 2.0,
            self.side.height - 2.0,
        )
    }
    pub fn scroll_track(r: Rect) -> Rect {
        Rect::new(r.x + r.width - 14.0, r.y + 3.0, 14.0, r.height - 6.0)
    }
    pub fn control(
        &self,
        p: Point,
        drafts: bool,
        modal: bool,
        guide: bool,
        library_scroll: f32,
        custom: usize,
    ) -> Option<Control> {
        use Control::*;
        let shared = [Workspace, Guide, Map, Support, Open, Save];
        if let Some(id) = shared.into_iter().find(|&c| self.rect(c).contains(p)) {
            return Some(id);
        }
        if modal {
            return None;
        }
        if guide {
            return (0..crate::guide::CHAPTERS.len())
                .map(Topic)
                .find(|&c| self.rect(c).contains(p));
        }
        if self.library(drafts).contains(p) {
            for i in 0..custom + crate::demos::DEMOS.len() {
                if self.library_entry(i, custom, library_scroll).contains(p) {
                    return Some(if i < custom {
                        UserScript(i)
                    } else {
                        Demo(i - custom)
                    });
                }
            }
        }
        let choices = [
            New,
            Speed,
            SplitWidth,
            SplitHeight,
            Run,
            Step,
            Reset,
            Input,
            MemoryLeft,
            MemoryRight,
            Follow,
            Base,
            Code,
        ];
        choices
            .into_iter()
            .find(|&c| self.rect(c).contains(p))
            .or_else(|| (drafts && self.rect(Draft).contains(p)).then_some(Draft))
    }

    pub fn rows(&self) -> usize {
        ((self.code.height - 14.0) / self.row_height).max(1.0) as usize
    }
    pub fn cols(&self) -> usize {
        ((self.code.width - self.gutter - 16.0) / self.char_width).max(1.0) as usize
    }
    pub fn tiles(&self) -> usize {
        ((self.tape.width - 32.0) / 65.0).clamp(6.0, 24.0) as usize
    }
}
