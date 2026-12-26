//! Desktop recognizer for a user-selected task tracker. It only accepts a
//! bounded pixel buffer. Text and intermediate tensors live for a single call.
mod ort;
mod vote;
use ort::{Graph, Runtime};
use std::sync::atomic::{AtomicBool, Ordering};
pub(super) use vote::UNCERTAIN;
use xunji::{
    ghost::Kind,
    vision::{self, ClueRead, Image},
};

pub(super) struct Reader {
    net: Runtime,
    chars: Vec<char>,
}
#[derive(Debug, Clone, Copy)]
struct Row {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    gap: bool,
    green: bool,
    red: bool,
}
impl Row {
    fn full(img: Image<'_>) -> Self {
        Self {
            x: 0,
            y: 0,
            w: img.w,
            h: img.h,
            gap: false,
            green: false,
            red: true,
        }
    }
    fn starts_task(&self, s: &str) -> bool {
        if self.gap {
            return true;
        }
        if !self.green {
            return false;
        }
        // Some display styles colour scene names and coordinates green too.
        // A green fragment of a wrapped clue is not itself a new heading.
        !s.starts_with(['去', '到', '（', '(', ',', '，', '、'])
            && !s.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '０'..='９'))
            && !s.contains("附近")
            && !s.contains("处抓")
            && !xunji::ghost::MAPS[1..]
                .iter()
                .any(|m| m.contains(s) || s.contains(m))
    }
    fn inset(mut self) -> Self {
        if self.h >= 12 {
            let shift = (self.h + 6) / 13;
            self.y += shift;
            // At 12 px, removing a third row of pixels can truncate a
            // digit's bottom stroke. Leave a minimum of ten for this pass.
            self.h -= shift + (self.h + 3) / 8;
        }
        self
    }
}

#[derive(Debug, Clone, Copy)]
struct Band {
    l: usize,
    r: usize,
    top: usize,
    bottom: usize,
    center: usize,
}

// A text detector produces narrow central bands inside the actual strokes.
// Find row valleys before expanding these bands. No assumption about the
// number of lines in a quest or how many pixels its font occupies.
fn bands(data: &[f32], stride: usize, w: usize, h: usize) -> Vec<Band> {
    let mut profile = vec![0; h];
    for (y, row) in data.chunks_exact(stride).take(h).enumerate() {
        profile[y] = row[..w].iter().filter(|&&n| n > 0.32).count();
    }
    let min = (w / 28).clamp(4, 13);
    let mut parts = Vec::new();
    let mut start = 0;
    // A final zero flushes a line that touches the edge of the selection.
    for (y, width) in profile.iter().copied().chain([0]).enumerate() {
        if width >= min {
            continue;
        }
        if y >= start + 2 {
            parts.push((start, y));
        }
        start = y + 1;
    }
    let mut result = vec![];
    while let Some((top, bottom)) = parts.pop() {
        if bottom - top > 8 {
            // One narrow strip can bridge adjacent lines with no blank pixels.
            let mut split = None;
            let mut best = 0.42;
            for y in top + 3..bottom - 3 {
                let left = *profile[y.saturating_sub(12).max(top)..y]
                    .iter()
                    .max()
                    .unwrap();
                let right = *profile[y + 1..(y + 13).min(bottom)].iter().max().unwrap();
                let ratio = profile[y] as f32 / left.min(right).max(1) as f32;
                if ratio < best {
                    best = ratio;
                    split = Some(y);
                }
            }
            if let Some(y) = split {
                parts.push((top, y));
                parts.push((y + 1, bottom));
                continue;
            }
        }
        let (mut l, mut r, mut mass, mut weighted) = (w, 0, 0, 0);
        for y in top..bottom {
            let row = &data[y * stride..y * stride + w];
            if let (Some(a), Some(b)) = (
                row.iter().position(|&v| v > 0.32),
                row.iter().rposition(|&v| v > 0.32),
            ) {
                l = l.min(a);
                r = r.max(b + 1);
                mass += profile[y];
                weighted += profile[y] * (2 * y + 1);
            }
        }
        if r > l + 3 && mass > 0 {
            result.push(Band {
                l,
                r,
                top,
                bottom,
                center: (weighted + mass) / (mass * 2),
            });
        }
    }
    result.sort_by_key(|r| r.center);
    result
}

#[derive(Debug, Clone, Copy)]
enum Treatment {
    Color,
    Red,
    Ink,
    Negative,
    Boost,
    Compact,
    RedContrast,
    Wide,
    Contrast,
}

#[derive(Debug, Clone)]
struct Text {
    value: String,
    confidence: Vec<u8>,
}

fn channel([r, g, b]: [i32; 3], c: usize, style: Treatment) -> f32 {
    let v = [b, g, r][c];
    let x = match style {
        Treatment::Color | Treatment::Compact | Treatment::Wide => v,
        Treatment::Negative => 255 - v,
        Treatment::Contrast => v * 2 - 64,
        Treatment::RedContrast => 255 - (r * 2 - g.max(b) - 30),
        Treatment::Boost => {
            if c == 2 {
                r * 2 - 50
            } else {
                v * 5 / 4
            }
        }
        Treatment::Red => 255 - (r * 3 / 2 - g.max(b) / 2 - 15),
        Treatment::Ink => 255 - (r - g.max(b)).max(g - r.max(b)).max(r.min(g)).max(b.min(g)) * 2,
    };
    x.clamp(0, 255) as f32
}

impl Reader {
    pub(super) fn new(stop: &AtomicBool) -> Option<Self> {
        let net = Runtime::new(stop)?;
        let mut chars = vec!['\0'];
        chars.extend(
            include_str!("../../../res/ocr/characters.txt")
                .lines()
                .filter_map(|s| s.chars().next()),
        );
        chars.push(' ');
        (chars.len() == 6625).then_some(Self { net, chars })
    }
    fn rows(&self, img: Image<'_>, stop: &AtomicBool) -> Option<Vec<Row>> {
        let (w, h) = (img.w, img.h);
        if h <= 35 || h <= 55 && w >= h * 5 {
            return Some(vec![Row::full(img)]);
        }
        self.detect_rows(img, stop)
    }

    fn detect_rows(&self, img: Image<'_>, stop: &AtomicBool) -> Option<Vec<Row>> {
        let (w, h) = (img.w, img.h);
        // Dense red lines on textured backgrounds can merge at the native scale.
        // Keep narrow columns sharp, and bound the amount of detector work.
        let width = (w * 2).min(448);
        let height = (width * h / w).max(1);
        let stride = width.next_multiple_of(32);
        let mut result = vec![];
        let mut from = 0;
        while from < height {
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            let count = (height - from).min(928);
            let rows = count.next_multiple_of(32);
            let size = stride * rows;
            let mut input = vec![-1.8; size * 3];
            for y in 0..count {
                for x in 0..width {
                    let [r, g, b] = img.rgb(
                        (2 * x + 1) * w / (2 * width),
                        (2 * (from + y) + 1) * h / (2 * height),
                    );
                    for (c, v) in [b, g, r].into_iter().enumerate() {
                        input[c * size + y * stride + x] =
                            (v as f32 / 255. - [0.485, 0.456, 0.406][c]) / [0.229, 0.224, 0.225][c];
                    }
                }
            }
            let heat = self.net.run(Graph::Detect, stride, rows, &mut input)?;
            let last = from + count >= height;
            for mut band in bands(&heat, stride, width, count) {
                if from > 0 && band.center < 40 || !last && band.center >= count - 40 {
                    continue;
                }
                band.top += from;
                band.bottom += from;
                band.center += from;
                result.push(band);
            }
            if last {
                break;
            }
            from += count - 80;
        }
        if result.is_empty() {
            return Some(if h <= 75 || w > 3 * h {
                vec![Row::full(img)]
            } else {
                vec![]
            });
        }
        let mut out = vec![];
        for (i, b) in result.iter().enumerate() {
            let span = b.bottom - b.top;
            let prior = i
                .checked_sub(1)
                .map(|i| b.center.saturating_sub(result[i].center));
            let next = result.get(i + 1).map(|n| n.center.saturating_sub(b.center));
            let nearest = prior.into_iter().chain(next).min().unwrap_or(2 * span);
            let expected = nearest.clamp((span * 7 / 5).max(4), (span * 3).max(5));
            let pad = |gap: Option<usize>| {
                let n = gap.filter(|&v| v < expected * 3 / 2).unwrap_or(expected);
                ((n * 55 + 50) / 100).max(span / 2 + 1)
            };
            let conv = |y: usize| (y * h + height / 2) / height;
            let y0 = conv(b.center.saturating_sub(pad(prior))).min(h);
            let y1 = conv(b.center + pad(next)).min(h);
            let mut x0 = b.l.saturating_sub(expected) * w / width;
            let mut x1 = ((b.r + expected) * w / width).min(w);
            // The detector can lose the left half of a low-contrast text line.
            // A partial box could silently chop a leading digit. Read the full
            // horizontal band for prose or an off-centre fragment.
            if (b.r - b.l) * 10 >= width * 3 || b.l * 4 >= width {
                x0 = 0;
                x1 = w;
            }
            if y1 < y0 + 5 || x1 < x0 + 6 {
                continue;
            }
            let mut green = 0;
            let mut ink = 0;
            let mut red = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    let [r, g, b] = img.rgb(x, y);
                    green += usize::from(g > 105 && g > r + 50 && g > b + 30);
                    red += usize::from(r > 110 && r > g + 50 && r > b + 40);
                    ink += usize::from(r.max(g).max(b) > 125);
                }
            }
            let heading =
                green > 6 && green * 5 > ink && green > red * 2 && (b.r - b.l) * 10 < width * 7;
            out.push(Row {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
                gap: prior.is_some_and(|v| v * 2 > expected * 5),
                green: heading,
                red: red > 7 && red * 12 > ink,
            });
        }
        Some(out)
    }

    fn line(&self, img: Image<'_>, row: Row, style: Treatment) -> Option<Text> {
        let wide = match style {
            Treatment::Compact => 43,
            Treatment::Boost => 54,
            Treatment::Wide => 55,
            _ => 48,
        };
        let cols = (row.w * wide / row.h).clamp(18, 936);
        let w = (cols + 24).next_multiple_of(8);
        let light = matches!(
            style,
            Treatment::Red | Treatment::Ink | Treatment::Negative | Treatment::RedContrast
        );
        let mut rgb = vec![if light { 1. } else { -1. }; 3 * w * 48];
        for y in 0..48 {
            let yf = ((y as f32 + 0.5) * row.h as f32 / 48. - 0.5).max(0.);
            let top = yf as usize;
            let bottom = (top + 1).min(row.h - 1);
            let ry = yf.fract();
            for x in 0..cols {
                let xf = ((x as f32 + 0.5) * row.w as f32 / cols as f32 - 0.5).max(0.);
                let left = xf as usize;
                let right = (left + 1).min(row.w - 1);
                let rx = xf.fract();
                let pixels = [
                    img.rgb(row.x + left, row.y + top),
                    img.rgb(row.x + right, row.y + top),
                    img.rgb(row.x + left, row.y + bottom),
                    img.rgb(row.x + right, row.y + bottom),
                ];
                for c in 0..3 {
                    let [a, b, d, e] = pixels.map(|p| channel(p, c, style));
                    let v = (a * (1. - rx) + b * rx) * (1. - ry) + (d * (1. - rx) + e * rx) * ry;
                    rgb[(c * 48 + y) * w + 12 + x] = v / 127.5 - 1.;
                }
            }
        }
        let tokens = self.net.run(Graph::Read, w, 48, &mut rgb)?;
        let mut prev = 0;
        let mut value = String::new();
        let mut confidence = Vec::<u8>::new();
        for token in tokens.chunks_exact(self.chars.len()) {
            let mut best = 0;
            for j in 1..token.len() {
                if token[j] > token[best] {
                    best = j;
                }
            }
            if best > 0 && !self.chars[best].is_whitespace() {
                let score = (token[best] * 100.) as u8;
                if best == prev {
                    if let Some(last) = confidence.last_mut() {
                        *last = (*last).max(score);
                    }
                } else {
                    value.push(self.chars[best]);
                    confidence.push(score);
                }
            }
            prev = best;
        }
        Some(Text { value, confidence })
    }

    pub(super) fn question(
        &self,
        img: Image<'_>,
        stop: &AtomicBool,
    ) -> Result<xunji::quiz::Question, &'static str> {
        const MISS: &str = "题干不清晰，请缩小选区或手动输入关键词";
        vision::Target::Question.check(img.w, img.h)?;
        if stop.load(Ordering::Relaxed) {
            return Err(STOPPED);
        }
        let rows = if img.h <= 23 {
            vec![Row::full(img)]
        } else {
            self.detect_rows(img, stop).ok_or(MISS)?
        };
        if rows.len() > 8 {
            return Err("选区包含太多行，请只框题干");
        }
        let mut all = String::new();
        for row in rows {
            let mut picked = String::new();
            let mut best = 0;
            for style in [Treatment::Color, Treatment::Negative, Treatment::Compact] {
                if stop.load(Ordering::Relaxed) {
                    return Err(STOPPED);
                }
                let Some(text) = self.line(img, row, style) else {
                    continue;
                };
                let n = text.confidence.len();
                if n == 0 {
                    continue;
                }
                let avg = text.confidence.iter().map(|&c| c as usize).sum::<usize>() / n;
                let score = avg + n.min(18);
                if score > best && avg >= 60 {
                    picked = text.value;
                    best = score;
                }
                if avg >= 93 && n > 3 {
                    break;
                }
            }
            if picked.is_empty() {
                return Err(MISS);
            }
            all.push_str(&picked);
            if all.ends_with(['?', '？']) {
                break;
            }
        }
        if all.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
            return Err(MISS);
        }
        if all.encode_utf16().count() > 96 {
            return Err("题干太长，请框主要文字或输入关键词");
        }
        Ok(xunji::quiz::Question::new(&all))
    }
}

const STOPPED: &str = "识别已停止";
const UNAVAILABLE: &str = "整栏识别未能启动，请手动输入或单独框选坐标";
struct Line {
    area: Row,
    text: Text,
}
impl Line {
    fn needs_check(&self) -> bool {
        let text = self.text.value.split("剩余").next().unwrap_or("");
        let text = text.split("倒计时").next().unwrap_or("");
        let digits = text
            .chars()
            .filter(|c| c.is_ascii_digit() || matches!(c, '０'..='９' | '〇'))
            .count();
        digits > 0
            && !(text.contains("第")
                && text.ends_with(['去', '）', ')'])
                && digits <= 2
                && !text.contains([',', '，', '、', '.']))
    }
}
impl Reader {
    pub(super) fn read(
        &self,
        img: Image<'_>,
        preferred: Kind,
        stop: &AtomicBool,
    ) -> Result<ClueRead, &'static str> {
        vision::Target::Clue.check(img.w, img.h)?;
        if stop.load(Ordering::Relaxed) {
            return Err(STOPPED);
        }
        let boxes = self.rows(img, stop).ok_or(UNAVAILABLE)?;
        if boxes.is_empty() {
            return Err("没找到任务文字，请检查选区是否被遮挡");
        }
        if boxes.len() > 80 {
            return Err("文字过多，请仅框任务追踪栏");
        }
        let mut lines = vec![];
        for area in boxes {
            if stop.load(Ordering::Relaxed) {
                return Err(STOPPED);
            }
            let text = self.line(img, area, Treatment::Color).ok_or(UNAVAILABLE)?;
            if area.starts_task(&text.value) && !lines.is_empty() {
                lines.push(Line {
                    area,
                    text: Text::empty(),
                });
            }
            lines.push(Line { area, text });
        }
        let whole = lines
            .iter()
            .map(|l| l.text.value.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        // A deliberately cropped numeric pair is the only case with neither
        // a map nor a title. Never use that shortcut in a tall task panel.
        let numbers =
            lines.len() == 1 && (img.h <= 55 || img.w >= 3 * img.h) && lines[0].text.just_numbers();
        let block = if numbers {
            None
        } else {
            Some(vision::locate_task(&whole, preferred)?)
        };
        let selection = block.as_ref().map(|b| b.lines.clone()).unwrap_or(0..1);
        let task = lines.get(selection).ok_or(vote::INCOMPLETE)?;
        let mut verify = task.iter().map(Line::needs_check).collect::<Vec<_>>();
        if !verify.iter().any(|v| *v) {
            for (item, retry) in task.iter().zip(&mut verify) {
                *retry = item.area.red && !item.text.value.contains("剩余");
            }
        }
        if !verify.iter().any(|v| *v) {
            return Err(vote::INCOMPLETE);
        }
        let mut results = vote::Votes::default();
        use Treatment::*;
        // Re-read the numeric lines alone. Preserve row order, task boundaries
        // and the original map even in a colour channel where a title vanishes.
        enum Crop {
            Full,
            Tight,
            Border,
            Top,
        }
        use Crop::*;
        let views = [
            (Color, Full),
            (Negative, Tight),
            (Negative, Full),
            (Red, Full),
            (RedContrast, Full),
            (Ink, Full),
            (Contrast, Full),
            (Wide, Full),
            (Boost, Full),
            (Color, Tight),
            (Compact, Full),
            (Compact, Border),
            (Compact, Top),
        ];
        for (pass, (mode, crop)) in views.into_iter().enumerate() {
            if matches!(crop, Border | Top)
                && !task
                    .iter()
                    .any(|l| l.area.h >= 12 && l.area.h <= 32 && l.needs_check())
            {
                continue;
            }
            let mut text = Text::empty();
            for (item, &check) in task.iter().zip(&verify) {
                if stop.load(Ordering::Relaxed) {
                    return Err(STOPPED);
                }
                if pass == 0 || !check {
                    text.append(&item.text);
                } else {
                    let r = item.area;
                    let area = match crop {
                        Tight => r.inset(),
                        Border if r.h >= 12 => Row {
                            y: r.y + 1,
                            h: r.h - 2,
                            ..r
                        },
                        Top if r.h >= 12 => Row {
                            y: r.y + 1,
                            h: r.h - 1,
                            ..r
                        },
                        _ => r,
                    };
                    let view = self.line(img, area, mode).ok_or(UNAVAILABLE)?;
                    text.append(&view);
                }
            }
            let reading = if let Some(ref block) = block {
                block.read(&text.value)
            } else if text.just_numbers() {
                vision::parse_text(&text.value)
            } else {
                Err(vote::INCOMPLETE)
            };
            match reading {
                Ok(v) => results.record(&text, v)?,
                Err(vision::TASK_CONFLICT) if pass == 0 => return Err(vision::TASK_CONFLICT),
                Err(_) => {}
            }
            if !numbers && let Some(read) = results.clear() {
                return Ok(read);
            }
        }
        results.finish()
    }
}
