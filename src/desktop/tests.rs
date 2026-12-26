use super::*;
use xunji::places::Note;
use xunji::ui::Align;

// Edit controls are separate child windows in the desktop app.
// Draw their text explicitly when exporting an in-memory test preview.
pub(super) fn render_edits(f: &mut Frame) {
    for it in &f.items {
        if let Action::Input(_) = it.action
            && !it.value.is_empty()
        {
            let mut r = it.bounds;
            r.x += 11;
            r.w -= 20;
            f.ops.push(Draw::Label(
                r,
                it.value.clone(),
                17,
                Face::Normal,
                Align::Left,
                f.colors.ink,
            ));
        }
    }
}

#[test]
fn native_layout_and_font_metrics() {
    let export = std::env::var_os("XUNJI_TEST_OUTPUT").map(std::path::PathBuf::from);
    let mut warnings = std::collections::BTreeSet::new();
    let mut snapshots = Vec::new();
    let mut app = App::default();
    snapshots.push(("ghost", app.clone()));
    let mut atlas = app.clone();
    atlas.activate(Action::Maps);
    atlas.activate(Action::PickMap(2));
    atlas.manual_edit(Field::Clue, "154, 65".into());
    snapshots.push(("aolai", atlas.clone()));
    atlas.activate(Action::Enlarge);
    snapshots.push(("aolai-large", atlas.clone()));
    atlas.activate(Action::MapMode(xunji::atlas::MapMode::Detail));
    snapshots.push(("aolai-detail", atlas.clone()));
    atlas.activate(Action::Enlarge);
    atlas.activate(Action::MapMode(xunji::atlas::MapMode::Full));
    atlas.activate(Action::Maps);
    atlas.activate(Action::PickMap(16));
    atlas.manual_edit(Field::Clue, "59, 131".into());
    snapshots.push(("wanzishan", atlas.clone()));
    atlas.activate(Action::SetBackdrop);
    snapshots.push(("map-import", atlas));
    app.activate(Action::Scan);
    snapshots.push(("scan-task", app.clone()));
    app.activate(Action::Pick(true));
    app.scan.begin();
    app.observe(Err("选区被挡，请移开寻迹窗口"));
    snapshots.push(("scan-live", app.clone()));
    snapshots.push(("mini-wait", app.clone()));
    let r =
        xunji::scanner::ResultData::Task(xunji::vision::parse_text("大唐境外(266,113)").unwrap());
    app.observe(Ok(r));
    app.observe(Ok(r));
    snapshots.push(("mini-clue", app.clone()));
    app.activate(Action::Stop);
    app.activate(Action::Maps);
    snapshots.push(("maps", app.clone()));
    app.activate(Action::PickMap(0));
    app.ghost.edit(Field::Clue, "100,100".into());
    app.ghost.edit(Field::Actual, "99,96".into());
    app.activate(Action::Record);
    snapshots.push(("ghost2", app.clone()));
    app.activate(Action::NewClue);
    snapshots.push(("blank", app.clone()));
    app.ghost.edit(Field::Clue, "42".into());
    snapshots.push(("invalid", app.clone()));
    app.activate(Action::Page(Page::Board));
    snapshots.push(("board", app.clone()));
    app.activate(Action::Scan);
    snapshots.push(("scan-position", app.clone()));
    let mut watched = app.clone();
    watched.activate(Action::Pick(true));
    watched.scan.begin();
    let read = xunji::scanner::ResultData::Position(xunji::vision::BoardRead {
        board: xunji::board::Board::opening(),
        chests: 1 | 1 << 8,
        highlighted: 0,
    });
    watched.observe(Ok(read));
    watched.observe(Ok(read));
    snapshots.push(("mini-board", watched.clone()));
    let next = xunji::scanner::ResultData::Position(xunji::vision::BoardRead {
        board: watched
            .game
            .pos
            .board
            .play(xunji::board::Side::White, Square::parse("C5").unwrap())
            .unwrap(),
        chests: 1 | 1 << 8,
        highlighted: 0,
    });
    watched.observe(Ok(next));
    watched.observe(Ok(next));
    assert_eq!(watched.game.pos.turn(), Some(xunji::board::Side::Black));
    snapshots.push(("live-black", watched));
    app.activate(Action::Stop);
    app.activate(Action::Mode(Mode::Preview));
    snapshots.push(("trial", app.clone()));
    app.activate(Action::Mode(Mode::Chests));
    for pos in ["E3", "H3", "B2"] {
        app.activate(Action::Cell(Square::parse(pos).unwrap()));
    }
    snapshots.push(("chests", app.clone()));
    app.activate(Action::Cell(Square::parse("C3").unwrap()));
    snapshots.push(("chests-limit", app.clone()));
    app.activate(Action::Mode(Mode::Edit));
    snapshots.push(("edit", app.clone()));
    app.activate(Action::Mode(Mode::Notes));
    app.activate(Action::Note(Note::Flower));
    for pos in ["A8", "E3", "H6", "F5", "C5"] {
        app.activate(Action::Cell(Square::parse(pos).unwrap()));
    }
    snapshots.push(("notes", app.clone()));
    app.activate(Action::Mode(Mode::Play));
    snapshots.push(("board-marked", app.clone()));
    app.activate(Action::Cell(Square::parse("C5").unwrap()));
    snapshots.push(("black", app.clone()));
    app.activate(Action::Theme);
    snapshots.push(("dark", app.clone()));
    app.activate(Action::Cell(Square::parse("C5").unwrap()));
    snapshots.push(("notice", app.clone()));
    app.activate(Action::Page(Page::Help));
    snapshots.push(("guide", app.clone()));
    let mut book = App::default();
    book.activate(Action::Page(Page::Quiz));
    snapshots.push(("quiz-idle", book.clone()));
    book.activate(Action::Scan);
    snapshots.push(("quiz-scan", book.clone()));
    book.activate(Action::Stop);
    book.manual_edit(Field::Query, "乡试第一名".into());
    snapshots.push(("quiz", book.clone()));
    book.manual_edit(Field::Query, "海内存知己".into());
    snapshots.push(("quiz-verse", book.clone()));
    book.manual_edit(Field::Query, "李白".into());
    snapshots.push(("quiz-browse", book.clone()));
    book.manual_edit(Field::Query, "哪个不是方寸山门派法术？".into());
    snapshots.push(("quiz-choices", book.clone()));
    let mut choices = book.clone();
    choices.activate(Action::Scan);
    choices.activate(Action::Pick(true));
    choices.scan.begin();
    let item = xunji::scanner::ResultData::Question(xunji::quiz::Question::new(
        "哪个不是方寸山门派法术？",
    ));
    choices.observe(Ok(item));
    choices.observe(Ok(item));
    snapshots.push(("mini-quiz-choices", choices));
    book.manual_edit(Field::Query, "以下哪个人不属于唐宋八大家？".into());
    snapshots.push(("quiz-negative", book.clone()));
    book.manual_edit(Field::Query, "不知道这串字出自哪里".into());
    snapshots.push(("quiz-missing", book.clone()));
    book.activate(Action::QuizMode(xunji::quiz::Mode::Skill));
    snapshots.push(("skill-idle", book.clone()));
    book.activate(Action::Scan);
    snapshots.push(("skill-scan", book.clone()));
    book.activate(Action::Stop);
    book.activate(Action::QuizExample(0));
    snapshots.push(("skill-answer", book.clone()));
    book.activate(Action::Theme);
    book.activate(Action::QuizExample(1));
    snapshots.push(("skill-browse", book.clone()));
    book.activate(Action::QuizMode(xunji::quiz::Mode::Exam));
    book.activate(Action::Scan);
    book.activate(Action::Pick(true));
    book.scan.begin();
    for _ in 0..2 {
        book.observe(Ok(xunji::scanner::ResultData::Question(
            xunji::quiz::Question::new("《西游记》的作者是谁？"),
        )));
    }
    snapshots.push(("mini-quiz", book.clone()));
    for (name, state) in snapshots {
        for scale in [1.0_f32, 1.25, 0.85] {
            let mut f = xunji::ui::desktop(&state, name.starts_with("mini-"));
            render_edits(&mut f);
            let view = Viewport::fit((f.w as f32 * scale) as i32, (f.h as f32 * scale) as i32, &f);
            let mut canvas = Surface::new(view.w, view.h).unwrap();
            canvas.draw(view, &f, None, None, None);
            if let Some(dir) = export.as_ref()
                && scale == 1.0
            {
                canvas.export(&dir.join(format!("{name}.bmp")));
            }
            for (s, d, extra) in canvas.fitted.drain(..) {
                if d > 1 || extra > 0 {
                    warnings.insert(format!(
                        "{name} {scale} {s}: fitted {d}px, overflow {extra}px"
                    ));
                }
                assert!(extra <= 0, "clipping {name} {scale} {s} by {extra}px");
            }
        }
    }
    if !warnings.is_empty() {
        eprintln!("Font adjustments: {warnings:#?}");
    }
}

#[test]
fn map_pointer_uses_scaled_window_coordinates_and_only_draws_the_label() {
    let mut app = App::default();
    app.activate(Action::Maps);
    app.activate(Action::PickMap(2));
    let f = layout(&app, false);
    let panel = f.maps().next().unwrap();
    let label = f.pointer_label.unwrap();
    for (w, h) in [(809, 628), (1200, 741), (1700, 1290)] {
        let v = Viewport::fit(w, h, &f);
        let d = v.client_rect(panel.dest);
        assert!(v.point_at(&f, d.left - 1, d.top).is_none());
        let centre = v
            .point_at(&f, (d.left + d.right) / 2, (d.top + d.bottom) / 2)
            .unwrap();
        assert!(centre.x.abs_diff(111) <= 1 && centre.y.abs_diff(75) <= 1);
        assert!(v.point_at(&f, d.right, d.top).is_none());
        let output = Surface::new(w, h).unwrap();
        let base = output.to_bytes();
        let mut source = Surface::new(v.w, v.h).unwrap();
        source.pointer(output.memory_dc(), v, label, centre);
        let pixels = output.to_bytes();
        let r = v.client_rect(label);
        let at = |x: i32, y: i32| {
            let p = ((y * w + x) * 4) as usize;
            [pixels[p + 2], pixels[p + 1], pixels[p]]
        };
        assert_eq!(at(r.left + 1, r.top + 1), [17, 104, 88]);
        let p = (((r.top + 1) * w + r.left - 1) * 4) as usize;
        assert_eq!(&pixels[p..p + 4], &base[p..p + 4]);
    }
}

#[test]
fn floating_maps_keep_both_markers_and_buttons_legible_across_dpi() {
    use xunji::{
        ghost::{Kind, MAPS, Point, suggested_cap},
        scanner::ResultData,
        vision::ClueRead,
    };
    let dir = std::env::var_os("XUNJI_TEST_OUTPUT").map(std::path::PathBuf::from);
    let mut app = App::default();
    app.activate(Action::Scan);
    app.activate(Action::Pick(true));
    app.scan.begin();
    for map in 1..MAPS.len() {
        let cap = suggested_cap(map).unwrap();
        let point = match map {
            1 => Point::new(438, 96),
            2 => Point::new(154, 65),
            13 => Point::new(95, 60),
            16 => Point::new(59, 131),
            _ => Point::new(cap.x / 2, cap.y / 2),
        };
        let kind = if map == 13 { Kind::King } else { Kind::Small };
        let data = ResultData::Task(ClueRead {
            point,
            map: Some(map),
            kind: Some(kind),
        });
        app.observe(Ok(data));
        app.observe(Ok(data));
        for tools in [false, true] {
            let f = xunji::ui::floating_map(&app, tools);
            assert!(f.maps().next().is_some());
            for it in &f.items {
                assert!(
                    f.maps()
                        .all(|m| xunji::atlas::intersect(m.dest, it.bounds).is_none())
                );
            }
            for scale in [0.8, 1., 1.25, 1.5] {
                let v = Viewport::fit((f.w as f32 * scale) as i32, (f.h as f32 * scale) as i32, &f);
                let mut canvas = Surface::new(v.w, v.h).unwrap();
                canvas.draw(v, &f, None, None, None);
                for (label, _, extra) in &canvas.fitted {
                    assert!(
                        *extra <= 0,
                        "clipped {label} (map {map}, tools {tools}, scale {scale}, {extra}px)"
                    );
                }
                for (i, it) in f.items.iter().enumerate() {
                    let r = v.client_rect(it.bounds);
                    assert_eq!(
                        v.hit(&f, (r.left + r.right) / 2, (r.top + r.bottom) / 2),
                        Some(i)
                    );
                }
                let raw = canvas.to_bytes();
                for panel in f.maps() {
                    let r = v.client_rect(panel.dest);
                    let mut red = 0;
                    let mut gold = 0;
                    for y in r.top..r.bottom {
                        let row = y as usize * v.w as usize * 4;
                        for px in raw[row + 4 * r.left as usize..row + 4 * r.right as usize]
                            .as_chunks::<4>()
                            .0
                        {
                            if px[2] > 235 && px[1] < 67 && px[0] < 68 {
                                red += 1;
                            }
                            if px[..3] == [49, 220, 255] {
                                gold += 1;
                            }
                        }
                    }
                    assert!(
                        red > 30 && gold > 5,
                        "missing markers (map {map}, red {red}, yellow {gold})"
                    );
                }
                if let Some(folder) = &dir
                    && scale == 1.
                {
                    let suffix = if tools { "-tools" } else { "" };
                    canvas.export(&folder.join(format!("float-{map:02}{suffix}.bmp")));
                }
            }
        }
    }
}

#[test]
fn hidden_edit_controls_and_actions() {
    // create() omits WS_VISIBLE. No ShowWindow, SetFocus, mouse or keyboard injection in this test.
    let hwnd = create().expect("create hidden window");
    assert_eq!(unsafe { IsWindowVisible(hwnd) }, 0);
    let edits = with_window(|w| w.edits).unwrap();
    assert_eq!(edit_text(edits[0]), "266, 113");
    unsafe {
        SetWindowTextW(edits[0], wide("（２４，１５１）").as_ptr());
    }
    with_window(|w| {
        assert_eq!(w.app.ghost.get(Field::Clue), "（２４，１５１）");
        assert!(w.app.ghost.plan.is_some());
        let mut run = |action: Action| {
            let i = w.frame.index(action).unwrap();
            let b = w.frame.items[i].bounds;
            assert_eq!(
                w.viewport.hit(
                    &w.frame,
                    w.viewport.x + w.viewport.px(b.cx()),
                    w.viewport.y + w.viewport.px(b.cy())
                ),
                Some(i)
            );
            w.execute(i, false);
        };
        run(Action::Page(Page::Quiz));
        run(Action::QuizExample(0));
        run(Action::QuizMode(xunji::quiz::Mode::Skill));
        run(Action::QuizExample(1));
        run(Action::QuizSelect(4));
        run(Action::QuizClear);
        run(Action::QuizMode(xunji::quiz::Mode::Exam));
        run(Action::Page(Page::Board));
        run(Action::Cell(Square::parse("F4").unwrap()));
        run(Action::Undo);
        run(Action::Redo);
        run(Action::Theme);
        run(Action::Page(Page::Ghost));
        run(Action::Scan);
        run(Action::Stop);
        run(Action::Maps);
        run(Action::PickMap(0));
        assert_eq!(w.app.game.pos.board.count(xunji::board::Side::White), 4);
        assert!(edit_text(w.edits[1]).is_empty());
        assert_eq!(w.app.ghost.get(Field::Clue), "（２４，１５１）");
        // A programmatic refresh of our own edits emits synchronous EN_CHANGE.
        // It must not be mistaken for typing and stop the active recognition.
        w.app.activate(Action::Scan);
        w.app.activate(Action::Pick(true));
        w.app.scan.begin();
        for (input, expected) in [("傲来国 (184,76)", "184, 76"), ("天宫 (102,34)", "102, 34")]
        {
            let item = xunji::scanner::ResultData::Task(xunji::vision::parse_text(input).unwrap());
            let old = edit_text(w.edits[0]);
            w.app.observe(Ok(item));
            w.rebuild(true);
            assert_eq!(edit_text(w.edits[0]), old);
            w.app.observe(Ok(item));
            w.rebuild(true);
            assert_eq!(edit_text(w.edits[0]), expected);
            assert!(w.app.scan.running());
        }
        let stop = w.frame.index(Action::Stop).unwrap();
        w.execute(stop, false);
        assert!(!w.app.scan.running());
        w.execute(w.frame.index(Action::Page(Page::Quiz)).unwrap(), false);
        assert_eq!(unsafe { IsWindowVisible(w.handle) }, 0);
    })
    .unwrap();
    let typed = "古代科举制度中，殿试第一名被称为什么？";
    unsafe {
        SetWindowTextW(edits[3], wide(typed).as_ptr());
    }
    with_window(|w| {
        assert_eq!(w.app.quiz.query, typed);
        assert_eq!(w.app.quiz.current().unwrap().answer, "状元");
        assert_eq!(w.app.ghost.get(Field::Clue), "102, 34");
        assert_eq!(unsafe { IsWindowVisible(w.handle) }, 0);
        w.execute(w.frame.index(Action::Page(Page::Ghost)).unwrap(), false);
        check_ghost_float(w);
    })
    .unwrap();
    unsafe {
        DestroyWindow(hwnd);
    }
    STATE.with(|s| s.borrow_mut().take());
}

// Exercise the actual HWND without showing it or starting desktop capture.
fn check_ghost_float(w: &mut Window) {
    let handle = w.handle;
    let style = |index| unsafe { GetWindowLongW(handle, index) as u32 };
    let old = (style(-16), style(-20) & 8, w.client());
    w.app.activate(Action::Scan);
    w.app.activate(Action::Pick(true));
    let rect = region::Region {
        x: 0,
        y: 0,
        w: 258,
        h: 480,
    };
    picker::selected_in_memory(rect);
    w.selected();
    assert!(w.monitor.is_some() && w.app.scan.live && w.frame.compact);
    let mut floating = RectI::default();
    unsafe {
        GetWindowRect(handle, &mut floating);
    }
    assert!(
        !rect.overlaps(floating),
        "the popup must avoid the selection"
    );
    assert_eq!(style(-16) & 0x00c40000, 0, "no title bar or resize frame");
    assert_ne!(style(-20) & 8, 0, "stays above other windows");
    assert_eq!(unsafe { IsWindowVisible(w.handle) }, 0);
    assert!(w.frame.items.is_empty());
    assert_eq!(
        unsafe { SendMessageW(handle, WM_MOUSEACTIVATE, handle as usize, 1) },
        3,
        "interacting with this map must not take focus"
    );
    w.drag_float(Pt { x: 60, y: 40 }, 49, 53);
    let mut moved = RectI::default();
    unsafe {
        GetWindowRect(handle, &mut moved);
    }
    assert_eq!(
        (moved.left, moved.top),
        (floating.left - 11, floating.top + 13)
    );
    assert_eq!(w.monitor.as_ref().unwrap().selection().x, rect.x);
    // A non-activated window can miss the release when dragged across the
    // edge. The next ordinary pointer movement must not pull it along.
    w.floating.as_mut().unwrap().drag = Some(Pt { x: 61, y: 38 });
    w.mouse(WM_MOUSEMOVE, 0, 42 | (72 << 16));
    let mut after = RectI::default();
    unsafe {
        GetWindowRect(handle, &mut after);
    }
    assert_eq!(
        (after.left, after.top),
        (moved.left, moved.top),
        "drag followed released mouse"
    );
    assert!(w.floating.as_ref().unwrap().drag.is_none());
    // Force a partially off-screen drop on our hidden test window.
    let mut info = MonitorInfo {
        size: size_of::<MonitorInfo>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(MonitorFromWindow(handle, 2), &mut info);
    }
    w.floating.as_mut().unwrap().drag = Some(Pt { x: 10, y: 5 });
    w.drag_float(Pt { x: 10, y: 5 }, 10, info.work.top - moved.top - 16);
    w.mouse(WM_LBUTTONUP, 0, 10 | (5 << 16));
    unsafe {
        GetWindowRect(handle, &mut after);
    }
    assert!(after.top >= info.work.top && after.bottom <= info.work.bottom);
    w.mouse(WM_MOUSEMOVE, 0, 42 | (72 << 16));
    assert!(w.frame.index(Action::Stop).is_some());
    assert!(w.frame.index(Action::ToggleSize).is_some());
    w.mouse(WM_MOUSELEAVE, 0, 0);
    assert!(w.frame.items.is_empty());
    w.mouse(WM_MOUSEMOVE, 0, 42 | (72 << 16));
    w.execute(w.frame.index(Action::ToggleSize).unwrap(), false);
    assert_eq!((style(-16), style(-20) & 8), (old.0, old.1));
    assert_eq!(
        (w.client().right, w.client().bottom),
        (old.2.right, old.2.bottom)
    );
    assert!(w.app.scan.running());
    w.execute(w.frame.index(Action::ToggleSize).unwrap(), false);
    w.mouse(WM_MOUSEMOVE, 0, 42 | (72 << 16));
    let button = w.frame.items[w.frame.index(Action::Stop).unwrap()].bounds;
    let point = w.viewport.client_rect(button);
    let xy = (((point.left + point.right) / 2) | (((point.top + point.bottom) / 2) << 16)) as isize;
    w.mouse(WM_LBUTTONDOWN, 1, xy);
    // A timer result landing between press and release must not swallow Stop.
    w.app.observe(Err("等待识别"));
    w.rebuild(true);
    w.mouse(WM_LBUTTONUP, 0, xy);
    assert!(
        !w.app.scan.running() && w.monitor.is_none(),
        "lost Stop across refresh"
    );
    assert_eq!((style(-16), style(-20) & 8), (old.0, old.1));
    w.app.activate(Action::Scan);
    w.app.activate(Action::Pick(true));
    picker::selected_in_memory(rect);
    w.selected();
    let escape = Message {
        hwnd: w.handle,
        w: VK_ESCAPE,
        ..Default::default()
    };
    assert!(w.key(&escape));
    assert!(w.monitor.is_none() && !w.app.scan.running());
    assert_eq!((style(-16), style(-20) & 8), (old.0, old.1));
    w.execute(w.frame.index(Action::ToggleSize).unwrap(), false);
    assert!(w.monitor.is_none() && !w.app.scan.running());
    assert_ne!(style(-20) & 8, 0);
    assert!(w.key(&escape));
    assert_eq!((style(-16), style(-20) & 8), (old.0, old.1));
    assert_eq!(unsafe { IsWindowVisible(w.handle) }, 0);
}

#[test]
fn region_copy_only_reads_our_synthetic_memory_dc() {
    use region::Region;
    use xunji::ghost::Point;
    use xunji::vision::{Image, Target, digits};
    let src = Surface::new(315, 94).unwrap();
    let dc = src.memory_dc();
    let mut b = RectI {
        left: 0,
        top: 0,
        right: 315,
        bottom: 94,
    };
    let whole = b;
    unsafe {
        let brush = CreateSolidBrush(win_color(0x112328));
        FillRect(dc, &b, brush);
        DeleteObject(brush);
        let f = font(23, Face::Normal);
        let prev = SelectObject(dc, f);
        SetTextColor(dc, win_color(0xfff293));
        b.left = 32;
        b.top = 27;
        DrawTextW(dc, wide("大唐境外（266，113）").as_ptr(), -1, &mut b, 0x820);
        SelectObject(dc, prev);
        DeleteObject(f);
    }
    let area = Region::from_points(
        Pt { x: 300, y: 69 },
        Pt { x: 12, y: 17 },
        whole,
        Target::Clue,
    )
    .unwrap();
    assert_eq!((area.x, area.y, area.w, area.h), (12, 17, 288, 52));
    assert!(area.overlaps(b));
    assert!(!area.overlaps(RectI {
        left: 300,
        right: 400,
        top: 0,
        bottom: 69
    }));
    assert!(area.read(Target::Clue).is_err());
    let crop = area.copy_region(dc).unwrap();
    assert_eq!(crop.len(), 288 * 52 * 4);
    let img = Image::new(288, 52, &crop, false).unwrap();
    assert_eq!(img.rgb(0, 0), [17, 35, 40]);
    assert_eq!(digits(img), Ok(Point::new(266, 113)));
    if let Some(ocr) = ocr::Ocr::new() {
        let flag = std::sync::atomic::AtomicBool::new(false);
        let result = ocr.read(img, false, &flag, false);
        assert!(result.is_some());
        println!("synthetic local test: {result:?}");
    }
}

#[test]
fn region_rejects_invalid_coordinates_and_supports_left_monitor() {
    use region::Region;
    use xunji::vision::Target;
    let r = RectI {
        left: -1920,
        top: -100,
        right: 1920,
        bottom: 1080,
    };
    let a = Pt { x: -850, y: 22 };
    let b = Pt { x: -570, y: 302 };
    assert!(Region::from_points(a, b, r, Target::Board).is_ok());
    assert!(Region::from_points(a, a, r, Target::Board).is_err());
    assert!(
        Region::from_points(
            Pt { x: -1950, y: 0 },
            Pt { x: -1800, y: 100 },
            r,
            Target::Clue
        )
        .is_err()
    );
    assert!(
        Region::from_points(
            Pt { x: -1111, y: 0 },
            Pt { x: 1900, y: 899 },
            r,
            Target::Clue
        )
        .is_err()
    );
}
