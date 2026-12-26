//! 可选的离线一致性检查。示例只输出手工样例在 Rust 中的界面摘要。
use xunji::board::Square;
use xunji::engine::Preference;
use xunji::ghost::Kind;
use xunji::session::{App, Field, Mode, Page};
use xunji::ui::{Action, Draw, layout};

fn show(app: &App, compact: bool, command: &str) {
    let f = layout(app, compact);
    let lines = f
        .ops
        .iter()
        .filter_map(|op| {
            if let Draw::Label(_, t, ..) = op {
                Some(t.as_str())
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    let controls = f
        .items
        .iter()
        .map(|it| format!("{}~{}~{}", it.label, it.value, it.enabled as u8))
        .collect::<Vec<_>>();
    println!(
        "{command}\t{}\t{}\t{}\t{}",
        u8::from(compact),
        f.summary,
        lines.join("|"),
        controls.join("|")
    );
}

fn click(a: &mut App, compact: bool, act: Action) {
    let idx = layout(a, compact).index(act).unwrap();
    a.activate(act);
    show(a, compact, &format!("click {idx}"));
}
fn input(a: &mut App, compact: bool, f: Field, value: &str) {
    a.manual_edit(f, value.to_owned());
    show(a, compact, &format!("input {} {value}", f.index()));
}

fn main() {
    use Action::{
        AcceptTrial, Bias, Cell, Compare, Maps, PickMap, Record, Redo, Remove, Restart, Theme,
        TrialNext, Type, Undo, Zone,
    };
    let a = &mut App::default();
    show(a, false, "start");
    click(a, false, Action::Scan);
    click(a, false, Action::Stop);
    click(a, true, Action::Scan);
    click(a, true, Action::Pick(false));
    click(a, true, Action::Stop);
    for map in 1..xunji::ghost::MAPS.len() {
        let compact = map % 2 == 1;
        click(a, compact, Maps);
        click(a, compact, PickMap(map));
        assert!(a.ghost.plan.is_some());
        for view in [
            xunji::atlas::MapMode::Detail,
            xunji::atlas::MapMode::Grid,
            xunji::atlas::MapMode::Full,
        ] {
            click(a, compact, Action::MapMode(view));
        }
        click(a, false, Action::Enlarge);
        click(a, false, Action::SetBackdrop);
        click(a, false, Action::Stop);
        click(a, false, Action::Enlarge);
    }
    click(a, false, Action::Example);
    for i in 0..40 {
        let small = i % 2 == 1;
        let value = format!("{}，{}", (i * 41) % 673, (i * 67) % 171);
        input(a, small, Field::Clue, &value);
        if a.ghost.plan.as_ref().is_some_and(|p| p.zones.len() > 1) {
            click(a, small, Zone(1));
        }
    }
    click(a, true, Maps);
    click(a, true, PickMap(0));
    click(a, false, Type(Kind::King));
    click(a, false, Bias);
    for value in ["０ ０", "(999,999)", "123.50", "-1,4", "2.3.5", "100,100"] {
        input(a, true, Field::Clue, value);
    }
    input(a, true, Field::Actual, "94 85");
    click(a, true, Record);
    click(a, true, Remove);
    click(a, false, Action::Page(Page::Board));
    click(a, true, Action::Scan);
    click(a, true, Action::Stop);
    click(a, false, Action::Scan);
    click(a, false, Action::Pick(true));
    click(a, false, Action::Stop);
    click(a, false, Action::Mode(Mode::Chests));
    click(a, false, Cell(Square::parse("D6").unwrap()));
    click(a, true, Action::Mode(Mode::Play));
    click(a, true, Action::Preference(Preference::Treasure));
    click(a, false, Action::Mode(Mode::Preview));
    click(a, false, TrialNext(true));
    click(a, true, Compare);
    click(a, false, AcceptTrial);
    click(a, false, Undo);
    click(a, false, Redo);
    for i in 0..60 {
        let Some(first) = a.game.choices.first() else {
            break;
        };
        let at = first.at;
        click(a, i % 2 == 1, Cell(at));
        if i == 24 {
            click(a, false, Theme);
        }
    }
    assert!(a.game.pos.turn().is_none());
    click(a, true, Restart);
    click(a, true, Action::Page(Page::Help));
}
