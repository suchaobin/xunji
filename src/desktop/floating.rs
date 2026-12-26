//! Only restyle the notebook's own HWND. The recognition area stays fixed
//! in screen coordinates; moving this window never moves the sampled region.
use super::{FLOATING, Window, ffi::*, region::Region};
use std::ptr::null_mut;
use xunji::ui::{FLOAT_H, FLOAT_W};

const GWL_STYLE: i32 = -16;
const GWL_EXSTYLE: i32 = -20;
const WS_POPUP: u32 = 0x8000_0000;
const WS_MAXIMIZE: u32 = 0x0100_0000;
const WS_EX_TOPMOST: i32 = 8;
const FRAME_MASK: u32 = 0x00cf_0000 | WS_POPUP | WS_MAXIMIZE;
const FRAME_NO_ACTIVATE: u32 = 0x0020 | 0x0010 | 0x0200;
const HWND_TOPMOST: Handle = -1isize as Handle;
const HWND_NOTOPMOST: Handle = -2isize as Handle;

pub(super) struct Floating {
    bounds: RectI,
    placement: Placement,
    style: u32,
    topmost: bool,
    pub live: bool,
    pub tools: bool,
    pub drag: Option<Pt>,
}

fn place(work: RectI, dpi: u32, area: Option<Region>, saved: Option<Pt>) -> RectI {
    let width = work.right - work.left;
    let height = work.bottom - work.top;
    let mut scale = (dpi as f32 / 96.).clamp(1., 1.5);
    if let Some(a) = area {
        // Any non-overlapping rectangle fits on at least one of the four
        // sides of the selection. Prefer normal size, then a 12 px margin.
        let side = (a.x - work.left).max(work.right - a.x - a.w as i32);
        let end = (a.y - work.top).max(work.bottom - a.y - a.h as i32);
        let limit =
            |pad| ((side - pad) as f32 / FLOAT_W as f32).max((end - pad) as f32 / FLOAT_H as f32);
        if limit(0) < scale {
            scale = limit(12).max(0.8);
        }
    }
    let scale = scale
        .min(width as f32 / FLOAT_W as f32)
        .min(height as f32 / FLOAT_H as f32);
    let w = (FLOAT_W as f32 * scale).round() as i32;
    let h = (FLOAT_H as f32 * scale).round() as i32;
    let gap = 12.min((width - w) / 2).min((height - h) / 2);
    let (l, r) = (work.left + gap, work.right - gap - w);
    let (t, b) = (work.top + gap, work.bottom - gap - h);
    let make = |x, y| RectI {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    let free = |rect| area.is_none_or(|a| !a.overlaps(rect));
    if let Some(pt) = saved {
        let prev = make(pt.x, pt.y);
        if prev.left >= work.left
            && prev.right <= work.right
            && prev.top >= work.top
            && prev.bottom <= work.bottom
            && free(prev)
        {
            return prev;
        }
    }
    for (x, y) in [
        (l, t),
        (r, t),
        (l, b),
        (r, b),
        (work.left, work.top),
        (work.right - w, work.top),
        (work.left, work.bottom - h),
        (work.right - w, work.bottom - h),
    ] {
        let candidate = make(x, y);
        if free(candidate) {
            return candidate;
        }
    }
    // If the selection spans most of the work area, the monitor will pause
    // instead of ever sampling our own popup.
    make(l, t)
}

impl Window {
    pub(super) fn enter_float(&mut self) {
        let hwnd = self.handle;
        let mut bounds = RectI::default();
        let mut placement = Placement {
            size: size_of::<Placement>() as u32,
            ..Default::default()
        };
        let mut info = MonitorInfo {
            size: size_of::<MonitorInfo>() as u32,
            ..Default::default()
        };
        // SAFETY: All style and geometry calls refer only to the current
        // thread's notebook. Keep WS_VISIBLE as it is, including during picking.
        unsafe {
            if IsIconic(hwnd) != 0
                || GetWindowRect(hwnd, &mut bounds) == 0
                || GetWindowPlacement(hwnd, &mut placement) == 0
                || GetMonitorInfoW(MonitorFromWindow(hwnd, 2), &mut info) == 0
            {
                return;
            }
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let topmost = GetWindowLongW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST != 0;
            let area = self.monitor.as_ref().map(|m| m.selection());
            let pos = place(info.work, GetDpiForWindow(hwnd), area, self.float_location);
            let next = (style & !FRAME_MASK) | WS_POPUP;
            FLOATING.with(|flag| flag.set(true));
            if SetWindowLongW(hwnd, GWL_STYLE, next as i32) == 0
                || SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    pos.left,
                    pos.top,
                    pos.right - pos.left,
                    pos.bottom - pos.top,
                    FRAME_NO_ACTIVATE,
                ) == 0
            {
                FLOATING.with(|flag| flag.set(false));
                SetWindowLongW(hwnd, GWL_STYLE, style as i32);
                SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, FRAME_NO_ACTIVATE | 7);
                return;
            }
            self.floating = Some(Floating {
                bounds,
                placement,
                style,
                topmost,
                live: self.app.scan.running(),
                tools: false,
                drag: None,
            });
        }
    }

    pub(super) fn leave_float(&mut self) {
        let Some(prev) = self.floating.take() else {
            return;
        };
        let hwnd = self.handle;
        FLOATING.with(|flag| flag.set(false));
        // SAFETY: Merge only the frame flags changed on entry. The window
        // can have become visible or minimized since the picker closed.
        unsafe {
            if prev.drag.is_some() {
                ReleaseCapture();
            }
            let mut current = RectI::default();
            let minimized = IsIconic(hwnd) != 0;
            if !minimized && GetWindowRect(hwnd, &mut current) != 0 {
                self.float_location = Some(Pt {
                    x: current.left,
                    y: current.top,
                });
            }
            let style =
                (GetWindowLongW(hwnd, GWL_STYLE) as u32 & !FRAME_MASK) | (prev.style & FRAME_MASK);
            SetWindowLongW(hwnd, GWL_STYLE, style as i32);
            let order = if prev.topmost {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            let b = prev.bounds;
            SetWindowPos(
                hwnd,
                order,
                b.left,
                b.top,
                b.right - b.left,
                b.bottom - b.top,
                FRAME_NO_ACTIVATE,
            );
            if minimized || prev.style & WS_MAXIMIZE != 0 {
                let mut original = prev.placement;
                original.show = if minimized { 7 } else { 3 };
                if minimized && prev.style & WS_MAXIMIZE != 0 {
                    original.flags |= 2;
                }
                SetWindowPlacement(hwnd, &original);
            }
        }
    }

    pub(super) fn show_tools(&mut self, visible: bool) {
        if let Some(f) = &mut self.floating
            && f.tools != visible
        {
            f.tools = visible;
            self.rebuild(false);
        }
    }

    pub(super) fn finish_drag(&mut self) -> bool {
        if self.floating.as_mut().and_then(|f| f.drag.take()).is_none() {
            return false;
        }
        let mut rect = RectI::default();
        let mut info = MonitorInfo {
            size: size_of::<MonitorInfo>() as u32,
            ..Default::default()
        };
        // Let the drag cross screens freely, but keep Expand and Stop
        // reachable once the user drops the window on the nearest monitor.
        unsafe {
            if GetCapture() == self.handle {
                ReleaseCapture();
            }
            if GetWindowRect(self.handle, &mut rect) != 0
                && GetMonitorInfoW(MonitorFromWindow(self.handle, 2), &mut info) != 0
            {
                let work = info.work;
                let x = rect.left.clamp(
                    work.left,
                    (work.right - (rect.right - rect.left)).max(work.left),
                );
                let y = rect.top.clamp(
                    work.top,
                    (work.bottom - (rect.bottom - rect.top)).max(work.top),
                );
                if x != rect.left || y != rect.top {
                    SetWindowPos(self.handle, null_mut(), x, y, 0, 0, 0x0015);
                }
            }
        }
        true
    }

    pub(super) fn drag_float(&self, start: Pt, x: i32, y: i32) {
        let mut rect = RectI::default();
        // The client and the outer rectangle have the same origin in popup
        // mode. Use the client delta rather than observing the global cursor.
        unsafe {
            if GetWindowRect(self.handle, &mut rect) != 0 {
                SetWindowPos(
                    self.handle,
                    null_mut(),
                    rect.left + x - start.x,
                    rect.top + y - start.y,
                    0,
                    0,
                    0x0015,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_work_area_shrinks_the_map_before_covering_a_tall_selection() {
        for origin in [-1200, 0, 1920] {
            let work = RectI {
                left: origin,
                right: origin + 1200,
                top: -24,
                bottom: 776,
            };
            let area = Region {
                x: origin + 362,
                y: 0,
                w: 536,
                h: 724,
            };
            let pos = place(
                work,
                144,
                Some(area),
                Some(Pt {
                    x: origin + 500,
                    y: 200,
                }),
            );
            assert!(!area.overlaps(pos), "blocked by {pos:?}");
            assert!(
                pos.left >= work.left
                    && pos.right <= work.right
                    && pos.top >= work.top
                    && pos.bottom <= work.bottom
            );
            assert!(pos.right - pos.left >= 256);
            let preferred = Pt {
                x: origin + 52,
                y: 88,
            };
            let saved = place(work, 120, None, Some(preferred));
            assert_eq!((saved.left, saved.top), (preferred.x, preferred.y));
        }
    }
}
