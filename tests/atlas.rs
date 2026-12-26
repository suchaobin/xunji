//! End-to-end checks for generated coordinate maps, a local custom image and the
//! projected search box. Fixture pixels are generated here, without a display.
use xunji::atlas::{self, Backdrop, MapMode, Panel, intersect};
use xunji::ghost::{Area, MAPS, Point, suggested_cap};
use xunji::scanner::{Phase, ResultData};
use xunji::session::{App, Field, Page};
use xunji::ui::{Action, Draw, layout, rect};
use xunji::vision::{Image, Target, parse_text};

fn choose(app: &mut App, i: usize) {
    app.activate(Action::Maps);
    app.activate(Action::PickMap(i));
    assert!(!app.maps_open);
    assert_eq!(app.ghost.map, i);
}

#[test]
fn atlas_provides_a_calibrated_canvas_for_each_named_map() {
    let caps = [
        (0, 0),
        (638, 118),
        (222, 150),
        (287, 142),
        (159, 209),
        (191, 119),
        (163, 123),
        (159, 119),
        (159, 119),
        (127, 143),
        (95, 71),
        (99, 74),
        (252, 167),
        (159, 119),
        (227, 169),
        (190, 142),
        (95, 191),
        (95, 143),
        (191, 143),
        (119, 89),
        (63, 47),
        (351, 335),
        (127, 127),
        (191, 167),
    ];
    assert_eq!(caps.len(), MAPS.len());
    for i in [0, MAPS.len(), usize::MAX] {
        assert!(atlas::reference(i).is_none());
        assert_eq!(suggested_cap(i), None);
    }
    for (i, &(x, y)) in caps.iter().enumerate().skip(1) {
        let img = atlas::reference(i).unwrap();
        let cap = Point::new(x, y);
        assert_eq!(suggested_cap(i), Some(cap), "{}", MAPS[i]);
        assert!(!img.custom());
        assert_eq!(img.pixels().len(), (img.image.w * img.image.h * 2) as usize);
        assert_eq!(intersect(img.content, img.image), Some(img.content));
        assert!(img.content.w >= 100 && img.content.h >= 70);
        let colors = (0..200)
            .map(|k| img.sample((k * 29 % img.image.w) * 256, (k * 17 % img.image.h) * 256))
            .collect::<std::collections::BTreeSet<_>>();
        assert!(colors.len() > 20, "{}", MAPS[i]);
        let c = img.content;
        let full = Panel::new(img.clone(), cap, img.image, None);
        let all = Area {
            lo: Point::default(),
            hi: cap,
        };
        assert_eq!(full.area(all), c);
        assert_eq!(full.position(Point::new(x + 1, 0)), None);
        assert_eq!(
            full.point_at(f64::from(c.x), f64::from(c.y)),
            Some(Point::new(0, y))
        );
        assert_eq!(
            full.point_at(f64::from(c.right()) - 0.01, f64::from(c.bottom()) - 0.01),
            Some(Point::new(x, 0))
        );
        assert_eq!(full.point_at(f64::from(c.x) - 0.1, 0.), None);
        assert_eq!(full.point_at(f64::NAN, 100.), None);
        assert_eq!(img.content, img.image, "no borders in a generated canvas");
        assert_eq!(full.point_at(0., 0.), Some(Point::new(0, y)));
        let cached = atlas::reference(i).unwrap();
        assert!(std::ptr::eq(cached.pixels(), img.pixels()));
    }
}

#[test]
fn demo_switches_to_valid_coordinates_without_touching_manual_input() {
    let mut app = App::default();
    for map in 1..MAPS.len() {
        choose(&mut app, map);
        assert!(app.ghost.example);
        let plan = app.ghost.plan.as_ref().unwrap();
        assert!(plan.range.contains(plan.query.clue));
        let f = layout(&app, false);
        assert!(f.pointer_label.is_some());
        let images = f.maps().count();
        assert_eq!(images, if map == 1 { 2 } else { 1 });
        assert_eq!(
            f.ops
                .iter()
                .filter(|v| matches!(v, Draw::Line(_, _, _, _, 3, 0xf63236)))
                .count(),
            4 * images
        );
        for layer in f.maps() {
            let red = layer.area(plan.range);
            assert_eq!(layer.visible(plan.range), Some(red));
        }
        if map == 1 {
            assert_eq!(
                plan.range,
                Area {
                    lo: Point::new(216, 63),
                    hi: Point::new(316, 118)
                }
            );
            assert_eq!(plan.zones[0].center(), Point::new(291, 90));
        }
        if map == 2 {
            assert_eq!(
                plan.range,
                Area {
                    lo: Point::new(104, 15),
                    hi: Point::new(204, 115)
                }
            );
        }
    }
    app.manual_edit(Field::Clue, "12，8".into());
    for i in [2, 19, 0, 1] {
        choose(&mut app, i);
        assert_eq!(app.ghost.get(Field::Clue), "12，8");
        assert!(!app.ghost.example);
    }
    app.activate(Action::NewClue);
    choose(&mut app, 3);
    assert!(app.ghost.get(Field::Clue).is_empty());
    assert!(app.ghost.plan.is_none());
    assert_eq!(layout(&app, false).maps().count(), 1);
}

#[test]
fn full_and_detail_preserve_bottom_left_origin_and_selected_zone() {
    let mut app = App::default();
    for i in 1..MAPS.len() {
        choose(&mut app, i);
        let img = atlas::reference(i).unwrap();
        let cap = atlas::cap(i).unwrap();
        for p in [
            Point::new(0, 0),
            Point::new(cap.x, 0),
            Point::new(0, cap.y),
            cap,
            Point::new(cap.x / 2, cap.y / 2),
        ] {
            app.manual_edit(Field::Clue, p.to_string());
            let plan = app.ghost.plan.as_ref().unwrap();
            for zone in &plan.zones {
                for slot in [rect(7, 19, 302, 230), rect(100, 95, 891, 340)] {
                    let panel = Panel::new(img.clone(), cap, slot, Some(*zone));
                    assert_eq!(intersect(panel.dest, slot), Some(panel.dest));
                    assert_eq!(intersect(panel.src, img.image), Some(panel.src));
                    assert_eq!(panel.visible(*zone), Some(panel.area(*zone)));
                    let centre = zone.center();
                    let (a, b) = panel.position(centre).unwrap();
                    let got = panel.point_at(f64::from(a), f64::from(b)).unwrap();
                    assert!(got.x.abs_diff(centre.x) <= 1 && got.y.abs_diff(centre.y) <= 1);
                    let (l, b) = panel.position(zone.lo).unwrap();
                    let (r, t) = panel.position(zone.hi).unwrap();
                    assert!(l <= r && b >= t);
                }
            }
        }
    }
}

#[test]
fn boundaries_cut_the_range_and_a_single_corner_cell_still_has_a_red_outline() {
    let mut app = App::default();
    choose(&mut app, 2);
    app.manual_edit(Field::Clue, "272,200".into());
    let cap = Point::new(222, 150);
    let range = app.ghost.plan.as_ref().unwrap().range;
    assert_eq!(range, Area { lo: cap, hi: cap });
    let f = layout(&app, false);
    assert!(f.maps().next().unwrap().visible(range).is_some());
    assert!(
        f.ops
            .iter()
            .any(|v| matches!(v, Draw::Line(_, _, _, _, 3, 0xf63236)))
    );
    assert!(!f.ops.iter().any(|v| matches!(v, Draw::Oval(_, 0x007463))));
    app.manual_edit(Field::Clue, "273,200".into());
    assert!(app.ghost.plan.is_none());
    let f = layout(&app, false);
    assert_eq!(f.maps().count(), 1);
    assert!(
        !f.ops
            .iter()
            .any(|v| matches!(v, Draw::Line(_, _, _, _, 3, 0xf63236)))
    );
    app.manual_edit(Field::Limit, "260,260".into());
    assert!(app.ghost.plan.is_some());
    app.manual_edit(Field::Limit, String::new());
    assert!(app.ghost.plan.is_none());
    app.activate(Action::ResetCap);
    assert_eq!(app.ghost.get(Field::Limit), "222, 150");
}

#[test]
fn local_map_requires_explicit_consent_and_only_changes_its_own_backdrop() {
    let mut app = App::default();
    choose(&mut app, 2);
    let saved = app.ghost.plan.clone();
    let data = (0..220 * 150)
        .flat_map(|n| {
            if n % 2 == 0 {
                [255u8, 0, 0, 255]
            } else {
                [0, 255, 0, 255]
            }
        })
        .collect::<Vec<_>>();
    let img = Image::new(220, 150, &data, true).unwrap();
    for i in [0, 1, 16, usize::MAX] {
        assert!(Backdrop::from_selection(i, img).is_err());
    }
    let bad = vec![128u8; data.len()];
    let blank = Image::new(220, 150, &bad, true).unwrap();
    assert!(Backdrop::from_selection(2, blank).is_err());
    assert!(Target::Map.check(79, 100).is_err());
    assert!(Target::Map.check(1600, 1600).is_err());
    app.install_background(img);
    assert!(!app.ghost.background().unwrap().custom());
    app.activate(Action::SetBackdrop);
    assert_eq!(app.target(), Some(Target::Map));
    app.install_background(img);
    assert!(!app.ghost.background().unwrap().custom());
    app.activate(Action::Pick(true));
    assert!(!app.scan.live);
    app.scan.begin();
    app.install_background(img);
    assert_eq!(app.scan.phase, Phase::Off);
    let custom = app.ghost.background().unwrap();
    assert!(custom.custom());
    let custom_frame = layout(&app, false);
    assert!(
        !custom_frame
            .ops
            .iter()
            .any(|op| matches!(op, Draw::Line(_, _, _, _, 1, 0x467078)))
    );
    assert_eq!(custom.sample(0, 0), 0xff0000);
    assert_eq!(custom.sample(256, 0), 0x00ff00);
    assert_eq!(app.ghost.plan, saved);
    choose(&mut app, 1);
    assert!(!app.ghost.background().unwrap().custom());
    choose(&mut app, 2);
    assert!(app.ghost.background().unwrap().custom());
    app.activate(Action::SetBackdrop);
    app.activate(Action::Pick(false));
    app.scan.begin();
    app.install_background(blank);
    assert!(app.scan.failed);
    assert!(app.ghost.background().unwrap().custom());
    app.activate(Action::SetBackdrop);
    app.activate(Action::ClearBackdrop);
    assert!(!app.ghost.background().unwrap().custom());
    assert_eq!(app.ghost.plan, saved);
}

#[test]
fn live_tasks_update_the_map_and_numeric_readings_retain_the_current_scene() {
    let mut app = App::default();
    let samples = [
        ("西凉女国", 6),
        ("北俱卢州", 14),
        ("建业城", 3),
        ("傲来国", 2),
    ];
    app.activate(Action::Scan);
    app.activate(Action::Pick(true));
    app.scan.begin();
    for (name, i) in samples {
        let old = app.ghost.map;
        let entry = ResultData::Task(parse_text(&format!("小鬼 {name}(38,25)")).unwrap());
        app.observe(Ok(entry));
        assert_eq!(app.ghost.map, old);
        app.observe(Ok(entry));
        assert_eq!(app.ghost.map, i);
        assert_eq!(app.ghost.plan.as_ref().unwrap().query.cap, suggested_cap(i));
    }
    let number = ResultData::Task(parse_text("（１６１，７４）").unwrap());
    for _ in 0..2 {
        app.observe(Ok(number));
    }
    assert!(app.scan.note.contains("核对地图"));
    assert_eq!(app.ghost.map, 2);
    assert_eq!(app.ghost.get(Field::Clue), "161, 74");
    let plan = app.ghost.plan.clone();
    for action in [
        Action::MapMode(MapMode::Grid),
        Action::MapMode(MapMode::Detail),
        Action::Enlarge,
        Action::Theme,
        Action::MapMode(MapMode::Full),
        Action::Enlarge,
    ] {
        app.activate(action);
        assert!(app.scan.running());
        assert_eq!(app.ghost.plan, plan);
        let actual = layout(&app, false);
        assert_eq!(
            actual.pointer_label.is_none(),
            app.ghost.view == MapMode::Grid
        );
    }
    app.activate(Action::Page(Page::Board));
    assert!(!app.scan.running());
    assert!(layout(&app, false).pointer_label.is_none());
    app.activate(Action::Page(Page::Ghost));
    choose(&mut app, 3);
    assert_eq!(app.ghost.get(Field::Clue), "161, 74");
    assert!(!app.ghost.example);
}

#[test]
fn generated_grid_uses_the_same_projection_as_the_search_box() {
    let mut app = App::default();
    choose(&mut app, 2);
    app.manual_edit(Field::Clue, "154,65".into());
    for limit in ["222,150", "315,205", "999,999"] {
        app.manual_edit(Field::Limit, limit.into());
        for view in [MapMode::Full, MapMode::Detail] {
            app.activate(Action::MapMode(view));
            let f = layout(&app, false);
            let map = f.maps().next().unwrap();
            assert_eq!(map.cap, Point::parse(limit).unwrap());
            let d = map.dest;
            let mid = map.point_at(d.cx().into(), d.cy().into()).unwrap();
            let mut nx = 0;
            let mut ny = 0;
            for op in &f.ops {
                if let Draw::Label(r, text, _, _, _, 0xc6e7e2) = op {
                    let value = text.parse::<u16>().unwrap();
                    assert_eq!(intersect(*r, d), Some(*r));
                    if r.y == d.bottom() - 21 {
                        assert_eq!(map.position(Point::new(value, mid.y)).unwrap().0, r.cx());
                        nx += 1;
                    } else {
                        assert_eq!(map.position(Point::new(mid.x, value)).unwrap().1, r.cy());
                        ny += 1;
                    }
                }
            }
            assert!(nx > 1 && ny > 1, "{view:?}: {nx} x {ny}");
        }
    }
}
