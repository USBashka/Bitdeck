use rusterize::native::NativeRequest;
use rusterize::{
    Command, Engine, Event, Key, Modifiers, Point, PointerPhase, Rect, Scene, Shape, Viewport,
};
use rusterize_app::App;

fn key(engine: &mut Engine<App>, key: Key, control: bool) {
    for pressed in [true, false] {
        engine.dispatch(Event::Key {
            key,
            pressed,
            repeat: false,
            modifiers: Modifiers {
                control,
                ..Default::default()
            },
        });
    }
}

fn pointer(engine: &mut Engine<App>, phase: PointerPhase, position: Point) {
    engine.dispatch(Event::Pointer {
        id: 1,
        phase,
        position,
        buttons: if phase == PointerPhase::Up { 0 } else { 1 },
    });
}

fn text_at(scene: &Scene, label: &str) -> Option<Point> {
    scene.commands().iter().find_map(|command| match command {
        Command::Text { text, baseline, .. } if text == label => Some(*baseline),
        _ => None,
    })
}

fn click_label(engine: &mut Engine<App>, label: &str) {
    let p = text_at(engine.frame(0.0).unwrap(), label).expect(label);
    let p = Point::new(p.x + 3.0, p.y - 4.0);
    pointer(engine, PointerPhase::Down, p);
    pointer(engine, PointerPhase::Up, p);
}

fn copy_document(engine: &mut Engine<App>) -> String {
    key(engine, Key::Unknown(65), true);
    key(engine, Key::Unknown(67), true);
    while let Some((_, request)) = engine.pop_native_request() {
        if let NativeRequest::WriteClipboard(contents) = request {
            return contents;
        }
    }
    panic!("copy command should contain the editor contents");
}

fn editor_thumb(scene: &Scene, current_line: &str) -> Rect {
    let line_x = text_at(scene, current_line).expect(current_line).x;
    let display_x = text_at(scene, "Дисплей").unwrap().x;
    scene
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Fill(Shape::RoundedRect(r, _), _)
                if r.x > line_x && r.x < display_x && r.width <= 8.0 && r.height >= 24.0 =>
            {
                Some(*r)
            }
            _ => None,
        })
        .expect("visible editor scrollbar thumb between source and display")
}

fn drag_thumb(engine: &mut Engine<App>, thumb: Rect, destination_y: f32) {
    let from = Point::new(thumb.x + thumb.width / 2.0, thumb.y + thumb.height / 2.0);
    // Keep dragging outside the track to verify pointer capture.
    let to = Point::new(from.x + 60.0, destination_y);
    pointer(engine, PointerPhase::Down, from);
    pointer(engine, PointerPhase::Move, to);
    pointer(engine, PointerPhase::Up, to);
}

#[test]
fn scrollbar_drag_moves_the_source_view_and_preserves_caret_and_contents() {
    let source = (0..120)
        .map(|i| format!("Заметка {i:03}"))
        .collect::<Vec<_>>()
        .join("\n");
    for (width, height) in [(1220.0, 750.0), (920.0, 610.0)] {
        let mut engine = Engine::new(App::default());
        engine.dispatch(Event::Resize(Viewport::new(width, height, 1.0)));
        key(&mut engine, Key::Unknown(78), true);
        engine.dispatch(Event::Text(source.clone()));
        key(&mut engine, Key::Home, true);
        key(&mut engine, Key::Down, false);
        key(&mut engine, Key::Right, false);
        let top = engine.frame(0.0).unwrap();
        assert!(text_at(top, "Стр 2  Стлб 2").is_some());
        let thumb = editor_thumb(top, "Заметка 000");
        drag_thumb(&mut engine, thumb, height);
        let bottom = engine.frame(0.0).unwrap();
        assert!(text_at(bottom, "Стр 2  Стлб 2").is_some());
        assert!(text_at(bottom, "Заметка 000").is_none());
        let thumb = editor_thumb(bottom, "Заметка 119");
        drag_thumb(&mut engine, thumb, 0.0);
        let top = engine.frame(0.0).unwrap();
        assert!(text_at(top, "Заметка 000").is_some());
        assert!(text_at(top, "Заметка 119").is_none());
        assert!(text_at(top, "Стр 2  Стлб 2").is_some());
        assert_eq!(copy_document(&mut engine), source);
    }
}

fn article_contains(scene: &Scene, text: &str) -> bool {
    scene.commands().iter().any(
        |command| matches!(command, Command::TextLayout { layout, .. } if layout.text() == text),
    )
}

#[test]
fn documentation_navigation_and_escape_preserve_the_modified_buffer() {
    let mut engine = Engine::new(App::default());
    engine.dispatch(Event::Resize(Viewport::new(920.0, 610.0, 1.0)));
    key(&mut engine, Key::Unknown(78), true);
    let source = "Моя программа\n+++[>++<-]";
    engine.dispatch(Event::Text(source.into()));
    click_label(&mut engine, "Документация");
    assert!(article_contains(engine.frame(0.0).unwrap(), "Первые шаги"));
    click_label(&mut engine, "Графика и порты");
    assert!(article_contains(
        engine.frame(0.0).unwrap(),
        "Графика и порты"
    ));
    engine.dispatch(Event::Scroll {
        position: Point::new(650.0, 360.0),
        delta: Point::new(0.0, 3500.0),
    });
    let bottom = engine.frame(0.0).unwrap();
    assert!(article_contains(bottom, "Три точки по диагонали"));
    assert!(!article_contains(bottom, "Графика и порты"));
    key(&mut engine, Key::Home, false);
    assert!(article_contains(
        engine.frame(0.0).unwrap(),
        "Графика и порты"
    ));
    key(&mut engine, Key::Right, false);
    assert!(article_contains(engine.frame(0.0).unwrap(), "Анимация"));
    engine.dispatch(Event::Text("лишний ввод".into()));
    key(&mut engine, Key::Escape, false);
    let editor = engine.frame(0.0).unwrap();
    assert!(text_at(editor, "Моя программа").is_some());
    assert!(text_at(editor, "Стр 2  Стлб 11").is_some());
    assert_eq!(copy_document(&mut engine), source);
}

#[test]
fn support_button_emits_one_boosty_request_from_either_tab() {
    let mut engine = Engine::new(App::default());
    engine.dispatch(Event::Resize(Viewport::new(1220.0, 750.0, 1.0)));
    for tab in ["Редактор", "Документация"] {
        click_label(&mut engine, tab);
        click_label(&mut engine, "Поддержать");
        let mut uris = Vec::new();
        while let Some((_, request)) = engine.pop_native_request() {
            if let NativeRequest::OpenUri(uri) = request {
                uris.push(uri);
            }
        }
        assert_eq!(uris, ["https://boosty.to/usbashka"], "{tab}");
    }
}
