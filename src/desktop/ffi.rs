//! 自有 Win32 窗口、输入框和绘制接口。选区像素读取接口在 region.rs 单独声明。
#![allow(non_snake_case, clippy::upper_case_acronyms)]
use std::ffi::c_void;
pub type Handle = *mut c_void;
pub type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

#[repr(C)]
#[derive(Default, Debug, Copy, Clone)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[repr(C)]
#[derive(Default)]
pub struct MonitorInfo {
    pub size: u32,
    pub full: RectI,
    pub work: RectI,
    pub flags: u32,
}
#[repr(C)]
#[derive(Default, Debug, Copy, Clone)]
pub struct Pt {
    pub x: i32,
    pub y: i32,
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct Placement {
    pub size: u32,
    pub flags: u32,
    pub show: u32,
    pub minimized: Pt,
    pub maximized: Pt,
    pub normal: RectI,
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct Message {
    pub hwnd: Handle,
    pub id: u32,
    pub w: usize,
    pub l: isize,
    pub time: u32,
    pub pt: Pt,
    pub private: u32,
}
#[repr(C)]
#[derive(Default)]
pub struct Paint {
    pub dc: Handle,
    pub erase: i32,
    pub update: RectI,
    pub restore: i32,
    pub inc: i32,
    pub reserved: [u8; 32],
}
#[repr(C)]
#[derive(Default)]
pub struct MinMax {
    reserved: Pt,
    max_size: Pt,
    max_pos: Pt,
    pub min: Pt,
    max: Pt,
}
#[repr(C)]
pub struct WndClass {
    pub size: u32,
    pub style: u32,
    pub proc: WndProc,
    pub cls_extra: i32,
    pub wnd_extra: i32,
    pub module: Handle,
    pub icon: Handle,
    pub cursor: Handle,
    pub background: Handle,
    pub menu: *const u16,
    pub name: *const u16,
    pub small_icon: Handle,
}
#[repr(C)]
#[derive(Default)]
pub struct Bitmap {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bits: u16,
    pub compression: u32,
    pub image_size: u32,
    pub px: i32,
    pub py: i32,
    pub used: u32,
    pub important: u32,
    pub palette: [u32; 1],
}
#[repr(C)]
pub struct MouseTrack {
    pub size: u32,
    pub flags: u32,
    pub hwnd: Handle,
    pub hover_time: u32,
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> Handle;
    pub fn GetCurrentThread() -> Handle;
    pub fn SetThreadPriority(thread: Handle, priority: i32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn SetProcessDpiAwarenessContext(value: isize) -> i32;
    pub fn GetDpiForSystem() -> u32;
    pub fn GetDpiForWindow(window: Handle) -> u32;
    pub fn RegisterClassExW(wc: *const WndClass) -> u16;
    pub fn CreateWindowExW(
        ext: u32,
        cls: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        module: Handle,
        param: Handle,
    ) -> Handle;
    pub fn ShowWindow(window: Handle, how: i32) -> i32;
    pub fn IsWindowVisible(window: Handle) -> i32;
    pub fn GetClientRect(hwnd: Handle, r: *mut RectI) -> i32;
    pub fn SetWindowPos(
        h: Handle,
        other: Handle,
        x: i32,
        y: i32,
        w: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    pub fn SystemParametersInfoW(action: u32, param: u32, value: Handle, flags: u32) -> i32;
    pub fn AdjustWindowRectExForDpi(
        r: *mut RectI,
        style: u32,
        menu: i32,
        ext: u32,
        dpi: u32,
    ) -> i32;
    pub fn LoadCursorW(instance: Handle, res: *const u16) -> Handle;
    pub fn LoadIconW(instance: Handle, res: *const u16) -> Handle;
    pub fn SetCursor(cursor: Handle) -> Handle;
    pub fn TrackMouseEvent(info: *mut MouseTrack) -> i32;
    pub fn GetMessageW(msg: *mut Message, h: Handle, first: u32, last: u32) -> i32;
    pub fn TranslateMessage(msg: *const Message) -> i32;
    pub fn DispatchMessageW(msg: *const Message) -> isize;
    pub fn DefWindowProcW(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize;
    pub fn PostQuitMessage(code: i32);
    pub fn SendMessageW(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize;
    pub fn SetFocus(hwnd: Handle) -> Handle;
    pub fn GetKeyState(code: i32) -> i16;
    pub fn SetWindowTextW(hwnd: Handle, value: *const u16) -> i32;
    pub fn GetWindowTextW(hwnd: Handle, buffer: *mut u16, count: i32) -> i32;
    pub fn InvalidateRect(hwnd: Handle, r: *const RectI, erase: i32) -> i32;
    pub fn BeginPaint(hwnd: Handle, paint: *mut Paint) -> Handle;
    pub fn EndPaint(hwnd: Handle, paint: *const Paint) -> i32;
    pub fn DrawTextW(hdc: Handle, text: *const u16, n: i32, rect: *mut RectI, flags: u32) -> i32;
    pub fn FillRect(hdc: Handle, r: *const RectI, brush: Handle) -> i32;
    pub fn DestroyWindow(hwnd: Handle) -> i32;
    pub fn GetWindowRect(window: Handle, r: *mut RectI) -> i32;
    pub fn GetWindowLongW(window: Handle, index: i32) -> i32;
    pub fn SetWindowLongW(window: Handle, index: i32, value: i32) -> i32;
    pub fn GetWindowPlacement(window: Handle, placement: *mut Placement) -> i32;
    pub fn SetWindowPlacement(window: Handle, placement: *const Placement) -> i32;
    pub fn GetSystemMetrics(code: i32) -> i32;
    pub fn IsIconic(window: Handle) -> i32;
    pub fn IsZoomed(window: Handle) -> i32;
    pub fn MonitorFromWindow(window: Handle, flags: u32) -> Handle;
    pub fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    pub fn SetTimer(hwnd: Handle, id: usize, ms: u32, callback: Handle) -> usize;
    pub fn KillTimer(hwnd: Handle, id: usize) -> i32;
    pub fn SetLayeredWindowAttributes(hwnd: Handle, key: u32, alpha: u8, flags: u32) -> i32;
    pub fn SetCapture(hwnd: Handle) -> Handle;
    pub fn GetCapture() -> Handle;
    pub fn ReleaseCapture() -> i32;
    pub fn PostMessageW(hwnd: Handle, id: u32, w: usize, l: isize) -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateCompatibleDC(hdc: Handle) -> Handle;
    pub fn CreateDIBSection(
        dc: Handle,
        info: *const Bitmap,
        usage: u32,
        bits: *mut Handle,
        section: Handle,
        offset: u32,
    ) -> Handle;
    pub fn SetDIBitsToDevice(
        hdc: Handle,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        sx: i32,
        sy: i32,
        start: u32,
        lines: u32,
        bits: *const c_void,
        info: *const Bitmap,
        rgb: u32,
    ) -> i32;
    pub fn DeleteDC(dc: Handle) -> i32;
    pub fn DeleteObject(obj: Handle) -> i32;
    pub fn SelectObject(dc: Handle, obj: Handle) -> Handle;
    pub fn GdiFlush() -> i32;
    pub fn SetBkColor(dc: Handle, rgb: u32) -> u32;
    pub fn SetBkMode(dc: Handle, mode: i32) -> i32;
    pub fn SetTextColor(dc: Handle, rgb: u32) -> u32;
    pub fn CreateFontW(
        height: i32,
        width: i32,
        angle: i32,
        orient: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        out: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Handle;
    pub fn CreateSolidBrush(color: u32) -> Handle;
    pub fn GetTextExtentPoint32W(dc: Handle, text: *const u16, n: i32, extent: *mut Pt) -> i32;
}
