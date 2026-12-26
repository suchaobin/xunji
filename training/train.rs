//! 可选。仅用 Windows 自带字体离屏合成训练样本，不需要下载训练集或机器学习库。
//! 在 xunji 根目录运行 rustc --edition 2024 -O training/train.rs -o train.exe 然后运行 train.exe。
#[path = "../src/vision/features.rs"]
mod features;
#[allow(dead_code)]
#[path = "../src/desktop/ffi.rs"]
mod ffi;
mod render;
use features::*;
use render::Canvas;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 22) as usize
    }
    fn uniform(&mut self) -> f32 {
        (self.next() % 100000) as f32 / 100000.
    }
}

fn dataset(r: &mut Rng) -> Vec<([f32; INPUT], usize)> {
    let mut samples = vec![];
    let mut can = Canvas::new(52, 52);
    let rejected: Vec<_> =
        "()（）[]【】丨一十,，+Xx/口大小洞在外内坐标地图鬼王附近消灭怪物场景法师官府个二回东海"
            .chars()
            .collect();
    let fonts = [
        "SimSun",
        "SimHei",
        "Microsoft YaHei",
        "Arial",
        "Tahoma",
        "Verdana",
        "Segoe UI",
        "Consolas",
        "DengXian",
        "KaiTi",
        "Times New Roman",
        "Courier New",
    ];
    for (f, font) in fonts.iter().enumerate() {
        for h in [11, 12, 13, 14, 15, 16, 17, 18, 20, 22, 24, 26, 32, 39] {
            for &(weight, q) in &[(400, 3), (400, 4), (700, 4), (400, 5)] {
                for k in 0..14 {
                    let ch = if k < 10 {
                        char::from(b'0' + k as u8)
                    } else {
                        rejected[r.next() % rejected.len()]
                    };
                    can.clear(0);
                    can.draw(&ch.to_string(), (font, h, weight, q), 3, 2, 0xffffff);
                    let buf = can.data();
                    let bytes: Vec<_> = buf
                        .chunks_exact(4)
                        .map(|p| ((p[0] as u16 + p[1] as u16 * 2 + p[2] as u16) / 4) as u8)
                        .collect();
                    let levels = if q == 3 { 1 } else { 3 };
                    for t in 0..levels {
                        let thresh = match t {
                            0 => 117,
                            1 => 69,
                            _ => 170,
                        };
                        let (mut x0, mut x1, mut y0, mut y1) = (52, 0, 52, 0);
                        for (i, &p) in bytes.iter().enumerate() {
                            if p >= thresh {
                                x0 = x0.min(i % 52);
                                x1 = x1.max(i % 52 + 1);
                                y0 = y0.min(i / 52);
                                y1 = y1.max(i / 52 + 1);
                            }
                        }
                        if y1 < y0 + 6 || x1 <= x0 || x1 - x0 > y1 - y0 + 2 {
                            continue;
                        }
                        let a = features(x1 - x0, y1 - y0, |x, y| {
                            bytes[(y0 + y) * 52 + x0 + x] >= thresh
                        });
                        samples.push((a, k.min(10)));
                        if f <= 2 && h < 19 {
                            samples.push((a, k.min(10)));
                        }
                    }
                }
            }
        }
    }
    samples
}

fn main() {
    let mut r = Rng(3456721);
    let mut samples = dataset(&mut r);
    println!("{} synthetic samples", samples.len());
    let mut w: Vec<f32> = (0..PARAMS).map(|_| (r.uniform() - 0.5) * 0.20).collect();
    let mut g = vec![0.; PARAMS];
    let mut vel = vec![0.; PARAMS];
    for epoch in 0..18 {
        let mut hits = 0;
        for i in 0..samples.len() {
            let k = i + r.next() % (samples.len() - i);
            samples.swap(i, k);
        }
        for batch in samples.chunks(56) {
            g.fill(0.);
            for (input, label) in batch {
                let mut a = *input;
                if epoch < 16 {
                    for v in &mut a {
                        *v += (r.uniform() - 0.5) * 0.19;
                        if r.next() % 157 == 0 {
                            *v = -*v;
                        }
                    }
                }
                let (hidden, mut output) = model(&a, &w);
                if output[*label] > 0.5 {
                    hits += 1;
                }
                output[*label] -= 1.;
                let mut back = [0f32; HIDDEN];
                for (i, &d) in output.iter().enumerate() {
                    let off = SPLIT + i * (HIDDEN + 1);
                    for k in 0..HIDDEN {
                        back[k] += w[off + k] * d;
                        g[off + k] += hidden[k] * d;
                    }
                    g[off + HIDDEN] += d;
                }
                for j in 0..HIDDEN {
                    if hidden[j] == 0. {
                        continue;
                    }
                    let off = j * (INPUT + 1);
                    for k in 0..INPUT {
                        g[off + k] += back[j] * a[k];
                    }
                    g[off + INPUT] += back[j];
                }
            }
            let rate = if epoch < 10 {
                0.020
            } else if epoch < 15 {
                0.007
            } else {
                0.002
            };
            for i in 0..PARAMS {
                vel[i] = 0.87 * vel[i] + rate * (g[i] / batch.len() as f32 + 0.00012 * w[i]);
                w[i] -= vel[i];
            }
        }
        if epoch % 5 == 0 || epoch == 17 {
            println!("epoch {epoch}: {hits} confident matches");
        }
    }
    let bytes: Vec<_> = w.iter().flat_map(|v| v.to_le_bytes()).collect();
    let path = std::env::args()
        .nth(1)
        .unwrap_or("src/vision/digits.bin".to_owned());
    std::fs::write(path, bytes).unwrap();
}
