//! 本程序的临时半透明选框层。只处理选框层自己的鼠标和按键消息。
//! 拖动时从未截取桌面图像，选框结束后先销毁此窗口再请求一次局部读取。
use super::{
    ffi::*,
    raster::{font, win_color},
    region::{self, Region},
};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use xunji::{ui::Face, vision::Target};

pub const OPEN: u32 = 0x8000 + 151;
pub const DONE: u32 = OPEN + 1;
pub type Picked = Result<Option<Region>, &'static str>;

#[derive(Clone, Copy)]
struct Picker {
    owner: Handle,
    rect: RectI,
    target: Target,
    from: Option<Pt>,
    to: Pt,
}
thread_local! {
    static ACTIVE:Cell<Option<Picker>>=const{Cell::new(None)};
    static RESULT:RefCell<Option<Picked>>=const{RefCell::new(None)};
    static REGISTERED:Cell<bool>=const{Cell::new(false)};
}

pub fn result() -> Option<Picked> {
    RESULT.with(|v| v.borrow_mut().take())
}

#[cfg(test)]
pub(super) fn selected_in_memory(area: Region) {
    RESULT.with(|slot| slot.replace(Some(Ok(Some(area)))));
}
fn finish(hwnd: Handle, accepted: bool) {
    let Some(s) = ACTIVE.with(Cell::take) else {
        return;
    };
    let pos = |mut p: Pt| {
        p.x += s.rect.left;
        p.y += s.rect.top;
        p
    };
    let result = if let Some(start) = s.from.filter(|_| accepted) {
        Region::from_points(pos(start), pos(s.to), s.rect, s.target).map(Some)
    } else {
        Ok(None)
    };
    RESULT.with(|v| *v.borrow_mut() = Some(result));
    // Clear ACTIVE first because ReleaseCapture and DestroyWindow can reenter proc.
    unsafe {
        if s.from.is_some() {
            ReleaseCapture();
        }
        ShowWindow(hwnd, 0);
        DestroyWindow(hwnd);
        if PostMessageW(s.owner, DONE, 0, 0) == 0 {
            ShowWindow(s.owner, 4);
        }
    }
}

fn paint(hwnd: Handle, s: Picker) {
    let mut p = Paint::default();
    let dc = unsafe { BeginPaint(hwnd, &mut p) };
    if !dc.is_null() {
        let (w, h) = (s.rect.right - s.rect.left, s.rect.bottom - s.rect.top);
        let fill = |x: i32, y: i32, r: i32, b: i32, c: u32| {
            let rect = RectI {
                left: x,
                top: y,
                right: r,
                bottom: b,
            };
            unsafe {
                let brush = CreateSolidBrush(win_color(c));
                FillRect(dc, &rect, brush);
                DeleteObject(brush);
            }
        };
        fill(0, 0, w, h, 0x001721);
        let mut label = match s.target {
            Target::Question => "框住完整题干，可跨行，避开选项    ·    Esc 取消".to_owned(),
            Target::Skill => "沿边框选一个技能图标，避开文字    ·    Esc 取消".to_owned(),
            Target::Clue => "框住任务追踪栏，从标题到最后一条    ·    Esc 取消".to_owned(),
            Target::Board => "沿外沿拖选 8 × 8 棋盘    ·    Esc 或右键取消".to_owned(),
            Target::Map => "只框小地图地形，去掉标题与边框    ·    Esc 或右键取消".to_owned(),
        };
        let (mut tx, mut ty) = (
            -s.rect.left + (unsafe { GetSystemMetrics(0) }) / 2 - 268,
            -s.rect.top + 28,
        );
        if let Some(a) = s.from {
            let b = s.to;
            let (l, t, r, d) = (a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
            let ok = s.target.check((r - l) as usize, (d - t) as usize).is_ok();
            let color = if ok { 0x45ffb4 } else { 0xffca52 };
            fill(l - 3, t - 3, r + 3, d + 3, color);
            fill(l, t, r, d, 0x010203); // transparent color key while drag capture is held
            tx = l;
            ty = if t >= 58 { t - 54 } else { d + 7 };
            label = format!(
                "{} × {}    ·    {}    ·    Esc 取消",
                r - l,
                d - t,
                if ok {
                    "松开鼠标识别"
                } else {
                    "请调整框选范围"
                }
            );
        }
        tx = tx.clamp(0, (w - 536).max(0));
        ty = ty.clamp(0, (h - 48).max(0));
        fill(tx, ty, tx + 536, ty + 46, 0x002934);
        fill(tx, ty, tx + 5, ty + 46, 0x7dffca);
        let mut r = RectI {
            left: tx + 12,
            top: ty,
            right: tx + 530,
            bottom: ty + 46,
        };
        let face = font(18, Face::Bold);
        unsafe {
            let old = SelectObject(dc, face);
            SetTextColor(dc, win_color(0xffffff));
            SetBkMode(dc, 1);
            DrawTextW(dc, wide(&label).as_ptr(), -1, &mut r, 0x825);
            SelectObject(dc, old);
            DeleteObject(face);
        }
    }
    unsafe {
        EndPaint(hwnd, &p);
    }
}

unsafe extern "system" fn proc(hwnd: Handle, code: u32, w: usize, l: isize) -> isize {
    let Some(mut s) = ACTIVE.with(Cell::get) else {
        return unsafe { DefWindowProcW(hwnd, code, w, l) };
    };
    let point = Pt {
        x: (l as i16 as i32).clamp(0, s.rect.right - s.rect.left),
        y: ((l >> 16) as i16 as i32).clamp(0, s.rect.bottom - s.rect.top),
    };
    match code {
        0x0f => paint(hwnd, s),
        0x14 => return 1,
        0x201 => {
            s.from = Some(point);
            s.to = point;
            ACTIVE.with(|x| x.set(Some(s)));
            // Standard mouse capture for the duration of this one drag within our picker.
            unsafe {
                SetCapture(hwnd);
            }
        }
        0x200 if s.from.is_some() => {
            s.to = point;
            ACTIVE.with(|x| x.set(Some(s)));
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
        }
        0x202 if s.from.is_some() => {
            s.to = point;
            ACTIVE.with(|x| x.set(Some(s)));
            finish(hwnd, true);
        }
        0x100 if w == 27 => finish(hwnd, false),
        0x06 if w & 0xffff == 0 => finish(hwnd, false),
        0x10 | 0x1f | 0x7e | 0x204 | 0x215 => finish(hwnd, false),
        _ => return unsafe { DefWindowProcW(hwnd, code, w, l) },
    }
    0
}

pub fn open(owner: Handle, target: Target) -> bool {
    if ACTIVE.with(Cell::get).is_some() {
        return false;
    }
    let class = wide("Xunji.Region.Picker");
    let bounds = region::desktop();
    let (w, h) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    if w <= 0 || h <= 0 || w > 32767 || h > 32767 {
        return false;
    }
    unsafe {
        let module = GetModuleHandleW(null());
        if !REGISTERED.with(Cell::get) {
            let winclass = WndClass {
                size: size_of::<WndClass>() as u32,
                style: 0,
                proc,
                cls_extra: 0,
                wnd_extra: 0,
                module,
                icon: null_mut(),
                cursor: LoadCursorW(null_mut(), 32515 as *const u16),
                background: null_mut(),
                menu: null(),
                name: class.as_ptr(),
                small_icon: null_mut(),
            };
            if RegisterClassExW(&winclass) == 0 {
                return false;
            }
            REGISTERED.with(|v| v.set(true));
        }
        // WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW. This short-lived
        // window is visible only during a user-initiated region selection.
        let hwnd = CreateWindowExW(
            0x80088,
            class.as_ptr(),
            wide("寻迹 · 选择识别区域").as_ptr(),
            0x80000000,
            bounds.left,
            bounds.top,
            w,
            h,
            null_mut(),
            null_mut(),
            module,
            null_mut(),
        );
        if hwnd.is_null() {
            return false;
        }
        if SetLayeredWindowAttributes(hwnd, win_color(0x010203), 117, 3) == 0 {
            DestroyWindow(hwnd);
            return false;
        }
        RESULT.with(|v| v.borrow_mut().take());
        ACTIVE.with(|slot| {
            slot.set(Some(Picker {
                owner,
                rect: bounds,
                target,
                from: None,
                to: Pt::default(),
            }))
        });
        // Show the picker first so that switching from the notebook is a single
        // foreground transition. The notebook cannot obstruct the selected region.
        ShowWindow(hwnd, 1);
        if ACTIVE.with(Cell::get).is_some() {
            ShowWindow(owner, 0);
            SetFocus(hwnd);
        }
    }
    true
}
