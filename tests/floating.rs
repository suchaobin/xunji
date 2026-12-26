use xunji::{
    atlas::MapMode,
    ghost::{Kind, Point},
    scanner::ResultData,
    session::{App, Field},
    ui::{Action, Draw, Frame, desktop},
    vision::ClueRead,
};

#[test]
fn portrait_maps_use_the_height_once_without_repeating_the_same_view() {
    for (map, x, y) in [(4, 79, 104), (16, 59, 131), (17, 47, 71)] {
        let mut app = live();
        for _ in 0..2 {
            app.observe(Ok(task(map, x, y)));
        }
        for tools in [false, true] {
            let f = xunji::ui::floating_map(&app, tools);
            assert_eq!(f.maps().count(), 1, "portrait map {map} repeated");
            let scene = f.maps().next().unwrap();
            assert!(
                scene.dest.h >= 244,
                "small portrait terrain: {:?}",
                scene.dest
            );
            assert_eq!(scene.src, scene.photo.image);
            assert!(
                f.items
                    .iter()
                    .all(|it| xunji::atlas::intersect(it.bounds, scene.dest).is_none())
            );
        }
    }
}

fn live() -> App {
    let mut app = App::default();
    app.activate(Action::Scan);
    app.activate(Action::Pick(true));
    app.scan.begin();
    app
}

fn task(map: usize, x: u16, y: u16) -> ResultData {
    ResultData::Task(ClueRead {
        point: Point::new(x, y),
        map: Some(map),
        kind: Some(Kind::Small),
    })
}

fn labels(f: &Frame) -> String {
    f.ops
        .iter()
        .filter_map(|op| match op {
            Draw::Label(_, s, ..) => Some(s.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn floating_map_replaces_the_control_panel_even_if_main_view_uses_grid() {
    let mut app = live();
    for _ in 0..2 {
        app.observe(Ok(task(2, 154, 65)));
    }
    app.activate(Action::MapMode(MapMode::Grid));
    let f = desktop(&app, true);
    let map = f
        .maps()
        .next()
        .expect("a real map, even if the main window uses the grid");
    assert!(map.dest.w * map.dest.h > f.w * f.h * 2 / 3);
    assert!(f.items.is_empty(), "no controls until pointer entry");
    let text = labels(&f);
    for expected in ["傲来国", "154, 65", "104–204", "15–115"] {
        assert!(text.contains(expected), "{text}");
    }
    assert_eq!(app.ghost.view, MapMode::Grid);
    assert!(desktop(&app, false).index(Action::ToggleSize).is_some());
}

#[test]
fn unconfirmed_or_lost_task_never_presents_stale_coordinates_in_float() {
    let mut app = live();
    let first = task(1, 438, 96);
    let next = task(13, 95, 60);
    assert_eq!(desktop(&app, true).maps().count(), 0);
    app.observe(Ok(first));
    assert_eq!(desktop(&app, true).maps().count(), 0);
    app.observe(Ok(first));
    assert_eq!(
        desktop(&app, true).maps().count(),
        2,
        "panorama and close-up"
    );
    app.observe(Ok(next));
    let pending = desktop(&app, true);
    assert_eq!(pending.maps().count(), 0);
    assert!(!labels(&pending).contains("438"));
    app.observe(Ok(next));
    assert!(labels(&desktop(&app, true)).contains("花果山"));
    app.observe(Err("选区被挡，请移开寻迹窗口"));
    let lost = desktop(&app, true);
    assert_eq!(lost.maps().count(), 0);
    assert!(!labels(&lost).contains("95, 60"));
    assert_eq!(
        app.ghost.get(Field::Clue),
        "95, 60",
        "keep the notebook entry"
    );
    app.observe(Ok(next));
    assert_eq!(
        desktop(&app, true).maps().count(),
        0,
        "reconfirm after a gap"
    );
    app.observe(Ok(next));
    assert_eq!(desktop(&app, true).maps().count(), 1);
}

#[test]
fn static_map_is_available_without_starting_capture() {
    let mut app = App::default();
    app.manual_edit(Field::Clue, "120, 65".into());
    assert!(desktop(&app, false).index(Action::ToggleSize).is_some());
    let f = desktop(&app, true);
    assert!(f.items.is_empty());
    assert!(labels(&f).contains("120, 65"));
    assert!(!app.scan.running());
    app.activate(Action::Scan);
    app.activate(Action::Pick(false));
    app.scan.begin();
    app.observe(Ok(task(2, 184, 76)));
    assert!(!app.scan.running());
    assert!(desktop(&app, false).index(Action::ToggleSize).is_some());
    assert!(labels(&desktop(&app, true)).contains("184, 76"));
    app.activate(Action::NewClue);
    assert!(desktop(&app, false).index(Action::ToggleSize).is_none());
}

#[test]
fn a_coordinate_only_reading_cannot_claim_it_recognized_the_map() {
    let mut app = live();
    let numeric = ResultData::Task(ClueRead {
        point: Point::new(77, 52),
        map: None,
        kind: None,
    });
    for _ in 0..2 {
        app.observe(Ok(numeric));
    }
    let text = labels(&desktop(&app, true));
    assert!(
        text.contains("77, 52") && text.contains("核对地图"),
        "{text}"
    );
    app.activate(Action::Stop);
    app.activate(Action::Maps);
    app.activate(Action::PickMap(0));
    app.activate(Action::Scan);
    app.activate(Action::Pick(true));
    app.scan.begin();
    for _ in 0..2 {
        app.observe(Ok(numeric));
    }
    let f = desktop(&app, true);
    assert_eq!(f.maps().count(), 0);
    assert!(labels(&f).contains("77, 52"));
    assert!(!labels(&f).contains("搜索顺序"));

    let mut once = App::default();
    once.activate(Action::Scan);
    once.activate(Action::Pick(false));
    once.scan.begin();
    once.observe(Ok(numeric));
    assert!(labels(&desktop(&once, true)).contains("核对地图"));
    once.activate(Action::Maps);
    once.activate(Action::PickMap(2));
    assert!(!labels(&desktop(&once, true)).contains("核对地图"));
}
