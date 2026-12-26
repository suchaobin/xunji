use super::*;
use crate::session::{App, Page};

/// Optional compact view for a single display. All controls belong to the notebook.
pub fn desktop(app: &App, small: bool) -> Frame {
    if app.scan.dialog() && app.page == Page::Ghost && !app.scan.backdrop {
        let mut frame = Frame::new(944, 676, app.dark, false);
        dialog(&mut frame, app, true);
        return frame;
    }
    let live = app.scan.phase == crate::scanner::Phase::Reading && app.scan.live;
    let ghost = app.page == Page::Ghost;
    let static_map = ghost
        && !app.maps_open
        && !app.scan.running()
        && !app.scan.dialog()
        && !app.scan.failed
        && app.ghost.map != 0
        && app.ghost.plan.is_some();
    if small && ghost && (live || static_map) {
        return floating_map(app, false);
    }
    if !live || !small {
        let mut f = shell::compose(app, false, true);
        if live || static_map {
            let r = rect(640, 16, 83, 40);
            f.outline(r, 9, 1, 0x5c9893, 0x1c514f);
            let label = if ghost { "悬浮窗" } else { "小窗" };
            f.center(r, label, 16, WHITE);
            f.mark(r, Action::ToggleSize, label, false);
        }
        return f;
    }
    let mut f = Frame::new(400, 666, app.dark, true);
    let p = f.colors;
    let is_board = app.page == Page::Board;
    f.fill(rect(0, 0, 400, 60), 0, NAVY);
    f.circle(19, 30, 5, MINT);
    f.strong(
        rect(34, 10, 166, 40),
        if app.page == Page::Quiz {
            if app.quiz.mode == crate::quiz::Mode::Exam {
                "科举 · 连续识别"
            } else {
                "识图 · 连续识别"
            }
        } else {
            "慈心 · 连续识别"
        },
        16,
        WHITE,
    );
    f.button(
        rect(191, 10, 80, 40),
        Action::ToggleSize,
        "展开",
        Style::Outline,
    );
    f.button(
        rect(280, 10, 109, 40),
        Action::Stop,
        "停止识别",
        Style::Warm,
    );
    let area = rect(10, 69, 380, 548);
    if !app.scan.has_reading() {
        f.panel(area);
        corners(&mut f, rect(145, 233, 110, 90), 17, p.accent);
        f.rule(166, 278, 234, 278, 3, p.accent);
        f.center(rect(21, 356, 358, 34), "等待清晰的选区画面", 19, p.ink);
        f.center(rect(21, 398, 358, 27), "连续两次一致后更新", 14, p.muted);
    } else if app.page == Page::Quiz {
        quiz_view::detail(&mut f, app, area);
    } else if is_board {
        let g = &app.game;
        f.panel(area);
        let r = rect(20, 80, 360, 60);
        f.fill(r, 9, p.soft);
        let (title, body) = if let Some(c) = g.choices.first() {
            let label = match g.pos.turn() {
                Some(crate::board::Side::White) => "白棋建议",
                _ => "黑棋推演",
            };
            (
                format!("{label}  {}", c.at),
                format!("翻 {} 子 · {}", c.gain, c.reply_text()),
            )
        } else {
            (g.pos.result(), "已终局".to_owned())
        };
        f.strong(rect(32, 88, 160, 44), title, 19, p.jade);
        f.right(rect(184, 88, 182, 44), body, 14, p.ink);
        board_view::grid(&mut f, g, rect(10, 141, 380, 476));
    }
    let (bg, fg) = if app.scan.failed {
        (p.sand, p.alert)
    } else {
        (p.soft, p.jade)
    };
    f.fill(rect(10, 625, 380, 33), 8, bg);
    let note = if app.scan.note.starts_with("选区被挡") {
        "请移开小窗，露出选区后会自动继续"
    } else {
        &app.scan.note
    };
    f.center(rect(15, 625, 370, 33), note, 13, fg);
    f.summary.clone_from(&app.scan.note);
    f
}

fn corners(f: &mut Frame, r: Rect, n: i32, c: Color) {
    for (x, y, dx, dy) in [
        (r.x, r.y, 1, 1),
        (r.right(), r.y, -1, 1),
        (r.x, r.bottom(), 1, -1),
        (r.right(), r.bottom(), -1, -1),
    ] {
        f.rule(x, y, x + n * dx, y, 2, c);
        f.rule(x, y, x, y + n * dy, 2, c);
    }
}

pub(super) fn control(f: &mut Frame, app: &App, y: i32) {
    if app.page == Page::Help {
        f.center(rect(f.w - 207, y - 16, 134, 32), "本地计算", 14, MINT);
        return;
    }
    let run = app.scan.running();
    let r = rect(f.w - 204, y - 20, 132, 40);
    let (fg, bg) = if run {
        (SUN, 0x4b4034)
    } else {
        (MINT, 0x1c514f)
    };
    f.outline(r, 9, 1, if run { SUN } else { 0x52938b }, bg);
    let (x, y) = (r.x + 23, r.cy());
    if run {
        f.fill(rect(x - 6, y - 6, 12, 12), 2, SUN);
    } else {
        corners(f, rect(x - 8, y - 8, 16, 16), 5, fg);
        f.rule(x - 4, y, x + 4, y, 2, fg);
    }
    let label = if run {
        "停止识别"
    } else if app.page == Page::Quiz {
        if app.quiz.mode == crate::quiz::Mode::Exam {
            "框选题干"
        } else {
            "框选图标"
        }
    } else {
        "屏幕识别"
    };
    f.text(
        rect(r.x + 40, r.y, r.w - 44, r.h),
        label,
        16,
        Face::Bold,
        Align::Center,
        if run { SUN } else { WHITE },
    );
    f.mark(r, if run { Action::Stop } else { Action::Scan }, label, run);
}

pub(super) fn notice(f: &mut Frame, app: &App) {
    let scan = &app.scan;
    let p = f.colors;
    if scan.note.is_empty() {
        return;
    }
    let text = if scan.running() && scan.live {
        format!("连续 · {}", scan.note)
    } else {
        scan.note.clone()
    };
    f.summary.push_str(&format!("  {text}"));
    let (bg, fg) = if scan.failed {
        (p.sand, p.alert)
    } else {
        (p.soft, p.jade)
    };
    let r = if f.compact {
        rect(10, 107, 380, 36)
    } else {
        rect(18, 644, 646, 27)
    };
    f.fill(r, 7, bg);
    f.circle(r.x + 14, r.cy(), 4, fg);
    f.left(
        rect(r.x + 24, r.y, r.w - 30, r.h),
        text,
        if f.compact { 13 } else { 14 },
        fg,
    );
}

fn tracker_example(f: &mut Frame, r: Rect) {
    let card = rect(r.x + 24, r.y + 13, 211, 127);
    f.fill(card, 6, 0x1b4747);
    f.fill(rect(card.x + 3, card.y + 3, card.w - 6, 26), 4, 0x245454);
    f.left(
        rect(card.x + 17, card.y + 3, 166, 26),
        "任务追踪",
        14,
        WHITE,
    );
    f.circle(card.right() - 17, card.y + 16, 3, MINT);
    f.strong(rect(card.x + 17, card.y + 32, 170, 22), "捉鬼", 15, MINT);
    for (i, label) in ["钟馗抓鬼（第 4 个）", "去大唐境外", "266，113 附近"]
        .iter()
        .enumerate()
    {
        f.left(
            rect(card.x + 26, card.y + 54 + i as i32 * 22, 179, 22),
            *label,
            15,
            if i == 0 { WHITE } else { SUN },
        );
    }
    corners(f, card, 15, SUN);
    let (x, y) = (card.right() + 14, r.cy());
    f.rule(x, y, x + 20, y, 2, MINT);
    f.rule(x + 13, y - 6, x + 20, y, 2, MINT);
    f.rule(x + 13, y + 6, x + 20, y, 2, MINT);
    f.left(rect(x + 42, y - 49, 147, 24), "跨行识别示例", 14, MINT);
    f.strong(rect(x + 42, y - 18, 147, 31), "大唐境外", 20, WHITE);
    f.strong(rect(x + 42, y + 13, 147, 34), "266, 113", 22, SUN);
}

pub(super) fn dialog(f: &mut Frame, app: &App, column: bool) {
    let board = app.page == Page::Board;
    let quiz = app.page == Page::Quiz;
    let skill = app.quiz.mode == crate::quiz::Mode::Skill;
    let p = f.colors;
    let w = if f.compact { 380 } else { 508 };
    let x = (f.w - w) / 2;
    let y = if f.compact { 14 } else { (f.h - 554) / 2 };
    f.ops.truncate(1);
    f.items.clear();
    if app.scan.backdrop {
        super::map_view::select_dialog(f, app, rect(x, y, w, 554));
        return;
    }
    let title = if quiz {
        if skill {
            "识别技能图标"
        } else {
            "识别科举题干"
        }
    } else if board {
        "识别慈心棋盘"
    } else if column {
        "识别整栏任务追踪"
    } else {
        "识别抓鬼坐标"
    };
    f.summary = format!("{title}。选择单次或连续识别。只在本机处理。");
    f.panel(rect(x, y, w, 554));
    let x = x + 18;
    let w = w - 36;
    f.heading(x, y + 16, w - 90, title);
    f.button(
        rect(x + w - 76, y + 10, 76, 42),
        Action::Stop,
        "返回",
        Style::Quiet,
    );
    let r = rect(x, y + 63, w, 153);
    f.fill(r, 10, NAVY);
    let mx = r.cx();
    if quiz {
        quiz_view::sample(f, r, skill);
    } else if board {
        let bx = mx - 56;
        let by = r.y + 21;
        f.fill(rect(bx, by, 112, 112), 0, 0x226e60);
        for n in 0..=8 {
            f.rule(bx + n * 14, by, bx + n * 14, by + 112, 1, 0x0c4943);
            f.rule(bx, by + n * 14, bx + 112, by + n * 14, 1, 0x0c4943);
        }
        for (col, row, light) in [(3, 3, true), (4, 4, true), (3, 4, false), (4, 3, false)] {
            f.circle(
                bx + col * 14 + 7,
                by + row * 14 + 7,
                5,
                if light { WHITE } else { 0x0d2226 },
            );
        }
        corners(f, rect(bx - 3, by - 3, 118, 118), 13, SUN);
        f.center(
            rect(x + 2, r.cy() - 16, w / 2 - 67, 32),
            "贴近外沿",
            14,
            MINT,
        );
        f.center(
            rect(mx + 65, r.cy() - 16, w / 2 - 67, 32),
            "框满 64 格",
            14,
            MINT,
        );
    } else if column {
        tracker_example(f, r);
    } else {
        f.center(
            rect(x, r.y + 12, w, 26),
            "只框一条任务，避开时间和其他坐标",
            14,
            MINT,
        );
        let b = rect(mx - 128, r.y + 52, 256, 52);
        f.fill(b, 3, 0x205254);
        corners(f, b, 14, SUN);
        f.text(
            b,
            "大唐境外（266，113）",
            20,
            Face::Bold,
            Align::Center,
            WHITE,
        );
        f.center(
            rect(x, r.bottom() - 36, w, 24),
            "数字、逗号和括号尽量保持完整",
            14,
            MINT,
        );
    }
    let intro = if quiz {
        if skill {
            [
                "紧贴图标四边框选，保留完整方形。",
                "不要框到题目和选项。相似图标请核对技能名。",
            ]
        } else {
            [
                "选中完整题干，换行一起框。请避开选项。",
                "识别结果会填入搜索框，可以手动改字。",
            ]
        }
    } else if board {
        [
            "识别黑白棋与宝箱，自动更新候选。",
            "无法判断回合时先按白棋，可用「校正」更改。",
        ]
    } else if column {
        [
            "一次框住右侧任务追踪栏，从标题到最后一条。",
            match app.ghost.kind {
                crate::ghost::Kind::Small => "地图和坐标可分行。大小鬼同时出现时优先读小鬼。",
                crate::ghost::Kind::King => "地图和坐标可分行。大小鬼同时出现时优先读鬼王。",
            },
        ]
    } else {
        [
            "识别 X、Y 后自动推算范围。",
            "请先选好地图和类型，识别后再核对。",
        ]
    };
    for (i, t) in intro.iter().enumerate() {
        f.left(
            rect(x + 1, y + 226 + 25 * i as i32, w - 2, 25),
            *t,
            15,
            if i == 0 { p.ink } else { p.muted },
        );
    }
    f.button(
        rect(x, y + 293, w, 46),
        Action::Pick(false),
        "单次识别",
        Style::Primary,
    );
    f.button(
        rect(x, y + 351, w, 46),
        Action::Pick(true),
        if column {
            "连续识别 · 极简悬浮窗"
        } else {
            "连续识别"
        },
        Style::Outline,
    );
    f.center(
        rect(x, y + 403, w, 29),
        if column {
            "自动置顶，移入可展开或停止，拖动地图可移动"
        } else {
            "连续模式约每 1.5 秒复查，两次一致后更新"
        },
        14,
        p.muted,
    );
    f.fill(rect(x, y + 443, w, 94), 9, p.sand);
    let lines = [
        "仅本地处理，不存图。识别中可随时停止。",
        "切换工具或手动改数据会停止连续识别。",
        "非官方工具，建议离线复盘，无法保证免封。",
    ];
    for (j, t) in lines.iter().enumerate() {
        f.left(
            rect(x + 12, y + 451 + j as i32 * 26, w - 24, 25),
            *t,
            14,
            p.gold,
        );
    }
}
