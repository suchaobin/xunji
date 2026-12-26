//! 离线坐标投影。默认底色由 Rust 生成，网格按当前投影在界面上绘制。
//! 图片左上为像素原点，坐标左下为原点。自选图仅在本次会话中保存为 RGB565。
use crate::ghost::{Area, MAPS, Point};
use crate::ui::{Rect, rect};
use crate::vision::{Image, Target};
use std::sync::{Arc, OnceLock};

// 估算用的坐标上限，与 MAPS 同序，包含端点。可在界面上手动修正。
const BOUNDS: [(u16, u16); MAPS.len()] = [
    (0, 0),     // 通用
    (638, 118), // 大唐境外
    (222, 150), // 傲来国
    (287, 142), // 建邺城
    (159, 209), // 长寿村
    (191, 119), // 朱紫国
    (163, 123), // 西梁女国
    (159, 119), // 宝象国
    (159, 119), // 江南野外
    (127, 143), // 女儿村
    (95, 71),   // 普陀山
    (99, 74),   // 五庄观
    (252, 167), // 天宫
    (159, 119), // 花果山
    (227, 169), // 北俱芦洲
    (190, 142), // 麒麟山
    (95, 191),  // 碗子山
    (95, 143),  // 波月洞
    (191, 143), // 女娲神迹
    (119, 89),  // 地狱迷宫三层
    (63, 47),   // 海底迷宫一层
    (351, 335), // 大唐国境
    (127, 127), // 东海湾
    (191, 167), // 长寿郊外
];

pub fn cap(index: usize) -> Option<Point> {
    let &(x, y) = BOUNDS.get(index)?;
    (x > 0 && y > 0).then_some(Point::new(x, y))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapMode {
    #[default]
    Full,
    Detail,
    Grid,
}

#[derive(Clone)]
pub struct Backdrop {
    bytes: Arc<[u8]>,
    custom: bool,
    pub image: Rect,
    pub content: Rect,
}

impl std::fmt::Debug for Backdrop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Backdrop")
            .field("image", &self.image)
            .field("content", &self.content)
            .field("custom", &self.custom())
            .finish()
    }
}

/// 只根据长宽比生成暗色画布。相同的场景尺寸无需存储任何游戏画面。
pub fn reference(index: usize) -> Option<Backdrop> {
    static CANVASES: [OnceLock<Backdrop>; MAPS.len()] = [const { OnceLock::new() }; MAPS.len()];
    let bounds = cap(index)?;
    let canvas = CANVASES[index].get_or_init(|| {
        let cols = i32::from(bounds.x) + 1;
        let rows = i32::from(bounds.y) + 1;
        let scale = (768 / cols.max(rows)).clamp(1, 5);
        let (w, h) = (cols * scale, rows * scale);
        let image = rect(0, 0, w, h);
        let mut pixels = Vec::with_capacity((w * h * 2) as usize);
        for y in 0..h {
            for x in 0..w {
                let u = 255 * x / w;
                let v = 255 * y / h;
                let r = 13 + u / 13;
                let g = 48 + (255 - v) / 7 + u / 16;
                let b = 61 + (255 - u) / 8 + (255 - v) / 15;
                let c = ((r >> 3) << 11 | (g >> 2) << 5 | (b >> 3)) as u16;
                pixels.extend_from_slice(&c.to_le_bytes());
            }
        }
        Backdrop {
            bytes: pixels.into(),
            custom: false,
            image,
            content: image,
        }
    });
    Some(canvas.clone())
}

impl Backdrop {
    pub fn custom(&self) -> bool {
        self.custom
    }
    pub fn pixels(&self) -> &[u8] {
        &self.bytes
    }
    pub fn from_selection(map: usize, img: Image<'_>) -> Result<Self, &'static str> {
        Target::Map.check(img.w, img.h)?;
        let sample = reference(map).ok_or("请先选择有名称的地图")?.content;
        let ratio = (img.w as f32 * sample.h as f32) / (img.h as f32 * sample.w as f32);
        if !(0.80..=1.25).contains(&ratio) {
            return Err("比例与所选地图不符，请只框完整的小地图");
        }
        // Bound memory even when large screen selections are supplied for every map.
        let factor = (img.w as f32 / 1024.).max(img.h as f32 / 800.).max(1.);
        let w = (img.w as f32 / factor).round() as usize;
        let h = (img.h as f32 / factor).round() as usize;
        let mut data = Vec::with_capacity(2 * w * h);
        let (mut light, mut dark) = (0usize, 0usize);
        let (mut min_l, mut max_l) = (255, 0);
        for y in 0..h {
            for x in 0..w {
                let [r, g, b] =
                    img.rgb((2 * x + 1) * img.w / (2 * w), (2 * y + 1) * img.h / (2 * h));
                let l = (r + 2 * g + b) / 4;
                min_l = min_l.min(l);
                max_l = max_l.max(l);
                light += usize::from(l > 30);
                dark += usize::from(l < 228);
                let rgb = (((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)) as u16;
                data.extend_from_slice(&rgb.to_le_bytes());
            }
        }
        if light.min(dark) < w * h / 25 {
            return Err("选区过暗或过亮，已保留原底图");
        }
        if max_l - min_l < 12 {
            return Err("选区缺少地形细节，已保留原底图");
        }
        let image = rect(0, 0, w as i32, h as i32);
        Ok(Self {
            bytes: data.into(),
            custom: true,
            image,
            content: image,
        })
    }

    /// Integer bilinear interpolation keeps detail sharp when zoomed.
    pub fn sample(&self, x256: i32, y256: i32) -> u32 {
        let x256 = x256.clamp(0, (self.image.w - 1) * 256);
        let y256 = y256.clamp(0, (self.image.h - 1) * 256);
        let (x, y) = (x256 / 256, y256 / 256);
        let x1 = (x + 1).min(self.image.w - 1);
        let y1 = (y + 1).min(self.image.h - 1);
        let (a, b) = ((x256 % 256) as u32, (y256 % 256) as u32);
        let bytes = self.pixels();
        let at = |u: i32, v: i32| {
            let k = ((v * self.image.w + u) * 2) as usize;
            let t = u32::from(u16::from_le_bytes([bytes[k], bytes[k + 1]]));
            let rb = ((t & 0xf800) << 8) | ((t & 31) << 3);
            let green = (t & 0x7e0) << 5;
            rb | ((rb >> 5) & 0x070007) | green | ((green >> 6) & 0x0300)
        };
        let mix = |p: u32, q: u32, t: u32| {
            let channel = |m: u32| (((p & m) * (256 - t) + (q & m) * t) >> 8) & m;
            channel(0xff00ff) | channel(0x00ff00)
        };
        mix(
            mix(at(x, y), at(x1, y), a),
            mix(at(x, y1), at(x1, y1), a),
            b,
        )
    }
}

/// A drawing operation and its coordinate transform are kept together. Zoom never
/// introduces a second map scale or a different vertical origin.
#[derive(Clone, Debug)]
pub struct Panel {
    pub photo: Backdrop,
    pub src: Rect,
    pub dest: Rect,
    pub cap: Point,
}

pub fn intersect(a: Rect, b: Rect) -> Option<Rect> {
    let l = a.x.max(b.x);
    let t = a.y.max(b.y);
    let w = a.right().min(b.right()) - l;
    let h = a.bottom().min(b.bottom()) - t;
    (w > 0 && h > 0).then_some(rect(l, t, w, h))
}

fn fit(src: Rect, slot: Rect) -> Rect {
    let scale = (slot.w as f64 / src.w as f64).min(slot.h as f64 / src.h as f64);
    let w = ((src.w as f64 * scale).round() as i32).max(1);
    let h = ((src.h as f64 * scale).round() as i32).max(1);
    rect(slot.x + (slot.w - w) / 2, slot.y + (slot.h - h) / 2, w, h)
}

impl Panel {
    pub fn new(photo: Backdrop, cap: Point, slot: Rect, focus: Option<Area>) -> Self {
        let image = photo.image;
        let mut panel = Self {
            photo,
            cap,
            src: image,
            dest: image,
        };
        if let Some(a) = focus {
            let target = panel.area(a);
            // Expand a preview to the available aspect ratio, keep the subject
            // inside the map and avoid zooming into a handful of source pixels.
            let aspect = slot.w as f64 / slot.h as f64;
            let max_w = image.w as f64;
            let max_h = image.h as f64;
            let min_w = (target.w as f64 * 1.54).max(max_w.min(106.)).min(max_w);
            let min_h = (target.h as f64 * 1.54).max(max_h.min(75.)).min(max_h);
            let mut w = min_w.max(min_h * aspect).min(max_w);
            let mut h = min_h.max(w / aspect).min(max_h);
            w = (h * aspect).max(min_w).min(max_w);
            h = (w / aspect).max(min_h).min(max_h);
            let (w, h) = (w.round() as i32, h.round() as i32);
            panel.src = rect(
                (target.cx() - w / 2).clamp(0, image.w - w),
                (target.cy() - h / 2).clamp(0, image.h - h),
                w,
                h,
            );
        }
        panel.dest = fit(panel.src, slot);
        panel
    }

    fn project(&self, x2: i32, y2: i32) -> (i32, i32) {
        let c = self.photo.content;
        let (s, d) = (self.src, self.dest);
        // Half-cell coordinates avoid staging through rounded source pixels.
        let axis = |v: i32, n: u16, origin: i32, size: i32, crop: (i32, i32), dst: (i32, i32)| {
            let native = origin as f64 + (v as f64 * size as f64) / (2. * (f64::from(n) + 1.));
            dst.0 + ((native - crop.0 as f64) * dst.1 as f64 / crop.1 as f64).round() as i32
        };
        (
            axis(x2, self.cap.x, c.x, c.w, (s.x, s.w), (d.x, d.w)),
            axis(
                2 * (i32::from(self.cap.y) + 1) - y2,
                self.cap.y,
                c.y,
                c.h,
                (s.y, s.h),
                (d.y, d.h),
            ),
        )
    }
    pub fn position(&self, p: Point) -> Option<(i32, i32)> {
        if p.x > self.cap.x || p.y > self.cap.y {
            return None;
        }
        let (x, y) = self.project(2 * i32::from(p.x) + 1, 2 * i32::from(p.y) + 1);
        let d = self.dest;
        (x >= d.x && x <= d.right() && y >= d.y && y <= d.bottom())
            .then(|| (x.min(d.right() - 1), y.min(d.bottom() - 1)))
    }
    /// Convert a pointer in the utility's own canvas to a cell. The image
    /// and any zoom crop use the same transform as the red search box.
    pub fn point_at(&self, x: f64, y: f64) -> Option<Point> {
        let (d, s, c) = (self.dest, self.src, self.photo.content);
        let cell = |p: f64, screen: (i32, i32), crop: (i32, i32), content: (i32, i32), max: u16| {
            let t = (p - f64::from(screen.0)) / f64::from(screen.1);
            if !(0.0..1.0).contains(&t) {
                return None;
            }
            let a = (f64::from(crop.0 - content.0) + t * f64::from(crop.1)) / f64::from(content.1);
            (0.0..1.0)
                .contains(&a)
                .then(|| ((a * (f64::from(max) + 1.)) as u16).min(max))
        };
        let col = cell(x, (d.x, d.w), (s.x, s.w), (c.x, c.w), self.cap.x)?;
        let row = cell(y, (d.y, d.h), (s.y, s.h), (c.y, c.h), self.cap.y)?;
        Some(Point::new(col, self.cap.y - row))
    }
    pub fn area(&self, a: Area) -> Rect {
        let (x, t) = self.project(i32::from(a.lo.x) * 2, (i32::from(a.hi.y) + 1) * 2);
        let (r, b) = self.project((i32::from(a.hi.x) + 1) * 2, i32::from(a.lo.y) * 2);
        // Retain the last single cell when the fitted map is smaller than its coordinate grid.
        let x = if a.lo.x <= self.cap.x && self.src.right() == self.photo.image.right() {
            x.min(self.dest.right() - 1)
        } else {
            x
        };
        let t = if a.hi.y <= self.cap.y && self.src.bottom() == self.photo.image.bottom() {
            t.min(self.dest.bottom() - 1)
        } else {
            t
        };
        rect(x, t, (r - x).max(1), (b - t).max(1))
    }
    pub fn visible(&self, a: Area) -> Option<Rect> {
        intersect(self.area(a), self.dest)
    }
}
