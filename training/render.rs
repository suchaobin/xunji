//! GDI 只往内存中的测试位图输出本机字体。无窗口、无桌面 DC、无屏幕读取。
use super::ffi::*;
use std::ptr::null_mut;
pub struct Canvas {
    dc: Handle,
    dib: Handle,
    old: Handle,
    data: *mut u32,
    pub w: usize,
    pub h: usize,
}
impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        assert!(w > 0 && h > 0 && w <= 1600 && h <= 500);
        let bitmap = Bitmap {
            size: 40,
            width: w as i32,
            height: -(h as i32),
            planes: 1,
            bits: 32,
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let mut p = null_mut();
            let dib = CreateDIBSection(dc, &bitmap, 0, &mut p, null_mut(), 0);
            assert!(!p.is_null());
            let old = SelectObject(dc, dib);
            SetBkMode(dc, 1);
            Self {
                dc,
                dib,
                old,
                data: p.cast(),
                w,
                h,
            }
        }
    }
    pub fn clear(&mut self, c: u32) {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.data, self.w * self.h).fill(c);
        }
    }
    pub fn draw(&mut self, text: &str, style: (&str, i32, i32, u32), x: i32, y: i32, c: u32) {
        let (family, size, weight, quality) = style;
        let tx = wide(text);
        unsafe {
            let f = CreateFontW(
                -size,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                quality,
                0,
                wide(family).as_ptr(),
            );
            let old = SelectObject(self.dc, f);
            let mut rect = RectI {
                left: x,
                top: y,
                right: self.w as i32,
                bottom: self.h as i32,
            };
            SetTextColor(
                self.dc,
                ((c & 255) << 16) | (c & 0xff00) | ((c >> 16) & 255),
            );
            DrawTextW(self.dc, tx.as_ptr(), -1, &mut rect, 0x820);
            SelectObject(self.dc, old);
            DeleteObject(f);
        }
    }
    pub fn data(&self) -> &[u8] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.data.cast(), self.w * self.h * 4)
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.dib);
            DeleteDC(self.dc);
        }
    }
}
