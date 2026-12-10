use rusterize::{Command, Engine, Event, Key, Modifiers, Point, PointerPhase, Scene, Viewport};
use rusterize_app::App;

fn label(scene: &Scene, name: &str) -> Option<Point> {
    scene.commands().iter().find_map(|command| match command {
        Command::Text { text, baseline, .. } if text == name => Some(*baseline),
        _ => None,
    })
}

fn display_image(scene: &Scene) -> Vec<u8> {
    scene
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Image {
                image, destination, ..
            } if destination.width > 128.0 && destination.width == destination.height => {
                Some(image)
            }
            _ => None,
        })
        .max_by_key(|image| image.width())
        .expect("visible display")
        .pixels()
        .to_vec()
}

fn pointer(app: &mut Engine<App>, phase: PointerPhase, position: Point) {
    app.dispatch(Event::Pointer {
        id: 0,
        phase,
        position,
        buttons: u32::from(phase != PointerPhase::Up),
    });
}

fn key(app: &mut Engine<App>, key: Key, control: bool) {
    for pressed in [true, false] {
        app.dispatch(Event::Key {
            key,
            pressed,
            repeat: false,
            modifiers: Modifiers {
                control,
                ..Modifiers::default()
            },
        });
    }
}

#[test]
fn radar_animates_pauses_and_resumes_using_window_events() {
    let mut app = Engine::new(App::default());
    app.dispatch(Event::Resize(Viewport::new(1220.0, 750.0, 1.0)));
    let baseline = label(app.frame(0.0).unwrap(), "Радар").expect("visible demo in the library");
    let point = Point::new(baseline.x + 2.0, baseline.y - 3.0);
    pointer(&mut app, PointerPhase::Down, point);
    pointer(&mut app, PointerPhase::Up, point);
    assert!(app.is_animating());
    let first = display_image(app.frame(0.02).unwrap());
    for i in 2..9 {
        app.frame(i as f64 * 0.02).unwrap();
    }
    key(&mut app, Key::Unknown(116), false);
    let paused = display_image(app.frame(0.18).unwrap());
    assert_ne!(paused, first);
    for frame in 1..=60 {
        app.frame(0.18 + frame as f64 / 60.0).unwrap();
    }
    assert!(!app.is_animating());
    assert_eq!(display_image(app.frame(2.0).unwrap()), paused);
    key(&mut app, Key::Unknown(116), false);
    for i in 1..8 {
        app.frame(2.0 + i as f64 * 0.02).unwrap();
    }
    assert_ne!(display_image(app.frame(2.16).unwrap()), paused);
}

#[test]
fn stepping_moves_the_caret_and_tape_independently_while_the_vm_is_paused() {
    use rusterize::{Color, Paint, Shape};

    fn positions(scene: &Scene) -> (f32, f32) {
        let caret = scene
            .commands()
            .iter()
            .find_map(|command| match command {
                Command::Stroke(Shape::RoundedRect(rect, _), Paint::Solid(color), _)
                    if *color == Color::hex(0xffa06b) =>
                {
                    Some(rect.x)
                }
                _ => None,
            })
            .expect("visible tape caret");
        let address = scene
            .commands()
            .iter()
            .find_map(|command| match command {
                Command::Text {
                    text,
                    baseline,
                    style,
                } if text == "1" && style.size == 10.5 => Some(baseline.x),
                _ => None,
            })
            .expect("visible tape address");
        (caret, address)
    }

    let mut app = Engine::new(App::default());
    app.dispatch(Event::Resize(Viewport::new(1220.0, 750.0, 1.0)));
    key(&mut app, Key::Unknown(78), true);
    app.dispatch(Event::Text(">>".into()));
    let initial = positions(app.frame(0.0).unwrap());
    key(&mut app, Key::Unknown(121), false);
    assert!(app.is_animating());
    let moving = app.frame(0.035).unwrap();
    assert!(label(moving, "@ 1").is_some());
    let (caret, address) = positions(moving);
    assert!(caret > initial.0 + 1.0);
    assert!(address < initial.1 - 1.0);
    for frame in 1..=60 {
        app.frame(0.035 + frame as f64 / 60.0).unwrap();
    }
    assert!(!app.is_animating());
    let settled = app.frame(1.1).unwrap();
    assert!(label(settled, "@ 1").is_some());
    let (caret, settled_address) = positions(settled);
    assert_eq!(caret, initial.0);
    assert!(settled_address < address);
}

#[test]
fn dragging_speed_to_one_command_per_second_updates_the_live_inspector() {
    let mut app = Engine::new(App::default());
    app.dispatch(Event::Resize(Viewport::new(1220.0, 750.0, 1.0)));
    let scene = app.frame(0.0).unwrap();
    let caption = label(scene, "Скорость").unwrap();
    let high = label(scene, "Макс.").unwrap();
    let step = label(scene, "Шаг").unwrap();
    assert!(caption.x > step.x && (caption.y - step.y).abs() < 24.0);
    let y = caption.y + 13.0;
    let low = Point::new(caption.x + 6.0, y);
    pointer(&mut app, PointerPhase::Down, Point::new(high.x + 22.0, y));
    pointer(&mut app, PointerPhase::Move, low);
    pointer(&mut app, PointerPhase::Up, low);
    assert!(label(app.frame(0.01).unwrap(), "1/с").is_some());

    key(&mut app, Key::Unknown(78), true);
    app.dispatch(Event::Text("+++++".into()));
    key(&mut app, Key::Unknown(116), false);
    let start = app.frame(0.02).unwrap();
    assert!(label(start, "[0]  1").is_some());
    assert!(label(start, "#2  +").is_some());
    for frame in 1..60 {
        let slow = app.frame(0.02 + frame as f64 / 60.0).unwrap();
        assert!(label(slow, "[0]  1").is_some());
    }
    let next = app.frame(1.02).unwrap();
    assert!(label(next, "[0]  2").is_some());
    assert!(label(next, "#3  +").is_some());
    key(&mut app, Key::Unknown(116), false);
    assert!(!app.is_animating());
    key(&mut app, Key::Unknown(121), false);
    let stepped = app.frame(2.02).unwrap();
    assert!(label(stepped, "[0]  3").is_some());
    assert!(label(stepped, "#4  +").is_some());
}
