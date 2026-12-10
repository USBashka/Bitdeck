use rusterize::{
    Command, Engine, Event, Image, Key, Modifiers, Point, PointerPhase, Rect, Scene, Viewport,
};
use rusterize_app::App;

fn press(engine: &mut Engine<App>, key: Key, control: bool) {
    let modifiers = Modifiers {
        control,
        ..Modifiers::default()
    };
    for pressed in [true, false] {
        engine.dispatch(Event::Key {
            key,
            pressed,
            repeat: false,
            modifiers,
        });
    }
}

fn click(engine: &mut Engine<App>, point: Point) {
    for (phase, buttons) in [(PointerPhase::Down, 1), (PointerPhase::Up, 0)] {
        engine.dispatch(Event::Pointer {
            id: 0,
            phase,
            position: point,
            buttons,
        });
    }
}

fn labels(scene: &Scene) -> Vec<&str> {
    scene
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn has_label(scene: &Scene, fragment: &str) -> bool {
    labels(scene)
        .iter()
        .any(|label| label.to_lowercase().contains(fragment))
}

fn screen(scene: &Scene) -> (&Image, Rect) {
    scene
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Image {
                image, destination, ..
            } if image.width() == image.height() => Some((image, *destination)),
            _ => None,
        })
        .max_by_key(|(image, _)| image.width())
        .expect("visible pixel display")
}

fn first_glyph(image: &Image, background: &[u8]) -> [u8; 9] {
    let width = image.width() as usize;
    assert_eq!(width % 128, 0);
    let zoom = width / 128;
    std::array::from_fn(|row| {
        let mut bits = 0;
        for column in 0..5 {
            let x = (3 + column) * zoom;
            let y = (3 + row) * zoom;
            let at = (y * width + x) * 4;
            let dot = &image.pixels()[at..at + 4];
            for dy in 0..zoom {
                let at = ((y + dy) * width + x) * 4;
                assert!(image.pixels()[at..at + zoom * 4]
                    .chunks_exact(4)
                    .all(|p| p == dot));
            }
            if dot != background {
                bits |= 16 >> column;
            }
        }
        bits
    })
}

#[test]
fn keyboard_program_waits_prints_unicode_draws_and_restarts_in_step_mode() {
    let mut engine = Engine::new(App::default());
    engine.dispatch(Event::Resize(Viewport::new(1220.0, 750.0, 1.0)));
    press(&mut engine, Key::Unknown(78), true); // Ctrl+N
    let source = format!("+>,.,.,.{}+", "<".repeat(257));
    for ch in source.chars() {
        engine.dispatch(Event::Text(ch.to_string()));
    }
    press(&mut engine, Key::Unknown(116), false); // F5
    assert!(engine.is_animating());
    let waiting = engine.frame(0.0).unwrap();
    assert!(has_label(waiting, "ожидание ввода"));
    let background = screen(waiting).0.pixels()[0..4].to_vec();
    let display = screen(waiting).1;
    for frame in 1..=60 {
        engine.frame(frame as f64 / 60.0).unwrap();
    }
    assert!(!engine.is_animating());
    assert!(has_label(engine.frame(1.0).unwrap(), "ожидание ввода"));

    press(&mut engine, Key::Tab, true);
    click(&mut engine, Point::new(display.x + 10.0, display.y + 10.0));
    engine.dispatch(Event::Text("Ё".into()));
    let typing = engine.frame(1.05).unwrap();
    let typed = first_glyph(screen(typing).0, &background);
    assert_eq!(typed, [10, 0, 31, 16, 30, 16, 16, 31, 0], "pixel glyph Ё");
    press(&mut engine, Key::Enter, false);
    let done = engine.frame(1.1).unwrap();
    assert!(has_label(done, "завершено"));
    let (image, _) = screen(done);
    let first_pixel = &image.pixels()[0..4];
    assert_ne!(first_pixel, background.as_slice());
    assert_eq!(first_glyph(image, &background), typed, "echoed glyph");

    press(&mut engine, Key::Unknown(121), false); // F10
    let stepped = engine.frame(1.2).unwrap();
    assert!(has_label(stepped, "пауза"));
    assert_eq!(&screen(stepped).0.pixels()[0..4], background);
    assert!(!engine.is_animating());
}

#[test]
fn display_demo_selection_and_hardware_map_work_at_three_window_sizes() {
    let mut engine = Engine::new(App::default());
    for (w, h) in [(820.0, 570.0), (1220.0, 750.0), (1600.0, 950.0)] {
        engine.dispatch(Event::Resize(Viewport::new(w, h, 1.0)));
        let scene = engine.frame(0.0).unwrap();
        let (image, area) = screen(scene);
        assert!(image.width() >= 128 && image.width() % 128 == 0);
        assert_eq!(area.width, area.height);
        assert_eq!(area.width % 128.0, 0.0);
        assert!(
            area.x >= 0.0 && area.y >= 0.0 && area.x + area.width <= w && area.y + area.height <= h
        );
        let echo = scene
            .commands()
            .iter()
            .find_map(|command| match command {
                Command::Text { text, baseline, .. } if text.to_lowercase() == "эхо" => {
                    Some(Point::new(baseline.x + 2.0, baseline.y - 3.0))
                }
                _ => None,
            })
            .expect("visible echo demo name");
        click(&mut engine, echo);
        let selected = engine.frame(0.1).unwrap();
        assert!(has_label(selected, "ожидание ввода"));
        assert!(has_label(selected, "лента памяти"));
        if w >= 1200.0 {
            let map_tab = selected
                .commands()
                .iter()
                .find_map(|command| match command {
                    Command::Text { text, baseline, .. } if text == "Карта портов" => {
                        Some(*baseline)
                    }
                    _ => None,
                })
                .expect("visible port map tab");
            assert!(map_tab.y < 70.0);
            click(&mut engine, Point::new(map_tab.x + 2.0, map_tab.y - 3.0));
        } else {
            press(&mut engine, Key::Unknown(112), false); // F1
        }
        let map = engine.frame(0.2).unwrap();
        assert!(!has_label(map, "лента памяти"));
        assert!(has_label(map, "прямая видеопамять"));
        assert!(has_label(map, "256"));
        press(&mut engine, Key::Escape, false);
        let workspace = engine.frame(0.3).unwrap();
        assert!(has_label(workspace, "лента памяти"));
        assert!(has_label(workspace, "ожидание ввода"));
        assert!(!has_label(workspace, "прямая видеопамять"));
    }
}
