use rusterize::native::{NativeRequest, NativeResponse};
use rusterize::{Command, Engine, Event, Key, Modifiers, Point, PointerPhase, Scene, Viewport};
use rusterize_app::App;
use std::{fs, path::Path, time::SystemTime};

fn shortcut(engine: &mut Engine<App>, letter: u8) {
    for pressed in [true, false] {
        engine.dispatch(Event::Key {
            key: Key::Unknown(letter.into()),
            pressed,
            repeat: false,
            modifiers: Modifiers {
                control: true,
                ..Default::default()
            },
        });
    }
}

fn choose_file(engine: &mut Engine<App>, path: &Path, save: bool) {
    shortcut(engine, if save { b'S' } else { b'O' });
    while let Some((id, request)) = engine.pop_native_request() {
        if let NativeRequest::FileDialog(dialog) = request {
            assert_eq!(dialog.save, save);
            engine.dispatch(Event::NativeResult {
                id,
                result: Ok(NativeResponse::Paths(vec![path.to_owned()])),
            });
            return;
        }
    }
    panic!("expected a file dialog");
}

fn label(scene: &Scene, name: &str) -> Point {
    // The title of the active editor can have the same name as a sidebar entry.
    scene
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Text { text, baseline, .. } if text == name => Some(*baseline),
            _ => None,
        })
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .unwrap_or_else(|| panic!("missing label: {name}"))
}

fn click(engine: &mut Engine<App>, name: &str) {
    let baseline = label(engine.frame(0.0).unwrap(), name);
    for (phase, buttons) in [(PointerPhase::Down, 1), (PointerPhase::Up, 0)] {
        engine.dispatch(Event::Pointer {
            id: 1,
            phase,
            position: Point::new(baseline.x + 2.0, baseline.y - 3.0),
            buttons,
        });
    }
}

fn launch() -> Engine<App> {
    let mut engine = Engine::new(App::default());
    engine.dispatch(Event::Resize(Viewport::new(1220.0, 750.0, 1.0)));
    engine
}

#[test]
fn sidebar_shows_new_and_imported_files_and_reopens_the_editable_draft() {
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("bitdeck-sidebar-{}-{nonce}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    // This integration test runs alone in its own executable.
    std::env::set_var("BITDECK_LIBRARY_DIR", dir.join("library"));
    let opened = dir.join("Открытый.bf");
    let saved = dir.join("Новый.bf");
    fs::write(&opened, "А").unwrap();
    let mut app = launch();
    choose_file(&mut app, &opened, false);
    app.dispatch(Event::Text("Б".into()));
    shortcut(&mut app, b'N');
    app.dispatch(Event::Text("В".into()));
    choose_file(&mut app, &saved, true);

    let scene = app.frame(0.0).unwrap();
    let first = label(scene, "Новый.bf");
    let second = label(scene, "Открытый.bf");
    assert!(first.y < second.y && second.y < label(scene, "Орбита").y);
    click(&mut app, "Открытый.bf");
    label(app.frame(0.0).unwrap(), "БА");
    shortcut(&mut app, b'Z');
    label(app.frame(0.0).unwrap(), "А");
    click(&mut app, "Эхо");
    label(app.frame(0.0).unwrap(), "Ожидание ввода");
    click(&mut app, "Новый.bf");
    label(app.frame(0.0).unwrap(), "В");
    drop(app);
    fs::remove_file(opened).unwrap();

    let mut app = launch();
    click(&mut app, "Новый.bf");
    label(app.frame(0.0).unwrap(), "В");
    click(&mut app, "Открытый.bf");
    let scene = app.frame(0.0).unwrap();
    label(scene, "Файл «Открытый.bf» отсутствует");
    label(scene, "В");
    fs::remove_dir_all(dir).unwrap();
}
