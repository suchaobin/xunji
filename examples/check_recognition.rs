//! 可选的 Windows 单行识别回归。只把合成文字绘到内存位图，从不访问桌面或外部窗口。
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../src/desktop/ffi.rs"]
mod ffi;
#[cfg(windows)]
#[path = "../src/desktop/ocr.rs"]
mod ocr;
#[cfg(windows)]
#[path = "../training/render.rs"]
mod render;

#[cfg(not(windows))]
fn main() {
    eprintln!("需要 Windows 自带字体和 OCR 组件。");
}

#[cfg(windows)]
fn main() {
    use std::sync::atomic::AtomicBool;
    use xunji::vision::Image;
    let mut canvas = render::Canvas::new(320, 52);
    let fonts = [
        "SimSun",
        "Microsoft YaHei UI",
        "SimHei",
        "Tahoma",
        "DengXian",
        "Arial",
        "KaiTi",
        "NSimSun",
    ];
    let palette = [
        (0x041521, 0xf7e972),
        (0x332c29, 0xffff00),
        (0x0a1412, 0xffffff),
        (0x24242f, 0x40f8eb),
        (0xb2bccd, 0x14307b),
        (0x203649, 0xfa7345),
    ];
    let mut seed = 12345678u64;
    let mut pick = |n| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((seed >> 32) % n) as usize
    };
    let os = if std::env::args().any(|a| a == "--digits-only") {
        None
    } else {
        ocr::Ocr::new()
    };
    let cancel = AtomicBool::new(false);
    let (mut good, mut errors, mut no_read) = (0, 0, 0);
    for k in 0..1600 {
        let font = fonts[k % fonts.len()];
        let size = [12, 14, 15, 16, 17, 19, 20, 24][pick(8)];
        let quality = [3, 4, 4, 5][pick(4)];
        let weight = if pick(8) == 0 { 700 } else { 400 };
        let (x, y) = (pick(470) as u16 + 1, pick(179) as u16 + 1);
        let (bg, fg) = palette[pick(6)];
        let text = match pick(6) {
            0 => format!("({x},{y})"),
            1 => format!("朱紫国 ({x}, {y})"),
            2 => format!("朱紫国[{x},{y}]"),
            3 => format!("朱紫国（{x}，{y}）"),
            4 => format!("朱紫国({x},{y})附近"),
            _ => format!("{x},{y}"),
        };
        let style = (font, size, weight, quality);
        canvas.clear(bg);
        if k % 3 == 0 && fg != 0x14307b {
            canvas.draw(&text, style, 9, 11, 0);
        }
        canvas.draw(&text, style, 8, 10, fg);
        let img = Image::new(canvas.w, canvas.h, canvas.data(), false).unwrap();
        match ocr::read_task(img, os.as_ref(), &cancel) {
            Ok(res) if res.point.x == x && res.point.y == y => good += 1,
            Ok(res) => {
                errors += 1;
                if errors <= 6 {
                    println!("case {k}: {font} {size} px {text} -> {}", res.point);
                }
            }
            Err(_) => no_read += 1,
        }
    }
    let mut false_hits = 0;
    let negatives = [
        "10:36:59",
        "经验 15 银两 365",
        "(54,78) (99,122)",
        "13:55",
        "任务已完成",
        "这是没有坐标的一行说明",
        "50/60",
        "天宫 123",
        "28.12.2026",
        "负重 39%",
        "abcxyz?",
        "330,210,147",
        "1738,32",
        "87,9915",
        "已完成 12/40",
        "12.3,00",
        "(85 , )",
        "12:00:00，12:30:45",
        "任务失败 17%",
    ];
    for text in negatives {
        for font in fonts {
            canvas.clear(0x0a2f37);
            canvas.draw(text, (font, 15, 400, 4), 6, 8, 0xfce782);
            let img = Image::new(canvas.w, canvas.h, canvas.data(), false).unwrap();
            if let Ok(res) = ocr::read_task(img, os.as_ref(), &cancel) {
                false_hits += 1;
                if false_hits <= 6 {
                    println!("false positive: {text} -> {}", res.point);
                }
            }
        }
    }
    println!("Windows OCR active: {}", os.is_some());
    println!("Synthetic lines (1600): {good} correct, {errors} incorrect, {no_read} declined.");
    println!(
        "Negative cases ({}): {false_hits} false positives.",
        negatives.len() * fonts.len()
    );
}
