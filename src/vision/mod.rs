//! 处理显式传入的一小块像素，不持有窗口或设备，不保存原图。
mod digits;
mod features;
mod grid;
mod panel;
mod task;
pub use digits::digits;
pub use grid::{BoardRead, board};
pub use task::{ClueRead, clue, combine, parse_text};

pub use panel::{CONFLICT as TASK_CONFLICT, TaskBlock, locate_task, parse_panel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Clue,
    Board,
    Map,
    Question,
    Skill,
}

impl Target {
    pub fn check(self, w: usize, h: usize) -> Result<(), &'static str> {
        match self {
            Self::Question
                if !(32..=1500).contains(&w) || !(10..=480).contains(&h) || w * h > 520_000 =>
            {
                Err("只框完整题干，可包含多行，请避开选项")
            }
            Self::Skill
                if !(20..=320).contains(&w)
                    || !(20..=320).contains(&h)
                    || w * 5 > h * 7
                    || h * 5 > w * 7 =>
            {
                Err("请沿图标外缘框一个方形图标，不要带文字")
            }
            Self::Map if w < 80 || h < 40 || w > 1600 || h > 1600 || w * h > 2_000_000 => {
                Err("请框选完整小地图，尺寸应在 80×40 至 1600×1600 之间")
            }
            Self::Clue if w < 18 || h < 7 => Err("选区太小，请包含完整的两个数字和逗号"),
            Self::Clue if w > 1440 || h > 2400 || w * h > 1_500_000 || (h > 480 && w > 850) => {
                Err("选区过大，请只框右侧任务追踪栏")
            }
            Self::Board if w < 108 || h < 108 => Err("棋盘太小，请框住完整的 8 × 8 方格"),
            Self::Board if w > 1600 || h > 1600 || w * h > 2_000_000 => {
                Err("请缩小选区，只框棋盘内的 8 × 8 方格")
            }
            Self::Board if w * 10 > h * 14 || h * 10 > w * 14 => {
                Err("请沿正方形棋盘外沿框选，去掉其他内容")
            }
            _ => Ok(()),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Image<'a> {
    pub w: usize,
    pub h: usize,
    data: &'a [u8],
    rgba: bool,
}
impl<'a> Image<'a> {
    pub fn new(w: usize, h: usize, bytes: &'a [u8], rgba: bool) -> Option<Self> {
        if !(1..=1600).contains(&w) || !(1..=2400).contains(&h) || bytes.len() != w * h * 4 {
            return None;
        }
        Some(Self {
            w,
            h,
            data: bytes,
            rgba,
        })
    }
    pub fn rgb(self, x: usize, y: usize) -> [i32; 3] {
        let k = (y * self.w + x) * 4;
        let [u, g, v] = [
            self.data[k] as i32,
            self.data[k + 1] as i32,
            self.data[k + 2] as i32,
        ];
        if self.rgba { [u, g, v] } else { [v, g, u] }
    }
    pub fn luma(self, x: usize, y: usize) -> i32 {
        let [r, g, b] = self.rgb(x, y);
        (r + 2 * g + b) / 4
    }
}
