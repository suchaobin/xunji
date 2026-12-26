//! 只找逗号两侧、基线一致的两组数字。不把孤立数字、时间或数量当作坐标。
use super::{Image, Target, features::*};
use crate::ghost::Point;
use std::sync::OnceLock;

const PARAM_BYTES: &[u8; PARAMS * 4] = include_bytes!("digits.bin");
static WEIGHTS: OnceLock<Vec<f32>> = OnceLock::new();
fn weights() -> &'static [f32] {
    WEIGHTS.get_or_init(|| {
        PARAM_BYTES
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()
    })
}
pub(super) const MULTIPLE: &str = "有多组坐标，请只框选一条任务";
pub(super) const UNCERTAIN: &str = "数字读法不一致，请缩小选区或手动核对";
pub(super) const NONE: &str = "没读清坐标，请框住同一行的两个数字和逗号";

#[derive(Clone, Copy, Debug)]
struct Glyph {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    digit: Option<u8>,
    prob: f32,
}
impl Glyph {
    fn base(self) -> usize {
        self.y + self.h
    }
    fn end(self) -> usize {
        self.x + self.w
    }
}

fn glyphs(mask: &[u8], w: usize, top: usize, bot: usize) -> Vec<Glyph> {
    let mut found = vec![];
    let mut lo = bot;
    let mut hi = top;
    let mut begin = 0;
    for x in 0..=w {
        let mut ink = false;
        if x < w {
            for y in top..bot {
                if mask[y * w + x] != 0 {
                    ink = true;
                    lo = lo.min(y);
                    hi = hi.max(y + 1);
                }
            }
        }
        if ink {
            continue;
        }
        if x > begin && hi > lo {
            let (width, height) = (x - begin, hi - lo);
            let mut glyph = Glyph {
                x: begin,
                y: lo,
                w: width,
                h: height,
                digit: None,
                prob: 0.,
            };
            classify(&mut glyph, mask, w);
            found.push(glyph);
        }
        begin = x + 1;
        lo = bot;
        hi = top;
    }
    // Windows 低分辨率字体偶尔会把首尾数字和半角括号绘在相邻两列。
    // 只在超出数字基线的笔画明确位于外侧时尝试分开，余下笔画仍需通过分类。
    let original = found.clone();
    for (j, part) in found.iter_mut().enumerate() {
        for left in [true, false] {
            let other = if left { j + 1 } else { j.wrapping_sub(1) };
            let Some(&d) = original.get(other) else {
                continue;
            };
            if d.digit.is_none()
                || part.base() <= d.base()
                || part.h <= d.h
                || part.w < d.h * 7 / 10
                || (part.digit.is_some() && part.h <= d.h + 1)
                || part.w > d.h * 14 / 10
                || part.y > d.y + 1
            {
                continue;
            }
            let mut depth = 0;
            let mut outside = 0;
            for xx in part.x..part.end() {
                if (d.base()..part.base()).any(|yy| mask[yy * w + xx] != 0) {
                    let pos = if left {
                        xx - part.x + 1
                    } else {
                        part.end() - xx
                    };
                    depth = depth.max(pos);
                    outside += 1;
                }
            }
            if depth == 0 || depth > d.h / 2 || outside == 0 {
                continue;
            }
            let mut best = None;
            let mut highest = 0.;
            for cut in depth..=(depth + 1).min(part.w - 1) {
                let begin = if left { part.x + cut } else { part.x };
                let end = if left { part.end() } else { part.end() - cut };
                let Some(candidate) = bound(mask, w, begin, end, part.y, part.base()) else {
                    continue;
                };
                if candidate.digit.is_none()
                    || candidate.prob < 0.94
                    || candidate.w * 10 > d.h * 9
                    || candidate.h.abs_diff(d.h) > 1
                    || candidate.base().abs_diff(d.base()) > 1
                {
                    continue;
                }
                let confidence = candidate.prob - 0.08 * (cut - depth) as f32;
                if confidence > highest {
                    highest = confidence;
                    best = Some(candidate);
                }
            }
            if let Some(split) = best {
                *part = split;
                break;
            }
        }
    }
    found
}

fn classify(g: &mut Glyph, mask: &[u8], stride: usize) {
    if !(6..=92).contains(&g.h) || g.w > g.h + 1 || g.w < 2 {
        return;
    }
    let input = features(g.w, g.h, |i, j| mask[(j + g.y) * stride + i + g.x] != 0);
    let (_, p) = model(&input, weights());
    if let Some((i, k)) = p.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) {
        g.prob = *k;
        if i < 10 && g.prob > 0.72 {
            g.digit = Some(i as u8);
        }
    }
    if g.w * 10 <= g.h * 4 && g.h >= 7 && g.digit.is_none() {
        // Low resolution serif “1”: a long central vertical stroke with caps above and below.
        let mut height = 0;
        let mut column = 0;
        for xx in g.x..g.end() {
            let n = (g.y..g.base())
                .filter(|&yy| mask[yy * stride + xx] != 0)
                .count();
            if n >= height {
                height = n;
                column = xx;
            }
        }
        if height * 10 >= g.h * 9
            && column > g.x
            && (column < g.end() - 1 || g.w <= 3)
            && (g.y..g.y + g.h / 3).any(|yy| mask[yy * stride + g.x] != 0)
        {
            g.digit = Some(1);
            g.prob = 0.85;
        }
    }
}
fn bound(mask: &[u8], w: usize, x0: usize, x1: usize, y0: usize, y1: usize) -> Option<Glyph> {
    let (mut l, mut r, mut top, mut bot) = (x1, x0, y1, y0);
    for y in y0..y1 {
        for x in x0..x1 {
            if mask[y * w + x] != 0 {
                l = l.min(x);
                r = r.max(x + 1);
                top = top.min(y);
                bot = bot.max(y + 1);
            }
        }
    }
    if r <= l || bot <= top {
        return None;
    }
    let mut out = Glyph {
        x: l,
        y: top,
        w: r - l,
        h: bot - top,
        digit: None,
        prob: 0.,
    };
    classify(&mut out, mask, w);
    Some(out)
}

#[derive(Default)]
struct Votes {
    points: Vec<(Point, u32, u32)>,
    multiple: bool,
}
impl Votes {
    fn add(&mut self, p: Point, score: u32) {
        if let Some(x) = self.points.iter_mut().find(|x| x.0 == p) {
            x.1 += score;
            x.2 += 1;
        } else {
            self.points.push((p, score, 1));
        }
    }
    fn result(mut self) -> Result<Point, &'static str> {
        if self.multiple {
            return Err(MULTIPLE);
        }
        self.points.sort_unstable_by_key(|x| std::cmp::Reverse(x.1));
        let Some(&(point, score, n)) = self.points.first() else {
            return Err(NONE);
        };
        if let Some((_, s, k)) = self.points.get(1)
            && (*k >= 2 || (*s) * 2 >= score || n < 3)
        {
            return Err(UNCERTAIN);
        }
        if n >= 2 { Ok(point) } else { Err(NONE) }
    }
}
fn coordinate(g: &[Glyph], i: usize) -> Option<(Point, u32)> {
    let (l, mark, r) = (g[i - 1], g[i], g[i + 1]);
    let h = l.h.max(r.h);
    let baseline = l.base().max(r.base());
    if l.digit.is_none()
        || r.digit.is_none()
        || mark.h * 2 > h + 1
        || mark.w * 2 > h + 1
        // A comma descends below the digit baseline. A decimal point or date
        // separator normally stops at the baseline.
        || mark.base() <= baseline
        || mark.y > baseline + 2
        || mark.x - l.end() > h * 3 / 2 + 1
        || r.x - mark.end() > h * 3 / 2 + 1
        || l.h.abs_diff(r.h) > 1 + h / 4
        || l.base().abs_diff(r.base()) > 1 + h / 5
    {
        return None;
    }
    let mut quality = 1f32;
    let mut number = |rev: bool| -> Option<u16> {
        let mut n = 0u16;
        let mut count = 0;
        let mut prev = mark;
        for j in 1..=4 {
            let k = if rev { i.wrapping_sub(j) } else { i + j };
            let Some(&c) = g.get(k) else {
                break;
            };
            let gap = if rev {
                prev.x - c.end()
            } else {
                c.x - prev.end()
            };
            if j > 1 && gap > h / 2 + 1 {
                break;
            }
            // Broken strokes next to an otherwise plausible number can turn a
            // three-digit coordinate into one or two digits. Reject that mask.
            if j > 1
                && c.digit.is_none()
                && c.h * 10 >= h * 6
                && c.h <= h
                && c.base() <= baseline
                && gap <= h / 2
            {
                return None;
            }
            if j > 1
                && c.h * 2 <= h + 1
                && c.base().abs_diff(baseline) <= h / 3 + 1
                && g.get(if rev { k.wrapping_sub(1) } else { k + 1 })
                    .is_some_and(|v| v.digit.is_some())
            {
                return None;
            }
            if j > 1
                && c.base() > baseline
                && c.w * 10 < h * 6
                && c.h > h
                && (c.digit.is_none() || c.h > h + 1 || c.w * 10 <= h * 4)
            {
                break;
            }
            if j > 1 && c.h > h && c.w * 10 <= h * 4 && c.digit == Some(1) && c.prob < 0.91 {
                return None;
            }
            if j > 1
                && gap <= h / 4 + 1
                && c.h >= h
                && c.w * 10 >= h * 7
                && c.base() > baseline
                && c.h * 10 <= h * 15
            {
                return None;
            }
            if c.h.abs_diff(h) > 1 + h / 4 || c.base().abs_diff(baseline) > 1 + h / 5 {
                break;
            }
            let Some(digit) = c.digit else {
                // An unclassified digit-sized blob pressed against the number might
                // be an omitted leading/trailing digit. Keep the old coordinates.
                if c.w * 10 >= h * 2 && gap <= h / 2 && c.h <= h + 1 && c.base() <= baseline {
                    return None;
                }
                break;
            };
            if count == 3 {
                return None;
            }
            n = if rev {
                n + u16::from(digit) * 10u16.pow(count)
            } else {
                n * 10 + u16::from(digit)
            };
            quality = quality.min(c.prob);
            count += 1;
            prev = c;
        }
        (count > 0).then_some(n)
    };
    let x = number(true)?;
    let y = number(false)?;
    Some((
        Point::new(x, y),
        (quality * 100.) as u32 + if mark.h > 1 { 35 } else { 0 },
    ))
}

fn find_mask(mask: &mut [u8], w: usize, h: usize, votes: &mut Votes) {
    // A long, solid underline must not join every digit into one component.
    for row in mask.chunks_exact_mut(w) {
        let mut left = 0;
        for x in 0..=w {
            if x < w && row[x] != 0 {
                continue;
            }
            if x - left >= 18 && (x - left >= w / 3 || x - left > 60) {
                row[left..x].fill(0);
            }
            left = x + 1;
        }
    }
    let mut top = 0;
    let mut first = None;
    for y in 0..=h {
        if y < h && mask[y * w..y * w + w].contains(&1) {
            continue;
        }
        let height = y - top;
        if (6..=104).contains(&height) {
            let g = glyphs(mask, w, top, y);
            for i in 1..g.len().saturating_sub(1) {
                if let Some((point, q)) = coordinate(&g, i) {
                    if first.is_some_and(|other| other != point) {
                        votes.multiple = true;
                    }
                    first = Some(point);
                    votes.add(point, q);
                }
            }
        }
        top = y + 1;
    }
}

pub fn digits(img: Image<'_>) -> Result<Point, &'static str> {
    let (w, h) = (img.w, img.h);
    Target::Clue.check(w, h)?;
    let mut hist = [0usize; 256];
    let mut luma = Vec::with_capacity(w * h);
    let mut color = Vec::with_capacity(w * h);
    let mut color_count = 0;
    for y in 0..h {
        for x in 0..w {
            let [r, g, b] = img.rgb(x, y);
            let l = (r + g * 2 + b) / 4;
            hist[l as usize] += 1;
            luma.push(l);
            let strong = (r.min(g) > 125 && r.min(g) > b + 45)
                || (g > 145 && g > r + 48 && g > b + 30)
                || (b.min(g) > 140 && b.min(g) > r + 50)
                || (r > 145 && r > b + 60 && r > g + 60);
            color_count += usize::from(strong);
            color.push(strong as u8);
        }
    }
    let percentile = |p: usize| {
        let mut sum = 0;
        for (i, n) in hist.iter().enumerate() {
            sum += *n;
            if sum * 1000 >= w * h * p {
                return i as i32;
            }
        }
        255
    };
    let (lo, bg, hi) = (percentile(1), percentile(500), percentile(999));
    let mut votes = Votes::default();
    let mut mask = vec![0u8; w * h];
    if color_count >= 12 && color_count < w * h / 2 {
        find_mask(&mut color, w, h, &mut votes);
    }
    for limit in [hi, lo] {
        let delta = limit - bg;
        if delta.abs() < 34 {
            continue;
        }
        for factor in [46, 63, 34, 71, 55, 51, 59, 48, 42] {
            let t = bg + delta * factor / 100;
            for (pixel, &l) in mask.iter_mut().zip(&luma) {
                *pixel = u8::from(if delta > 0 { l >= t } else { l <= t });
            }
            find_mask(&mut mask, w, h, &mut votes);
        }
    }
    votes.result()
}
