//! 图标只存统计量和比较位，不嵌入、显示或还原图像。全部计算在选区内完成。
use crate::vision::Image;

#[derive(Debug, Clone, Copy)]
pub struct Print {
    // 亮度、横纵梯度、红绿及蓝黄对比
    bits: [u64; 5],
    // 平均色、对比度和各通道的直方图
    stats: [u8; 18],
}
impl Print {
    pub fn parse(hex: &str) -> Option<Self> {
        if hex.len() != 116 || !hex.is_ascii() {
            return None;
        }
        let mut bits = [0; 5];
        for (i, n) in bits.iter_mut().enumerate() {
            *n = u64::from_str_radix(&hex[i * 16..i * 16 + 16], 16).ok()?;
        }
        let mut stats = [0; 18];
        for (i, n) in stats.iter_mut().enumerate() {
            *n = u8::from_str_radix(&hex[80 + i * 2..82 + i * 2], 16).ok()?;
        }
        Some(Self { bits, stats })
    }

    pub fn distance(&self, other: &Self) -> u32 {
        let delta = |i: usize| (self.bits[i] ^ other.bits[i]).count_ones();
        let color = |range: std::ops::Range<usize>| {
            range
                .map(|i| u32::from(self.stats[i].abs_diff(other.stats[i])))
                .sum::<u32>()
        };
        3 * delta(0)
            + 2 * (delta(1) + delta(2))
            + delta(3)
            + delta(4)
            + color(0..3) / 2
            + color(3..6) / 2
            + color(6..18) / 8
    }

    pub fn detailed(&self) -> bool {
        self.stats[3..6].iter().any(|&v| v >= 11)
    }

    /// 在 8 × 8 网格内做分层采样。外沿使用千分比，以兼容不同 DPI。
    pub fn from_image(img: Image<'_>, edges: [usize; 4]) -> Self {
        let axis = |len: usize, a: usize, b: usize| {
            let mut pos = [0usize; 32];
            for (i, n) in pos.iter_mut().enumerate() {
                *n = (len * (a * 64 + (2 * i + 1) * (1000 - a - b)) / 64000).min(len - 1);
            }
            pos
        };
        let xs = axis(img.w, edges[0], edges[2]);
        let ys = axis(img.h, edges[1], edges[3]);
        let mut pixels = [[0i32; 3]; 64];
        let mut sum = [0i32; 3];
        let mut hist = [0i32; 12];
        for (v, &y) in ys.iter().enumerate() {
            for (u, &x) in xs.iter().enumerate() {
                let rgb = img.rgb(x, y);
                for ch in 0..3 {
                    let value = rgb[ch];
                    pixels[(v / 4) * 8 + u / 4][ch] += value;
                    sum[ch] += value;
                    hist[ch * 4 + (value as usize >> 6)] += 1;
                }
            }
        }
        let luma = |[r, g, b]: [i32; 3]| r + 2 * g + b;
        let mut bits = [0u64; 5];
        let mut dev = [0; 3];
        for (i, &p) in pixels.iter().enumerate() {
            for ch in 0..3 {
                dev[ch] += (p[ch] - sum[ch] / 64).abs();
            }
            let [r, g, b] = p;
            let x = i % 8;
            let y = i / 8;
            let values = [
                luma(p) * 64 > luma(sum),
                luma(pixels[y * 8 + (x + 1).min(7)]) > luma(pixels[y * 8 + x.saturating_sub(1)]),
                luma(pixels[(y + 1).min(7) * 8 + x]) > luma(pixels[y.saturating_sub(1) * 8 + x]),
                (r - g) * 64 > sum[0] - sum[1],
                (2 * b - r - g) * 64 > 2 * sum[2] - sum[0] - sum[1],
            ];
            for (d, v) in bits.iter_mut().zip(values) {
                *d = (*d << 1) | v as u64;
            }
        }
        let mut stats = [0u8; 18];
        for ch in 0..3 {
            stats[ch] = (sum[ch] / 1024) as u8;
            stats[3 + ch] = (dev[ch] / 1024) as u8;
        }
        for (k, n) in hist.iter().enumerate() {
            stats[k + 6] = (n / 8) as u8;
        }
        Self { bits, stats }
    }
}
