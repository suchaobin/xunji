//! 归一化为小网格内的笔画覆盖率，外加宽高比。训练和推断共用。
pub const W: usize = 10;
pub const H: usize = 14;
pub const INPUT: usize = W * H + 1;
pub const HIDDEN: usize = 40;
pub const CLASS: usize = 11; // 0..9 和其他字符
pub const PARAMS: usize = (INPUT + 1) * HIDDEN + (HIDDEN + 1) * CLASS;

pub fn features(width: usize, height: usize, pixel: impl Fn(usize, usize) -> bool) -> [f32; INPUT] {
    let mut out = [0f32; INPUT];
    for y in 0..height {
        let top = H * y;
        let end = top + H;
        for x in 0..width {
            if !pixel(x, y) {
                continue;
            }
            let left = W * x;
            let right = left + W;
            for iy in top / height..=(end - 1) / height {
                let cy = end.min((iy + 1) * height) - top.max(iy * height);
                for ix in left / width..=(right - 1) / width {
                    let cx = right.min((ix + 1) * width) - left.max(ix * width);
                    out[iy * W + ix] += (cx * cy) as f32;
                }
            }
        }
    }
    for v in &mut out[..W * H] {
        *v = *v * 2. / (width * height) as f32 - 1.;
    }
    out[W * H] = (width as f32 / height as f32 - 0.58) * 6.;
    out
}

pub fn layer<const M: usize, const N: usize>(input: &[f32; M], weights: &[f32]) -> [f32; N] {
    let mut result = [0.; N];
    for (row, out) in weights.chunks_exact(M + 1).zip(&mut result) {
        let mut sum = row[M];
        for k in 0..M {
            sum += row[k] * input[k];
        }
        *out = sum;
    }
    result
}

pub const SPLIT: usize = (INPUT + 1) * HIDDEN;
pub fn model(input: &[f32; INPUT], weights: &[f32]) -> ([f32; HIDDEN], [f32; CLASS]) {
    let mut hidden = layer(input, &weights[..SPLIT]);
    for k in &mut hidden {
        *k = k.max(0.0);
    }
    let mut probs = layer(&hidden, &weights[SPLIT..]);
    let m = probs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    for k in &mut probs {
        *k = (*k - m).exp();
    }
    let total = probs.iter().sum::<f32>();
    for k in &mut probs {
        *k /= total;
    }
    (hidden, probs)
}
