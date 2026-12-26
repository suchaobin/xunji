//! 以本窗口自己的顶向下 DIB 为唯一画布。形状使用像素覆盖率抗锯齿，
//! 字形交给系统字体栅格器。此处不会取得桌面或其他应用的 DC。
use super::ffi::*;
use std::ptr::null_mut;
use xunji::ui::{Align, Color, Draw, FOCUS, Face, Frame, Rect};

pub fn win_color(c: Color) -> u32 {
    ((c & 255) << 16) | (c & 0xff00) | ((c >> 16) & 255)
}

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub scale: f32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Viewport {
    pub fn fit(w: i32, h: i32, frame: &Frame) -> Self {
        let s = (w as f32 / frame.w as f32)
            .min(h as f32 / frame.h as f32)
            .clamp(0.25, 3.0);
        let (width, height) = (
            (frame.w as f32 * s).round() as i32,
            (frame.h as f32 * s).round() as i32,
        );
        Self {
            scale: s,
            x: (w - width) / 2,
            y: (h - height) / 2,
            w: width,
            h: height,
        }
    }
    pub fn px(self, x: i32) -> i32 {
        (x as f32 * self.scale).round() as i32
    }
    pub fn map(self, r: Rect) -> RectI {
        RectI {
            left: self.px(r.x),
            top: self.px(r.y),
            right: self.px(r.right()),
            bottom: self.px(r.bottom()),
        }
    }
    pub fn client_rect(self, bounds: Rect) -> RectI {
        let mut r = self.map(bounds);
        r.left += self.x;
        r.right += self.x;
        r.top += self.y;
        r.bottom += self.y;
        r
    }
    pub fn point_at(self, frame: &Frame, x: i32, y: i32) -> Option<xunji::ghost::Point> {
        frame.pointer_label?;
        // Respect the exact rounded pixel bounds used for rasterisation.
        frame.maps().find_map(|layer| {
            let d = layer.dest;
            let r = self.client_rect(d);
            let tx = (f64::from(x - r.left) + 0.5) / f64::from(r.right - r.left);
            let ty = (f64::from(y - r.top) + 0.5) / f64::from(r.bottom - r.top);
            layer.point_at(
                f64::from(d.x) + tx * f64::from(d.w),
                f64::from(d.y) + ty * f64::from(d.h),
            )
        })
    }
    pub fn hit(self, f: &Frame, x: i32, y: i32) -> Option<usize> {
        let (u, v) = (x - self.x, y - self.y);
        if u < 0 || v < 0 {
            return None;
        }
        f.item_at(
            (u as f32 / self.scale) as i32,
            (v as f32 / self.scale) as i32,
        )
    }
}

pub fn font(size: i32, face: Face) -> Handle {
    let (name, weight) = match face {
        Face::Normal => ("Microsoft YaHei UI", 400),
        Face::Bold => ("Microsoft YaHei UI", 700),
        Face::Digits => ("Segoe UI", 700),
        Face::Title => ("KaiTi", 700),
    };
    // SAFETY: the nul-terminated face name is valid for the duration of the call.
    unsafe {
        CreateFontW(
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
            4,
            0,
            wide(name).as_ptr(),
        )
    }
}

struct Painter<'a> {
    data: &'a mut [u32],
    width: i32,
    height: i32,
    scale: f32,
}

impl Painter<'_> {
    fn terrain(&mut self, view: Viewport, panel: &xunji::atlas::Panel) {
        let r = view.map(panel.dest);
        let src = panel.src;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 1 || h < 1 {
            return;
        }
        let start = r.left.max(0);
        let end = r.right.min(self.width);
        let xs: Vec<_> = (start..end)
            .map(|i| src.x * 256 + ((2 * (i - r.left) + 1) * src.w * 128) / w - 128)
            .collect();
        for y in r.top.max(0)..r.bottom.min(self.height) {
            let v = src.y * 256 + ((2 * (y - r.top) + 1) * src.h * 128) / h - 128;
            let i = (y * self.width + start) as usize;
            for (x, &u) in xs.iter().enumerate() {
                self.data[i + x] = panel.photo.sample(u, v);
            }
        }
    }
    fn shade(&mut self, view: Viewport, r: Rect, ink: Color, alpha: u8) {
        let q = view.map(r);
        for y in q.top.max(0)..q.bottom.min(self.height) {
            for x in q.left.max(0)..q.right.min(self.width) {
                self.blend(x, y, ink, f32::from(alpha) / 255.);
            }
        }
    }
    fn blend(&mut self, x: i32, y: i32, c: Color, coverage: f32) {
        if coverage <= 0.0 || x < 0 || x >= self.width || y < 0 || y >= self.height {
            return;
        }
        let slot = &mut self.data[(self.width * y + x) as usize];
        if coverage >= 1.0 {
            *slot = c;
            return;
        }
        let k = (coverage * 256.0) as u32;
        let inv = 256 - k;
        let rb = ((c & 0xff00ff) * k + (*slot & 0xff00ff) * inv) >> 8;
        let g = ((c & 0x00ff00) * k + (*slot & 0x00ff00) * inv) >> 8;
        *slot = (rb & 0xff00ff) | (g & 0xff00);
    }
    fn fill(&mut self, r: Rect, rad: i32, c: Color) {
        let s = self.scale;
        let (l, t) = (
            (r.x as f32 * s).round() as i32,
            (r.y as f32 * s).round() as i32,
        );
        let (u, b) = (
            (r.right() as f32 * s).round() as i32,
            (r.bottom() as f32 * s).round() as i32,
        );
        if l >= u || t >= b || l >= self.width || u <= 0 {
            return;
        }
        let radius = (rad as f32 * s).min((u - l).min(b - t) as f32 * 0.5);
        for y in t.max(0)..b.min(self.height) {
            let dy = (radius - ((y - t).min(b - y - 1) as f32 + 0.5)).max(0.);
            let edge = if dy > 0. {
                radius - (radius * radius - dy * dy).max(0.).sqrt()
            } else {
                0.
            };
            let off = edge.floor() as i32;
            let a = (l + off).max(0);
            let z = (u - off).min(self.width);
            if a >= z {
                continue;
            }
            let row = y * self.width;
            let partial = edge > off as f32;
            if partial {
                self.blend(a, y, c, 1.0 - edge.fract());
                if z - 1 > a {
                    self.blend(z - 1, y, c, 1.0 - edge.fract());
                }
            }
            let pad = i32::from(partial);
            if a + pad < z - pad {
                self.data[(row + a + pad) as usize..(row + z - pad) as usize].fill(c);
            }
        }
    }
    fn line(&mut self, x: i32, y: i32, u: i32, v: i32, w: i32, c: Color) {
        let s = self.scale;
        let (ax, ay) = (x as f32 * s, y as f32 * s);
        let (bx, by) = (u as f32 * s, v as f32 * s);
        let (dx, dy) = (bx - ax, by - ay);
        let denom = (dx * dx + dy * dy).max(0.001);
        let rad = (s * w as f32).max(1.0) * 0.5;
        for j in (ay.min(by) - rad - 1.) as i32..=(ay.max(by) + rad + 1.) as i32 {
            for i in (ax.min(bx) - rad - 1.) as i32..=(ax.max(bx) + rad + 1.) as i32 {
                let px = i as f32 + 0.5 - ax;
                let py = j as f32 + 0.5 - ay;
                let t = ((px * dx + py * dy) / denom).clamp(0.0, 1.0);
                let (d, e) = (px - t * dx, py - t * dy);
                self.blend(i, j, c, rad + 0.5 - (d * d + e * e).sqrt());
            }
        }
    }
    fn ring(&mut self, r: Rect, w: i32, c: Color) {
        let x = r.x;
        let y = r.y;
        let u = r.right();
        let v = r.bottom();
        self.line(x, y, u, y, w, c);
        self.line(u, y, u, v, w, c);
        self.line(x, v, u, v, w, c);
        self.line(x, y, x, v, w, c);
    }
}

pub struct Surface {
    dc: Handle,
    bitmap: Handle,
    previous: Handle,
    data: *mut u32,
    info: Bitmap,
    fonts: Vec<(i32, Face, Handle)>,
    #[cfg(test)]
    pub fitted: Vec<(String, i32, i32)>,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
            return None;
        }
        let info = Bitmap {
            size: 40,
            width: w,
            height: -h,
            planes: 1,
            bits: 32,
            ..Default::default()
        };
        let mut raw = null_mut();
        // SAFETY: a private memory DC and owned DIB; no other DC selected this bitmap.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let bitmap = CreateDIBSection(dc, &info, 0, &mut raw, null_mut(), 0);
            if bitmap.is_null() || raw.is_null() {
                DeleteDC(dc);
                return None;
            }
            let previous = SelectObject(dc, bitmap);
            if previous.is_null() || previous as isize == -1 {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            SetBkMode(dc, 1);
            Some(Self {
                dc,
                bitmap,
                previous,
                data: raw.cast(),
                info,
                fonts: vec![],
                #[cfg(test)]
                fitted: Vec::new(),
            })
        }
    }
    pub fn size(&self) -> (i32, i32) {
        (self.info.width, -self.info.height)
    }
    pub(super) fn memory_dc(&self) -> Handle {
        self.dc
    }
    pub(super) fn to_bytes(&self) -> Vec<u8> {
        let (w, h) = self.size();
        // SAFETY: the memory DC owns a top-down DIB of exactly w*h*4 bytes.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.data.cast::<u8>(), w as usize * h as usize * 4).to_vec()
        }
    }
    fn get_font(&mut self, size: i32, face: Face) -> Handle {
        if let Some((_, _, obj)) = self.fonts.iter().find(|(s, f, _)| *s == size && *f == face) {
            return *obj;
        }
        let obj = font(size, face);
        self.fonts.push((size, face, obj));
        obj
    }
    pub fn draw(
        &mut self,
        view: Viewport,
        f: &Frame,
        hover: Option<usize>,
        focus: Option<usize>,
        down: Option<usize>,
    ) {
        let (width, height) = self.size();
        let len = (width * height) as usize;
        // SAFETY: 32 bpp means exactly width pixels per row. Finish all GDI
        // access before creating the temporary exclusive Rust view of the DIB.
        let data = unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.data, len)
        };
        let mut canvas = Painter {
            data,
            width,
            height,
            scale: view.scale,
        };
        for op in &f.ops {
            match *op {
                Draw::Map(ref panel) => canvas.terrain(view, panel),
                Draw::Shade(r, c, a) => canvas.shade(view, r, c, a),
                Draw::Fill(r, rad, c) => canvas.fill(r, rad, c),
                Draw::Oval(r, c) => canvas.fill(r, r.w / 2, c),
                Draw::Line(x, y, u, v, w, c) => canvas.line(x, y, u, v, w, c),
                Draw::Label(..) => {}
            }
        }
        if let Some(item) = hover.and_then(|i| f.items.get(i)) {
            let r = item.bounds.inset(2);
            let darken = if hover == down { 0.22 } else { 0.095 };
            let mapped = view.map(r);
            for y in mapped.top..mapped.bottom {
                for x in mapped.left..mapped.right {
                    canvas.blend(x, y, 0x43af99, darken);
                }
            }
        }
        if let Some(item) = focus.and_then(|i| f.items.get(i)) {
            canvas.ring(item.bounds.inset(1), 2, FOCUS);
        }
        for op in &f.ops {
            if let Draw::Label(r, s, size, face, align, color) = op {
                self.write(view, *r, s, (*size, *face, *align, *color));
            }
        }
        unsafe {
            GdiFlush();
        }
    }
    fn write(&mut self, view: Viewport, bounds: Rect, s: &str, style: (i32, Face, Align, Color)) {
        let (size, face, align, color) = style;
        let mut area = view.map(bounds);
        let mut pixels = view.px(size);
        let min = (pixels * 8 / 10).max(9);
        let chars: Vec<u16> = s.encode_utf16().collect();
        let n = chars.len() as i32;
        let dc = self.dc;
        let mut ext = Pt::default();
        let flags = 0x20
            | 0x4
            | 0x800
            | 0x8000
            | match align {
                Align::Left => 0,
                Align::Center => 1,
                Align::Right => 2,
            };
        // SAFETY: the selected font is owned by this surface. Restore the old font
        // before rendering the next label or dropping the font cache.
        unsafe {
            let old = SelectObject(dc, self.get_font(pixels, face));
            loop {
                GetTextExtentPoint32W(dc, chars.as_ptr(), n, &mut ext);
                if (ext.x <= area.right - area.left && ext.y <= area.bottom - area.top + 2)
                    || pixels <= min
                {
                    break;
                }
                pixels -= 1;
                SelectObject(dc, self.get_font(pixels, face));
            }
            #[cfg(test)]
            if pixels < view.px(size) || ext.x > area.right - area.left {
                self.fitted.push((
                    s.to_owned(),
                    view.px(size) - pixels,
                    ext.x - (area.right - area.left),
                ));
            }
            SetTextColor(dc, win_color(color));
            DrawTextW(dc, chars.as_ptr(), n, &mut area, flags);
            SelectObject(dc, old);
        }
    }
    /// Paint just a temporary label on the utility's own window DC. The
    /// backing pixels, including the original legend, remain unchanged.
    pub fn pointer(&mut self, dc: Handle, v: Viewport, bounds: Rect, pos: xunji::ghost::Point) {
        let mut r = v.client_rect(bounds);
        let text = wide(&format!("指向  {pos}"));
        let face = self.get_font(v.px(14).max(6), Face::Bold);
        // SAFETY: this is a paint DC of our own window. All selected
        // objects and colours are restored before returning to the caller.
        unsafe {
            let brush = CreateSolidBrush(win_color(0x116858));
            FillRect(dc, &r, brush);
            DeleteObject(brush);
            let old = SelectObject(dc, face);
            let bk = SetBkMode(dc, 1);
            let color = SetTextColor(dc, win_color(0xffffff));
            DrawTextW(dc, text.as_ptr(), -1, &mut r, 0x20 | 4 | 1 | 0x800);
            SetTextColor(dc, color);
            SetBkMode(dc, bk);
            SelectObject(dc, old);
        }
    }
    pub fn present(&self, dc: Handle, v: Viewport) {
        // SAFETY: the destination comes from BeginPaint on our own top-level window.
        unsafe {
            SetDIBitsToDevice(
                dc,
                v.x,
                v.y,
                v.w as u32,
                v.h as u32,
                0,
                0,
                0,
                v.h as u32,
                self.data.cast(),
                &self.info,
                0,
            );
        }
    }
    #[cfg(test)]
    pub fn export(&self, path: &std::path::Path) {
        use std::io::Write;
        let (w, h) = self.size();
        let size = (w * h * 4) as u32;
        let mut out = std::fs::File::create(path).unwrap();
        out.write_all(b"BM").unwrap();
        for value in [
            54 + size,
            0,
            54,
            40,
            w as u32,
            (-h) as u32,
            0x0020_0001,
            0,
            size,
            0,
            0,
            0,
            0,
        ] {
            out.write_all(&value.to_le_bytes()).unwrap();
        }
        let data = unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.data.cast::<u8>(), size as usize)
        };
        out.write_all(data).unwrap();
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: all temporary font selections have been restored, and this
        // surface is the sole owner of the memory DC, the bitmap and fonts.
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            for &(_, _, obj) in &self.fonts {
                if !obj.is_null() {
                    DeleteObject(obj);
                }
            }
            DeleteDC(self.dc);
        }
    }
}
