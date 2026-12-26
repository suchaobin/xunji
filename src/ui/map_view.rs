//! 地图标注只绘在寻迹自己的画布上。红框始终对应估算范围，近景不会修改估算。
use super::*;
use crate::{
    atlas::{Backdrop, MapMode, Panel, intersect},
    ghost::{Area, MAPS, Plan, suggested_cap},
    session::Ghost,
};
use Style::*;

const RED: Color = 0xf63236;
const JADE: Color = 0x007463;
const DOT: Color = 0xffdc31;
const SHADOW: Color = 0x2a171a;

fn border(f: &mut Frame, r: Rect, width: i32, color: Color) {
    let (l, t, h, b) = (r.x, r.y, r.right(), r.bottom());
    for (x, y, a, c) in [(l, t, h, t), (h, t, h, b), (h, b, l, b), (l, b, l, t)] {
        f.rule(x, y, a, c, width, color);
    }
}
fn tag(f: &mut Frame, r: Rect, is_actual: bool) {
    let (x, y) = (r.cx(), r.cy());
    if is_actual {
        for (w, c) in [(6, 0x501953), (3, 0xffcaff)] {
            f.rule(x - 7, y, x + 7, y, w, c);
            f.rule(x, y - 7, x, y + 7, w, c);
        }
    } else {
        f.circle(x, y, 6, 0x3d281c);
        f.circle(x, y, 4, DOT);
    }
}
fn wash(f: &mut Frame, r: Rect, c: Color, alpha: u8) {
    if r.w > 0 && r.h > 0 {
        f.ops.push(Draw::Shade(r, c, alpha));
    }
}

fn darken_outside(f: &mut Frame, full: Rect, a: Rect) {
    for r in [
        rect(full.x, full.y, full.w, a.y - full.y),
        rect(full.x, a.bottom(), full.w, full.bottom() - a.bottom()),
        rect(full.x, a.y, a.x - full.x, a.h),
        rect(a.right(), a.y, full.right() - a.right(), a.h),
    ] {
        wash(f, r, 0x081523, 44);
    }
}

/// Only draw the true outer edges. A zoom crop crossing the range should
/// not acquire false red borders at the edge of the viewport.
fn range_box(f: &mut Frame, full: Rect, range: Rect) {
    let Some(v) = intersect(range, full) else {
        return;
    };
    darken_outside(f, full, v);
    let (l, t, r, b) = (v.x, v.y, v.right(), v.bottom());
    for (thickness, c) in [(6, SHADOW), (5, 0xfff4e3), (3, RED)] {
        for (show, x, y, xx, yy) in [
            (range.x >= full.x, l, t, l, b),
            (range.y >= full.y, l, t, r, t),
            (range.right() <= full.right(), r, t, r, b),
            (range.bottom() <= full.bottom(), l, b, r, b),
        ] {
            if show {
                f.rule(x, y, xx, yy, thickness, c);
            }
        }
    }
}

// 根据当前视口选择刻度。底色没有坐标信息，修改上限和缩放后
// 重新投影所有刻度，使其始终与红框、鼠标读数使用相同的坐标系。
fn draw_backdrop(f: &mut Frame, layer: &Panel) {
    f.ops.push(Draw::Map(layer.clone()));
    if layer.photo.custom() {
        return;
    }
    let d = layer.dest;
    let Some(mid) = layer.point_at(f64::from(d.cx()), f64::from(d.cy())) else {
        return;
    };
    let spacing = |max: u16, pixels: i32, crop: i32, full: i32, gap: i32| {
        let shown = (f64::from(max) + 1.) * f64::from(crop) / f64::from(full);
        let required = shown * f64::from(gap) / f64::from(pixels);
        [
            1, 2, 5, 10, 20, 25, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000, 50000,
        ]
        .into_iter()
        .find(|&step| f64::from(step) >= required)
        .unwrap_or(u16::MAX)
    };
    let dx = spacing(layer.cap.x, d.w, layer.src.w, layer.photo.content.w, 54);
    let dy = spacing(layer.cap.y, d.h, layer.src.h, layer.photo.content.h, 36);
    let grid = 0x467078;
    let ink = 0xc6e7e2;
    let mut ticks = Vec::new();
    for value in (0..=layer.cap.x).step_by(usize::from(dx)) {
        if let Some((x, _)) = layer.position(crate::ghost::Point::new(value, mid.y)) {
            f.rule(x, d.y, x, d.bottom() - 1, 1, grid);
            if x >= d.x + 44 && x + 21 < d.right() && d.h >= 40 {
                ticks.push((rect(x - 21, d.bottom() - 21, 42, 19), value));
            }
        }
    }
    for value in (0..=layer.cap.y).step_by(usize::from(dy)) {
        if let Some((_, y)) = layer.position(crate::ghost::Point::new(mid.x, value)) {
            f.rule(d.x, y, d.right() - 1, y, 1, grid);
            if y >= d.y + 11 && y + 26 < d.bottom() && d.w >= 60 {
                ticks.push((rect(d.x + 3, y - 9, 42, 19), value));
            }
        }
    }
    for (r, value) in ticks {
        f.text(r, value.to_string(), 12, Face::Digits, Align::Center, ink);
    }
}

/// The floating view never inherits the main view's grid, magnification or
/// selected zone. Only the task point and the entire estimate belong here.
pub(super) fn floating_terrain(f: &mut Frame, g: &Ghost, room: Rect, photo: Backdrop, plan: &Plan) {
    let Some(cap) = plan.query.cap.or_else(|| suggested_cap(g.map)) else {
        return;
    };
    let draw = |f: &mut Frame, slot: Rect, close: bool| {
        let layer = Panel::new(photo.clone(), cap, slot, close.then_some(plan.range));
        let bounds = layer.dest;
        let range = layer.area(plan.range);
        let point = layer.position(plan.query.clue);
        draw_backdrop(f, &layer);
        range_box(f, bounds, range);
        if range.w < 10 || range.h < 10 {
            border(f, range.inset(-3), 3, 0xfff4e3);
            border(f, range.inset(-3), 2, RED);
        }
        if let Some((x, y)) = point {
            tag(f, rect(x, y, 0, 0), false);
        }
    };
    let raw = photo.image;
    if raw.w > 3 * raw.h {
        let h = (room.w * raw.h / raw.w).min(room.h / 2);
        draw(f, rect(room.x, room.y, room.w, h), false);
        draw(
            f,
            rect(room.x, room.y + h + 8, room.w, room.h - h - 8),
            true,
        );
    } else {
        draw(f, room, false);
    }
}

fn annotate(f: &mut Frame, layer: &Panel, g: &Ghost, overview: bool) {
    let Some(plan) = &g.plan else { return };
    let z = plan.zones[g.zone];
    let current = layer.visible(z);
    // A hint may only graze a corner. The centre marker would completely
    // obscure that final cell, so emphasise the outline there instead.
    let small = layer.visible(plan.range).filter(|v| v.w < 14 || v.h < 14);
    if let Some(r) = current {
        wash(f, r, 0x21ffe0, 52);
        if r.w >= 12 && r.h >= 12 && !overview {
            border(f, r.inset(2), 3, 0x074c43);
            border(f, r.inset(2), 1, 0x76ffe5);
        }
    }
    range_box(f, layer.dest, layer.area(plan.range));
    if let Some(v) = small {
        border(f, v.inset(-4), 3, 0xfff4e3);
        border(f, v.inset(-4), 2, RED);
    }
    if !overview {
        for (i, &zone) in plan.zones.iter().enumerate() {
            if let Some(hit) = layer.visible(zone) {
                f.mark(
                    hit,
                    Action::Zone(i),
                    format!("第 {} 区，中心点 {}", i + 1, zone.center()),
                    i == g.zone,
                );
            }
        }
        if small.is_none()
            && let Some((x, y)) = layer.position(z.center())
        {
            let radius = if current.is_some_and(|r| r.w >= 28 && r.h >= 28) {
                11
            } else {
                7
            };
            f.circle(x, y, radius + 2, 0x002d2b);
            f.circle(x, y, radius + 1, WHITE);
            f.circle(x, y, radius, JADE);
            if radius >= 10 {
                f.text(
                    rect(x - 11, y - 11, 22, 22),
                    (g.zone + 1).to_string(),
                    14,
                    Face::Bold,
                    Align::Center,
                    WHITE,
                );
            }
        }
    }
    if let Some((x, y)) = layer.position(plan.query.clue) {
        let on_pin = small.is_none()
            && !overview
            && layer
                .position(z.center())
                .is_some_and(|(u, v)| x.abs_diff(u) < 15 && y.abs_diff(v) < 15);
        if on_pin {
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                for (w, c) in [(4, SHADOW), (2, DOT)] {
                    f.rule(x + dx * 13, y + dy * 13, x + dx * 18, y + dy * 18, w, c);
                }
            }
        } else {
            tag(f, rect(x, y, 0, 0), false);
        }
    }
    if let Some((x, y)) = g.recorded.and_then(|r| layer.position(r.actual)) {
        tag(f, rect(x, y, 0, 0), true);
    }
}

fn paint(
    f: &mut Frame,
    room: Rect,
    g: &Ghost,
    photo: Backdrop,
    focus: Option<Area>,
    overview: bool,
) {
    let cap = g
        .plan
        .as_ref()
        .and_then(|v| v.query.cap)
        .or_else(|| suggested_cap(g.map))
        .unwrap();
    let layer = Panel::new(photo, cap, room, focus);
    f.fill(layer.dest.inset(-2), 2, 0x213733);
    draw_backdrop(f, &layer);
    annotate(f, &layer, g, overview);
}

fn terrain(f: &mut Frame, g: &Ghost, room: Rect, photo: Backdrop) {
    let p = f.colors;
    f.fill(room, 10, p.plot);
    let slot = room.inset(8);
    if let Some(plan) = g.plan.as_ref() {
        match g.view {
            MapMode::Grid => {
                ghost_view::chart(f, room, plan, g.zone, g.recorded.map(|r| r.actual));
                return;
            }
            MapMode::Detail => {
                paint(f, slot, g, photo, Some(plan.zones[g.zone]), false);
                return;
            }
            MapMode::Full if photo.image.w > 3 * photo.image.h => {
                // For long panoramas the lower viewport is anchored to the whole
                // red box, so selecting a new zone does not pan the overview.
                let h = (slot.w * photo.image.h / photo.image.w).min(slot.h / 2 - 18);
                let a = rect(slot.x, slot.y, slot.w, h);
                let b = rect(slot.x, a.bottom() + 25, slot.w, slot.h - h - 25);
                paint(f, a, g, photo.clone(), None, true);
                let yy = a.bottom() + 12;
                let half = if f.compact { 95 } else { 120 };
                f.rule(a.x, yy, room.cx() - half, yy, 1, p.border);
                f.rule(room.cx() + half, yy, a.right(), yy, 1, p.border);
                f.center(
                    rect(room.cx() - half, yy - 12, half * 2, 24),
                    "上方全图   /   下方范围近景",
                    12,
                    p.muted,
                );
                paint(f, b, g, photo, Some(plan.range), false);
                return;
            }
            _ => {}
        }
    }
    paint(f, slot, g, photo, None, false);
}
fn legend(f: &mut Frame, g: &Ghost, plan: &Plan, r: Rect) {
    let p = f.colors;
    let (x, y) = (r.x, r.cy());
    let thin = r.w < 400;
    let label = if thin {
        format!(
            "X {}–{}  Y {}–{}",
            plan.range.lo.x, plan.range.hi.x, plan.range.lo.y, plan.range.hi.y
        )
    } else {
        format!("范围   {}", plan.range.label())
    };
    border(f, rect(x + 2, y - 6, 16, 12), 2, RED);
    let gap = if thin { 131 } else { 171 };
    f.strong(
        rect(x + 26, r.y, r.w - gap - 25, r.h),
        label,
        if thin { 13 } else { 15 },
        p.ink,
    );
    let right = r.right() - gap;
    if g.view != MapMode::Grid {
        f.pointer_label = Some(rect(right, y - 15, gap, 30));
    }
    let clue = plan.query.clue;
    if let Some(mark) = g.recorded {
        tag(f, rect(right + 12, y, 0, 0), true);
        f.left(
            rect(right + 25, r.y, gap - 25, r.h),
            format!("实录 {}", mark.actual),
            if thin { 13 } else { 14 },
            p.muted,
        );
    } else {
        tag(f, rect(right + 12, y, 0, 0), false);
        let name = if !plan.range.contains(clue) {
            "图外"
        } else {
            "提示"
        };
        f.left(
            rect(right + 25, r.y, gap - 25, r.h),
            format!("{name} {clue}"),
            if thin { 13 } else { 14 },
            p.muted,
        );
    }
}

fn navigation(f: &mut Frame, g: &Ghost, plan: &Plan, r: Rect, large: bool) {
    let p = f.colors;
    let n = plan.zones.len();
    let z = plan.zones[g.zone];
    let (x, y, w) = (r.x, r.y, r.w);
    let big = large && !f.compact;
    let bw = if w < 380 { 84 } else { 103 };
    let prev = rect(x, y, bw, 40);
    let next = rect(r.right() - bw, y, bw, 40);
    f.button(
        prev,
        Action::Zone(g.zone.saturating_sub(1)),
        "上一区",
        if g.zone == 0 { Disabled } else { Outline },
    );
    f.button(
        next,
        Action::Zone(g.zone + 1),
        "下一区",
        if g.zone + 1 == n { Disabled } else { Primary },
    );
    let direction = z.direction(plan.query.clue);
    let desc = if big {
        format!("第 {} / {} 区", g.zone + 1, n)
    } else {
        format!("第 {} / {} 区  ·  {}", g.zone + 1, n, direction)
    };
    f.center(
        rect(prev.right() + 2, y, w - 2 * bw - 4, 40),
        desc,
        if w < 380 { 13 } else { 15 },
        p.muted,
    );
}

fn readout(f: &mut Frame, g: &Ghost, plan: &Plan, area: Rect, large: bool) {
    let p = f.colors;
    let z = plan.zones[g.zone];
    let center = z.center();
    let direction = z.direction(plan.query.clue);
    let lead = if g.zone == 0 {
        "优先查"
    } else {
        "接着查"
    };
    let title = if direction == "附近" && g.zone == 0 {
        "先查附近".to_owned()
    } else {
        format!("{lead}{direction}")
    };
    let (x, y, w) = (area.x, area.y, area.w);
    let big = large && !f.compact;
    f.summary = format!(
        "{title}，参考点 {center}。当前区 {}。经验范围 {}。{}。",
        z.label(),
        plan.range.label(),
        MAPS[g.map]
    );
    let box_w = if big { w - 377 } else { w };
    let h = if big { 72 } else { 76 };
    f.fill(rect(x, y, box_w, h), 10, p.soft);
    let split = if box_w < 390 { 138 } else { box_w / 2 - 19 };
    f.strong(rect(x + 13, y + 6, split - 17, 24), title, 14, p.jade);
    f.text(
        rect(x + 12, y + 27, split - 14, 40),
        center.to_string(),
        if w < 390 { 23 } else { 27 },
        Face::Digits,
        Align::Left,
        p.jade,
    );
    f.fill(rect(x + split, y + 12, 1, h - 24), 0, p.border);
    f.circle(x + split + 18, y + 18, 5, BUTTON);
    f.left(
        rect(x + split + 29, y + 5, box_w - split - 34, 26),
        "当前分区",
        14,
        p.jade,
    );
    f.strong(
        rect(x + split + 13, y + 32, box_w - split - 16, 32),
        z.label(),
        if w < 390 { 14 } else { 16 },
        p.ink,
    );
    if big {
        navigation(f, g, plan, rect(x + box_w + 14, y + 15, 363, 40), true);
    } else {
        navigation(f, g, plan, rect(x, y + 86, w, 40), false);
        let detail = if !plan.range.contains(plan.query.clue) {
            "提示在地图外，已裁剪范围".to_owned()
        } else if plan.nearby >= 5 {
            format!("附近实录 {} 条", plan.nearby)
        } else {
            plan.reason.to_owned()
        };
        f.left(rect(x, y + 129, w - 2, 24), detail, 13, p.muted);
        if w >= 450 {
            f.right(
                rect(x + w - 171, y + 129, 171, 24),
                "中心点仅供参考",
                13,
                p.muted,
            );
        }
    }
    if let Some((_, text)) = g.error {
        f.summary.push_str(text);
    } else if let Some(r) = g.recorded {
        f.summary.push_str(if r.in_first {
            "已记录，命中首区。"
        } else if r.in_range {
            "实际坐标在后续区域。"
        } else {
            "实际坐标超出范围。"
        });
    }
}

pub(super) fn panel(f: &mut Frame, g: &Ghost, r: Rect, large: bool) {
    let Some(photo) = g.background() else { return };
    let p = f.colors;
    f.panel(r);
    let (x, y, w) = (r.x + 15, r.y, r.w - 30);
    let thin = w < 400;
    let bw = if thin { 45 } else { 53 };
    let mut right = x + w;
    if !f.compact {
        let n = if large { 90 } else { 59 };
        right -= n;
        f.button(
            rect(right, y + 10, n, 35),
            Action::Enlarge,
            if large { "收起大图" } else { "大图" },
            Outline,
        );
        right -= 7;
    }
    let n = if thin { 50 } else { 71 };
    right -= n;
    f.button(
        rect(right, y + 10, n, 35),
        Action::SetBackdrop,
        if thin { "换图" } else { "换底图" },
        Quiet,
    );
    right -= 7;
    for (mode, label) in [
        (MapMode::Grid, "分区"),
        (MapMode::Detail, "近景"),
        (MapMode::Full, "全图"),
    ] {
        right -= bw;
        let enabled = g.plan.is_some() || mode == MapMode::Full;
        let on = mode == g.view || (mode == MapMode::Full && g.plan.is_none());
        f.button(
            rect(right, y + 10, bw, 35),
            Action::MapMode(mode),
            label,
            if !enabled {
                Disabled
            } else if on {
                On
            } else {
                Quiet
            },
        );
        right -= 4;
    }
    let name = MAPS[g.map];
    let title_w = right - x;
    let label = if photo.custom() {
        "自选"
    } else {
        "坐标图"
    };
    let title = if title_w >= (name.chars().count() as i32 + 5) * 19 {
        format!("{name} · {label}")
    } else {
        name.to_owned()
    };
    let size = if title_w < 145 { 16 } else { 19 };
    f.fill(rect(x, y + 19, 4, 18), 2, p.jade);
    f.strong(rect(x + 12, y + 11, title_w - 12, 34), title, size, p.ink);
    let h = if large { 353 } else { 284 };
    let room = rect(x, y + 53, w, h);
    terrain(f, g, room, photo);
    if let Some(plan) = &g.plan {
        let bar = rect(x, room.bottom() + 2, w, 39);
        legend(f, g, plan, bar);
        readout(
            f,
            g,
            plan,
            rect(x, bar.bottom() + 3, w, if large { 78 } else { 153 }),
            large,
        );
    } else {
        let msg = g
            .error
            .map_or("输入或识别坐标后，红框将标出估算范围", |e| e.1);
        f.summary = format!("{name}。{msg}");
        let by = room.bottom() + 19;
        f.fill(
            rect(x, by, w, 67),
            9,
            if g.error.is_some() { p.sand } else { p.soft },
        );
        f.center(
            rect(x + 4, by + 8, w - 8, 51),
            msg,
            15,
            if g.error.is_some() { p.alert } else { p.jade },
        );
        if !large {
            f.center(
                rect(x, by + 83, w, 31),
                "红框标范围，黄点是任务提示，绿点是分区中心",
                14,
                p.muted,
            );
            f.center(
                rect(x, by + 117, w, 31),
                "可点「换底图」使用自己的小地图",
                14,
                p.muted,
            );
        }
    }
}

pub(super) fn select_dialog(f: &mut Frame, app: &App, r: Rect) {
    let p = f.colors;
    let (x, y, w) = (r.x + 18, r.y, r.w - 36);
    let g = &app.ghost;
    f.summary = format!("为{}选取小地图，仅保留在本次会话。", MAPS[g.map]);
    f.panel(r);
    f.heading(x, y + 14, w - 86, "更换小地图");
    f.button(rect(x + w - 74, y + 9, 74, 40), Action::Stop, "返回", Quiet);
    let room = rect(x, y + 61, w, 170);
    f.fill(room, 8, p.plot);
    if let Some(bg) = g.background() {
        let layer = Panel::new(bg, suggested_cap(g.map).unwrap(), room.inset(9), None);
        let dest = layer.dest;
        draw_backdrop(f, &layer);
        border(f, dest, 2, p.jade);
    }
    f.strong(
        rect(x, y + 238, w, 31),
        format!("当前地图   {}", MAPS[g.map]),
        17,
        p.ink,
    );
    for (i, line) in [
        "请仅框选你有权使用的完整底图。",
        "去掉标题、边框、坐标栏及其他窗口内容。",
        "底图只在本次打开时保留，不写盘、不上传。",
    ]
    .iter()
    .enumerate()
    {
        f.left(rect(x, y + 276 + i as i32 * 26, w, 25), *line, 14, p.muted);
    }
    f.button(
        rect(x, y + 368, w, 46),
        Action::Pick(false),
        "框选小地图",
        Primary,
    );
    f.button(
        rect(x, y + 424, w, 43),
        Action::ClearBackdrop,
        "恢复坐标图",
        if g.images[g.map].is_some() {
            Outline
        } else {
            Disabled
        },
    );
    f.center(
        rect(x, y + 484, w, 28),
        "换图将停止连续识别，保留任务坐标。",
        14,
        p.gold,
    );
    f.center(
        rect(x, y + 510, w, 28),
        "建议退出游戏后用截图复盘。",
        13,
        p.muted,
    );
}
