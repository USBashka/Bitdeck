use rusterize::native::NativeRequest;
use rusterize::{
    Command, Engine, Event, Key, Modifiers, Point, PointerPhase, Rect, Scene, Shape, Viewport,
};
use rusterize_app::App;

fn pointer(engine: &mut Engine<App>, phase: PointerPhase, point: Point, buttons: u32) {
    engine.dispatch(Event::Pointer {
        id: 1,
        phase,
        position: point,
        buttons,
    });
}

fn drag(engine: &mut Engine<App>, from: Point, to: Point) {
    pointer(engine, PointerPhase::Down, from, 1);
    pointer(engine, PointerPhase::Move, to, 1);
    pointer(engine, PointerPhase::Up, to, 0);
}

fn key(engine: &mut Engine<App>, key: Key, pressed: bool, control: bool) {
    engine.dispatch(Event::Key {
        key,
        pressed,
        repeat: false,
        modifiers: Modifiers {
            control,
            ..Modifiers::default()
        },
    });
}

fn chord(engine: &mut Engine<App>, keycode: Key) {
    key(engine, keycode, true, true);
    key(engine, keycode, false, false);
}

fn wheel(engine: &mut Engine<App>, point: Point, amount: f32) {
    engine.dispatch(Event::Scroll {
        position: point,
        delta: Point::new(0.0, amount),
    });
}

fn label(scene: &Scene, wanted: &str) -> (Point, f32) {
    scene
        .commands()
        .iter()
        .find_map(|cmd| match cmd {
            Command::Text {
                text,
                baseline,
                style,
            } if text == wanted => Some((*baseline, style.size)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing label {wanted:?}"))
}

fn surfaces(scene: &Scene) -> impl Iterator<Item = Rect> + '_ {
    scene.commands().iter().filter_map(|cmd| match cmd {
        Command::Fill(Shape::RoundedRect(rect, _), _) => Some(*rect),
        _ => None,
    })
}

fn grip(scene: &Scene, vertical: bool) -> Point {
    let (w, h) = if vertical { (2.0, 30.0) } else { (30.0, 2.0) };
    let rect = surfaces(scene)
        .find(|r| r.width == w && r.height == h)
        .expect("splitter handle");
    Point::new(rect.x + w / 2.0, rect.y + h / 2.0)
}

fn screen(scene: &Scene, viewport: Viewport) -> Rect {
    let (image, rect) = scene
        .commands()
        .iter()
        .find_map(|cmd| match cmd {
            Command::Image {
                image, destination, ..
            } if image.width() >= 128 && image.height() == image.width() => {
                Some((image, *destination))
            }
            _ => None,
        })
        .expect("visible display");
    let physical = |value: f32| value * viewport.scale;
    for edge in [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height] {
        let px = physical(edge);
        assert!((px - px.round()).abs() < 0.001, "subpixel edge {px}");
    }
    assert_eq!(rect.width, rect.height);
    assert_eq!(image.width(), physical(rect.width).round() as u32);
    assert_eq!(image.width() % 128, 0);
    assert!(rect.x >= 0.0 && rect.x + rect.width <= viewport.size.width);
    assert!(rect.y >= 0.0 && rect.y + rect.height <= viewport.size.height);
    rect
}

#[test]
fn dragging_both_splitters_changes_the_physical_integer_scale() {
    for dpi in [1.0, 1.25] {
        let viewport = Viewport::new(1440.0, 920.0, dpi);
        let mut engine = Engine::new(App::default());
        engine.dispatch(Event::Resize(viewport));
        let first = engine.frame(0.0).unwrap();
        let before = screen(first, viewport);
        let from = grip(first, true);
        drag(&mut engine, from, Point::new(from.x - 230.0, from.y));
        let wide = engine.frame(0.1).unwrap();
        let enlarged = screen(wide, viewport);
        assert!(enlarged.width > before.width, "left splitter at {dpi}");
        let from = grip(wide, false);
        drag(&mut engine, from, Point::new(from.x, from.y - 330.0));
        let short = engine.frame(0.2).unwrap();
        let reduced = screen(short, viewport);
        assert!(reduced.width < enlarged.width, "bottom splitter at {dpi}");
        let from = grip(short, false);
        drag(&mut engine, from, Point::new(from.x, from.y + 330.0));
        assert_eq!(screen(engine.frame(0.3).unwrap(), viewport), enlarged);
        engine.request_redraw();
        assert_eq!(screen(engine.frame(0.4).unwrap(), viewport), enlarged);
        engine.dispatch(Event::Resize(viewport));
        assert_eq!(screen(engine.frame(0.5).unwrap(), viewport), enlarged);
    }
    let mut engine = Engine::new(App::default());
    let minimum = Viewport::new(820.0, 570.0, 1.25);
    engine.dispatch(Event::Resize(minimum));
    let scene = engine.frame(0.0).unwrap();
    let from = grip(scene, true);
    drag(&mut engine, from, Point::new(minimum.size.width, from.y));
    let scene = engine.frame(0.1).unwrap();
    let from = grip(scene, false);
    drag(&mut engine, from, Point::new(from.x, 0.0));
    let smallest = screen(engine.frame(0.2).unwrap(), minimum);
    assert_eq!((smallest.width * minimum.scale).round(), 128.0);
}

#[test]
fn header_actions_and_transport_controls_fit_without_overlap() {
    let mut engine = Engine::new(App::default());
    for width in [820.0, 939.0, 940.0, 1140.0, 1440.0] {
        engine.dispatch(Event::Resize(Viewport::new(width, 570.0, 1.25)));
        let mut previous_right = 0.0;
        for tab in ["Редактор", "Документация", "Карта портов", "Поддержать"]
        {
            let (baseline, _) = label(engine.frame(0.0).unwrap(), tab);
            let p = Point::new(baseline.x + 2.0, baseline.y - 5.0);
            pointer(&mut engine, PointerPhase::Move, p, 0);
            let rect = surfaces(engine.frame(0.0).unwrap())
                .find(|r| r.height >= 30.0 && r.height < 50.0 && r.contains(p))
                .expect("highlighted tab");
            assert!(rect.x >= previous_right, "overlapping tab {tab} at {width}");
            previous_right = rect.x + rect.width;
        }
        let scene = engine.frame(0.0).unwrap();
        let files: Vec<_> = surfaces(scene)
            .filter(|r| r.height == 34.0 && r.y < 60.0)
            .collect();
        assert_eq!(files.len(), 2);
        for rect in files {
            assert!(rect.x >= previous_right && rect.x + rect.width <= width);
            previous_right = rect.x + rect.width;
        }
        let (step, _) = label(scene, "Шаг");
        let controls: Vec<_> = surfaces(scene)
            .filter(|r| r.height == 32.0 && (r.y..r.y + r.height).contains(&step.y))
            .collect();
        assert_eq!(controls.len(), 3, "run, step and reset");
        assert!(controls
            .windows(2)
            .all(|pair| pair[0].x + pair[0].width <= pair[1].x));
        let track = surfaces(scene)
            .filter(|r| r.height == 4.0 && (controls[0].y..controls[0].y + 32.0).contains(&r.y))
            .max_by(|a, b| a.width.total_cmp(&b.width))
            .expect("execution speed track");
        assert!(track.width > 0.0 && track.x > controls[2].x + controls[2].width);
        assert!(track.x + track.width < grip(scene, true).x);
    }
}

fn caret_label(scene: &Scene) -> &str {
    scene
        .commands()
        .iter()
        .find_map(|cmd| match cmd {
            Command::Text { text, .. } if text.starts_with("Стр ") => Some(text.as_str()),
            _ => None,
        })
        .expect("editor caret location")
}

#[test]
fn ctrl_wheel_keeps_the_source_under_the_mouse_and_release_restores_scrolling() {
    let mut engine = Engine::new(App::default());
    engine.dispatch(Event::Resize(Viewport::new(1220.0, 750.0, 1.25)));
    chord(&mut engine, Key::Unknown(78));
    let source = (0..64)
        .map(|i| format!("строка {i:02} алфавит+данные для проверки"))
        .collect::<Vec<_>>()
        .join("\n");
    engine.dispatch(Event::Text(source.clone()));
    chord(&mut engine, Key::Home);
    let scene = engine.frame(0.0).unwrap();
    let (line, font) = label(scene, "строка 04 алфавит");
    let point = Point::new(line.x + 9.2 * (font * 0.55), line.y - 5.0);
    drag(&mut engine, point, point);
    let wanted = caret_label(engine.frame(0.1).unwrap()).to_owned();
    assert_eq!(wanted, "Стр 5  Стлб 10");
    key(&mut engine, Key::Unknown(17), true, true);
    wheel(&mut engine, point, -120.0);
    let zoomed = engine.frame(0.2).unwrap();
    let (_, enlarged_font) = label(zoomed, "данные для проверки");
    assert!(enlarged_font > font);
    assert_eq!(caret_label(zoomed), wanted);
    drag(&mut engine, point, point);
    assert_eq!(caret_label(engine.frame(0.3).unwrap()), wanted);
    wheel(&mut engine, point, 40.0);
    let (_, decreased_font) = label(engine.frame(0.4).unwrap(), "данные для проверки");
    assert!(decreased_font < enlarged_font && decreased_font > font);
    key(&mut engine, Key::Unknown(17), false, false);
    let before_scroll = engine.frame(0.5).unwrap();
    let first_before = first_visible_number(before_scroll);
    wheel(&mut engine, point, 104.0);
    let after_scroll = engine.frame(0.6).unwrap();
    let (_, after_font) = label(after_scroll, "данные для проверки");
    assert_eq!(after_font, decreased_font);
    assert!(first_visible_number(after_scroll) > first_before);
    assert_eq!(caret_label(after_scroll), wanted);
    chord(&mut engine, Key::Unknown(65));
    chord(&mut engine, Key::Unknown(67));
    while let Some((_, request)) = engine.pop_native_request() {
        if let NativeRequest::WriteClipboard(copied) = request {
            assert_eq!(copied, source);
            return;
        }
    }
    panic!("missing source clipboard request");
}

fn first_visible_number(scene: &Scene) -> u32 {
    scene
        .commands()
        .iter()
        .find_map(|cmd| match cmd {
            Command::Text { text, .. } if text.ends_with(" алфавит") => {
                text.split_whitespace().find_map(|part| part.parse().ok())
            }
            _ => None,
        })
        .expect("visible source row")
}
