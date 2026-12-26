use super::*;
use crate::ghost::{Kind, MAPS, Plan, Point};
use crate::session::{App, Field, Ghost};
use Style::*;

pub(super) fn view(f: &mut Frame, app: &App, a: Rect, b: Rect) {
    let g = &app.ghost;
    let p = f.colors;
    f.panel(a);
    let x = a.x + 18;
    let w = a.w - 36;
    let y = a.y;
    f.heading(x, y + 14, 145, "任务线索");
    let example = rect(a.right() - 114, y + 8, 96, 44);
    f.right(
        example,
        if g.example {
            "示例数据"
        } else {
            "载入示例"
        },
        14,
        p.jade,
    );
    f.mark(example, Action::Example, "载入示例", g.example);
    for (i, (k, label)) in [(Kind::Small, "小鬼"), (Kind::King, "鬼王")]
        .into_iter()
        .enumerate()
    {
        f.button(
            rect(x + 72 * i as i32, y + 57, 66, 42),
            Action::Type(k),
            label,
            if g.kind == k { On } else { Quiet },
        );
    }
    let select = rect(x + 152, y + 57, w - 152, 42);
    f.outline(select, 8, 1, p.border, p.panel);
    f.strong(
        rect(select.x + 12, select.y, select.w - 50, 42),
        MAPS[g.map],
        15,
        p.ink,
    );
    let (ax, ay) = (select.right() - 21, select.cy());
    f.rule(ax - 5, ay - 2, ax, ay + 3, 2, p.muted);
    f.rule(ax, ay + 3, ax + 5, ay - 2, 2, p.muted);
    f.mark(
        select,
        Action::Maps,
        format!("切换地图，当前为{}", MAPS[g.map]),
        false,
    );
    f.strong(rect(x, y + 109, 140, 26), "任务坐标   X, Y", 15, p.ink);
    let bad = g.error.map(|e| e.0);
    let cue_error = bad == Some(Field::Clue);
    f.right(
        rect(x + 136, y + 109, w - 136, 26),
        if cue_error {
            "请填两项 0–999 的整数"
        } else {
            "逗号或空格分隔"
        },
        13,
        if cue_error { p.alert } else { p.muted },
    );
    f.field(
        rect(x, y + 140, w, 47),
        Field::Clue,
        g.get(Field::Clue),
        "例如 266,113",
        bad == Some(Field::Clue),
    );
    f.left(
        rect(x, y + 194, 180, 25),
        if bad == Some(Field::Limit) {
            "核对上限"
        } else if g.map == 0 {
            "地图右上限  ·  可留空"
        } else {
            "地图上限"
        },
        14,
        if bad == Some(Field::Limit) {
            p.alert
        } else {
            p.muted
        },
    );
    if g.map != 0 {
        let r = rect(x + 90, y + 190, 82, 31);
        f.right(r, "恢复默认", 13, p.jade);
        f.mark(r, Action::ResetCap, "恢复默认地图上限", false);
    }
    f.left(rect(x + 186, y + 194, w - 186, 25), "排序方式", 14, p.muted);
    f.field(
        rect(x, y + 222, 172, 42),
        Field::Limit,
        g.get(Field::Limit),
        "按地图默认值",
        bad == Some(Field::Limit),
    );
    f.button(
        rect(x + 186, y + 222, w - 186, 42),
        Action::Bias,
        if g.bias {
            "经验排序"
        } else {
            "仅看范围"
        },
        if g.bias { On } else { Outline },
    );
    f.button(
        rect(x, y + 278, 116, 42),
        Action::NewClue,
        "新坐标",
        Outline,
    );
    f.button(
        rect(x + 126, y + 278, w - 126, 42),
        Action::Compute,
        "推算范围",
        Primary,
    );
    let summary = if f.compact {
        let area = rect(10, b.bottom() + 12, 380, 202);
        f.panel(area);
        area
    } else {
        f.fill(rect(x, y + 337, w, 1), 0, p.line);
        rect(a.x, y + 340, a.w, 202)
    };
    review(f, g, summary);
    if g.map != 0 {
        map_view::panel(f, g, b, false);
        return;
    }
    f.panel(b);
    f.heading(b.x + 19, b.y + 14, 173, "通用坐标分区");
    f.button(
        rect(b.right() - 170, b.y + 9, 152, 38),
        Action::Maps,
        "选地图看范围",
        Outline,
    );
    if let Some(plan) = &g.plan {
        result(f, g, plan, b);
        if let Some((_, txt)) = g.error {
            f.summary.push_str(txt);
        } else if let Some(record) = g.recorded {
            f.summary.push_str(if record.in_first {
                "已记录，命中首区。"
            } else if record.in_range {
                "实际坐标在后续区域。"
            } else {
                "实际坐标超出范围。"
            });
        }
    } else {
        let msg = g.error.map_or("输入任务坐标后显示分区", |e| e.1);
        f.summary = msg.to_owned();
        let c = if g.error.is_some() { p.alert } else { p.jade };
        f.fill(rect(b.x + 20, b.y + 63, b.w - 40, 394), 12, p.sub);
        let (cx, cy) = (b.cx(), b.y + 205);
        for d in -2..=2 {
            f.rule(cx - 60, cy + 24 * d, cx + 60, cy + 24 * d, 1, p.grid);
            f.rule(cx + 24 * d, cy - 60, cx + 24 * d, cy + 60, 1, p.grid);
        }
        f.circle(cx, cy, 24, c);
        f.circle(cx, cy, 21, p.sub);
        f.circle(cx, cy, 6, c);
        f.text(
            rect(b.x + 20, cy + 78, b.w - 40, 34),
            msg,
            16,
            Face::Bold,
            Align::Center,
            c,
        );
        f.center(
            rect(b.x + 20, cy + 118, b.w - 40, 28),
            "示例  266,113    或    266 113",
            15,
            p.muted,
        );
        f.center(
            rect(b.x + 10, b.bottom() - 69, b.w - 20, 34),
            "可手动填写，或用右上角的屏幕识别",
            14,
            p.muted,
        );
    }
}

fn review(f: &mut Frame, g: &Ghost, a: Rect) {
    let p = f.colors;
    let x = a.x + 18;
    let y = a.y;
    let w = a.w - 36;
    f.strong(rect(x, y + 12, 150, 32), "实际坐标复核", 17, p.ink);
    f.right(
        rect(x + 135, y + 12, w - 135, 32),
        "选填  ·  仅保留本次记录",
        13,
        p.muted,
    );
    f.field(
        rect(x, y + 52, w - 105, 42),
        Field::Actual,
        g.get(Field::Actual),
        "实际坐标  X,Y",
        g.error.is_some_and(|e| e.0 == Field::Actual),
    );
    f.button(
        rect(x + w - 96, y + 52, 96, 42),
        Action::Record,
        "记一笔",
        if g.plan.is_some() { Outline } else { Disabled },
    );
    let (message, c) = if let Some((Field::Actual, e)) = g.error {
        (e, p.alert)
    } else if let Some(record) = g.recorded {
        if record.in_first {
            ("已记录，实际落点在首查区域内", p.jade)
        } else if record.in_range {
            ("已记录，实际落点在后续区域", p.gold)
        } else {
            ("已记录，实际落点超出范围，请核对", p.alert)
        }
    } else {
        ("可记录实际位置，核对是否落在首查区", p.muted)
    };
    f.left(rect(x, y + 102, w, 28), message, 14, c);
    let n = g.records.len();
    let known = g.records.iter().filter(|r| r.in_first).count();
    f.fill(rect(x, y + 141, w, 44), 8, p.sub);
    f.left(
        rect(x + 10, y + 141, w - 110, 44),
        format!("首区命中 {known}   /   已记 {n}"),
        14,
        p.ink,
    );
    let rm = rect(x + w - 98, y + 141, 96, 44);
    f.center(rm, "撤销上条", 14, if n > 0 { p.jade } else { p.dim });
    if n > 0 {
        f.mark(rm, Action::Remove, "撤销上条", false);
    }
}

pub(super) fn result(f: &mut Frame, g: &Ghost, plan: &Plan, b: Rect) {
    let p = f.colors;
    let x = b.x + 18;
    let y = b.y;
    let w = b.w - 36;
    let z = plan.zones[g.zone];
    let clue = plan.query.clue;
    let center = z.center();
    let direction = z.direction(clue);
    let n = plan.zones.len();
    let step = g.zone + 1;
    let lead = if step == 1 { "优先查" } else { "接着查" };
    let title = if direction == "附近" {
        if step == 1 {
            "先查附近".to_owned()
        } else {
            "接着查附近".to_owned()
        }
    } else {
        format!("{lead}{direction}")
    };
    f.summary = format!(
        "{title}，参考点 {center}。当前区 {}。经验范围 {}。",
        z.label(),
        plan.range.label()
    );
    f.fill(rect(x, y + 55, w, 91), 10, p.soft);
    let split = if f.compact { 138 } else { w / 2 - 15 };
    f.strong(rect(x + 14, y + 63, split - 15, 25), title, 15, p.jade);
    f.text(
        rect(x + 13, y + 89, split - 12, 46),
        center.to_string(),
        if f.compact { 23 } else { 32 },
        Face::Digits,
        Align::Left,
        p.jade,
    );
    f.fill(rect(x + split, y + 70, 1, 61), 0, p.border);
    f.left(
        rect(x + split + 15, y + 67, w - split - 20, 26),
        format!("第 {step} 区  /  共 {n} 区"),
        14,
        p.jade,
    );
    f.strong(
        rect(x + split + 15, y + 98, w - split - 20, 30),
        z.label(),
        if f.compact { 14 } else { 17 },
        p.ink,
    );
    let board = rect(x, y + 161, w, 239);
    chart(f, board, plan, g.zone, g.recorded.map(|r| r.actual));
    f.left(
        rect(x, y + 407, w, 25),
        format!("经验范围     {}", plan.range.label()),
        15,
        p.ink,
    );
    let prev = rect(x, y + 445, if f.compact { 84 } else { 104 }, 42);
    let next = rect(x + w - prev.w, y + 445, prev.w, 42);
    f.button(
        prev,
        Action::Zone(g.zone.saturating_sub(1)),
        "上一区",
        if step > 1 { Outline } else { Disabled },
    );
    f.button(
        next,
        Action::Zone(g.zone + 1),
        "下一区",
        if step < n { Primary } else { Disabled },
    );
    let desc = if !plan.range.contains(clue) {
        "提示在边界外".into()
    } else if plan.nearby >= 5 {
        format!("附近实录 {} 条", plan.nearby)
    } else {
        "可点分区查看".into()
    };
    f.center(
        rect(prev.right() + 3, prev.y, w - 2 * prev.w - 6, 42),
        desc,
        14,
        p.muted,
    );
    f.left(rect(x, y + 500, w, 26), plan.reason, 14, p.muted);
    if !f.compact {
        f.right(
            rect(x + w - 186, y + 500, 186, 26),
            "中心点仅供参考",
            13,
            p.muted,
        );
    }
}

pub(super) fn chart(f: &mut Frame, r: Rect, plan: &Plan, active: usize, actual: Option<Point>) {
    let p = f.colors;
    f.fill(r, 10, p.plot);
    let a = plan.range;
    let (nx, ny) = a.dimensions();
    let body = rect(r.x + 43, r.y + 40, r.w - 66, r.h - 72);
    let fx = |v: u16| body.x + ((i32::from(v) - i32::from(a.lo.x)) * body.w) / i32::from(nx);
    let fy = |v: u16| body.bottom() - ((i32::from(v) - i32::from(a.lo.y)) * body.h) / i32::from(ny);
    let pos = |pt: Point| ((fx(pt.x) + fx(pt.x + 1)) / 2, (fy(pt.y) + fy(pt.y + 1)) / 2);
    let zone_rect = |z: crate::ghost::Area| {
        let l = fx(z.lo.x);
        let t = fy(z.hi.y + 1);
        rect(l, t, fx(z.hi.x + 1) - l, fy(z.lo.y) - t)
    };
    let key_x = r.x + 18;
    f.circle(key_x, r.y + 18, 5, p.gold);
    f.left(
        rect(key_x + 12, r.y + 4, 135, 28),
        format!("提示 {}", plan.query.clue),
        13,
        p.muted,
    );
    let green = r.x + if f.compact { 140 } else { 172 };
    f.fill(rect(green, r.y + 13, 11, 11), 3, BUTTON);
    f.left(rect(green + 17, r.y + 4, 95, 28), "当前分区", 13, p.muted);
    if let Some(pt) = actual.filter(|pt| a.contains(*pt)) {
        f.right(
            rect(r.right() - 131, r.y + 4, 120, 28),
            format!("+ 实际 {pt}"),
            13,
            p.alert,
        );
    } else {
        f.right(
            rect(r.right() - 120, r.y + 4, 106, 28),
            "示意图  Y 向上",
            13,
            p.muted,
        );
    }
    f.fill(body, 0, p.sub);
    f.fill(zone_rect(plan.zones[active]), 0, p.band);
    for i in 1..10 {
        let x = body.x + body.w * i / 10;
        let y = body.y + body.h * i / 10;
        f.rule(x, body.y, x, body.bottom(), 1, p.grid);
        f.rule(body.x, y, body.right(), y, 1, p.grid);
    }
    for (i, &z) in plan.zones.iter().enumerate() {
        let b = zone_rect(z);
        for (x, y, xx, yy) in [
            (b.x, b.y, b.right(), b.y),
            (b.x, b.y, b.x, b.bottom()),
            (b.right(), b.y, b.right(), b.bottom()),
            (b.x, b.bottom(), b.right(), b.bottom()),
        ] {
            f.rule(x, y, xx, yy, 1, p.border);
        }
        f.mark(
            b,
            Action::Zone(i),
            format!("第 {} 区，中心点 {}", i + 1, z.center()),
            i == active,
        );
    }
    // 分区编号给出查看顺序，线段仅连接相邻步骤，不用于寻路。
    for pair in plan.zones.windows(2) {
        let (x, y) = pos(pair[0].center());
        let (u, v) = pos(pair[1].center());
        for i in (0..20).step_by(2) {
            let at = |a, b, i| a + (b - a) * i / 20;
            f.rule(
                at(x, u, i),
                at(y, v, i),
                at(x, u, i + 1),
                at(y, v, i + 1),
                1,
                p.jade,
            );
        }
    }
    let cur = zone_rect(plan.zones[active]);
    for (x, y, xx, yy) in [
        (cur.x, cur.y, cur.right(), cur.y),
        (cur.x, cur.y, cur.x, cur.bottom()),
        (cur.right(), cur.y, cur.right(), cur.bottom()),
        (cur.x, cur.bottom(), cur.right(), cur.bottom()),
    ] {
        f.rule(x, y, xx, yy, 2, p.jade);
    }
    for (i, z) in plan.zones.iter().enumerate() {
        let (x, y) = pos(z.center());
        let now = i == active;
        let radius = if now { 13 } else { 10 };
        f.circle(x, y, radius, if now { BUTTON } else { p.border });
        if !now {
            f.circle(x, y, radius - 1, p.panel);
        }
        f.text(
            rect(x - 12, y - 12, 24, 24),
            (i + 1).to_string(),
            if now { 15 } else { 13 },
            Face::Bold,
            Align::Center,
            if now { WHITE } else { p.ink },
        );
    }
    if a.contains(plan.query.clue) {
        let (x, y) = pos(plan.query.clue);
        let on_mark = plan.zones.iter().any(|z| {
            let (mx, my) = pos(z.center());
            x.abs_diff(mx) < 15 && y.abs_diff(my) < 15
        });
        if on_mark {
            // 用对称准星保留提示点的真实位置，避免把圆点错移至相邻格。
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                f.rule(
                    x + dx * 11,
                    y + dy * 11,
                    x + dx * 17,
                    y + dy * 17,
                    3,
                    p.gold,
                );
                f.rule(x + dx * 11, y + dy * 11, x + dx * 17, y + dy * 17, 1, SUN);
            }
        } else {
            f.circle(x, y, 6, p.gold);
            f.circle(x, y, 4, SUN);
        }
    }
    if let Some(point) = actual.filter(|pt| a.contains(*pt)) {
        let (x, y) = pos(point);
        f.rule(x - 7, y, x + 7, y, 3, p.alert);
        f.rule(x, y - 7, x, y + 7, 3, p.alert);
    }
    f.right(
        rect(r.x + 1, body.y - 10, 34, 20),
        a.hi.y.to_string(),
        12,
        p.muted,
    );
    if ny > 1 {
        f.right(
            rect(r.x + 1, body.bottom() - 10, 34, 20),
            a.lo.y.to_string(),
            12,
            p.muted,
        );
    }
    f.center(
        rect(body.x - 20, body.bottom() + 8, 40, 21),
        a.lo.x.to_string(),
        12,
        p.muted,
    );
    if nx > 1 {
        f.center(
            rect(body.right() - 20, body.bottom() + 8, 40, 21),
            a.hi.x.to_string(),
            12,
            p.muted,
        );
    }
    f.center(
        rect(body.cx() - 75, body.bottom() + 8, 150, 21),
        "X  向右",
        12,
        p.muted,
    );
}

pub(super) fn maps(f: &mut Frame, selected: usize) {
    let p = f.colors;
    f.ops.truncate(1);
    f.pointer_label = None;
    f.items.clear();
    f.summary = "选择地图".into();
    let (cols, rows) = if f.compact { (3, 8) } else { (4, 6) };
    let (cell_w, cell_h) = if f.compact { (119, 56) } else { (158, 58) };
    let width = cols * cell_w + 32;
    let height = rows * cell_h + 143;
    let box_r = rect(
        (f.w - width) / 2,
        if f.compact { 14 } else { (f.h - height) / 2 },
        width,
        height,
    );
    f.panel(box_r);
    f.heading(box_r.x + 19, box_r.y + 18, 188, "选择地图");
    f.button(
        rect(box_r.right() - 106, box_r.y + 13, 86, 40),
        Action::Maps,
        "返回",
        Outline,
    );
    for (i, &map) in MAPS.iter().enumerate() {
        let r = rect(
            box_r.x + 20 + (i as i32 % cols) * cell_w,
            box_r.y + 73 + (i as i32 / cols) * cell_h,
            cell_w - 8,
            cell_h - 8,
        );
        f.button(
            r,
            Action::PickMap(i),
            map,
            if selected == i { On } else { Quiet },
        );
    }
    f.center(
        rect(box_r.x + 8, box_r.bottom() - 56, width - 16, 34),
        "选择场景查看小地图，通用仅显示坐标分区",
        14,
        p.muted,
    );
}
