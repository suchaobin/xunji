use super::{board_view, ghost_view, *};
use crate::session::{App, Page};

/// 设计坐标独立于显示器 DPI。小屏使用同一控件组成的单列布局。
pub fn layout(app: &App, compact: bool) -> Frame {
    compose(app, compact, app.page == Page::Quiz)
}
pub(super) fn compose(app: &App, compact: bool, native: bool) -> Frame {
    let compact = compact && app.page != Page::Quiz;
    let (w, h) = if compact {
        (
            400,
            match app.page {
                Page::Ghost => 1260,
                Page::Board => 1196,
                Page::Help | Page::Quiz => 1252,
            },
        )
    } else {
        (944, 676)
    };
    let offset = if compact && !app.scan.note.is_empty() {
        42
    } else {
        0
    };
    let h = h + offset;
    let mut f = Frame::new(w, h, app.dark, compact);
    if app.scan.dialog() {
        scan_view::dialog(&mut f, app, false);
        return f;
    }
    header(&mut f, app, native);
    let (a, b) = if compact {
        let height = match app.page {
            Page::Ghost => 330,
            Page::Board => 476,
            Page::Help | Page::Quiz => 548,
        };
        (
            rect(10, 112 + offset, 380, height),
            rect(10, 124 + height + offset, 380, 548),
        )
    } else {
        let left = match app.page {
            Page::Ghost => 368,
            Page::Board => 458,
            Page::Help => 446,
            Page::Quiz => 466,
        };
        (
            rect(18, 90, left, 548),
            rect(34 + left, 90, 892 - left, 548),
        )
    };
    if app.page == Page::Ghost && app.ghost.enlarged && app.ghost.map != 0 && !compact {
        map_view::panel(&mut f, &app.ghost, rect(18, 90, 908, 548), true);
    } else {
        match app.page {
            Page::Ghost => ghost_view::view(&mut f, app, a, b),
            Page::Board => {
                board_view::view(&mut f, &app.game, a, b, app.scan.running() && app.scan.live)
            }
            Page::Help => help(&mut f, a, b, native),
            Page::Quiz => quiz_view::view(&mut f, app, a, b),
        }
    }
    let p = f.colors;
    if compact {
        f.center(
            rect(6, h - 34, w - 12, 26),
            "仅供离线复盘   ·   非官方工具，无法保证免封",
            13,
            p.muted,
        );
    } else {
        if app.scan.note.is_empty() {
            f.left(
                rect(22, h - 37, 430, 34),
                "识别默认关闭    /    本次记录随窗口关闭清空",
                13,
                p.muted,
            );
        }
        f.right(
            rect(w - 460, h - 37, 438, 34),
            concat!(
                "非官方工具，无法保证免封    ·    v",
                env!("CARGO_PKG_VERSION_MAJOR"),
                ".",
                env!("CARGO_PKG_VERSION_MINOR")
            ),
            13,
            p.muted,
        );
    }
    scan_view::notice(&mut f, app);
    if app.maps_open {
        ghost_view::maps(&mut f, app.ghost.map);
    }
    f
}

fn header(f: &mut Frame, app: &App, native: bool) {
    let w = f.w;
    let h = if f.compact { 100 } else { 72 };
    f.fill(rect(0, 0, w, h), 0, NAVY);
    let (mx, my) = if f.compact { (28, 25) } else { (42, 36) };
    // 原创罗盘，标记和配色在窗口、图表与图标中保持一致。
    f.circle(mx, my, 18, MINT);
    f.circle(mx, my, 16, NAVY);
    for (dx, dy) in [(-20, 0), (20, 0), (0, -20), (0, 20)] {
        f.rule(
            mx + dx * 7 / 10,
            my + dy * 7 / 10,
            mx + dx,
            my + dy,
            2,
            MINT,
        );
    }
    f.rule(mx - 7, my + 9, mx + 3, my - 9, 3, WHITE);
    f.rule(mx + 3, my - 9, mx + 7, my + 5, 3, WHITE);
    f.circle(mx + 4, my - 10, 4, SUN);
    f.text(
        rect(mx + 27, my - 21, 72, 42),
        "寻迹",
        29,
        Face::Title,
        Align::Left,
        WHITE,
    );
    if !f.compact {
        f.rule(153, 20, 153, 52, 1, 0x41636a);
        // 远山线描。
        let mut prev = (570, 68);
        for (x, y) in [
            (612, 52),
            (632, 59),
            (665, 41),
            (686, 50),
            (720, 32),
            (748, 46),
            (788, 38),
            (823, 51),
            (865, 34),
            (890, 45),
            (944, 23),
        ] {
            f.rule(prev.0, prev.1, x, y, 1, 0x27515a);
            prev = (x, y);
        }
        f.circle(686, 18, 6, 0x31555a);
    }
    let (nav_x, nav_y, tw) = if f.compact {
        (5, 50, 130)
    } else if native {
        (166, 11, 116)
    } else {
        (178, 11, 122)
    };
    for (i, (page, title)) in [
        (Page::Ghost, "抓鬼预判"),
        (Page::Board, "慈心渡鬼"),
        (Page::Quiz, "答题知识库"),
        (Page::Help, "使用说明"),
    ]
    .into_iter()
    .filter(|&(page, _)| native || page != Page::Quiz)
    .enumerate()
    {
        let r = rect(nav_x + i as i32 * tw, nav_y, tw, 48);
        let on = page == app.page;
        let col = if on { WHITE } else { 0xc7dadc };
        let (x, y) = (r.x + if native { 15 } else { 19 }, r.cy());
        match page {
            Page::Ghost => {
                f.circle(x, y, 8, col);
                f.circle(x, y, 6, NAVY);
                f.circle(x, y, 2, col);
                for (dx, dy) in [(10, 0), (-10, 0), (0, 10), (0, -10)] {
                    f.rule(x + dx, y + dy, x + dx / 2, y + dy / 2, 2, col);
                }
            }
            Page::Board => {
                f.outline(rect(x - 9, y - 9, 18, 18), 3, 1, col, NAVY);
                f.circle(x - 3, y - 3, 3, col);
                f.circle(x + 3, y + 3, 3, col);
            }
            Page::Quiz => {
                for d in [-1, 1] {
                    f.rule(x, y - 6, x + 9 * d, y - 8, 2, col);
                    f.rule(x + 9 * d, y - 8, x + 9 * d, y + 6, 2, col);
                    f.rule(x + 9 * d, y + 6, x, y + 8, 2, col);
                }
                f.rule(x, y - 6, x, y + 8, 2, col);
            }
            Page::Help => {
                f.circle(x, y, 9, col);
                f.circle(x, y, 7, NAVY);
                f.circle(x, y - 4, 1, col);
                f.rule(x, y - 1, x, y + 5, 2, col);
            }
        }
        f.text(
            if native {
                rect(r.x + 29, r.y, r.w - 31, r.h)
            } else {
                rect(r.x + 36, r.y, r.w - 38, r.h)
            },
            title,
            16,
            if on { Face::Bold } else { Face::Normal },
            Align::Left,
            col,
        );
        if on {
            f.fill(rect(r.x + 7, h - 4, r.w - 20, 4), 2, SUN);
        }
        f.mark(r, Action::Page(page), title, on);
    }
    scan_view::control(f, app, my);
    let r = rect(w - 64, my - 22, 52, 44);
    let (x, y) = (r.cx(), r.cy());
    if app.dark {
        f.circle(x, y, 5, SUN);
        for (dx, dy) in [
            (0, 11),
            (8, 8),
            (11, 0),
            (8, -8),
            (0, -11),
            (-8, -8),
            (-11, 0),
            (-8, 8),
        ] {
            f.rule(x + dx * 2 / 3, y + dy * 2 / 3, x + dx, y + dy, 2, SUN);
        }
    } else {
        f.circle(x, y, 10, WHITE);
        f.circle(x + 4, y - 4, 9, NAVY);
        f.circle(x + 7, y - 6, 2, SUN);
    }
    f.mark(
        r,
        Action::Theme,
        if app.dark {
            "切换浅色"
        } else {
            "切换深色"
        },
        app.dark,
    );
}

fn help(f: &mut Frame, a: Rect, b: Rect, native: bool) {
    let p = f.colors;
    f.summary = "寻迹使用说明。仅供离线练习和复盘。".into();
    for (r, title, sections) in [
        (
            a,
            "抓鬼预判",
            [
                (
                    "01   填线索",
                    [
                        "Windows 可框任务追踪整栏，网页版框坐标。",
                        "也可填 266,113 或 266 113，回车重算。",
                        if native {
                            "连续识别后自动显示置顶悬浮窗。"
                        } else {
                            "每张图预填上限，可修改或恢复默认值。"
                        },
                    ],
                ),
                (
                    "02   看小地图",
                    [
                        "红框为横纵各 ±50 的范围，金点是提示。",
                        "绿点为分区中心，鼠标指向地图看坐标。",
                        if native {
                            "拖动悬浮窗，移入可展开或停止识别。"
                        } else {
                            "「换底图」可框选自有截图，关窗即清除。"
                        },
                    ],
                ),
                (
                    "03   用实际结果复核",
                    [
                        "同地图同类型、提示点相距不超过 60 的",
                        "有效记录至少 5 条，且某轴至少 75% 同向",
                        "才调整该轴的顺序。通用地图不做调整。",
                    ],
                ),
            ],
        ),
        (
            b,
            "慈心渡鬼",
            [
                (
                    "01   手动记谱",
                    [
                        "框选棋盘或点击合法格。白棋为我方。",
                        "试算可预览翻子和应手，确认后才记谱。",
                        "黑棋以实际落点为准，可悔棋或校正。",
                    ],
                ),
                (
                    "02   看建议",
                    [
                        "棋力按局面排序。宝箱与插旗偏好可改变",
                        "白棋的排序。残局算到底时优先保胜负。",
                        "任务坐标是参考值，任务类型请自己标记。",
                    ],
                ),
                (
                    "03   复盘与速记",
                    [
                        "双方无棋可下时终局。新局保留任务标记。",
                        "射箭若每次可射 1 或 2，最后射中者胜，",
                        "就优先给对方留下 3 的倍数个靶子。",
                    ],
                ),
            ],
        ),
    ] {
        f.panel(r);
        let x = r.x + 20;
        f.heading(x, r.y + 15, r.w - 40, title);
        for (i, (heading, lines)) in sections.into_iter().enumerate() {
            let y = r.y + 62 + i as i32 * 135;
            f.strong(rect(x, y, r.w - 40, 28), heading, 16, p.jade);
            for (j, line) in lines.into_iter().enumerate() {
                f.left(
                    rect(x, y + 32 + j as i32 * 26, r.w - 40, 26),
                    line,
                    15,
                    p.ink,
                );
            }
            if i < 2 {
                f.fill(rect(x, y + 120, r.w - 40, 1), 0, p.line);
            }
        }
        let tip = if r == a {
            [
                "范围和方向来自玩家经验，无法得知真坐标。",
                "点「经验排序」可切换到「仅看范围」。",
            ]
        } else {
            [
                "非官方工具，不保证免封。",
                "建议退出游戏后再练习，以官方规则为准。",
            ]
        };
        let strip = rect(r.x + 14, r.bottom() - 81, r.w - 28, 66);
        f.fill(strip, 9, if r == a { p.soft } else { p.sand });
        for (i, t) in tip.into_iter().enumerate() {
            f.left(
                rect(x + 6, strip.y + 7 + 26 * i as i32, r.w - 52, 26),
                t,
                14,
                if r == a { p.jade } else { p.gold },
            );
        }
    }
}
