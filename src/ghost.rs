//! 处理手动输入或选区识别得到的坐标。区间是经验搜索范围，不能代表服务器的生成分布。
//! 任何方向规则只改变先后顺序，分区并集始终覆盖所选矩形。
use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: u16,
    pub y: u16,
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, {}", self.x, self.y)
    }
}

impl Point {
    pub const fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }
    pub fn distance2(self, other: Self) -> u32 {
        let dx = u32::from(self.x.abs_diff(other.x));
        let dy = u32::from(self.y.abs_diff(other.y));
        dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
    }
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        if raw.chars().count() > 40 {
            return Err("请只填写一组坐标");
        }
        let normalized: String = raw
            .trim()
            .chars()
            .map(|c| match c {
                '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
                '，' | '、' | '。' | '．' | '.' | '/' | '；' | ';' | '×' | 'x' | 'X' | '＊'
                | '*' => ',',
                '（' | '[' | '【' => '(',
                '）' | ']' | '】' => ')',
                c => c,
            })
            .collect();
        let mut text = normalized.trim();
        if let Some(inner) = text.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            text = inner.trim();
        }
        if text.is_empty() {
            return Err("请输入横、纵坐标，例如 266,113");
        }
        let num = |s: &str| -> Result<u16, &'static str> {
            let s = s.trim();
            if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
                return Err("坐标需为 0 到 999 的整数");
            }
            s.parse::<u16>()
                .ok()
                .filter(|&v| v <= 999)
                .ok_or("单个坐标不能超过 999")
        };
        let (x, y) = if let Some(pair) = text.split_once(',') {
            pair
        } else {
            let mut parts = text.split_whitespace();
            let x = parts.next().unwrap_or("");
            let y = parts.next().ok_or("请用空格或逗号分隔 X 和 Y")?;
            if parts.next().is_some() {
                return Err("请只填写一组坐标");
            }
            (x, y)
        };
        Ok(Self::new(num(x)?, num(y)?))
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Small,
    King,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Small => "小鬼",
            Self::King => "鬼王",
        }
    }
}

pub const MAPS: [&str; 24] = [
    "通用",
    "大唐境外",
    "傲来国",
    "建邺城",
    "长寿村",
    "朱紫国",
    "西梁女国",
    "宝象国",
    "江南野外",
    "女儿村",
    "普陀山",
    "五庄观",
    "天宫",
    "花果山",
    "北俱芦洲",
    "麒麟山",
    "碗子山",
    "波月洞",
    "女娲神迹",
    "地狱迷宫三层",
    "海底迷宫一层",
    "大唐国境",
    "东海湾",
    "长寿郊外",
];

pub fn suggested_cap(map: usize) -> Option<Point> {
    crate::atlas::cap(map)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Query {
    pub clue: Point,
    pub kind: Kind,
    pub map: usize,
    pub cap: Option<Point>,
    pub use_bias: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub lo: Point,
    pub hi: Point,
}

impl Area {
    pub fn contains(self, p: Point) -> bool {
        (self.lo.x..=self.hi.x).contains(&p.x) && (self.lo.y..=self.hi.y).contains(&p.y)
    }
    pub fn center(self) -> Point {
        Point::new(self.lo.x.midpoint(self.hi.x), self.lo.y.midpoint(self.hi.y))
    }
    pub fn dimensions(self) -> (u16, u16) {
        (self.hi.x - self.lo.x + 1, self.hi.y - self.lo.y + 1)
    }
    pub fn cells(self) -> u32 {
        let (w, h) = self.dimensions();
        u32::from(w) * u32::from(h)
    }
    pub fn label(self) -> String {
        format!(
            "X {}–{}    Y {}–{}",
            self.lo.x, self.hi.x, self.lo.y, self.hi.y
        )
    }
    pub fn direction(self, clue: Point) -> &'static str {
        let m = self.center();
        let axis = |a: u16, b: u16| {
            if a.abs_diff(b) < 4 {
                0
            } else if a > b {
                1
            } else {
                -1
            }
        };
        match (axis(m.x, clue.x), axis(m.y, clue.y)) {
            (-1, -1) => "左下",
            (-1, 0) => "左侧",
            (-1, 1) => "左上",
            (1, -1) => "右下",
            (1, 0) => "右侧",
            (1, 1) => "右上",
            (0, -1) => "下方",
            (0, 1) => "上方",
            _ => "附近",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub query: Query,
    pub actual: Point,
    pub in_first: bool,
    pub in_range: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub query: Query,
    pub range: Area,
    /// 固定首查区域后，最小化各分区中心之间的直线总路程。
    pub zones: Vec<Area>,
    pub reason: &'static str,
    pub nearby: usize,
    pub adjusted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bias {
    Smaller,
    Middle,
    Larger,
}

fn guide(q: Query) -> (Bias, Bias, &'static str) {
    use Bias::*;
    if !q.use_bias {
        return (Middle, Middle, "仅按坐标和边界分区");
    }
    if q.kind == Kind::King {
        return (Smaller, Smaller, "鬼王经验顺序，先查左下");
    }
    if matches!(MAPS[q.map], "普陀山" | "五庄观") {
        return (Smaller, Smaller, "小地图经验顺序，先查左下");
    }
    let side = |v| match v {
        0..=49 => Smaller,
        151.. => Larger,
        _ => Middle,
    };
    let (x, y) = (side(q.clue.x), side(q.clue.y));
    if MAPS[q.map] == "大唐境外" && q.clue.x > 150 && q.clue.y <= 120 {
        return (Larger, Smaller, "境外经验顺序，优先右下");
    }
    if x == Middle && y == Middle {
        (x, y, "方向线索不足，从中间向外查")
    } else {
        (x, y, "按小于 50、大于 150 的经验分区")
    }
}

/// 附近同图、同类、可复核的实录足够多时，才允许对经验顺序作调整。
/// “通用”不指明地图，不把不同地图的记录混在一起学习。
fn fit(q: Query, records: &[Record], mut bx: Bias, mut by: Bias) -> (Bias, Bias, usize) {
    if q.map == 0 || !q.use_bias {
        return (bx, by, 0);
    }
    let mut n = 0;
    let mut votes = [0; 4];
    for r in records {
        if r.query.map != q.map
            || r.query.kind != q.kind
            || !r.in_range
            || r.query.clue.distance2(q.clue) > 3600
        {
            continue;
        }
        n += 1;
        for (k, (target, clue)) in [(r.actual.x, r.query.clue.x), (r.actual.y, r.query.clue.y)]
            .into_iter()
            .enumerate()
        {
            if target.saturating_add(4) < clue {
                votes[2 * k] += 1;
            }
            if target > clue.saturating_add(4) {
                votes[2 * k + 1] += 1;
            }
        }
    }
    if n >= 5 {
        for (k, b) in [&mut bx, &mut by].into_iter().enumerate() {
            if votes[2 * k] * 4 >= 3 * n {
                *b = Bias::Smaller;
            }
            if votes[2 * k + 1] * 4 >= 3 * n {
                *b = Bias::Larger;
            }
        }
    }
    (bx, by, n)
}

fn axis(lo: u16, hi: u16, v: u16, bias: Bias) -> Vec<(u16, u16)> {
    debug_assert!(lo <= hi);
    let clamped = v.clamp(lo, hi);
    let (mut a, mut b) = match bias {
        Bias::Smaller => (lo, clamped),
        Bias::Larger => (clamped, hi),
        Bias::Middle if hi - lo <= 50 => (lo, hi),
        Bias::Middle => (lo.max(clamped.saturating_sub(25)), hi.min(clamped + 25)),
    };
    // 边界恰落在提示点上时，避免推荐只有一行的极窄区域。
    if b - a < 8 && hi - lo >= 8 {
        if a == lo {
            b = hi.min(lo + 12);
        } else if b == hi {
            a = lo.max(hi.saturating_sub(12));
        }
    }
    // 紧贴边缘的零星几格并入首区，避免下一区在图上变成不可点击的细线。
    if a - lo < 7 {
        a = lo;
    }
    if hi - b < 7 {
        b = hi;
    }
    let mut pieces = vec![(a, b)];
    if lo < a {
        pieces.push((lo, a - 1));
    }
    if b < hi {
        pieces.push((b + 1, hi));
    }
    pieces
}

/// 区域最多 9 个。子集动态规划穷尽从首区出发的所有访问顺序，不要求返回。
/// 距离按千分之一格取整，整数计算保证桌面和网页顺序一致。
fn order_stops(zones: &mut [Area]) {
    let n = zones.len();
    if n < 3 {
        return;
    }
    let mut lengths = [[0_u32; 9]; 9];
    for (i, &a) in zones.iter().enumerate() {
        for (j, &b) in zones.iter().enumerate().take(i) {
            let square = a.center().distance2(b.center());
            let d = (u64::from(square) * 1_000_000).isqrt() as u32;
            lengths[i][j] = d;
            lengths[j][i] = d;
        }
    }
    let all = (1_usize << n) - 2;
    let mut costs = vec![[0_u32; 9]; all / 2 + 1];
    let mut picks = vec![[0_u8; 9]; all / 2 + 1];
    for mask in (2..=all).step_by(2) {
        for (here, distances) in lengths.iter().enumerate().take(n) {
            if mask & (1 << here) != 0 {
                continue;
            }
            let mut best = u32::MAX;
            let mut bits = mask;
            while bits != 0 {
                let dst = bits.trailing_zeros() as usize;
                let rest = mask ^ (1 << dst);
                let distance = distances[dst] + costs[rest / 2][dst];
                if distance < best {
                    best = distance;
                    picks[mask / 2][here] = dst as u8;
                }
                bits &= bits - 1;
            }
            costs[mask / 2][here] = best;
        }
    }
    let original = zones.to_vec();
    let (mut mask, mut here) = (all, 0);
    for z in zones.iter_mut().skip(1) {
        here = picks[mask / 2][here] as usize;
        *z = original[here];
        mask ^= 1 << here;
    }
}

impl Plan {
    pub fn make(q: Query, records: &[Record]) -> Result<Self, &'static str> {
        if q.map >= MAPS.len() {
            return Err("请重新选择地图");
        }
        let p = q.clue;
        if p.x > 999 || p.y > 999 {
            return Err("单个坐标不能超过 999");
        }
        let limit = q.cap.unwrap_or(Point::new(999, 999));
        if limit.x == 0 || limit.y == 0 {
            return Err("地图上限需大于 0，或留空");
        }
        let lo = Point::new(p.x.saturating_sub(50), p.y.saturating_sub(50));
        let hi = Point::new((p.x + 50).min(limit.x), (p.y + 50).min(limit.y));
        if lo.x > hi.x || lo.y > hi.y {
            return Err("范围与地图不相交，请核对上限或坐标");
        }
        let range = Area { lo, hi };
        let (gx, gy, reason) = guide(q);
        let (bx, by, nearby) = fit(q, records, gx, gy);
        let adjusted = gx != bx || gy != by;
        let xs = axis(lo.x, hi.x, p.x, bx);
        let ys = axis(lo.y, hi.y, p.y, by);
        let mut zones = Vec::with_capacity(xs.len() * ys.len());
        for &(y0, y1) in &ys {
            for &(x0, x1) in &xs {
                zones.push(Area {
                    lo: Point::new(x0, y0),
                    hi: Point::new(x1, y1),
                });
            }
        }
        order_stops(&mut zones);
        let center = zones[0].center();
        let conflict = |d: Bias, v: u16, c: u16| {
            matches!(d, Bias::Smaller) && c > v || matches!(d, Bias::Larger) && c < v
        };
        let reason =
            if !range.contains(p) || conflict(bx, p.x, center.x) || conflict(by, p.y, center.y) {
                "提示贴近边界，已调整首查区域"
            } else if adjusted {
                "方向已按附近实录调整"
            } else {
                reason
            };
        Ok(Self {
            query: q,
            range,
            zones,
            reason,
            nearby,
            adjusted,
        })
    }
    pub fn record(&self, actual: Point) -> Record {
        Record {
            query: self.query,
            actual,
            in_first: self.zones[0].contains(actual),
            in_range: self.range.contains(actual),
        }
    }
}
