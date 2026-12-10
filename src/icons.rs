use rusterize::{Canvas, Color, Path, Rect, Shape, Transform};

fn outline(c: &mut Canvas<'_>, points: &[(i16, i16)], color: Color) {
    let mut path = Path::builder().move_to((points[0].0 as f32, points[0].1 as f32));
    for &(x, y) in &points[1..] {
        path = path.line_to((x as f32, y as f32));
    }
    c.stroke(path.build(), color, 1.75);
}

fn triangle(c: &mut Canvas<'_>, x: f32, y: f32, width: f32, height: f32, color: Color) {
    c.fill(
        Path::builder()
            .move_to((x, y))
            .line_to((x + width, y + height / 2.0))
            .line_to((x, y + height))
            .close()
            .build(),
        color,
    );
}

fn frame(c: &mut Canvas<'_>, x: f32, y: f32, w: f32, h: f32, corner: f32, color: Color) {
    c.stroke(
        Shape::RoundedRect(Rect::new(x, y, w, h), corner),
        color,
        1.75,
    );
}

pub fn icon(c: &mut Canvas<'_>, name: &str, x: f32, y: f32, size: f32, color: Color) {
    c.with_save(|c| {
        c.translate(x, y);
        c.transform(Transform::scale(size / 24.0, size / 24.0));
        match name {
            "code" => {
                outline(c, &[(8, 7), (3, 12), (8, 17)], color);
                outline(c, &[(16, 7), (21, 12), (16, 17)], color);
                outline(c, &[(14, 4), (10, 20)], color);
            }
            "display" => {
                frame(c, 2.5, 4.5, 19.0, 13.0, 2.0, color);
                outline(c, &[(12, 18), (12, 20)], color);
                outline(c, &[(7, 20), (17, 20)], color);
            }
            "chip" => {
                frame(c, 5.5, 5.5, 13.0, 13.0, 1.8, color);
                frame(c, 9.0, 9.0, 6.0, 6.0, 0.6, color);
                for pin in [9, 15] {
                    outline(c, &[(pin, 2), (pin, 5)], color);
                    outline(c, &[(pin, 19), (pin, 22)], color);
                    outline(c, &[(2, pin), (5, pin)], color);
                    outline(c, &[(19, pin), (22, pin)], color);
                }
            }
            "play" => triangle(c, 6.0, 4.0, 13.0, 16.0, color),
            "pause" => {
                c.rounded_rect(Rect::new(5.5, 4.5, 4.0, 15.0), 0.7, color);
                c.rounded_rect(Rect::new(14.5, 4.5, 4.0, 15.0), 0.7, color);
            }
            "step" => {
                triangle(c, 4.5, 5.0, 10.5, 14.0, color);
                c.fill_rect(Rect::new(17.2, 5.0, 2.3, 14.0), color);
            }
            "reset" => {
                c.stroke(
                    Path::builder()
                        .move_to((4.6, 9.4))
                        .cubic_to((6.0, 5.6), (9.0, 3.9), (12.2, 4.0))
                        .cubic_to((17.0, 4.0), (20.2, 7.7), (20.2, 12.0))
                        .cubic_to((20.2, 16.5), (16.8, 20.0), (12.1, 20.0))
                        .cubic_to((8.4, 20.0), (5.8, 18.0), (4.6, 15.5))
                        .build(),
                    color,
                    1.75,
                );
                outline(c, &[(4, 4), (4, 10), (10, 10)], color);
            }
            "open" => {
                outline(
                    c,
                    &[(3, 18), (3, 6), (9, 6), (11, 8), (18, 8), (18, 10)],
                    color,
                );
                outline(c, &[(3, 18), (6, 11), (22, 11), (19, 18), (3, 18)], color);
            }
            "save" => {
                outline(
                    c,
                    &[(4, 4), (17, 4), (20, 7), (20, 20), (4, 20), (4, 4)],
                    color,
                );
                outline(c, &[(8, 5), (8, 10), (15, 10), (15, 5)], color);
                outline(c, &[(8, 19), (8, 14), (16, 14), (16, 19)], color);
            }
            "plus" => {
                outline(c, &[(12, 4), (12, 20)], color);
                outline(c, &[(4, 12), (20, 12)], color);
            }
            "send" => {
                outline(c, &[(3, 10), (21, 3), (15, 21), (11, 14), (3, 10)], color);
                outline(c, &[(11, 14), (19, 5)], color);
            }
            "left" => outline(c, &[(14, 5), (7, 12), (14, 19)], color),
            "right" => outline(c, &[(10, 5), (17, 12), (10, 19)], color),
            "map" => {
                outline(
                    c,
                    &[
                        (3, 6),
                        (9, 4),
                        (15, 7),
                        (21, 5),
                        (21, 18),
                        (15, 20),
                        (9, 17),
                        (3, 19),
                        (3, 6),
                    ],
                    color,
                );
                outline(c, &[(9, 5), (9, 17)], color);
                outline(c, &[(15, 7), (15, 19)], color);
            }
            "close" => {
                outline(c, &[(6, 6), (18, 18)], color);
                outline(c, &[(18, 6), (6, 18)], color);
            }
            "target" => {
                c.stroke(Shape::Ellipse(Rect::new(5.0, 5.0, 14.0, 14.0)), color, 1.75);
                for &(x, y, dx, dy) in
                    &[(12, 2, 0, 5), (12, 17, 0, 5), (2, 12, 5, 0), (17, 12, 5, 0)]
                {
                    outline(c, &[(x, y), (x + dx, y + dy)], color);
                }
                c.circle((12.0, 12.0), 1.6, color);
            }
            "library" => {
                frame(c, 3.5, 4.0, 4.0, 15.5, 0.5, color);
                frame(c, 8.5, 4.0, 3.5, 15.5, 0.5, color);
                outline(c, &[(14, 6), (17, 5), (21, 18), (18, 19), (14, 6)], color);
            }
            "terminal" => {
                frame(c, 2.5, 4.5, 19.0, 15.0, 1.8, color);
                outline(c, &[(6, 9), (9, 12), (6, 15)], color);
                outline(c, &[(12, 15), (17, 15)], color);
            }
            "draft" => {
                outline(
                    c,
                    &[(5, 3), (14, 3), (19, 8), (19, 21), (5, 21), (5, 3)],
                    color,
                );
                outline(c, &[(14, 4), (14, 8), (18, 8)], color);
                outline(c, &[(8, 13), (16, 13)], color);
                outline(c, &[(8, 16), (13, 16)], color);
            }
            _ => {}
        }
    });
}

pub fn brand(c: &mut Canvas<'_>, x: f32, y: f32) {
    static IMAGE: std::sync::OnceLock<rusterize::Image> = std::sync::OnceLock::new();
    let image = IMAGE.get_or_init(|| {
        let data = include_bytes!("../assets/brand.rle");
        let (palette, runs) = data[1..].split_at(4 * usize::from(data[0]));
        let mut pixels = Vec::with_capacity(96 * 96 * 4);
        for run in runs.chunks_exact(2) {
            let index = 4 * usize::from(run[1]);
            for _ in 0..run[0] {
                pixels.extend_from_slice(&palette[index..index + 4]);
            }
        }
        rusterize::Image::rgba(96, 96, pixels).expect("valid embedded logo")
    });
    c.image(image, Rect::new(x, y, 40.0, 40.0), 1.0);
}

pub fn demo(c: &mut Canvas<'_>, i: usize, area: Rect) {
    c.with_save(|c| {
        c.translate(area.x, area.y);
        c.transform(Transform::scale(area.width / 32.0, area.height / 32.0));
        let backgrounds = [
            0x302845, 0x25372f, 0x3e3027, 0x1e363b, 0x1c342d, 0x272b43, 0x3b2d3f, 0x383025,
        ];
        let background = backgrounds.get(i).copied().unwrap_or(0x302e32);
        c.rounded_rect(Rect::new(0.0, 0.0, 32.0, 32.0), 5.0, Color::hex(background));
        match i {
            0 => {
                let ring = Color::hex(0xc9a8f3);
                c.stroke(
                    Path::builder()
                        .move_to((3.5, 21.6))
                        .cubic_to((2.3, 18.4), (26.0, 7.5), (28.2, 10.7))
                        .build(),
                    ring.with_alpha(145),
                    1.4,
                );
                c.circle((15.8, 15.8), 7.6, Color::hex(0x9463cb));
                c.with_save(|c| {
                    c.clip(Shape::Ellipse(Rect::new(8.2, 8.2, 15.2, 15.2)));
                    c.ellipse(Rect::new(5.5, 7.2, 16.0, 9.0), Color::hex(0xb78be1));
                    c.stroke(
                        Path::builder()
                            .move_to((7.0, 16.4))
                            .cubic_to((12.3, 16.4), (18.6, 18.0), (24.2, 13.0))
                            .build(),
                        Color::hex(0xa880d3),
                        1.2,
                    );
                });
                c.stroke(
                    Path::builder()
                        .move_to((28.2, 10.7))
                        .cubic_to((31.0, 14.4), (3.8, 26.0), (3.5, 21.6))
                        .build(),
                    ring,
                    1.65,
                );
                c.fill_rect(Rect::new(5.0, 6.0, 1.5, 1.5), Color::hex(0xc4b3e1));
                c.fill_rect(Rect::new(25.0, 24.0, 1.2, 1.2), Color::hex(0x9987b5));
            }
            1 => {
                let green = Color::hex(0xa1d890);
                c.rounded_rect(Rect::new(4.5, 6.0, 23.0, 19.5), 2.1, Color::hex(0x1e2d25));
                c.stroke(
                    Shape::RoundedRect(Rect::new(4.5, 6.0, 23.0, 19.5), 2.1),
                    Color::hex(0x719478),
                    1.0,
                );
                c.fill_rect(Rect::new(5.0, 10.0, 22.0, 1.0), Color::hex(0x536e59));
                c.fill_rect(Rect::new(7.0, 7.5, 2.0, 1.0), green);
                outline(c, &[(8, 14), (12, 17), (8, 20)], green);
                c.fill_rect(Rect::new(15.0, 19.5, 6.0, 1.6), green);
            }
            2 => {
                let amber = Color::hex(0xedb67d);
                outline(c, &[(6, 12), (25, 12), (20, 7)], amber);
                outline(c, &[(25, 12), (20, 17)], amber);
                let low = Color::hex(0xc68a62);
                outline(c, &[(26, 21), (7, 21), (12, 26)], low);
                outline(c, &[(7, 21), (12, 16)], low);
            }
            3 => {
                for n in [8, 16, 24] {
                    c.line(
                        (n as f32, 5.0),
                        (n as f32, 27.0),
                        Color::hex(0x29484f),
                        0.65,
                    );
                    c.line(
                        (4.0, n as f32),
                        (28.0, n as f32),
                        Color::hex(0x29484f),
                        0.65,
                    );
                }
                outline(
                    c,
                    &[
                        (3, 18),
                        (6, 18),
                        (10, 10),
                        (15, 22),
                        (21, 8),
                        (25, 18),
                        (29, 18),
                    ],
                    Color::hex(0x88dacf),
                );
            }
            4 => {
                for d in [12.0, 23.0] {
                    c.stroke(
                        Shape::Ellipse(Rect::new(16.0 - d / 2.0, 16.0 - d / 2.0, d, d)),
                        Color::hex(0x568b76),
                        1.0,
                    );
                }
                c.line((16.0, 16.0), (24.5, 8.0), Color::hex(0xb7e6a3), 2.0);
                c.line((16.0, 16.0), (22.5, 6.5), Color::hex(0x5c9e78), 1.0);
                c.circle((21.0, 13.0), 1.6, Color::hex(0xd0f5a6));
                c.circle((11.0, 19.5), 1.0, Color::hex(0x6bb490));
            }
            5 => {
                let palette = [0x86d5c3, 0x88cae3, 0xbb9cdb, 0xd398c9];
                for (i, height) in [3, 5, 4, 6, 3].into_iter().enumerate() {
                    for j in 0..height {
                        c.fill_rect(
                            Rect::new(5.5 + 4.4 * i as f32, 23.5 - 2.7 * j as f32, 3.0, 1.8),
                            Color::hex(palette[(j / 2).min(3)]),
                        );
                    }
                    c.fill_rect(
                        Rect::new(5.5 + 4.4 * i as f32, 20.5 - 2.7 * height as f32, 3.0, 1.1),
                        Color::hex(0xdeedf3),
                    );
                }
            }
            6 => {
                let colours = [
                    0xffbb81, 0xdd98bb, 0xb093d8, 0xaecf88, 0x82c9c5, 0x72a9d8, 0xd8d4c7, 0xa69fbb,
                    0x82758b,
                ];
                for (n, color) in colours.into_iter().enumerate() {
                    c.rounded_rect(
                        Rect::new(
                            6.0 + 7.0 * (n % 3) as f32,
                            6.0 + 7.0 * (n / 3) as f32,
                            5.7,
                            5.7,
                        ),
                        1.2,
                        Color::hex(color),
                    );
                }
            }
            _ => {
                let gold = Color::hex(0xe4c38d);
                c.rounded_rect(Rect::new(6.0, 5.0, 20.0, 22.0), 3.0, Color::hex(0x514433));
                c.fill_rect(Rect::new(9.0, 8.0, 14.0, 4.0), Color::hex(0x9aab87));
                for i in [0.0, 5.0] {
                    c.fill_rect(Rect::new(9.0 + i, 15.0, 2.5, 2.5), gold);
                    c.fill_rect(Rect::new(9.0 + i, 20.0, 2.5, 2.5), gold);
                }
                c.rounded_rect(Rect::new(20.0, 15.0, 3.0, 8.0), 1.0, Color::hex(0xeaac72));
            }
        }
    });
}
