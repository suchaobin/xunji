use xunji::{
    board::{Board, Side, Square},
    ghost::{Kind, Point},
    scanner::{Phase, ResultData},
    session::{App, Field, Page},
    ui::Action,
    vision::{self, BoardRead, ClueRead, Image, Target},
};
fn task(x: u16, y: u16) -> ResultData {
    ResultData::Task(ClueRead {
        point: Point::new(x, y),
        map: Some(1),
        kind: Some(Kind::Small),
    })
}
fn prepare(a: &mut App, live: bool) {
    assert!(!a.scan.running());
    a.activate(Action::Scan);
    assert!(a.scan.dialog());
    a.activate(Action::Pick(live));
    assert_eq!(a.scan.phase, Phase::Picking);
    a.scan.begin();
    assert_eq!(a.scan.phase, Phase::Reading);
}

#[test]
fn task_text_ocr_normalization_and_uniqueness() {
    let r = vision::parse_text("钟 馗 抓 鬼　大 唐 境 外 〔 ２ ６ ６ ， 1 1 3 〕 附 近").unwrap();
    assert_eq!(ResultData::Task(r), task(266, 113));
    let k = vision::parse_text("黑无常 鬼王 傲来国 (36, 91) 第3轮").unwrap();
    assert_eq!(
        (k.kind, k.map, k.point),
        (Some(Kind::King), Some(2), Point::new(36, 91))
    );
    for text in [
        "",
        "14:40",
        "03:12:00",
        "当前 180",
        "18,22,9",
        "128,17 和 99,81",
        "1000,86",
        "-5,80",
        "l98,2",
        "O0,52",
        "12.34,56",
        "[1O4,109]",
    ] {
        assert!(vision::parse_text(text).is_err(), "{text}");
    }
    let img = vec![90; 40 * 18 * 4];
    let pic = Image::new(40, 18, &img, false).unwrap();
    assert!(vision::clue(pic, &["大唐境外 (26,11)".into(), "大唐境外 (26,17)".into()]).is_err());
    assert!(vision::clue(pic, &["小鬼 (17,18)".into(), "鬼王 (17,18)".into()]).is_err());
    assert!(vision::clue(pic, &["(109,72)".into()]).is_err());
    assert!(vision::clue(pic, &["(3,92)".into(), "(3,92)".into()]).is_err());
    assert!(vision::clue(pic, &["(109,72)".into(), "109,72".into()]).is_ok());
    assert!(vision::parse_text("大唐境外（躬9，1）").is_err());
    let ok = vision::combine(Ok(Point::new(184, 76)), &["傲 来 国 （ 1 ， 76 ）".into()]).unwrap();
    assert_eq!(ok.map, Some(2));
    assert_eq!(ok.point, Point::new(184, 76));
    assert!(vision::combine(Ok(Point::new(184, 76)), &["(164,76)".into()]).is_err());
}
#[test]
fn observation_is_opt_in_and_stable() {
    let mut a = App::default();
    a.observe(Ok(task(20, 33)));
    assert!(a.ghost.example);
    a.activate(Action::Pick(true));
    assert_eq!(a.scan.phase, Phase::Off);
    prepare(&mut a, true);
    a.observe(Ok(task(339, 85)));
    assert!(a.ghost.example);
    a.observe(Err("遮挡"));
    a.observe(Ok(task(288, 100)));
    assert!(a.ghost.example);
    a.observe(Ok(task(288, 100)));
    assert_eq!(a.ghost.get(Field::Clue), "288, 100");
    a.activate(Action::Zone(1));
    a.observe(Ok(task(288, 100)));
    assert_eq!(a.ghost.zone, 1);
    a.observe(Err("画面不清"));
    assert_eq!(a.ghost.zone, 1);
    a.observe(Ok(task(288, 100)));
    assert_eq!(a.ghost.zone, 1);
    assert!(!a.scan.failed);
    a.observe(Ok(task(266, 100)));
    a.activate(Action::Stop);
    a.observe(Ok(task(266, 100)));
    assert_eq!(a.ghost.get(Field::Clue), "288, 100");
    assert!(!a.scan.running());
    assert!(a.ghost.records.is_empty());
}
#[test]
fn one_shot_and_manual_switch_never_keep_sampling() {
    let mut a = App::default();
    prepare(&mut a, false);
    a.observe(Ok(task(277, 88)));
    assert_eq!(a.scan.phase, Phase::Off);
    assert_eq!(a.ghost.get(Field::Clue), "277, 88");
    prepare(&mut a, false);
    a.observe(Ok(task(988, 987)));
    assert!(a.scan.failed);
    assert_eq!(a.ghost.get(Field::Clue), "277, 88");
    prepare(&mut a, true);
    a.activate(Action::NewClue);
    assert!(!a.scan.running());
    prepare(&mut a, true);
    a.activate(Action::Page(Page::Board));
    a.observe(Ok(task(150, 70)));
    assert_eq!(a.ghost.get(Field::Clue), "");
    assert!(!a.scan.running());
}
#[test]
fn typing_overrides_pending_scan_and_clears_stale_notices() {
    for live in [false, true] {
        let mut a = App::default();
        prepare(&mut a, live);
        if live {
            a.observe(Ok(task(219, 93)));
        }
        a.manual_edit(Field::Clue, "38,54".into());
        a.observe(Ok(task(219, 93)));
        assert_eq!(a.scan.phase, Phase::Off);
        assert_eq!(a.ghost.get(Field::Clue), "38,54");
        assert!(a.scan.note.is_empty());
        prepare(&mut a, true);
        a.activate(Action::Stop);
        a.manual_edit(Field::Clue, "39,54".into());
        assert!(a.scan.note.is_empty());
        assert_eq!(a.ghost.get(Field::Clue), "39,54");
    }
}
#[test]
fn dimensions_rejected_before_allocation() {
    for (w, h) in [(0, 10), (usize::MAX, usize::MAX), (2200, 201), (10, 7)] {
        assert!(Target::Board.check(w, h).is_err());
        assert!(Target::Clue.check(w, h).is_err());
        assert!(Image::new(w, h, &[], false).is_none());
    }
    let dark = vec![5; 240 * 240 * 4];
    let img = Image::new(240, 240, &dark, true).unwrap();
    assert!(vision::board(img).is_err());
    assert!(vision::digits(img).is_err());
}
fn synthetic(b: Board, chests: u64, step: usize, pad: usize, rgba: bool) -> (usize, Vec<u8>) {
    let w = step * 8 + 1 + 2 * pad;
    let mut image = vec![255; w * w * 4];
    for y in 0..w {
        for x in 0..w {
            let mut c = [19, 41, 59];
            if x >= pad && x < w - pad && y >= pad && y < w - pad {
                let (u, v) = (x - pad, y - pad);
                if u % step == 0 || v % step == 0 {
                    c = [87, 70, 64];
                } else {
                    let sq = Square::at((v / step) as u8, (u / step) as u8).unwrap();
                    let (i, j) = (
                        (u % step) as f32 / step as f32 - 0.5,
                        (v % step) as f32 / step as f32 - 0.5,
                    );
                    let r2 = i * i + j * j;
                    c = [152 + (x % 23) as u8, 166, 133 + (y % 13) as u8];
                    if b.legal(Side::White) & sq.bit() != 0 {
                        c = [242, 218, 189];
                    }
                    if chests & sq.bit() != 0 && i.abs() <= 0.43 && j.abs() <= 0.43 {
                        c = if r2 < 0.075 {
                            [208, 167, 52]
                        } else {
                            [116, 19, 23]
                        };
                    }
                    if let Some(side) = b.get(sq)
                        && r2 < 0.105
                    {
                        let val = (if side == Side::White { 220.0 } else { 28.0 }
                            - 40. * i
                            - 40. * j) as u8;
                        c = [val; 3];
                    }
                }
            }
            if !rgba {
                c.reverse();
            }
            let start = (y * w + x) * 4;
            image[start..start + 3].copy_from_slice(&c);
        }
    }
    (w, image)
}
#[test]
fn colored_highlights_treasures_and_scaled_board_edges() {
    let b = Board::opening()
        .play(Side::White, Square::parse("C5").unwrap())
        .unwrap();
    let chests = (1 << 5) | (1 << 48) | (1 << 63);
    for (size, pad) in [(18, 0), (24, 1), (30, 3), (35, 18), (48, 46), (63, 17)] {
        for rgba in [true, false] {
            let (w, data) = synthetic(b, chests, size, pad, rgba);
            let img = Image::new(w, w, &data, rgba).unwrap();
            let r = vision::board(img).unwrap_or_else(|why| panic!("{size}/{pad}/{rgba}: {why}"));
            assert_eq!(r.board, b);
            assert_eq!(r.chests, chests);
            assert_eq!(r.highlighted, b.legal(Side::White));
        }
    }
}
#[test]
fn discard_unconnected_and_incomplete_board() {
    for (keep, extra) in [(0, None), (1, Some("H8"))] {
        let mut b = Board::opening();
        if keep == 0 {
            b.set(Square::parse("D4").unwrap(), None);
        }
        if let Some(at) = extra {
            b.set(Square::parse(at).unwrap(), Some(Side::White));
        }
        let (w, data) = synthetic(b, 0, 30, 4, true);
        assert!(vision::board(Image::new(w, w, &data, true).unwrap()).is_err());
    }
}
#[test]
fn import_is_one_undoable_action_and_recovers_the_turn() {
    let mut a = App::default();
    a.activate(Action::Page(Page::Board));
    let initial = a.game.pos;
    let chosen = Square::parse("F4").unwrap();
    let b = initial.board.play(Side::White, chosen).unwrap();
    let item = ResultData::Position(BoardRead {
        board: b,
        chests: 1,
        highlighted: 0,
    });
    prepare(&mut a, true);
    a.observe(Ok(item));
    assert_eq!(a.game.pos, initial);
    a.observe(Ok(item));
    a.observe(Ok(item));
    assert_eq!(a.game.pos.board, b);
    assert_eq!(a.game.pos.chests, 1);
    assert_eq!(a.game.pos.last, Some((Side::White, chosen)));
    assert_eq!(a.game.pos.turn(), Some(Side::Black));
    a.activate(Action::Undo);
    assert_eq!(a.game.pos, initial);
    assert!(!a.scan.running());
    a.activate(Action::Redo);
    assert_eq!(a.game.pos.board, b);
    assert!(!a.scan.running());
}
