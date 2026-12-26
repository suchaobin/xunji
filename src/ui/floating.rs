//! Map-only desktop view. The buttons stay out of the terrain even when
//! the map switches between landscape and portrait.
use super::*;
use crate::ghost::MAPS;

pub const FLOAT_W: i32 = 320;
pub const FLOAT_H: i32 = 288;
const BASE: Color = 0x0c252e;
const BAND: Color = 0x133945;
const GOLD: Color = 0xffdc31;
const FOOT: i32 = 255;

pub fn floating_map(app: &App, tools: bool) -> Frame {
    let mut f = Frame::new(FLOAT_W, FLOAT_H, app.dark, true);
    let g = &app.ghost;
    let live = app.scan.running() && app.scan.live;
    let reading = app.scan.current_task();
    let plan = g.plan.as_ref().filter(|_| !live || reading.is_some());
    f.outline(rect(0, 0, FLOAT_W, FLOAT_H), 0, 1, 0x477273, BASE);
    let photo = plan.and_then(|_| g.background());
    let portrait = photo
        .as_ref()
        .is_some_and(|bg| bg.image.h * 9 > bg.image.w * 10);
    if portrait {
        f.fill(rect(198, 1, 121, 286), 0, BAND);
    } else {
        f.fill(rect(1, 1, FLOAT_W - 2, 32), 0, BAND);
        f.fill(rect(1, FOOT, FLOAT_W - 2, 32), 0, BAND);
    }
    if let Some(plan) = plan {
        let clue = plan.query.clue;
        let name = MAPS[g.map];
        let (hint, color) = if g.needs_map_check {
            ("核对地图", SUN)
        } else if !plan.range.contains(clue) {
            ("提示在图外", SUN)
        } else if reading.is_some_and(|r| r.kind.is_none()) {
            ("核对类型", SUN)
        } else if g.example {
            ("示例", SUN)
        } else if !live {
            ("静态", 0xbfdbda)
        } else {
            (g.kind.label(), MINT)
        };
        let a = plan.range;
        let span = format!("X {}–{}    Y {}–{}", a.lo.x, a.hi.x, a.lo.y, a.hi.y);
        f.summary = format!("{name}  {clue}  {hint}  {span}");
        if portrait {
            f.strong(rect(210, 9, 102, 30), name, 17, WHITE);
            f.circle(215, 52, 4, color);
            f.left(rect(228, 39, 85, 26), hint, 13, color);
            f.rule(211, 76, 306, 76, 1, 0x35616a);
            f.circle(215, 99, 4, GOLD);
            f.left(rect(229, 86, 82, 26), "任务坐标", 13, 0xc5dedc);
            f.text(
                rect(210, 111, 103, 32),
                clue.to_string(),
                21,
                Face::Digits,
                Align::Left,
                WHITE,
            );
            f.rule(211, 156, 306, 156, 1, 0x35616a);
            f.outline(rect(211, 174, 15, 11), 2, 2, 0xff7373, BAND);
            f.left(rect(233, 166, 79, 26), "估算范围", 13, 0xc5dedc);
            f.strong(
                rect(210, 194, 103, 24),
                format!("X  {}–{}", a.lo.x, a.hi.x),
                15,
                WHITE,
            );
            f.strong(
                rect(210, 219, 103, 24),
                format!("Y  {}–{}", a.lo.y, a.hi.y),
                15,
                WHITE,
            );
        } else {
            f.circle(13, 17, 4, color);
            let name_w = name.chars().count() as i32 * 16 + 3;
            f.strong(rect(24, 1, name_w, 31), name, 16, WHITE);
            f.left(rect(28 + name_w, 1, 183 - name_w, 31), hint, 13, color);
            f.circle(222, 17, 4, GOLD);
            f.text(
                rect(230, 0, 80, 33),
                clue.to_string(),
                18,
                Face::Digits,
                Align::Right,
                WHITE,
            );
            f.outline(rect(11, FOOT + 11, 15, 11), 2, 2, 0xff7373, BAND);
            f.strong(
                rect(34, FOOT, if tools { 156 } else { 275 }, 32),
                span,
                if tools { 13 } else { 15 },
                0xf4f9f8,
            );
        }
        if let Some(photo) = photo {
            let room = if portrait {
                rect(7, 7, 187, 274)
            } else {
                rect(7, 39, 306, 210)
            };
            map_view::floating_terrain(&mut f, g, room, photo, plan);
        } else {
            f.center(rect(15, 105, 290, 34), "未识别到地图名", 18, WHITE);
            f.center(
                rect(15, 145, 290, 28),
                "展开后选择地图，或重新框选完整任务",
                14,
                MINT,
            );
        }
    } else {
        waiting(&mut f, app);
    }
    if tools {
        let btn = |f: &mut Frame, x, a, label: &str, fg, bg| {
            let r = rect(x, FOOT + 2, 54, 28);
            f.fill(r, 6, bg);
            f.center(r, label, 14, fg);
            f.mark(r, a, label, false);
        };
        btn(
            &mut f,
            if live { 202 } else { 260 },
            Action::ToggleSize,
            "展开",
            WHITE,
            0x255958,
        );
        if live {
            btn(&mut f, 260, Action::Stop, "停止", 0xffdda0, 0x594237);
        }
    }
    f
}

fn waiting(f: &mut Frame, app: &App) {
    let s = &app.scan;
    let blocked = s.failed && s.note.starts_with("选区被挡");
    let (title, note, color) = if blocked {
        ("请移开悬浮窗", "露出任务追踪栏后自动继续", SUN)
    } else if s.failed {
        ("等待抓鬼任务", s.note.as_str(), SUN)
    } else if s.confirming() {
        ("正在复核坐标", "连续两次识别一致后显示地图", MINT)
    } else {
        ("正在读取任务栏", "等待清晰的地图和坐标", MINT)
    };
    f.summary = format!("{title}  {note}");
    f.circle(13, 17, 4, color);
    f.strong(rect(24, 1, 260, 31), "抓鬼预判", 16, WHITE);
    f.right(rect(135, 1, 173, 31), "连续识别", 13, color);
    for dx in [-1, 1] {
        for dy in [-1, 1] {
            let (x, y) = (160 + dx * 24, 98 + dy * 18);
            f.rule(x, y, x - dx * 11, y, 2, color);
            f.rule(x, y, x, y - dy * 11, 2, color);
        }
    }
    f.rule(144, 98, 176, 98, 2, color);
    f.center(rect(12, 130, 296, 34), title, 18, WHITE);
    let chars: Vec<_> = note.chars().take(60).collect();
    for (i, line) in chars.chunks(20).enumerate() {
        f.center(
            rect(10, 170 + i as i32 * 22, 300, 22),
            line.iter().collect::<String>(),
            14,
            0xbfdbda,
        );
    }
    f.left(rect(12, FOOT, 176, 32), "拖动可移开悬浮窗", 13, MINT);
}
