//! Off-screen fixtures only. No input window or capture device.
use crate::desktop::ffi;
#[path = "render.rs"]
pub(super) mod render;
use render::Canvas;

pub fn panel(font: &str, size: i32, quality: u32, probe: bool) -> Canvas {
    colors(font, size, quality, probe, 0xff3325)
}
pub fn colors(font: &str, size: i32, quality: u32, probe: bool, hot: u32) -> Canvas {
    let mut image = Canvas::new(size as usize * 14, size as usize * 19);
    image.clear(0x182637);
    let title = 0x40ef68;
    let text = 0xffe893;
    let style = (font, size, 400, quality);
    let mut row = |i: i32, s: &str, c: u32| {
        image.draw(
            s,
            style,
            if c == title { size / 2 } else { size },
            size / 3 + i * (size + size / 4),
            c,
        );
    };
    row(0, "任务追踪", 0xeaf9ff);
    row(1, "师门任务", title);
    row(2, "前往傲来国(33,68)找人", text);
    row(3, "剩余(23)分钟", text);
    if probe {
        row(4, "捉鬼", title);
        row(5, "钟馗抓鬼（第4个）：去", text);
        row(6, "大唐境外", hot);
        row(7, "438，96 附近抓冤魂", hot);
        row(8, "鬼王", title);
        row(9, "降服千年厉鬼（第2个）", text);
        row(10, "去花果山的175，", hot);
        row(11, "60附近降服厉鬼", hot);
        row(12, "剩余（40）分钟", text);
    }
    row(13, "任务链", title);
    row(14, "去长安城(225,42)", text);
    image
}
