use Side::*;
use xunji::board::{Board, Side, Square, squares};
use xunji::places::Note;
use xunji::session::{App, Field, Game, Mode, Page, Position};
use xunji::ui::{Action, Draw, Rect, layout};
fn s(t: &str) -> Square {
    Square::parse(t).unwrap()
}

#[test]
fn note_restart_undo_and_redo() {
    let mut g = Game::default();
    g.set_mode(Mode::Notes);
    g.note = Note::Arrow;
    g.choose(s("C5"));
    assert_eq!(g.pos.notes[s("C5").index()], Note::Arrow);
    g.set_mode(Mode::Chests);
    g.choose(s("C5"));
    g.choose(s("A1"));
    g.choose(s("H4"));
    g.choose(s("B8"));
    assert_eq!(g.pos.chests.count_ones(), 3);
    assert!(g.notice.is_some());
    let start = g.pos;
    g.set_mode(Mode::Play);
    g.choose(s("C5"));
    assert_eq!(g.pos.chests.count_ones(), 2);
    assert_eq!(g.pos.turn(), Some(Black));
    let moved = g.pos;
    g.undo();
    assert_eq!(g.pos, start);
    g.redo();
    assert_eq!(g.pos, moved);
    g.restart();
    assert_eq!(g.pos.notes, moved.notes);
    assert_eq!(g.pos.chests, 0);
    assert_eq!(g.pos.board, Board::opening());
    g.undo();
    assert_eq!(g.pos, moved);
    g.undo();
    g.choose(s("E3"));
    assert!(!g.can_redo());
    g.set_mode(Mode::Notes);
    g.clear_marks();
    assert_eq!(g.pos.notes, [Note::Unknown; 64]);
    g.undo();
    assert_eq!(g.pos.notes, moved.notes);
}

#[test]
fn arbitrary_edit_pass_and_reset() {
    let mut g = Game::default();
    let before = g.pos;
    g.choose(s("H8"));
    assert_eq!(g.pos, before);
    assert!(!g.can_undo());
    g.set_mode(Mode::Edit);
    g.clear_marks();
    g.choose(s("A1"));
    g.paint = Some(Black);
    g.choose(s("B1"));
    g.set_side(Black);
    g.set_mode(Mode::Play);
    assert!(g.pos.skipped());
    assert_eq!(g.pos.turn(), Some(White));
    assert_eq!(g.choices.len(), 1);
    assert_eq!(g.choices[0].at, s("C1"));
    g.choose(s("C1"));
    assert_eq!(g.pos.turn(), None);
    assert_eq!(g.pos.result(), "白棋胜 3 子");
    g.undo();
    assert_eq!(g.choices.len(), 1);
    g.set_mode(Mode::Edit);
    g.paint = None;
    g.choose(s("B1"));
    g.set_mode(Mode::Play);
    assert!(g.choices.is_empty());
    g.restart();
    assert_eq!(g.pos, Position::default());
    assert_eq!(g.choices.len(), 4);
}

fn bounds_in_frame(r: Rect, w: i32, h: i32) {
    assert!(
        r.x >= 0 && r.y >= 0 && r.w > 0 && r.h > 0 && r.right() <= w && r.bottom() <= h,
        "{r:?} outside {w} {h}"
    );
}
fn check(a: &App) {
    for compact in [false, true] {
        let f = layout(a, compact);
        assert!(!f.summary.is_empty());
        for d in &f.ops {
            match d {
                Draw::Map(layer) => {
                    bounds_in_frame(layer.dest, f.w, f.h);
                    bounds_in_frame(layer.src, layer.photo.image.w, layer.photo.image.h);
                }
                Draw::Fill(r, ..) | Draw::Shade(r, ..) | Draw::Oval(r, _) | Draw::Label(r, ..) => {
                    bounds_in_frame(*r, f.w, f.h)
                }
                Draw::Line(x, y, u, v, ..) => assert!(
                    *x >= 0
                        && *u >= 0
                        && *x <= f.w
                        && *u <= f.w
                        && *y >= 0
                        && *v >= 0
                        && *y <= f.h
                        && *v <= f.h
                ),
            }
        }
        for (i, it) in f.items.iter().enumerate() {
            bounds_in_frame(it.bounds, f.w, f.h);
            if !it.enabled {
                continue;
            }
            assert!(!it.label.is_empty());
            assert_eq!(
                f.item_at(it.bounds.cx(), it.bounds.cy()),
                Some(i),
                "unreachable {:?}, compact {compact}",
                it.action
            );
            for other in &f.items[i + 1..] {
                let (r, q) = (it.bounds, other.bounds);
                assert!(
                    r.x >= q.right() || q.x >= r.right() || r.y >= q.bottom() || q.y >= r.bottom(),
                    "overlap {} and {}",
                    it.label,
                    other.label
                );
            }
        }
    }
}

#[test]
fn semantic_controls_and_layout_bounds_all_modes() {
    let mut app = App::default();
    check(&app);
    app.activate(Action::Maps);
    check(&app);
    assert!(layout(&app, false).index(Action::Compute).is_none());
    app.activate(Action::PickMap(11));
    check(&app);
    app.activate(Action::NewClue);
    check(&app);
    app.ghost.edit(Field::Clue, "150 150".into());
    check(&app);
    app.ghost.edit(Field::Actual, "121 127".into());
    app.activate(Action::Record);
    check(&app);
    for page in [Page::Help, Page::Board] {
        app.activate(Action::Page(page));
        check(&app);
    }
    for mode in [
        Mode::Preview,
        Mode::Play,
        Mode::Notes,
        Mode::Edit,
        Mode::Chests,
    ] {
        app.activate(Action::Mode(mode));
        check(&app);
        app.activate(Action::Cell(s("F4")));
        check(&app);
    }
    app.activate(Action::Mode(Mode::Edit));
    app.activate(Action::Clear);
    app.activate(Action::Mode(Mode::Play));
    check(&app);
    app.activate(Action::Restart);
    check(&app);
}

#[test]
fn preview_is_tentative_until_explicitly_accepted() {
    let mut a = App {
        page: Page::Board,
        ..App::default()
    };
    let before = a.game.pos;
    a.activate(Action::Mode(Mode::Preview));
    assert!(a.game.trial().is_some());
    for _ in 0..a.game.choices.len() {
        let (_, trial, after) = a.game.trial().unwrap();
        assert_eq!(Some(after), before.board.play(White, trial.at));
        assert_eq!(a.game.pos, before);
        assert!(!a.game.can_undo());
        a.activate(Action::TrialNext(true));
    }
    a.activate(Action::Cell(s("C5")));
    a.activate(Action::Cell(s("A1")));
    assert!(a.game.notice.is_some());
    assert_eq!(a.game.trial().unwrap().1.at, s("C5"));
    a.activate(Action::Mode(Mode::Play));
    assert!(a.game.trial().is_none());
    assert_eq!(a.game.pos, before);
    a.activate(Action::Mode(Mode::Preview));
    a.activate(Action::Cell(s("D6")));
    let (_, choice, after) = a.game.trial().unwrap();
    a.activate(Action::Compare);
    assert!(a.game.show_original);
    check(&a);
    assert_eq!(a.game.pos, before);
    a.activate(Action::Compare);
    assert!(!a.game.show_original);
    a.activate(Action::AcceptTrial);
    assert_eq!(a.game.pos.board, after);
    assert_eq!(choice.reply, Some(a.game.choices[0].at));
    a.activate(Action::Undo);
    assert_eq!(a.game.pos, before);
    assert!(!a.game.can_undo());
}

#[test]
fn location_lookup_never_marks_a_task() {
    let mut g = Game::default();
    g.set_mode(Mode::Notes);
    let old = g.pos;
    for square in squares(!0) {
        g.choose(square);
    }
    assert_eq!(g.pos, old);
    assert!(!g.can_undo());
}

#[test]
fn completed_game_accepts_only_manual_actions_and_can_be_replayed() {
    let mut app = App {
        page: Page::Board,
        ..App::default()
    };
    let start = app.game.pos;
    let mut n = 0;
    while app.game.pos.turn().is_some() {
        let legal = app.game.pos.legal();
        let c = app.game.choices[0];
        let turn = app.game.pos.turn();
        assert_ne!(legal & c.at.bit(), 0);
        assert_eq!(app.game.choices.len(), squares(legal).count());
        assert_eq!(app.game.pos.board.empty(), 60 - n);
        app.activate(Action::Cell(c.at));
        if turn == Some(White) && app.game.pos.turn() == Some(Black) {
            assert_eq!(c.reply, Some(app.game.choices[0].at));
        }
        n += 1;
        check(&app);
        assert!(n <= 60);
    }
    assert!(n > 20);
    let end = app.game.pos;
    assert!(app.game.choices.is_empty());
    for _ in 0..n {
        app.activate(Action::Undo);
    }
    assert_eq!(app.game.pos, start);
    assert!(!app.game.can_undo());
    for _ in 0..n {
        app.activate(Action::Redo);
    }
    assert_eq!(app.game.pos, end);
    assert!(!app.game.can_redo());
}
