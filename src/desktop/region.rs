//! 唯一读取屏幕像素的模块。只复制经用户拖选及尺寸校验的矩形。
//! 测试版本没有获取桌面 DC 的入口，只能从测试提供的离屏位图复制。
use super::{ffi::*, raster::Surface};
use xunji::vision::Target;

#[cfg(not(test))]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetDC(window: Handle) -> Handle;
    fn ReleaseDC(window: Handle, dc: Handle) -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn BitBlt(
        dest: Handle,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        source: Handle,
        sx: i32,
        sy: i32,
        op: u32,
    ) -> i32;
}

pub fn desktop() -> RectI {
    unsafe {
        let x = GetSystemMetrics(76);
        let y = GetSystemMetrics(77);
        RectI {
            left: x,
            top: y,
            right: x + GetSystemMetrics(78),
            bottom: y + GetSystemMetrics(79),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
}

impl Region {
    pub fn from_points(a: Pt, b: Pt, bounds: RectI, target: Target) -> Result<Self, &'static str> {
        let w = a.x.abs_diff(b.x) as usize;
        let h = a.y.abs_diff(b.y) as usize;
        target.check(w, h)?;
        let area = Self {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
            w,
            h,
        };
        if !area.inside(bounds) {
            return Err("选区超出屏幕范围，请重选");
        }
        Ok(area)
    }
    pub fn inside(self, r: RectI) -> bool {
        self.x >= r.left
            && self.y >= r.top
            && self.x.saturating_add(self.w as i32) <= r.right
            && self.y.saturating_add(self.h as i32) <= r.bottom
    }
    pub fn overlaps(self, r: RectI) -> bool {
        self.x < r.right
            && self.y < r.bottom
            && self.x + self.w as i32 > r.left
            && self.y + self.h as i32 > r.top
    }
    pub(super) fn copy_region(self, source: Handle) -> Result<Vec<u8>, &'static str> {
        let Some(mem) = Surface::new(self.w as i32, self.h as i32) else {
            return Err("无法为选区分配内存");
        };
        // SAFETY: origin and dimensions have been checked, destination is our own DIB.
        let ok = unsafe {
            BitBlt(
                mem.memory_dc(),
                0,
                0,
                self.w as i32,
                self.h as i32,
                source,
                self.x,
                self.y,
                0x00cc0020,
            )
        };
        if ok == 0 {
            return Err("系统无法读取选区，请改用手动输入");
        }
        Ok(mem.to_bytes())
    }
    #[cfg(not(test))]
    pub fn read(self, target: Target) -> Result<Vec<u8>, &'static str> {
        use std::ptr::null_mut;
        target.check(self.w, self.h)?;
        if !self.inside(desktop()) {
            return Err("显示区域已改变，请重新框选");
        }
        // A common DC is acquired and released on this UI thread for one copy.
        let source = unsafe { GetDC(null_mut()) };
        if source.is_null() {
            return Err("无法获取选区画面，请改用手动输入");
        }
        let result = self.copy_region(source);
        unsafe {
            ReleaseDC(null_mut(), source);
        }
        result
    }
    #[cfg(test)]
    pub fn read(self, _: Target) -> Result<Vec<u8>, &'static str> {
        Err("测试不读取桌面")
    }
}
