//! 善恶棋盘定位。先拟合 9 条等间隔的格线，再分开统计格心、圆周与四角。
//! 整张图不需要固定分辨率或固定的背景纹理。
use super::{Image, Target};
use crate::board::{Board, Side, Square, neighbors};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardRead {
    pub board: Board,
    pub chests: u64,
    pub highlighted: u64,
}

#[derive(Clone, Copy)]
struct Axis {
    start: f32,
    pitch: f32,
}
impl Axis {
    fn center(self, i: usize) -> f32 {
        self.start + (i as f32 + 0.5) * self.pitch
    }
}

fn fit(profile: &[i32]) -> Option<Axis> {
    let n = profile.len();
    let mut scores = vec![0; n];
    let d = (n / 86).clamp(2, 12);
    for i in d..n - d {
        let valley = profile[i - d] + profile[i + d] - 2 * profile[i];
        let edge = (profile[i - d] - profile[i + d]).abs();
        scores[i] = (valley.max(-valley / 2) - edge / 4).clamp(0, 310);
    }
    // 以第 2、8 条线为锚点。允许用户把两侧外边线稍微裁掉。
    let peaks: Vec<usize> = (1..n - 1)
        .filter(|&i| scores[i] >= 11 && scores[i] >= scores[i - 1] && scores[i] > scores[i + 1])
        .collect();
    let mut best = 0;
    let mut out = None;
    let radius = (n / 290).clamp(1, 4) as i32;
    for &a in peaks.iter().filter(|&&a| a < n * 38 / 100) {
        for &b in peaks.iter().rev().take_while(|&&b| b > n * 62 / 100) {
            let pitch = (b - a) as f32 / 6.;
            if pitch < n as f32 * 0.078 || pitch > n as f32 * 0.134 {
                continue;
            }
            let start = a as f32 - pitch;
            if start < -pitch * 0.26 || b as f32 + pitch > n as f32 + pitch * 0.26 {
                continue;
            }
            let mut value = 0;
            let mut seen = 0;
            for i in 0..=8 {
                let mid = (start + i as f32 * pitch).round() as i32;
                let mut v = 0;
                for dx in -radius..=radius {
                    if let Some(&s) = scores.get((mid + dx) as usize) {
                        v = v.max(s - dx.abs() * 4);
                    }
                }
                if v > 13 && i != 0 && i != 8 {
                    seen += 1;
                }
                value += if i == 0 || i == 8 { v / 2 } else { v };
            }
            if seen < 5 || value < 150 {
                continue;
            }
            value -= ((start + b as f32 + pitch - n as f32).abs() * 36. / pitch) as i32;
            if value > best {
                best = value;
                out = Some(Axis { start, pitch });
            }
        }
    }
    out
}

#[derive(Default)]
struct Area {
    n: i32,
    lum: i32,
    chroma: i32,
    pale: i32,
    dark: i32,
    red: i32,
    gold: i32,
    warm: i32,
    neutral: i32,
    flash: i32,
}
impl Area {
    fn add(&mut self, [r, g, b]: [i32; 3]) {
        let l = (r + 2 * g + b) / 4;
        let c = r.max(g).max(b) - r.min(g).min(b);
        self.n += 1;
        self.lum += l;
        self.chroma += c;
        self.pale += i32::from(l > 170 && c < 29);
        self.dark += i32::from(l < 83 && c < 42);
        self.red += i32::from(r > 55 && r > g + 32 && r > b + 22);
        self.gold += i32::from(r > 95 && g > 71 && b * 10 < r.min(g) * 6 && r >= g - 20);
        self.warm += i32::from(l > 181 && r > b + 24 && g > b + 14);
        self.neutral += i32::from(c < 22);
        self.flash += i32::from(l > 222 && c < 25);
    }
    fn l(&self) -> i32 {
        self.lum / self.n.max(1)
    }
    fn c(&self) -> i32 {
        self.chroma / self.n.max(1)
    }
    fn frac(&self, n: i32) -> i32 {
        100 * n / self.n.max(1)
    }
}

enum Tile {
    Empty,
    Highlight,
    Man(Side),
    Treasure,
    Unclear,
}
fn classify(img: Image<'_>, x: f32, y: f32, dx: f32, dy: f32) -> Tile {
    let mut core = Area::default();
    let mut ring = Area::default();
    let mut outer = Area::default();
    let mut corners = Area::default();
    // Sampling in a fixed grid avoids resolution-dependent thresholds.
    for j in -11..=11i32 {
        for i in -11..=11i32 {
            let px = (x + dx * (i as f32 / 26.)).round() as i32;
            let py = (y + dy * (j as f32 / 26.)).round() as i32;
            if !(0..img.w as i32).contains(&px) || !(0..img.h as i32).contains(&py) {
                continue;
            }
            let pixel = img.rgb(px as usize, py as usize);
            match i * i + j * j {
                0..=36 => core.add(pixel),
                37..=60 => ring.add(pixel),
                101..=131 => outer.add(pixel),
                _ => {}
            }
            if i.abs() >= 7 && j.abs() >= 7 {
                corners.add(pixel);
            }
        }
    }
    // 宝箱由金色中心和暗红衬底共同限定，中心四格不应出现宝箱。
    if core.c() > 78
        && core.l() < 173
        && ((core.frac(core.gold) >= 12 && corners.frac(corners.red) >= 9)
            || (core.frac(core.gold) >= 35 && outer.frac(outer.red) >= 8))
    {
        return Tile::Treasure;
    }
    let pale = core.frac(core.pale);
    let dark = core.frac(core.dark);
    let change = core.l() - outer.l();
    if dark >= 67
        && core.l() < 81
        && ring.frac(ring.dark) >= 43
        && (change < -17 || outer.c() > core.c() + 15)
    {
        return Tile::Man(Side::Black);
    }
    if pale >= 72
        && core.l() > 181
        && core.c() < 23
        && ring.frac(ring.pale) > 38
        && (change > 16 || outer.c() > core.c() + 16 || (change > 7 && core.frac(core.flash) > 14))
    {
        return Tile::Man(Side::White);
    }
    if core.l() > 200
        && outer.l() > 196
        && core.frac(core.warm) >= 64
        && outer.frac(outer.warm) >= 55
    {
        return Tile::Highlight;
    }
    // 棋子被鼠标、动画等遮住时，宁可等待下一次识别。
    if (dark >= 39 && change < -47 && core.frac(core.neutral) > 41)
        || (pale >= 46 && change > 33 && core.frac(core.neutral) > 39)
    {
        return Tile::Unclear;
    }
    Tile::Empty
}

pub fn board(img: Image<'_>) -> Result<BoardRead, &'static str> {
    Target::Board.check(img.w, img.h)?;
    let mut u = vec![0; img.w];
    let mut v = vec![0; img.h];
    let (mx, my) = (img.w / 7, img.h / 7);
    for (y, vy) in v.iter_mut().enumerate() {
        for (x, ux) in u.iter_mut().enumerate() {
            let light = img.luma(x, y);
            if (my..img.h - my).contains(&y) {
                *ux += light;
            }
            if (mx..img.w - mx).contains(&x) {
                *vy += light;
            }
        }
    }
    for k in &mut u {
        *k /= (img.h - 2 * my) as i32;
    }
    for k in &mut v {
        *k /= (img.w - 2 * mx) as i32;
    }
    let fail = "格线不清，请沿 8 × 8 棋盘的边缘重选";
    let x = fit(&u).ok_or(fail)?;
    let y = fit(&v).ok_or(fail)?;
    if (x.pitch - y.pitch).abs() > x.pitch.max(y.pitch) * 0.12 {
        return Err(fail);
    }
    let mut b = Board::default();
    let mut chests = 0;
    let mut highlighted = 0;
    for i in 0..64 {
        let sq = Square::of(i).unwrap();
        match classify(
            img,
            x.center(i as usize % 8),
            y.center(i as usize / 8),
            x.pitch,
            y.pitch,
        ) {
            Tile::Empty => {}
            Tile::Highlight => highlighted |= sq.bit(),
            Tile::Treasure => chests |= sq.bit(),
            Tile::Man(s) => b.set(sq, Some(s)),
            Tile::Unclear => return Err("有棋格被遮挡，请移开鼠标或等待画面稳定"),
        }
    }
    let middle = Board::opening().occupied();
    if b.occupied() & middle != middle || chests.count_ones() > 3 {
        return Err("未读到完整棋局，请检查中央四子和棋盘边缘");
    }
    if b.occupied() == middle && b != Board::opening() {
        return Err("开局棋色不符，请调整框选位置");
    }
    let mut joined = middle;
    loop {
        let next = joined | (neighbors(joined) & b.occupied());
        if next == joined {
            break;
        }
        joined = next;
    }
    if joined != b.occupied() {
        return Err("棋子分布异常，请等棋盘完整显示后重试");
    }
    Ok(BoardRead {
        board: b,
        chests,
        highlighted,
    })
}
