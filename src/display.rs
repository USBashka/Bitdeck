use crate::editor::Editor;
use crate::vm::{rgb, Machine, HEIGHT, WIDTH};
use rusterize::{Canvas, Color, Image, Point, Rect};
use std::collections::{HashMap, VecDeque};

#[path = "pixel_font.rs"]
mod pixel_font;

const ADVANCE: usize = 6;
const LINE: usize = 10;
const MARGIN: usize = 3;
const COLUMNS: usize = (WIDTH - 2 * MARGIN) / ADVANCE;
const ROWS: usize = (HEIGHT - 2 * MARGIN) / LINE;
type Pixel = [u8; 4];
const INK: Pixel = [251, 244, 224, 255];
const CARET: Pixel = [135, 222, 226, 255];
const SELECTION: Pixel = [49, 79, 91, 255];

fn cell_width(ch: char) -> usize {
    match ch as u32 {
        0x300..=0x36f
        | 0x1ab0..=0x1aff
        | 0x1dc0..=0x1dff
        | 0x200c..=0x200d
        | 0x20d0..=0x20ff
        | 0xfe00..=0xfe0f
        | 0xfe20..=0xfe2f
        | 0x1f3fb..=0x1f3ff
        | 0xe0020..=0xe007f
        | 0xe0100..=0xe01ef => 0,
        0x1100..=0x115f
        | 0x2e80..=0xa4cf
        | 0xac00..=0xd7a3
        | 0xf900..=0xfaff
        | 0xff01..=0xff60
        | 0x1f000..=0x1faff
        | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Position {
    row: usize,
    column: usize,
}

#[derive(Clone, Default)]
struct Row {
    text: String,
    cells: usize,
}

#[derive(Clone, Default)]
struct Console {
    rows: VecDeque<Row>,
    carriage_return: bool,
}

impl Console {
    fn newline(&mut self) {
        self.rows.push_back(Row::default());
        self.carriage_return = false;
    }

    fn pos(&self) -> Position {
        Position {
            row: self.rows.len().saturating_sub(1),
            column: self.rows.back().map_or(0, |row| row.cells),
        }
    }

    fn put(&mut self, ch: char) -> Position {
        if self.rows.is_empty() {
            self.newline();
        }
        if self.carriage_return {
            *self.rows.back_mut().unwrap() = Row::default();
            self.carriage_return = false;
        }
        let last = self.rows.back().unwrap();
        let width = if last.text.ends_with('\u{200d}') {
            0
        } else {
            cell_width(ch)
        };
        if last.cells + width > COLUMNS {
            self.newline();
        }
        let start = self.pos();
        let last = self.rows.back_mut().unwrap();
        last.text.push(ch);
        last.cells += width;
        start
    }

    fn append_char(&mut self, ch: char) -> Position {
        match ch {
            '\n' => {
                if self.rows.is_empty() {
                    self.newline();
                }
                let pos = self.pos();
                self.newline();
                pos
            }
            '\r' => {
                self.carriage_return = true;
                self.pos()
            }
            '\t' => {
                let count = 4 - self.rows.back().map_or(0, |r| r.cells) % 4;
                let start = self.put(' ');
                for _ in 1..count {
                    self.put(' ');
                }
                start
            }
            _ if !ch.is_control() => self.put(ch),
            _ => self.pos(),
        }
    }

    fn append_output(&mut self, text: &str) {
        for ch in text.chars() {
            self.append_char(ch);
            while self.rows.len() > ROWS {
                self.rows.pop_front();
            }
        }
    }
}

#[derive(Default)]
struct TerminalView {
    rows: Vec<Row>,
    first: usize,
    stops: Vec<Position>,
    caret: Option<Position>,
    selection: Option<(Position, Position)>,
}

impl TerminalView {
    fn new(output: &Console, input: &Editor, focus: bool) -> Self {
        let mut combined = output.clone();
        let mut stops = Vec::new();
        if combined.rows.is_empty() {
            combined.newline();
        }
        if combined.carriage_return && (focus || !input.text().is_empty()) {
            *combined.rows.back_mut().unwrap() = Row::default();
            combined.carriage_return = false;
        }
        for ch in input.text().chars() {
            stops.push(combined.append_char(ch));
        }
        stops.push(combined.pos());
        let caret = focus.then(|| stops[input.cursor().1]);
        let selection = input
            .selection()
            .filter(|_| focus)
            .map(|((_, a), (_, b))| (stops[a], stops[b]));
        let tail = combined.rows.len().saturating_sub(ROWS);
        let first = caret.map_or(tail, |pos| tail.min(pos.row));
        let rows = combined.rows.into_iter().skip(first).take(ROWS).collect();
        Self {
            rows,
            first,
            stops,
            caret,
            selection,
        }
    }

    fn hit(&self, x: f32, y: f32) -> usize {
        let row = self.first + ((y - MARGIN as f32) / LINE as f32).floor().max(0.0) as usize;
        let start = self.stops.partition_point(|p| p.row < row);
        let end = self.stops.partition_point(|p| p.row <= row);
        if start >= end {
            return start.min(self.stops.len() - 1);
        }
        (start..end)
            .min_by(|&a, &b| {
                let distance =
                    |i: usize| ((MARGIN + self.stops[i].column * ADVANCE) as f32 - x).abs();
                distance(a).total_cmp(&distance(b)).then_with(|| b.cmp(&a))
            })
            .unwrap_or(start)
    }

    fn raster(&self, cache: &mut GlyphCache) -> Vec<Pixel> {
        let mut pixels = vec![[0; 4]; WIDTH * HEIGHT];
        for (i, line) in self.rows.iter().enumerate() {
            let row = self.first + i;
            let y = MARGIN + i * LINE;
            if let Some((a, b)) = self.selection.filter(|(a, b)| a.row <= row && row <= b.row) {
                let start = if row == a.row { a.column } else { 0 };
                let end = if row == b.row { b.column } else { line.cells };
                for dy in 0..LINE {
                    let offset = (y + dy) * WIDTH + MARGIN;
                    pixels[offset + start * ADVANCE..offset + end * ADVANCE].fill(SELECTION);
                }
            }
            let mut x = MARGIN;
            let mut chars = line.text.char_indices().peekable();
            while let Some((start, ch)) = chars.next() {
                let mut previous = ch;
                while let Some(&(_, next)) = chars.peek() {
                    if previous != '\u{200d}' && cell_width(next) > 0 {
                        break;
                    }
                    previous = next;
                    chars.next();
                }
                let end = chars.peek().map_or(line.text.len(), |&(n, _)| n);
                let width = cell_width(ch) * ADVANCE;
                if width > 0 && !ch.is_whitespace() {
                    let cluster = &line.text[start..end];
                    if let Some(mask) = (ch.len_utf8() == cluster.len())
                        .then(|| pixel_font::bitmap(ch))
                        .flatten()
                    {
                        paint_bitmap(&mut pixels, x, y, mask);
                    } else {
                        cache.paint(&mut pixels, x, y, width, cluster);
                    }
                }
                x += width;
            }
            if let Some(pos) = self.caret.filter(|p| p.row == row) {
                let x = MARGIN + pos.column * ADVANCE;
                for dy in 0..LINE - 1 {
                    pixels[(y + dy) * WIDTH + x] = CARET;
                }
            }
        }
        pixels
    }
}

fn paint_bitmap(pixels: &mut [Pixel], x: usize, y: usize, rows: [u8; 9]) {
    for (dy, mask) in rows.iter().enumerate() {
        for dx in 0..5 {
            if mask & (16 >> dx) != 0 {
                pixels[(y + dy) * WIDTH + x + dx] = INK;
            }
        }
    }
}

#[derive(Default)]
struct GlyphCache(HashMap<String, Option<Vec<Pixel>>>);

impl GlyphCache {
    fn paint(&mut self, pixels: &mut [Pixel], x: usize, y: usize, width: usize, cluster: &str) {
        if !self.0.contains_key(cluster) {
            if self.0.len() >= 512 {
                self.0.clear();
            }
            self.0
                .insert(cluster.to_owned(), native_glyph(cluster, width));
        }
        if let Some(glyph) = &self.0[cluster] {
            for (dy, row) in glyph.chunks_exact(width).enumerate() {
                let offset = (y + dy) * WIDTH + x;
                for (dx, pixel) in row.iter().enumerate() {
                    if pixel[3] != 0 {
                        pixels[offset + dx] = *pixel;
                    }
                }
            }
        } else {
            paint_bitmap(pixels, x, y, pixel_font::bitmap('�').unwrap());
        }
    }
}

#[cfg(windows)]
fn native_glyph(cluster: &str, width: usize) -> Option<Vec<Pixel>> {
    use rusterize::{FontFamily, Scene, TextStyle};
    let mut scene = Scene::default();
    let mut c = Canvas::new(&mut scene);
    c.clear(Color::TRANSPARENT);
    let size = if width > ADVANCE { 10.0 } else { 8.0 };
    c.text(
        cluster,
        (0.0, 8.0),
        TextStyle::new(size, Color::rgb(INK[0], INK[1], INK[2])).family(FontFamily::Monospace),
    );
    c.finish().ok()?;
    let bgra = rusterize::windows::render_offscreen(&scene, width as u32, LINE as u32, 1.0).ok()?;
    let stamp: Vec<_> = bgra
        .chunks_exact(4)
        .map(|p| {
            let a = u32::from(p[3]);
            if a < 65 {
                return [0; 4];
            }
            let channel = |v| ((u32::from(v) * 255 + a / 2) / a).min(255) as u8;
            [channel(p[2]), channel(p[1]), channel(p[0]), 255]
        })
        .collect();
    stamp.iter().any(|pixel| pixel[3] != 0).then_some(stamp)
}

#[cfg(not(windows))]
fn native_glyph(_: &str, _: usize) -> Option<Vec<Pixel>> {
    None
}

#[derive(Default)]
pub struct Display {
    epoch: Option<u64>,
    consumed: usize,
    console: Console,
    input: String,
    focus: bool,
    cursor: usize,
    selection: Option<((usize, usize), (usize, usize))>,
    view: TerminalView,
    dimensions: (u32, u32),
    glyphs: GlyphCache,
    layer: Option<Vec<Pixel>>,
    frame: Vec<Pixel>,
    indexed: Vec<u8>,
    image: Option<Image>,
}

impl Display {
    fn sync(&mut self, vm: &Machine, input: &Editor, focus: bool) {
        let reset = self.epoch != Some(vm.output_epoch()) || self.consumed > vm.output.len();
        if reset {
            self.console = Console::default();
            self.consumed = 0;
            self.epoch = Some(vm.output_epoch());
        }
        let new_output = self.consumed != vm.output.len();
        if new_output {
            self.console.append_output(&vm.output[self.consumed..]);
            self.consumed = vm.output.len();
        }
        if !reset
            && !new_output
            && self.focus == focus
            && self.cursor == input.cursor().1
            && self.selection == input.selection()
            && self.input == input.text()
        {
            return;
        }
        self.focus = focus;
        self.cursor = input.cursor().1;
        self.selection = input.selection();
        self.input.clear();
        self.input.push_str(input.text());
        self.view = TerminalView::new(&self.console, input, focus);
        self.layer = None;
        self.image = None;
    }

    pub fn input_index(&mut self, area: Rect, point: Point, vm: &Machine, input: &Editor) -> usize {
        self.sync(vm, input, true);
        self.view.hit(
            (point.x - area.x) * WIDTH as f32 / area.width,
            (point.y - area.y) * HEIGHT as f32 / area.height,
        )
    }

    pub fn draw(
        &mut self,
        c: &mut Canvas<'_>,
        area: Rect,
        vm: &Machine,
        scale: f32,
        input: &Editor,
        focus: bool,
    ) {
        if !scale.is_finite() || scale <= 0.0 || area.width <= 0.0 || area.height <= 0.0 {
            return;
        }
        self.sync(vm, input, focus);
        let x = (area.x * scale).round();
        let y = (area.y * scale).round();
        let (w, h) = (
            ((area.x + area.width) * scale).round() - x,
            ((area.y + area.height) * scale).round() - y,
        );
        if w < 1.0 || h < 1.0 {
            return;
        }
        let destination = Rect::new(x / scale, y / scale, w / scale, h / scale);
        let size = (w as u32, h as u32);
        if self.dimensions != size {
            self.dimensions = size;
            self.image = None;
        }
        let ink_changed = self.layer.is_none();
        if ink_changed || self.indexed != vm.pixels {
            let layer = self
                .layer
                .get_or_insert_with(|| self.view.raster(&mut self.glyphs));
            let palette: [Pixel; 256] = std::array::from_fn(|i| {
                let [r, g, b] = rgb(i as u8);
                [r, g, b, 255]
            });
            self.indexed.clone_from(&vm.pixels);
            self.frame.clear();
            self.frame
                .extend(self.indexed.iter().zip(layer).map(|(&index, pixel)| {
                    if pixel[3] == 0 {
                        palette[index as usize]
                    } else {
                        *pixel
                    }
                }));
            self.image = None;
        }
        if u64::from(size.0) * u64::from(size.1) <= 16_777_216 {
            if self.image.is_none() {
                let rgba = enlarge(&self.frame, size.0 as usize, size.1 as usize);
                self.image = Image::rgba(size.0, size.1, rgba).ok();
            }
            if let Some(im) = &self.image {
                c.image(im, destination, 1.0);
            }
        } else {
            // Rusterize caps single textures at 64 MiB.
            let step_x = destination.width / WIDTH as f32;
            let step_y = destination.height / HEIGHT as f32;
            for (row, line) in self.frame.chunks_exact(WIDTH).enumerate() {
                let mut start = 0;
                while start < WIDTH {
                    let [r, g, b, _] = line[start];
                    let run = line[start..]
                        .iter()
                        .take_while(|&&p| p == line[start])
                        .count();
                    c.fill_rect(
                        Rect::new(
                            destination.x + start as f32 * step_x,
                            destination.y + row as f32 * step_y,
                            run as f32 * step_x,
                            step_y,
                        ),
                        Color::rgb(r, g, b),
                    );
                    start += run;
                }
            }
        }
    }
}

fn enlarge(source: &[Pixel], w: usize, h: usize) -> Vec<u8> {
    let mut result = vec![0; w * h * 4];
    let x_map: Vec<_> = (0..w).map(|x| (2 * x + 1) * WIDTH / (2 * w)).collect();
    let pitch = w * 4;
    let mut last = None;
    for y in 0..h {
        let sy = (2 * y + 1) * HEIGHT / (2 * h);
        let start = y * pitch;
        if last == Some(sy) {
            result.copy_within(start - pitch..start, start);
        } else {
            let line = &source[sy * WIDTH..(sy + 1) * WIDTH];
            for (dst, &x) in result[start..start + pitch].chunks_exact_mut(4).zip(&x_map) {
                dst.copy_from_slice(&line[x]);
            }
        }
        last = Some(sy);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_wraps_after_output_and_tracks_mouse_and_selection() {
        let mut vm = Machine::new("").unwrap();
        vm.output = "ё".repeat(COLUMNS - 1);
        let mut editor = Editor::new("x猫ab");
        editor.set_cursor(0, 4, false);
        editor.set_cursor(0, 1, true);
        let mut display = Display::default();
        display.sync(&vm, &editor, true);
        let view = &display.view;
        assert_eq!(view.rows.len(), 2);
        assert!(view.rows[0].text.ends_with("ёx"));
        assert_eq!(view.rows[1].text, "猫ab");
        assert_eq!(view.selection.unwrap().0.row, 1);
        assert_eq!(view.stops[2].row, 1);
        let area = Rect::new(21.0, 12.0, 320.0, 320.0);
        let x = area.x + (MARGIN + 2 * ADVANCE) as f32 * 2.5;
        let y = area.y + (MARGIN + LINE + 3) as f32 * 2.5;
        assert_eq!(display.input_index(area, Point::new(x, y), &vm, &editor), 2);
        editor.set_text("");
        vm.output.push_str("x猫ab\n");
        display.sync(&vm, &editor, true);
        assert_eq!(display.view.rows[1].text, "猫ab");
        assert_eq!(display.view.rows[2].text, "");
    }

    #[test]
    fn a_long_input_scrolls_to_the_cursor_in_both_directions() {
        let mut output = Console::default();
        output.append_output("Введите строку\n");
        let mut edit = Editor::new(&"ф".repeat(COLUMNS * ROWS * 2));
        edit.set_cursor(0, usize::MAX, false);
        let end = TerminalView::new(&output, &edit, true);
        assert_eq!(end.caret.unwrap().row - end.first, ROWS - 1);
        edit.home(false);
        let start = TerminalView::new(&output, &edit, true);
        assert!(start.caret.unwrap().row >= start.first);
        assert_eq!(start.hit(0.0, MARGIN as f32), 0);
        for i in 0..28 {
            output.append_output(&format!("\n{i}"));
        }
        assert_eq!(output.rows.len(), ROWS);
        assert_eq!(output.rows.back().unwrap().text, "27");
    }

    #[test]
    fn printable_ascii_and_russian_have_pixel_glyphs_including_both_dots_on_yo() {
        let russian = ('А'..='я').chain(['Ё', 'ё']);
        for ch in (' '..='~').chain(russian) {
            let glyph = pixel_font::bitmap(ch).expect("missing bitmap");
            assert!(glyph.iter().all(|row| row & !31 == 0));
            assert!(ch == ' ' || glyph.iter().any(|&row| row != 0));
        }
        for ch in ['ё', 'Ё'] {
            let mask = pixel_font::bitmap(ch).unwrap();
            assert_eq!(mask.iter().find(|&&row| row != 0), Some(&0b01010));
        }
    }

    #[test]
    fn text_input_selection_and_graphics_share_one_grid_at_every_scale() {
        let mut vm = Machine::new("").unwrap();
        vm.output = "Привет, Ё!\nλ · 猫 · 🚀\n".into();
        vm.pixels.fill(7);
        vm.pixels[WIDTH * HEIGHT - 1] = 4;
        let mut input = Editor::new("Ёж");
        input.select_all();
        let mut display = Display::default();
        for (mult, dpi) in [(1usize, 1.0), (2, 1.25), (3, 1.5), (4, 2.0)] {
            let width = mult * WIDTH;
            let area = Rect::new(0.0, 0.0, width as f32 / dpi, width as f32 / dpi);
            let mut scene = rusterize::Scene::default();
            let mut c = Canvas::new(&mut scene);
            display.draw(&mut c, area, &vm, dpi, &input, true);
            c.finish().unwrap();
            let [rusterize::Command::Image { image, .. }] = scene.commands() else {
                panic!("expected one composed display")
            };
            assert_eq!(image.width(), width as u32);
            assert_eq!(image.height(), width as u32);
            let pixel = |x: usize, y: usize| {
                let offset = (y * width + x) * 4;
                &image.pixels()[offset..offset + 4]
            };
            for y in 0..width {
                for x in 0..width {
                    assert_eq!(pixel(x, y), &display.frame[(y / mult) * WIDTH + x / mult]);
                }
            }
            #[cfg(windows)]
            {
                let bgra =
                    rusterize::windows::render_offscreen(&scene, width as u32, width as u32, dpi)
                        .unwrap();
                for (rendered, rgba) in bgra.chunks_exact(4).zip(image.pixels().chunks_exact(4)) {
                    assert_eq!(rendered, [rgba[2], rgba[1], rgba[0], rgba[3]]);
                }
            }
            let logical = |x, y| pixel(x * mult, y * mult);
            let draft_y = MARGIN + 2 * LINE;
            assert_eq!(logical(MARGIN, draft_y), SELECTION);
            assert_eq!(logical(MARGIN + 1, draft_y), INK);
            assert_eq!(logical(MARGIN + 3, draft_y), INK);
            assert_eq!(logical(MARGIN + 2 * ADVANCE, draft_y + 7), CARET);
            assert_eq!(&logical(WIDTH - 1, HEIGHT - 1)[..3], rgb(4));
            #[cfg(windows)]
            for (col, color) in [(4, false), (9, true)] {
                let found = (MARGIN + LINE..MARGIN + 2 * LINE).any(|y| {
                    (MARGIN + col * ADVANCE..MARGIN + (col + 2) * ADVANCE).any(|x| {
                        let p = logical(x, y);
                        if color {
                            p[0].saturating_sub(p[1]) > 50
                        } else {
                            p[..3] != rgb(7)
                        }
                    })
                });
                assert!(found, "Unicode glyph missing in column {col}");
            }
        }
    }

    #[test]
    fn click_after_joined_emoji_lands_at_the_visible_cluster_boundary() {
        let mut vm = Machine::new("").unwrap();
        vm.output = "X".into();
        let input = Editor::new("👩‍🚀z");
        let mut display = Display::default();
        let area = Rect::new(8.0, 16.0, 384.0, 384.0);
        let point = Point::new(area.x + (MARGIN + 3 * ADVANCE) as f32 * 3.0, area.y + 15.0);
        assert_eq!(display.input_index(area, point, &vm, &input), 3);
    }
}
