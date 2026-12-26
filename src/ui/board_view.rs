use super::*;
use crate::board::{Board, Side, Square};
use crate::engine::{Choice, Preference};
use crate::places::{Note, place};
use crate::session::{Game, Mode};
use Style::*;

const BOARD: Color = 0x155646;
const TILE: Color = 0x247260;
const ALT: Color = 0x226c5c;
const EDGE: Color = 0x0c463b;
const BLACK: Color = 0x12222d;

pub(super) fn view(f: &mut Frame, g: &Game, a: Rect, b: Rect, live: bool) {
    f.panel(a);
    f.panel(b);
    grid(f, g, a);
    let p = f.colors;
    let bx = b.x + 17;
    let by = b.y;
    let w = b.w - 34;
    let turn = g.pos.turn();
    let title = match g.mode {
        Mode::Preview => turn.map_or_else(|| "已终局".to_owned(), |s| format!("{}试算", s.name())),
        Mode::Edit => "校正棋面".to_owned(),
        Mode::Chests => format!("宝箱  {} / 3", g.pos.chests.count_ones()),
        Mode::Notes => "任务速记".to_owned(),
        Mode::Play => turn.map_or_else(|| g.pos.result(), |s| format!("{}回合", s.name())),
    };
    f.heading(bx, by + 14, 174, &title);
    let status = match g.mode {
        Mode::Preview => "尚未记谱".into(),
        Mode::Play if turn.is_some() => {
            if g.analysis.exact {
                "已推演至终局".into()
            } else {
                format!(
                    "{} 个落点   ·   {} 层推演",
                    g.choices.len(),
                    g.analysis.depth
                )
            }
        }
        Mode::Play => "双方无合法落点".into(),
        Mode::Edit => "手动摆子".into(),
        Mode::Chests => "仅可标记空格".into(),
        Mode::Notes => "本次窗口有效".into(),
    };
    f.right(rect(bx + 163, by + 14, w - 163, 30), status, 14, p.muted);
    let bw = (w + 6) / 5;
    for (i, (mode, label)) in [
        (Mode::Play, "记谱"),
        (Mode::Preview, "试算"),
        (Mode::Chests, "宝箱"),
        (Mode::Edit, "校正"),
        (Mode::Notes, "任务"),
    ]
    .into_iter()
    .enumerate()
    {
        f.button(
            rect(bx + i as i32 * bw, by + 57, bw - 6, 42),
            Action::Mode(mode),
            label,
            if mode == Mode::Preview && turn.is_none() {
                Disabled
            } else if g.mode == mode {
                On
            } else {
                Quiet
            },
        );
    }
    let r = rect(bx, by + 112, w, 420);
    match g.mode {
        Mode::Preview => preview(f, g, r),
        Mode::Play => play(f, g, r, live),
        Mode::Chests => chests(f, g, r),
        Mode::Edit => edit(f, g, r),
        Mode::Notes => notes(f, g, r),
    }
    if let Some(txt) = g.notice
        && g.mode == Mode::Play
    {
        f.ops.retain(
            |op| !matches!(op,Draw::Label(r,..) if r.x>=bx && r.cy()>=by+489 && r.cy()<by+535),
        );
        f.fill(rect(bx, by + 489, w, 46), 8, p.sand);
        f.center(rect(bx + 3, by + 489, w - 6, 46), txt, 14, p.gold);
    }
    f.summary = if let Some((_, c, after)) = g.trial() {
        format!(
            "试算 {}，翻 {} 子。{}。落子后白 {} 子，黑 {} 子。尚未记谱。",
            c.at,
            c.gain,
            c.reply_text(),
            after.count(Side::White),
            after.count(Side::Black)
        )
    } else if g.mode == Mode::Notes {
        g.inspect.map_or_else(
            || "任务速记。选择格子查看地点。".to_owned(),
            |s| format!("任务速记。{s} {}", site_text(g, s)),
        )
    } else {
        format!(
            "{title}，白 {} 子，黑 {} 子。{}",
            g.pos.board.count(Side::White),
            g.pos.board.count(Side::Black),
            g.notice.map(str::to_owned).unwrap_or_else(|| g
                .choices
                .first()
                .filter(|_| g.mode == Mode::Play)
                .map_or(String::new(), |c| format!(
                    "建议 {}。{}",
                    c.at,
                    c.reply_text()
                )))
        )
    };
    if let Some(msg) = g.notice
        && !f.summary.contains(msg)
    {
        f.summary.push_str(msg);
    }
}

pub(super) fn grid(f: &mut Frame, g: &Game, r: Rect) {
    let p = f.colors;
    let x = r.x + 16;
    let y = r.y;
    let trial = g.trial().filter(|_| !g.show_original);
    let shown = trial.map_or(g.pos.board, |v| v.2);
    f.heading(
        x,
        y + 12,
        130,
        if trial.is_some() {
            "试算后棋面"
        } else if g.show_original {
            "原始棋面"
        } else {
            "善恶棋盘"
        },
    );
    let counts = format!(
        "白 {}    黑 {}    空 {}",
        shown.count(Side::White),
        shown.count(Side::Black),
        shown.empty()
    );
    f.text(
        rect(x + 120, y + 12, r.w - 154, 30),
        counts,
        15,
        Face::Bold,
        Align::Right,
        p.ink,
    );
    let step = if f.compact { 42 } else { 48 };
    let left = r.cx() - 4 * step + 7;
    let top = y + if f.compact { 69 } else { 78 };
    let full = rect(left, top, 8 * step, 8 * step);
    f.fill(full.inset(-5), 10, EDGE);
    for i in 0..8 {
        f.text(
            rect(left + i * step, top - 31, step, 24),
            char::from(b'A' + i as u8).to_string(),
            14,
            Face::Bold,
            Align::Center,
            p.muted,
        );
        f.text(
            rect(left - 26, top + i * step, 20, step),
            (i + 1).to_string(),
            14,
            Face::Bold,
            Align::Center,
            p.muted,
        );
    }
    let legal = if g.mode == Mode::Play || g.mode == Mode::Chests || g.mode == Mode::Preview {
        g.pos.legal()
    } else {
        0
    };
    for i in 0..64 {
        let sq = Square::of(i).unwrap();
        let cell = rect(
            left + i32::from(sq.col()) * step,
            top + i32::from(sq.row()) * step,
            step,
            step,
        );
        let cx = cell.cx();
        let cy = cell.cy();
        let piece = shown.get(sq);
        let flipped =
            trial.is_some() && g.pos.board.get(sq).is_some() && g.pos.board.get(sq) != piece;
        let is_reply = trial.is_some_and(|v| v.1.reply == Some(sq));
        let rank = g.choices.iter().take(3).position(|m| m.at == sq);
        let playable = legal & sq.bit() != 0;
        let chest = g.pos.chests & sq.bit() != 0;
        let last = trial.is_none() && g.pos.last.is_some_and(|(_, s)| s == sq);
        let note = g.pos.notes[sq.index()];
        let selected = g.inspect == Some(sq) && g.mode != Mode::Play;
        let base = if (sq.col() + sq.row()) % 2 == 0 {
            TILE
        } else {
            ALT
        };
        let fill = if g.mode == Mode::Notes && note != Note::Unknown {
            0x12503f
        } else {
            base
        };
        f.fill(cell.inset(1), 1, fill);
        if g.mode == Mode::Notes {
            let label = if note == Note::Unknown {
                place(sq).map_or("·", |p| map_code(p.map))
            } else {
                note.short()
            };
            let col = if note == Note::Unknown { 0xe2eee9 } else { SUN };
            let font = if note == Note::Unknown { 14 } else { 20 };
            f.text(cell, label, font, Face::Bold, Align::Center, col);
        } else if let Some(side) = piece {
            let radius = step * 35 / 100;
            f.circle(cx, cy + 2, radius + 1, BOARD);
            if flipped {
                f.circle(cx, cy, radius + 3, SUN);
            }
            let (rim, middle, top) = match side {
                Side::White => (0xd6e2dc, 0xf4f5ee, WHITE),
                Side::Black => (0x081a23, BLACK, 0x283944),
            };
            f.circle(cx, cy, radius, rim);
            f.circle(cx, cy - 1, radius - 1, middle);
            f.circle(cx - 2, cy - 4, radius - 5, top);
            if last {
                f.circle(cx, cy, 5, 0xa97526);
                f.circle(cx, cy, 3, SUN);
            }
        } else {
            if is_reply {
                f.circle(cx, cy, 13, EDGE);
                f.text(cell, "应", 15, Face::Bold, Align::Center, SUN);
            } else if playable && g.mode == Mode::Preview {
                f.circle(cx, cy, 6, WHITE);
                f.circle(cx, cy, 4, base);
            }
            if playable && g.mode == Mode::Play {
                if let Some(n) = rank {
                    let (fill, ink) = if n == 0 {
                        (SUN, 0x4e330b)
                    } else {
                        (0xd4ede3, EDGE)
                    };
                    f.circle(cx, cy, if n == 0 { 15 } else { 12 }, fill);
                    f.text(
                        cell,
                        (n + 1).to_string(),
                        if n == 0 { 19 } else { 15 },
                        Face::Bold,
                        Align::Center,
                        ink,
                    );
                } else {
                    f.circle(cx, cy, 5, 0xd0e9df);
                    f.circle(cx, cy, 3, base);
                }
            }
            if chest {
                if g.mode == Mode::Chests {
                    chest_icon(f, cx, cy, 10);
                } else {
                    chest_icon(f, cell.right() - 9, cell.y + 8, 6);
                }
            } else if g.mode == Mode::Chests {
                f.circle(cx, cy, 2, 0x71a996);
            }
            if note != Note::Unknown && g.mode == Mode::Play {
                let tag = rect(cell.x + 1, cell.bottom() - 16, 16, 15);
                f.fill(tag, 2, EDGE);
                f.center(tag, note.short(), 12, WHITE);
            }
        }
        if selected {
            for (xa, ya, xb, yb) in [
                (cell.x, cell.y, cell.right(), cell.y),
                (cell.x, cell.y, cell.x, cell.bottom()),
                (cell.right(), cell.y, cell.right(), cell.bottom()),
                (cell.x, cell.bottom(), cell.right(), cell.bottom()),
            ] {
                f.rule(xa, ya, xb, yb, 2, SUN);
            }
        }
        let info = match piece {
            Some(s) => s.name(),
            None if playable => "可下",
            None => "空格",
        };
        let mut text = format!("{sq} {info}");
        if flipped {
            text.push_str("，将翻转");
        }
        if is_reply {
            text.push_str("，预计应手");
        }
        if let Some(id) = rank.filter(|_| g.mode == Mode::Play) {
            text.push_str(&format!("，第 {} 个候选", id + 1));
        }
        if chest {
            text.push_str("，宝箱");
        }
        if let Some(site) = place(sq) {
            text.push_str(&format!("，{}", site.label()));
        }
        if note != Note::Unknown {
            text.push_str(note.name());
        }
        f.mark(cell, Action::Cell(sq), text, selected);
    }
    let footer = r.bottom() - 54;
    let gaps = 8;
    let bw = (r.w - 32 - 2 * gaps) / 3;
    let commands = if g.mode == Mode::Preview {
        [
            ("上一候选", Action::TrialNext(false), g.choices.len() > 1),
            ("下一候选", Action::TrialNext(true), g.choices.len() > 1),
            (
                if g.show_original {
                    "看试算"
                } else {
                    "看原局"
                },
                Action::Compare,
                true,
            ),
        ]
    } else {
        [
            ("悔棋", Action::Undo, g.can_undo()),
            ("重做", Action::Redo, g.can_redo()),
            ("新局", Action::Restart, true),
        ]
    };
    for (idx, (label, action, on)) in commands.into_iter().enumerate() {
        f.button(
            rect(x + (bw + gaps) * idx as i32, footer, bw, 41),
            action,
            label,
            if on { Outline } else { Disabled },
        );
    }
    if !f.compact {
        let legend = match g.mode {
            Mode::Preview if g.show_original => "当前为原局，方框是准备试算的落点",
            Mode::Preview => "方框为试算点    金圈为翻子    应为预计应手",
            Mode::Play => "数字为前三选点    空圈可下    金点为上一步",
            Mode::Chests => "点空格标记宝箱，再点一次取消",
            Mode::Edit => "点格子摆棋，完成后回到记谱",
            Mode::Notes => "显示区域简称，标记后显示任务类型",
        };
        f.center(
            rect(x, full.bottom() + 5, r.w - 32, 25),
            legend,
            13,
            p.muted,
        );
    }
}

fn map_code(name: &str) -> &'static str {
    match name {
        "长寿村" => "长寿",
        "朱紫国" => "朱紫",
        "宝象国" => "宝象",
        "建邺城" => "建邺",
        "大唐国境" => "国境",
        "大唐境外" => "境外",
        "长寿郊外" => "郊外",
        "江南野外" => "野外",
        "西梁女国" => "西梁",
        "傲来国" => "傲来",
        "东海湾" => "东海",
        "花果山" => "花果",
        _ => "·",
    }
}

fn chest_icon(f: &mut Frame, x: i32, y: i32, r: i32) {
    f.outline(
        rect(x - r, y - r + 2, 2 * r, 2 * r - 3),
        3,
        1,
        0x73430f,
        SUN,
    );
    f.rule(x - r, y, x + r, y, 1, 0x73430f);
    f.fill(rect(x - 2, y - 1, 4, 4), 1, 0x714719);
}

fn play(f: &mut Frame, g: &Game, r: Rect, live: bool) {
    let p = f.colors;
    let w = r.w;
    let x = r.x;
    let y = r.y;
    let Some(side) = g.pos.turn() else {
        f.fill(rect(x, y + 14, w, 163), 12, p.soft);
        f.text(
            rect(x, y + 38, w, 56),
            g.pos.result(),
            28,
            Face::Bold,
            Align::Center,
            p.jade,
        );
        f.center(
            rect(x, y + 102, w, 35),
            "双方均无合法落点，本局结束",
            15,
            p.jade,
        );
        f.center(
            rect(x, y + 198, w, 33),
            "新局保留任务标记，清空棋盘与宝箱。",
            14,
            p.muted,
        );
        f.button(
            rect(x + 36, y + 258, w - 72, 48),
            Action::Restart,
            "开始新局",
            Primary,
        );
        return;
    };
    if side == Side::White {
        let width = (w + 6) / 3;
        for (i, (pref, label)) in [
            (Preference::Position, "棋力优先"),
            (Preference::Treasure, "宝箱优先"),
            (Preference::Travel, "插旗优先"),
        ]
        .into_iter()
        .enumerate()
        {
            f.button(
                rect(x + i as i32 * width, y, width - 6, 38),
                Action::Preference(pref),
                label,
                if g.prefer == pref { On } else { Quiet },
            );
        }
    } else {
        f.fill(rect(x, y, w, 38), 8, p.sand);
        let text = if live {
            "等待黑棋落子，请保持棋盘可见"
        } else {
            "黑棋落子后，识别棋盘或点格记谱"
        };
        f.center(rect(x, y, w, 38), text, 15, p.gold);
    }
    if let Some(&best) = g.choices.first() {
        let bg = rect(x, y + 50, w, 124);
        f.fill(bg, 12, p.soft);
        let label = if side == Side::White {
            "建议落点"
        } else {
            "可能应手"
        };
        f.strong(rect(x + 14, y + 59, 88, 26), label, 14, p.jade);
        f.text(
            rect(x + 12, y + 81, 83, 55),
            best.at.to_string(),
            36,
            Face::Digits,
            Align::Left,
            p.jade,
        );
        f.fill(rect(x + 94, y + 67, 1, 65), 0, p.border);
        f.strong(
            rect(x + 108, y + 61, w - 118, 31),
            site_text(g, best.at),
            if f.compact { 14 } else { 16 },
            p.ink,
        );
        f.left(
            rect(x + 108, y + 94, w - 117, 30),
            details(best, g.analysis.exact, side),
            14,
            p.jade,
        );
        f.left(rect(x + 14, y + 135, w - 27, 29), why(best, g), 14, p.jade);
        f.mark(
            bg,
            Action::Cell(best.at),
            format!("记录{label} {}", best.at),
            false,
        );
        f.strong(rect(x, y + 183, 135, 32), "其他候选", 15, p.ink);
        f.right(
            rect(x + 125, y + 183, w - 125, 32),
            if live {
                "点格或候选会停止识别"
            } else {
                "点候选可直接记谱"
            },
            13,
            p.muted,
        );
        for (i, &c) in g.choices.iter().skip(1).take(2).enumerate() {
            let row = rect(x, y + 220 + i as i32 * 54, w, 48);
            f.fill(row, 8, p.sub);
            f.text(
                rect(x + 9, row.y, 41, row.h),
                c.at.to_string(),
                19,
                Face::Digits,
                Align::Left,
                p.ink,
            );
            f.left(
                rect(x + 55, row.y, w - 156, row.h),
                site_text(g, c.at),
                if f.compact { 13 } else { 14 },
                p.ink,
            );
            let end = if g.analysis.exact {
                margin(c)
            } else {
                format!("翻 {} 子", c.gain)
            };
            f.right(rect(x + w - 99, row.y, 87, row.h), end, 14, p.jade);
            f.mark(
                row,
                Action::Cell(c.at),
                format!("记录 {}，{}", c.at, site_text(g, c.at)),
                false,
            );
        }
        if g.choices.len() == 1 {
            f.left(
                rect(x, y + 222, w, 42),
                "本手只有一个合法落点。",
                14,
                p.muted,
            );
        }
    }
    f.fill(rect(x, y + 334, w, 1), 0, p.line);
    let text = if g.pos.skipped() {
        format!("{}无合法落点，{}继续", g.pos.expected.name(), side.name())
    } else if let Some((s, last)) = g.pos.last {
        format!("上手 {} {}    {}", s.name(), last, site_text(g, last))
    } else if live {
        "棋面变化后自动更新，请核对当前轮次".to_owned()
    } else if g.pos.board == Board::opening() && side == Side::White {
        "白棋先行，点数字或空圈记录一步".to_owned()
    } else {
        "请核对轮次，可在「校正」中更改".to_owned()
    };
    f.left(rect(x, y + 345, w, 29), text, 14, p.ink);
    let detail = if side == Side::Black {
        "推演按强防守计算，实际落点可能不同"
    } else if g.prefer == Preference::Treasure && g.pos.chests == 0 {
        "先在「宝箱」中标记空格，再按偏好排序"
    } else if f.compact {
        "数字为前三选点，金点为上一步"
    } else {
        "切到「试算」可比较其他落点，再决定是否记谱"
    };
    f.left(rect(x, y + 379, w, 33), detail, 14, p.muted);
}

fn margin(c: Choice) -> String {
    let m = c.exact_margin();
    if m == 0 {
        "终局和棋".into()
    } else {
        format!("终局 {m:+} 子")
    }
}

fn details(c: Choice, exact: bool, side: Side) -> String {
    let prediction = match c.reply {
        Some(at) if side == Side::White => format!("预计黑棋 {at}"),
        Some(_) => format!("白棋可下 {} 处", c.replies),
        None => c.reply_text(),
    };
    if exact {
        format!("{}  ·  {}", margin(c), prediction)
    } else {
        format!("翻 {} 子   ·   {}", c.gain, prediction)
    }
}

fn why(c: Choice, g: &Game) -> String {
    let mut parts = vec![];
    if c.at.bit() & g.pos.chests != 0 {
        parts.push("宝箱");
    }
    if place(c.at).is_some_and(|p| p.flag()) {
        parts.push("可插旗");
    }
    parts.push(c.reason(g.pos.board));
    parts.join(" · ")
}

fn site_text(g: &Game, s: Square) -> String {
    let mut text = place(s).map_or_else(|| "中心格".into(), |p| p.label());
    let note = g.pos.notes[s.index()];
    if note != Note::Unknown {
        text.push_str("  ");
        text.push_str(note.name());
    }
    text
}

fn selected(f: &mut Frame, g: &Game, r: Rect) {
    let p = f.colors;
    f.fill(r, 10, p.sub);
    if let Some(msg) = g.notice {
        f.fill(r, 10, p.sand);
        f.center(r, msg, 14, p.gold);
    } else if let Some(sq) = g.inspect {
        f.strong(
            rect(r.x + 12, r.y + 9, r.w - 24, 27),
            format!("{sq}    {}", site_text(g, sq)),
            15,
            p.ink,
        );
        let note = if g.pos.chests & sq.bit() != 0 {
            "已标记宝箱"
        } else if place(sq).is_some_and(|place| place.flag()) {
            "该场景可插旗"
        } else {
            "地点为近似值，以实际任务为准"
        };
        f.left(rect(r.x + 12, r.y + 38, r.w - 24, 26), note, 14, p.muted);
    } else {
        f.center(
            r,
            match g.mode {
                Mode::Chests => "点空格标记，地点将在这里显示",
                Mode::Edit => "校正后可在此处核对格子",
                _ => "点格子查看地点",
            },
            14,
            p.muted,
        );
    }
}

fn pair_actions(f: &mut Frame, r: Rect, label: &str) {
    let w = (r.w - 10) / 2;
    f.button(rect(r.x, r.y + 367, w, 46), Action::Clear, label, Outline);
    f.button(
        rect(r.right() - w, r.y + 367, w, 46),
        Action::Mode(Mode::Play),
        "返回记谱",
        Primary,
    );
}

fn chests(f: &mut Frame, g: &Game, r: Rect) {
    let p = f.colors;
    let x = r.x;
    let y = r.y;
    let w = r.w;
    f.strong(rect(x, y + 1, w, 32), "点空格添加或取消宝箱", 16, p.ink);
    f.left(
        rect(x, y + 32, w, 32),
        "宝箱只影响推荐顺序，不会改变合法落点。",
        14,
        p.muted,
    );
    for (i, at) in crate::board::squares(g.pos.chests).enumerate() {
        let row = rect(x, y + 74 + i as i32 * 54, w, 46);
        f.fill(row, 8, p.sand);
        chest_icon(f, x + 22, row.cy(), 10);
        f.strong(
            rect(x + 44, row.y, w - 116, row.h),
            format!("{at}   {}", site_text(g, at)),
            14,
            p.gold,
        );
        f.right(rect(row.right() - 72, row.y, 57, row.h), "取消", 14, p.gold);
        f.mark(row, Action::Cell(at), format!("取消 {at} 的宝箱"), false);
    }
    if g.pos.chests == 0 {
        f.fill(rect(x, y + 75, w, 145), 10, p.soft);
        chest_icon(f, r.cx(), y + 126, 18);
        f.center(rect(x, y + 156, w, 31), "可选标记，最多三个", 15, p.jade);
    }
    selected(f, g, rect(x, y + 259, w, 76));
    pair_actions(f, r, "清空宝箱");
}

fn edit(f: &mut Frame, g: &Game, r: Rect) {
    let p = f.colors;
    let x = r.x;
    let y = r.y;
    let w = r.w;
    f.strong(rect(x, y + 6, w, 30), "选择棋子，再点格子", 16, p.ink);
    let step = (w + 6) / 3;
    for (i, (kind, label)) in [
        (Some(Side::White), "摆白棋"),
        (Some(Side::Black), "摆黑棋"),
        (None, "擦除"),
    ]
    .into_iter()
    .enumerate()
    {
        f.button(
            rect(x + i as i32 * step, y + 49, step - 6, 46),
            Action::Paint(kind),
            label,
            if g.paint == kind { On } else { Outline },
        );
    }
    f.strong(rect(x, y + 120, w, 30), "下一手轮到", 16, p.ink);
    let bw = (w - 8) / 2;
    for (i, side) in [Side::White, Side::Black].into_iter().enumerate() {
        f.button(
            rect(x + (bw + 8) * i as i32, y + 162, bw, 44),
            Action::Turn(side),
            side.name(),
            if g.pos.expected == side { On } else { Outline },
        );
    }
    selected(f, g, rect(x, y + 230, w, 76));
    let msg = if g.pos.board == Board::default() {
        "空棋盘需先摆出双方棋子"
    } else if g.pos.turn().is_none() {
        "当前双方均无棋可下，请核对棋面"
    } else if g.pos.skipped() {
        "所选一方无棋可下，记谱时自动停手"
    } else {
        "校正只改所点的一格，可逐步撤销"
    };
    f.left(rect(x, y + 317, w, 32), msg, 14, p.muted);
    pair_actions(f, r, "清空棋盘");
}

fn notes(f: &mut Frame, g: &Game, r: Rect) {
    let p = f.colors;
    let x = r.x;
    let y = r.y;
    let w = r.w;
    f.strong(
        rect(x, y + 5, w, 29),
        if g.note == Note::Unknown {
            "点棋格查地点"
        } else {
            "点棋格标记任务"
        },
        16,
        p.ink,
    );
    f.left(
        rect(x, y + 39, w, 29),
        "选任务类型可标记，同类同格再点可取消。",
        14,
        p.muted,
    );
    let step = (w + 6) / 3;
    for (i, n) in Note::ALL.into_iter().enumerate() {
        let r = rect(
            x + (i % 3) as i32 * step,
            y + 84 + (i / 3) as i32 * 54,
            step - 6,
            46,
        );
        f.button(
            r,
            Action::Note(n),
            if n == Note::Unknown {
                "查地点"
            } else {
                n.name()
            },
            if g.note == n { On } else { Outline },
        );
    }
    selected(f, g, rect(x, y + 207, w, 76));
    f.left(
        rect(x, y + 292, w, 30),
        "地点相对固定，任务种类可能变化。",
        14,
        p.muted,
    );
    f.left(
        rect(x, y + 321, w, 30),
        "新局保留个人标记，关窗后清空。",
        14,
        p.muted,
    );
    pair_actions(f, r, "清空标记");
}

fn preview(f: &mut Frame, g: &Game, r: Rect) {
    let p = f.colors;
    let (x, y, w) = (r.x, r.y, r.w);
    let Some((index, c, after)) = g.trial() else {
        f.center(rect(x, y + 60, w, 48), "当前棋局没有合法落点", 16, p.ink);
        f.button(
            rect(x, y + 140, w, 44),
            Action::Mode(Mode::Play),
            "返回记谱",
            Primary,
        );
        return;
    };
    f.fill(rect(x, y, w, 105), 10, p.soft);
    f.text(
        rect(x + 12, y + 11, 76, 52),
        c.at.to_string(),
        36,
        Face::Digits,
        Align::Left,
        p.jade,
    );
    f.strong(
        rect(x + 94, y + 11, w - 101, 32),
        site_text(g, c.at),
        15,
        p.ink,
    );
    f.left(
        rect(x + 94, y + 43, w - 103, 32),
        format!(
            "候选 {} / {}     翻 {} 子",
            index + 1,
            g.choices.len(),
            c.gain
        ),
        14,
        p.jade,
    );
    f.left(rect(x + 13, y + 70, w - 26, 27), why(c, g), 14, p.jade);
    let other = g.pos.turn().unwrap().other();
    let response = if let Some(s) = c.reply {
        format!("{}可能下在 {s}", other.name())
    } else if c.ends {
        "双方都无法再落子".to_owned()
    } else {
        format!("{}停手，己方继续", other.name())
    };
    f.strong(rect(x, y + 120, w, 31), response, 18, p.ink);
    let corners = after.legal(other) & crate::board::CORNERS;
    let risk = if corners == 0 {
        "下一手无角可占".to_owned()
    } else {
        let names = crate::board::squares(corners)
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .join("、");
        format!("可占角 {names}")
    };
    let outcome = if c.ends {
        g.pos
            .turn()
            .map(|side| format!("{}净胜子数 {:+}", side.name(), after.diff(side)))
            .unwrap_or_default()
    } else if c.replies == 0 {
        "对方已无合法落点".to_owned()
    } else {
        format!("对方有 {} 个落点，{}", c.replies, risk)
    };
    f.left(
        rect(x, y + 158, w, 31),
        outcome,
        15,
        if corners == 0 { p.muted } else { p.alert },
    );
    let score = if g.analysis.exact {
        format!("双方最优应对时，本手{}", margin(c))
    } else {
        format!(
            "落子后白 {} 子，黑 {} 子。应手为棋力推演。",
            after.count(Side::White),
            after.count(Side::Black)
        )
    };
    f.left(rect(x, y + 193, w, 30), score, 14, p.muted);
    f.fill(rect(x, y + 239, w, 1), 0, p.line);
    f.left(
        rect(x, y + 254, w, 30),
        "方框是试算点，金圈表示将翻转的棋子。",
        14,
        p.ink,
    );
    f.left(
        rect(x, y + 285, w, 29),
        "「应」是预计应手。点其他空圈比较走法。",
        14,
        p.ink,
    );
    if let Some(msg) = g.notice {
        f.left(rect(x, y + 318, w, 29), msg, 14, p.alert);
    }
    let bw = (w - 10) / 2;
    f.button(
        rect(x, y + 367, bw, 46),
        Action::Mode(Mode::Play),
        "放弃试算",
        Outline,
    );
    f.button(
        rect(r.right() - bw, y + 367, bw, 46),
        Action::AcceptTrial,
        "确认记谱",
        Primary,
    );
}
