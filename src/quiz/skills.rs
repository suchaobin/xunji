use super::{catalog::icons, fingerprint::Print};
use crate::vision::{Image, Target};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillRead {
    pub(super) ids: [u16; 3],
    pub(super) certain: bool,
}

// 在平坦的题面底色与图标外框之间找明显的颜色跳变。
// 每个方向只检查近端边缘。该候选与固定采样并存，避免吞掉图标内的留白。
fn frame(img: Image<'_>) -> [usize; 4] {
    std::array::from_fn(|edge| {
        let (width, height) = if edge % 2 == 0 {
            (img.w, img.h)
        } else {
            (img.h, img.w)
        };
        let line = |x: usize, y: usize| match edge {
            0 => img.rgb(x, y),
            1 => img.rgb(y, x),
            2 => img.rgb(img.w - 1 - x, y),
            _ => img.rgb(y, img.h - 1 - x),
        };
        let mut best = (35, 0);
        for x in 1..=width / 4 {
            let diff: i32 = (0..12)
                .map(|i| {
                    let y = height * (i + 4) / 20;
                    let a = line(x - 1, y);
                    let b = line(x, y);
                    ((a[0] - b[0]).abs() + 2 * (a[1] - b[1]).abs() + (a[2] - b[2]).abs()) / 4
                })
                .sum::<i32>()
                / 12;
            if diff > best.0 {
                best = (diff, x)
            }
            if diff > 72 {
                break;
            }
        }
        (best.1 * 1000 + width / 2) / width
    })
}

// 只允许小幅边距和偏心修正，不在整屏滑动搜索图标。
pub fn recognize(img: Image<'_>) -> Result<SkillRead, &'static str> {
    Target::Skill.check(img.w, img.h)?;
    let db = icons();
    if db.len() < 3 {
        return Err("图标库没有就绪，请改用技能名搜索");
    }
    let mut best = vec![u32::MAX; db.len()];
    let mut sample = |rect, penalty| {
        let fp = Print::from_image(img, rect);
        if fp.detailed() {
            for (dist, entry) in best.iter_mut().zip(db) {
                *dist = (*dist)
                    .min((fp.distance(&entry.print)).min(fp.distance(&entry.inner) + 3) + penalty);
            }
        }
    };
    let edges = frame(img);
    sample(edges, 0);
    let center =
        std::array::from_fn(|i| edges[i] + (1000 - edges[i] - edges[(i + 2) % 4]) * 110 / 1000);
    sample(center, 2);
    // 常见 40 像素图标左右各留数像素时，优先补一次整像素对齐。
    for side in [32, 34, 36, 38, 40, 42, 44, 48, 50, 56, 60, 64, 80] {
        if side <= img.w.min(img.h) && side * 2 >= img.w.max(img.h) {
            let a = ((img.w - side) * 500 + img.w / 2) / img.w;
            let b = ((img.h - side) * 500 + img.h / 2) / img.h;
            sample([a, b, a, b], 2);
        }
    }
    // 右边和下边同时存在外框时，再按估算出的图标宽度进行一次相对定位。
    // 轻微偏移对十几像素宽的笔画影响很大，保留未经校正的候选。
    let offset = edges[2].min(edges[3]);
    let adjust =
        (offset > 5 && offset <= 180 && edges[2].abs_diff(edges[3]) < 30).then_some(offset);
    for start in std::iter::once(0).chain(adjust) {
        for gap in [0, 25, 50, 75, 100, 110, 125, 150, 175, 200, 225, 250] {
            let border = start + ((1000 - 2 * start) * gap + 500) / 1000;
            let d = (((1000 - 2 * start) * 32 + 500) / 1000) as i32;
            let penalty = if start == 0 { (border / 20) as u32 } else { 1 };
            sample([border; 4], penalty);
            for (x, y) in [
                (-d, 0),
                (d, 0),
                (0, -d),
                (0, d),
                (d, d),
                (-d, d),
                (-d, -d),
                (d, -d),
            ] {
                let shift = |v: i32| (border as i32 + v).max(0) as usize;
                sample([shift(x), shift(y), shift(-x), shift(-y)], penalty + 2);
            }
        }
    }
    let mut order: Vec<_> = (0..db.len()).collect();
    order.sort_unstable_by_key(|&i| (best[i], i));
    let first = best[order[0]];
    let second = best[order[1]];
    if first > 198 || (first > 165 && second < first + 17) {
        return Err("图标不够清晰或未收录，请贴边重框或按名称查询");
    }
    Ok(SkillRead {
        ids: [order[0] as u16, order[1] as u16, order[2] as u16],
        certain: first <= 150 && (second >= first + 29 || first <= 55),
    })
}
