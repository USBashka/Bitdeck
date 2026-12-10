use rusterize::*;
use std::sync::LazyLock;

pub struct Chapter {
    pub title: &'static str,
    body: &'static str,
}

pub static CHAPTERS: LazyLock<Vec<Chapter>> = LazyLock::new(|| {
    include_str!("../GUIDE.md")
        .split("\n## ")
        .skip(1)
        .filter_map(|s| s.split_once('\n'))
        .map(|(title, body)| Chapter {
            title: title.trim(),
            body,
        })
        .collect()
});

struct Row {
    top: f32,
    height: f32,
    left: TextLayout,
    right: Option<TextLayout>,
    kind: Style,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Title,
    Heading,
    Body,
    Code,
    Table,
    TableHead,
}

#[derive(Default)]
pub struct Guide {
    pub chapter: usize,
    pub offset: f32,
    width: f32,
    key_width: f32,
    pub height: f32,
    rows: Vec<Row>,
}

impl Guide {
    pub fn select(&mut self, chapter: usize) {
        self.chapter = chapter.min(CHAPTERS.len() - 1);
        self.offset = 0.0;
        self.width = 0.0;
    }

    fn line(&mut self, left: &str, right: Option<&str>, kind: Style, width: f32) {
        let title = Color::hex(0xf1ebe3);
        let style = match kind {
            Style::Title => TextStyle::new(29.0, title).bold(),
            Style::Heading => TextStyle::new(18.0, title).bold(),
            Style::Body => TextStyle::new(15.5, Color::hex(0xd0cbcc)),
            Style::Code => TextStyle::new(16.0, Color::hex(0x9edbda)).family(FontFamily::Monospace),
            Style::Table => {
                TextStyle::new(14.0, Color::hex(0xffae80)).family(FontFamily::Monospace)
            }
            Style::TableHead => TextStyle::new(12.5, Color::hex(0xc3b9c9)).bold(),
        };
        let column = if right.is_some() {
            self.key_width - 16.0
        } else if kind == Style::Code {
            width - 32.0
        } else {
            width
        };
        let Ok(left) = TextLayout::new(left, style, TextOptions::wrap(column)) else {
            return;
        };
        let right = right.and_then(|s| {
            TextLayout::new(
                s,
                TextStyle::new(14.0, Color::hex(0xd5d1d1)),
                TextOptions::wrap(width - self.key_width - 12.0),
            )
            .ok()
        });
        let extra = match kind {
            Style::Code => 24.0,
            Style::Table | Style::TableHead => 16.0,
            _ => 0.0,
        };
        let height = left
            .metrics()
            .height
            .max(right.as_ref().map_or(0.0, |t| t.metrics().height))
            + extra;
        if kind == Style::Heading {
            self.height += 9.0;
        }
        self.rows.push(Row {
            top: self.height,
            height,
            left,
            right,
            kind,
        });
        self.height += height
            + match kind {
                Style::Table | Style::TableHead => 0.0,
                Style::Heading => 8.0,
                _ => 15.0,
            };
    }

    pub fn arrange(&mut self, r: Rect) {
        let width = (r.width - 76.0).clamp(280.0, 850.0);
        if self.width != width {
            self.width = width;
            self.key_width = (width * 0.32).clamp(132.0, 200.0);
            self.rows.clear();
            self.height = 24.0;
            let chapter = &CHAPTERS[self.chapter];
            self.line(chapter.title, None, Style::Title, width);
            let mut lines = chapter.body.lines();
            while let Some(line) = lines.next() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if line.starts_with("```") {
                    let code = lines
                        .by_ref()
                        .take_while(|line| !line.trim().starts_with("```"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    self.line(&code, None, Style::Code, width);
                } else if let Some(s) = line.strip_prefix("### ") {
                    self.line(s, None, Style::Heading, width);
                } else if line.starts_with('|') {
                    if line.starts_with("|---") {
                        continue;
                    }
                    if let Some((a, b)) = line.trim_matches('|').split_once('|') {
                        let header = matches!(a.trim(), "Команда" | "Адрес" | "Клавиши");
                        self.line(
                            a.trim(),
                            Some(b.trim()),
                            if header {
                                Style::TableHead
                            } else {
                                Style::Table
                            },
                            width,
                        );
                    }
                } else {
                    self.line(line, None, Style::Body, width);
                }
            }
            self.height += 12.0;
        }
        self.offset = self.offset.min((self.height - r.height).max(0.0));
    }

    pub fn draw(&self, c: &mut Canvas<'_>, r: Rect) {
        let x = r.x + 32.0;
        c.with_save(|c| {
            c.clip(r);
            for row in &self.rows {
                let y = r.y + row.top - self.offset;
                if y + row.height < r.y || y > r.y + r.height {
                    continue;
                }
                let mut inset = 0.0;
                let mut top = y;
                if row.kind == Style::Code {
                    c.rounded_rect(
                        Rect::new(x, y, self.width, row.height),
                        4.0,
                        Color::hex(0x19191f),
                    );
                    c.fill_rect(Rect::new(x, y, 2.0, row.height), Color::hex(0x87c9d4));
                    inset = 14.0;
                    top += 12.0;
                } else if matches!(row.kind, Style::Table | Style::TableHead) {
                    if row.kind == Style::TableHead {
                        c.rounded_rect(
                            Rect::new(x, y, self.width, row.height),
                            3.0,
                            Color::hex(0x302e36),
                        );
                    }
                    c.fill_rect(
                        Rect::new(x, y + row.height - 1.0, self.width, 1.0),
                        Color::hex(0x39383f),
                    );
                    inset = 7.0;
                    top += 8.0;
                }
                c.text_layout(&row.left, (x + inset, top));
                if let Some(right) = &row.right {
                    c.text_layout(right, (x + self.key_width, top));
                }
            }
        });
    }
}
