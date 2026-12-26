//! 桌面入口。默认不采集，用户显式框选后才启用临时识别计时器。
//! 控件和消息仅属于本程序。无常驻服务、全局快捷键或自动输入。
mod ffi;
mod floating;
mod monitor;
mod ocr;
mod picker;
mod raster;
mod recognizer;
mod region;
#[cfg(test)]
mod tests;

use ffi::*;
use raster::{Surface, Viewport, font, win_color};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use xunji::board::Square;
use xunji::scanner::Phase;
use xunji::session::{App, Field, Mode, Page};
#[cfg(test)]
use xunji::ui::layout;
use xunji::ui::{Action, Draw, Face, Frame};

const STYLE: u32 = 0x00cf_0000 | 0x0200_0000; // WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN
const SWP_NOACTIVATE_NOZORDER: u32 = 0x14;
const WM_COMMAND: u32 = 0x0111;
const EN_CHANGE: usize = 0x0300;
const ID_EDIT: usize = 200;
const WM_KEYDOWN: u32 = 0x0100;
const VK_RETURN: usize = 0x0d;
const VK_TAB: usize = 9;
const VK_ESCAPE: usize = 0x1b;
const WM_PAINT: u32 = 0x0f;
const WM_SIZE: u32 = 5;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_MOUSELEAVE: u32 = 0x02a3;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSEACTIVATE: u32 = 0x21;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_SETCURSOR: u32 = 0x20;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_DPICHANGED: u32 = 0x02e0;
const WM_GETMINMAXINFO: u32 = 0x24;
const EM_SETSEL: u32 = 0xb1;
const EM_SETLIMITTEXT: u32 = 0xc5;
const EM_SETCUEBANNER: u32 = 0x1501;

thread_local! {
    // 窗口回调可能重入。只在顶层回调修改状态，嵌套的普通系统消息交给 DefWindowProcW。
    static STATE:RefCell<Option<Window>>=const{RefCell::new(None)};
    static SMALL:Cell<bool>=const{Cell::new(false)};
    static FLOATING:Cell<bool>=const{Cell::new(false)};
}

fn with_window<T>(op: impl FnOnce(&mut Window) -> T) -> Option<T> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(op))
}

struct Window {
    handle: Handle,
    monitor: Option<monitor::Monitor>,
    normal: Option<(RectI, bool)>,
    floating: Option<floating::Floating>,
    float_location: Option<Pt>,
    app: App,
    frame: Frame,
    viewport: Viewport,
    surface: Option<Surface>,
    edits: [Handle; 4],
    edit_font: Handle,
    edit_brush: Handle,
    edit_px: i32,
    dark: bool,
    hover: Option<usize>,
    pointer: Option<xunji::ghost::Point>,
    pressed: Option<usize>,
    focus: Option<usize>,
    dirty: bool,
}

fn edit_text(control: Handle) -> String {
    let mut buf = [0u16; 97];
    // SAFETY: control is one of our EDIT children, with room for a terminator.
    let n = unsafe { GetWindowTextW(control, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

impl Window {
    fn new(handle: Handle, module: Handle) -> Option<Self> {
        let app = App::default();
        let frame = xunji::ui::desktop(&app, false);
        let viewport = Viewport::fit(frame.w, frame.h, &frame);
        let class = wide("EDIT");
        let mut edits = [null_mut(); 4];
        for field in Field::DESKTOP {
            let i = field.index();
            // SAFETY: child control is hosted solely in our private top-level window.
            let control = unsafe {
                CreateWindowExW(
                    0,
                    class.as_ptr(),
                    null(),
                    0x40010080,
                    0,
                    0,
                    10,
                    10,
                    handle,
                    (ID_EDIT + i) as Handle,
                    module,
                    null_mut(),
                )
            };
            if control.is_null() {
                return None;
            }
            edits[i] = control;
            let hint = match field {
                Field::Clue => "例如 266,113",
                Field::Limit => "按地图默认值",
                Field::Actual => "实际坐标  X, Y",
                Field::Query => "输入关键词或粘贴题干",
            };
            unsafe {
                SendMessageW(
                    control,
                    EM_SETLIMITTEXT,
                    if field == Field::Query { 96 } else { 40 },
                    0,
                );
                SendMessageW(control, EM_SETCUEBANNER, 1, wide(hint).as_ptr() as isize);
            }
        }
        let mut result = Self {
            handle,
            monitor: None,
            normal: None,
            floating: None,
            float_location: None,
            app,
            frame,
            viewport,
            surface: None,
            edits,
            edit_font: null_mut(),
            edit_brush: null_mut(),
            edit_px: 0,
            dark: false,
            hover: None,
            pointer: None,
            pressed: None,
            focus: None,
            dirty: true,
        };
        result.resize();
        Some(result)
    }

    fn invalidate(&mut self) {
        self.dirty = true;
        unsafe {
            InvalidateRect(self.handle, null(), 0);
        }
    }
    fn client(&self) -> RectI {
        let mut r = RectI::default();
        unsafe {
            GetClientRect(self.handle, &mut r);
        }
        r
    }
    fn resize(&mut self) {
        if !self.app.scan.running()
            && self.normal.is_some()
            && unsafe { IsIconic(self.handle) } == 0
        {
            self.restore_size();
        }
        let r = self.client();
        if r.right < 1 || r.bottom < 1 {
            return;
        }
        self.viewport = Viewport::fit(r.right, r.bottom, &self.frame);
        self.pointer = None;
        if self.surface.as_ref().map(Surface::size) != Some((self.viewport.w, self.viewport.h)) {
            self.surface = Surface::new(self.viewport.w, self.viewport.h);
        }
        self.sync_edits();
        self.invalidate();
    }
    fn sync_edits(&mut self) {
        let v = self.viewport;
        let pixels = v.px(17).max(11);
        let p = self.frame.colors;
        if pixels != self.edit_px || self.dark != self.app.dark {
            let new_font = font(pixels, Face::Normal);
            let new_brush = unsafe { CreateSolidBrush(win_color(p.input)) };
            for child in self.edits {
                unsafe {
                    SendMessageW(child, 0x30, new_font as usize, 1);
                }
            }
            if !self.edit_font.is_null() {
                unsafe {
                    DeleteObject(self.edit_font);
                }
            }
            if !self.edit_brush.is_null() {
                unsafe {
                    DeleteObject(self.edit_brush);
                }
            }
            self.edit_font = new_font;
            self.edit_brush = new_brush;
            self.edit_px = pixels;
            self.dark = self.app.dark;
        }
        for field in Field::DESKTOP {
            let h = self.edits[field.index()];
            let Some(i) = self.frame.index(Action::Input(field)) else {
                unsafe {
                    ShowWindow(h, 0);
                }
                continue;
            };
            let item = &self.frame.items[i];
            let r = v.map(item.bounds);
            let margin = v.px(10).max(5);
            let height = (pixels * 15 / 10 + 2).min(r.bottom - r.top - 2);
            let top = v.y + (r.top + r.bottom - height) / 2;
            unsafe {
                SetWindowPos(
                    h,
                    null_mut(),
                    v.x + r.left + margin,
                    top,
                    r.right - r.left - 2 * margin,
                    height,
                    SWP_NOACTIVATE_NOZORDER | 0x40,
                );
                if edit_text(h) != item.value {
                    SetWindowTextW(h, wide(&item.value).as_ptr());
                }
                InvalidateRect(h, null(), 1);
            }
        }
    }
    fn rebuild(&mut self, controls: bool) {
        if self.floating.as_ref().is_some_and(|f| f.live) && !self.app.scan.running() {
            self.leave_float();
        }
        let prev = self
            .focus
            .and_then(|i| self.frame.items.get(i))
            .map(|it| it.action);
        let previous_size = (self.frame.w, self.frame.h);
        let next = if let Some(f) = &self.floating {
            xunji::ui::floating_map(&self.app, f.tools)
        } else {
            xunji::ui::desktop(&self.app, self.normal.is_some())
        };
        // OCR can finish between a button press and release. Keep the press
        // only when every floating control still occupies the very same hitbox.
        let buttons = |i: &xunji::ui::Item| (i.action, i.bounds, i.enabled);
        if self.floating.is_none()
            || !self
                .frame
                .items
                .iter()
                .map(buttons)
                .eq(next.items.iter().map(buttons))
        {
            self.hover = None;
            self.pressed = None;
        }
        self.frame = next;
        self.pointer = None;
        self.focus = prev.and_then(|a| self.frame.index(a));
        if previous_size != (self.frame.w, self.frame.h) {
            self.resize();
            return;
        }
        if controls {
            self.sync_edits();
        }
        self.invalidate();
    }
    fn paint(&mut self, dc: Handle) {
        let r = self.client();
        let v = self.viewport;
        unsafe {
            let brush = CreateSolidBrush(win_color(self.frame.colors.bg));
            if self.surface.is_none() || v.x != 0 || v.y != 0 || v.w != r.right || v.h != r.bottom {
                FillRect(dc, &r, brush);
            }
            DeleteObject(brush);
        }
        if let Some(s) = &mut self.surface {
            if self.dirty {
                // 输入框文字交给原生 EDIT，防止其提示文字与底层重合。
                let mut f = self.frame.clone();
                f.ops.retain(|op| {
                    !matches!(op,Draw::Label(r,..) if self.frame.items.iter().any(|it|
                    matches!(it.action,Action::Input(_)) && it.bounds.contains(r.cx(),r.cy())))
                });
                s.draw(v, &f, self.hover, self.focus, self.pressed);
                self.dirty = false;
            }
            s.present(dc, v);
            if let (Some(bounds), Some(pos)) = (self.frame.pointer_label, self.pointer) {
                s.pointer(dc, v, bounds, pos);
            }
        }
    }
    fn request_focus(&mut self, index: Option<usize>, select: bool) {
        self.focus = index;
        // Hidden tests must never activate a window. Only focus controls if our app is already visible.
        if unsafe { IsWindowVisible(self.handle) } != 0 {
            if let Some(Action::Input(field)) = index
                .and_then(|i| self.frame.items.get(i))
                .map(|v| v.action)
            {
                let h = self.edits[field.index()];
                unsafe {
                    SetFocus(h);
                    if select {
                        SendMessageW(h, EM_SETSEL, 0, -1);
                    }
                }
            } else {
                unsafe {
                    SetFocus(self.handle);
                }
            }
        }
        self.invalidate();
    }
    fn execute(&mut self, idx: usize, keyboard: bool) {
        let Some(it) = self.frame.items.get(idx).filter(|it| it.enabled) else {
            return;
        };
        let action = it.action;
        let from_float = self.floating.is_some();
        if action == Action::ToggleSize {
            self.toggle_size();
            self.rebuild(true);
            if keyboard || (!from_float && self.floating.is_none()) {
                self.request_focus(self.frame.index(Action::ToggleSize), false);
            }
            return;
        }
        if let Action::Input(_) = action {
            if self.app.scan.running() {
                self.app.scan.stop("已切回手动，屏幕识别已停止", false);
                self.monitor = None;
                self.rebuild(true);
                self.request_focus(self.frame.index(action), true);
                return;
            }
            self.request_focus(Some(idx), true);
            return;
        }
        let request = self.app.activate(action);
        if !self.app.scan.running() {
            self.monitor = None;
        }
        self.rebuild(true);
        if self.app.scan.phase == Phase::Picking && matches!(action, Action::Pick(_)) {
            if unsafe {
                IsWindowVisible(self.handle) == 0
                    || PostMessageW(self.handle, picker::OPEN, 0, 0) == 0
            } {
                self.app.scan.stop("请从可见窗口重新选择区域", true);
                self.rebuild(true);
            }
            return;
        }
        let next = if let Some(field) = request {
            self.frame.index(Action::Input(field))
        } else if self.app.scan.dialog() {
            self.frame.index(Action::Pick(false))
        } else if self.app.maps_open {
            self.frame.index(Action::PickMap(self.app.ghost.map))
        } else if keyboard {
            self.frame
                .index(action)
                .or_else(|| self.frame.index(Action::Maps))
        } else {
            None
        };
        if !from_float || keyboard {
            self.request_focus(next, true);
        }
    }
    fn restore_size(&mut self) {
        if let Some((b, maximized)) = self.normal.take() {
            SMALL.with(|v| v.set(false));
            unsafe {
                if IsZoomed(self.handle) != 0 {
                    ShowWindow(self.handle, 9);
                }
                SetWindowPos(
                    self.handle,
                    null_mut(),
                    b.left,
                    b.top,
                    b.right - b.left,
                    b.bottom - b.top,
                    SWP_NOACTIVATE_NOZORDER,
                );
                if maximized {
                    ShowWindow(self.handle, 3);
                }
            }
        }
    }
    fn toggle_size(&mut self) {
        if self.floating.is_some() {
            self.leave_float();
            return;
        }
        if self.app.page == Page::Ghost {
            self.enter_float();
            return;
        }
        if self.normal.is_some() {
            self.restore_size();
            return;
        }
        let Some(reader) = &self.monitor else {
            return;
        };
        if !self.app.scan.live || self.app.scan.phase != Phase::Reading {
            return;
        }
        let mut old = RectI::default();
        unsafe {
            let maximized = IsZoomed(self.handle) != 0;
            if maximized {
                ShowWindow(self.handle, 9);
            }
            if GetWindowRect(self.handle, &mut old) == 0 {
                return;
            }
            let info = reader.compact_bounds(old);
            let Some(b) = info else {
                return;
            };
            SMALL.with(|v| v.set(true));
            if SetWindowPos(
                self.handle,
                null_mut(),
                b.left,
                b.top,
                b.right - b.left,
                b.bottom - b.top,
                SWP_NOACTIVATE_NOZORDER,
            ) != 0
            {
                self.normal = Some((old, maximized));
            } else {
                SMALL.with(|v| v.set(false));
            }
        }
    }
    fn selected(&mut self) {
        let Some(result) = picker::result() else {
            return;
        };
        if self.app.scan.phase == Phase::Picking {
            match result {
                Ok(Some(area)) => {
                    self.monitor = self.app.target().and_then(|t| {
                        monitor::Monitor::new(self.handle, area, t, self.app.ghost.kind)
                    });
                    if self.monitor.is_some() {
                        self.app.scan.begin();
                        if self.app.page == Page::Ghost && self.app.scan.live {
                            self.enter_float();
                        }
                    } else {
                        self.app.scan.stop("无法创建识别任务，请重新选择", true);
                    }
                }
                Ok(None) => self.app.scan.stop("已取消框选", false),
                Err(reason) => self.app.scan.stop(reason, true),
            }
        }
        if self.monitor.is_none() {
            unsafe {
                ShowWindow(self.handle, 1);
            }
        }
        self.rebuild(true);
    }
    fn tick(&mut self) {
        let Some(reader) = &mut self.monitor else {
            return;
        };
        if self.app.scan.phase != Phase::Reading {
            self.monitor = None;
            return;
        }
        let first = reader.first;
        if self.app.scan.backdrop {
            if let Err(reason) = reader.take_map(&mut self.app) {
                self.app.scan.stop(reason, true);
            }
            reader.reveal(false);
            self.monitor = None;
            self.rebuild(true);
            return;
        }
        let result = reader.tick();
        if first {
            reader.reveal(self.app.scan.live);
        }
        let old = self.app.scan.clone();
        match result {
            Ok(Some(v)) => self.app.observe(v),
            Err(e) => {
                if self.app.page == Page::Quiz {
                    self.app.quiz.clear();
                }
                self.app.scan.stop(e, true);
            }
            Ok(None) => return,
        }
        if !self.app.scan.running() {
            self.monitor = None;
        }
        if self.app.scan != old {
            self.rebuild(true);
        }
    }
    fn halt(&mut self, msg: &str) {
        if let Some(reader) = self.monitor.take() {
            if reader.first {
                reader.reveal(false);
            }
            self.app.scan.stop(msg, false);
            self.rebuild(true);
        }
    }
    fn command(&mut self, w: usize, l: isize) {
        let id = w & 0xffff;
        if !(ID_EDIT..ID_EDIT + self.edits.len()).contains(&id)
            || self.edits[id - ID_EDIT] != l as Handle
        {
            return;
        }
        let field = Field::DESKTOP[id - ID_EDIT];
        let control = self.edits[field.index()];
        if self.frame.index(Action::Input(field)).is_none() {
            return;
        }
        match w >> 16 {
            EN_CHANGE => {
                let text = edit_text(control);
                self.monitor = None;
                self.app.manual_edit(field, text);
                self.rebuild(false);
                if matches!(field, Field::Clue | Field::Limit) {
                    let actual = self.edits[2];
                    if !edit_text(actual).is_empty() {
                        unsafe {
                            SetWindowTextW(actual, wide("").as_ptr());
                        }
                    }
                }
            }
            0x100 => {
                self.focus = self.frame.index(Action::Input(field));
                self.invalidate();
            }
            0x200 => {
                self.focus = None;
                self.invalidate();
            }
            _ => {}
        }
    }
    fn mouse(&mut self, id: u32, buttons: usize, l: isize) {
        let (x, y) = (l as i16 as i32, (l >> 16) as i16 as i32);
        let floating = self.floating.is_some();
        if floating {
            if id == WM_MOUSEMOVE {
                if let Some(start) = self.floating.as_ref().and_then(|f| f.drag) {
                    if buttons & 1 != 0 {
                        self.drag_float(start, x, y);
                        return;
                    }
                    self.finish_drag();
                }
                if self.floating.as_ref().is_some_and(|f| !f.tools) {
                    self.show_tools(true);
                    self.track_leave();
                }
            } else if id == WM_MOUSELEAVE {
                self.show_tools(false);
            } else if id == WM_LBUTTONUP && self.finish_drag() {
                self.track_leave();
                return;
            }
        }
        let hit = self.viewport.hit(&self.frame, x, y);
        match id {
            WM_MOUSEMOVE => {
                let point = self.viewport.point_at(&self.frame, x, y);
                if !floating
                    && (point.is_some() || hit.is_some())
                    && self.hover.is_none()
                    && self.pointer.is_none()
                {
                    self.track_leave();
                }
                if self.hover != hit {
                    self.hover = hit;
                    self.invalidate();
                } else if self.pointer != point
                    && let Some(bounds) = self.frame.pointer_label
                {
                    let r = self.viewport.client_rect(bounds);
                    unsafe {
                        InvalidateRect(self.handle, &r, 0);
                    }
                }
                self.pointer = point;
            }
            WM_MOUSELEAVE => {
                self.hover = None;
                self.pointer = None;
                self.pressed = None;
                self.invalidate();
            }
            WM_LBUTTONDOWN => {
                if hit.is_none()
                    && let Some(f) = &mut self.floating
                {
                    f.drag = Some(Pt { x, y });
                    unsafe {
                        SetCapture(self.handle);
                    }
                    return;
                }
                self.hover = hit;
                self.pressed = hit;
                self.invalidate();
            }
            WM_LBUTTONUP => {
                let pressed = self.pressed.take();
                if let Some(i) = hit.filter(|i| Some(*i) == pressed) {
                    self.execute(i, false);
                } else {
                    self.invalidate();
                }
            }
            _ => {}
        }
    }
    fn track_leave(&self) {
        let mut track = MouseTrack {
            size: size_of::<MouseTrack>() as u32,
            flags: 2,
            hwnd: self.handle,
            hover_time: 0,
        };
        unsafe {
            TrackMouseEvent(&mut track);
        }
    }
    fn key(&mut self, msg: &Message) -> bool {
        let key = msg.w;
        let control = self.edits.iter().position(|h| *h == msg.hwnd);
        if control.is_none() && msg.hwnd != self.handle {
            return false;
        }
        if self.floating.is_some() && matches!(key, VK_ESCAPE | VK_TAB) {
            self.show_tools(true);
            if key == VK_ESCAPE && !self.app.scan.running() {
                self.leave_float();
                self.rebuild(true);
                return true;
            }
        }
        if key == VK_ESCAPE {
            if self.app.scan.dialog() || self.app.scan.running() {
                if let Some(i) = self.frame.index(Action::Stop) {
                    self.execute(i, true);
                }
                return true;
            }
            if self.app.ghost.enlarged
                && self.app.page == Page::Ghost
                && let Some(i) = self.frame.index(Action::Enlarge)
            {
                self.execute(i, true);
                return true;
            }
            if self.app.maps_open {
                self.app.maps_open = false;
                self.rebuild(true);
                self.request_focus(self.frame.index(Action::Maps), false);
                return true;
            }
            if self.app.page == Page::Board && self.app.game.mode != Mode::Play {
                self.app.game.set_mode(Mode::Play);
                self.rebuild(true);
                return true;
            }
            return false;
        }
        if key == VK_TAB {
            let step = if unsafe { GetKeyState(0x10) } < 0 {
                -1
            } else {
                1
            };
            let n = self.frame.items.len() as i32;
            let current = self
                .focus
                .map(|i| i as i32)
                .unwrap_or(if step > 0 { -1 } else { 0 });
            for k in 1..=n {
                let idx = (current + k * step).rem_euclid(n) as usize;
                let it = &self.frame.items[idx];
                if !it.enabled {
                    continue;
                }
                // The board is a single Tab stop. Its 64 squares use the arrow keys.
                if matches!(it.action, Action::Cell(_)) && it.bounds.w == it.bounds.h {
                    let inside = self
                        .focus
                        .and_then(|i| self.frame.items.get(i))
                        .is_some_and(|c| {
                            matches!(c.action, Action::Cell(_)) && c.bounds.w == c.bounds.h
                        });
                    if inside {
                        continue;
                    }
                    if let Some(first) = self
                        .app
                        .game
                        .choices
                        .first()
                        .and_then(|c| self.frame.index(Action::Cell(c.at)))
                    {
                        self.request_focus(Some(first), false);
                        return true;
                    }
                }
                self.request_focus(Some(idx), true);
                return true;
            }
        }
        if let Some(i) = control {
            if key == VK_RETURN {
                let action = if i == Field::Query.index() {
                    Action::QuizSelect(0)
                } else if i == 2 {
                    Action::Record
                } else {
                    Action::Compute
                };
                if let Some(index) = self.frame.index(action) {
                    self.execute(index, true);
                }
                return true;
            }
            return false;
        }
        if self.app.page == Page::Board
            && unsafe { GetKeyState(0x11) } < 0
            && matches!(key, 0x5a | 0x59)
        {
            let action = if key == 0x5a {
                Action::Undo
            } else {
                Action::Redo
            };
            if let Some(index) = self.frame.index(action) {
                self.execute(index, true);
            }
            return true;
        }
        if let Some(i) = self.focus {
            if matches!(key, VK_RETURN | 0x20) {
                if msg.l & (1 << 30) == 0 {
                    self.execute(i, true);
                }
                return true;
            }
            let action = self.frame.items.get(i).map(|it| it.action);
            if let Some(Action::PickMap(pos)) = action {
                let into = match key {
                    0x25 if pos % 4 != 0 => pos.checked_sub(1),
                    0x26 => pos.checked_sub(4),
                    0x27 if pos % 4 != 3 => Some(pos + 1),
                    0x28 => Some(pos + 4),
                    _ => None,
                };
                if let Some(next) = into.and_then(|j| self.frame.index(Action::PickMap(j))) {
                    self.request_focus(Some(next), false);
                }
                return matches!(key, 0x25..=0x28);
            }
            if let Some(Action::Cell(pos)) = action {
                let (dx, dy) = match key {
                    0x25 => (-1, 0),
                    0x26 => (0, -1),
                    0x27 => (1, 0),
                    0x28 => (0, 1),
                    _ => return false,
                };
                if let Some(s) =
                    Square::at((pos.row() as i32 + dy) as u8, (pos.col() as i32 + dx) as u8)
                {
                    self.request_focus(self.frame.index(Action::Cell(s)), false);
                }
                return true;
            }
        }
        false
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush);
            }
            if !self.edit_font.is_null() {
                DeleteObject(self.edit_font);
            }
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: Handle, code: u32, w: usize, l: isize) -> isize {
    match code {
        2 => {
            with_window(|win| {
                win.monitor = None;
                win.app.scan.clear();
            });
            unsafe {
                PostQuitMessage(0);
            }
            return 0;
        } // WM_DESTROY
        picker::OPEN => {
            with_window(|win| {
                if win.app.scan.phase != Phase::Picking || win.handle != hwnd {
                    return;
                }
                if !win
                    .app
                    .target()
                    .is_some_and(|target| picker::open(hwnd, target))
                {
                    win.app.scan.stop("无法打开选框，请重试", true);
                    win.rebuild(true);
                }
            });
            return 0;
        }
        picker::DONE => {
            with_window(Window::selected);
            return 0;
        }
        0x0113 if w == monitor::TIMER => {
            with_window(Window::tick);
            return 0;
        }
        0x007e => {
            with_window(|win| win.halt("显示设置已改变，请重选区域"));
        }
        0x14 => return 1, // WM_ERASEBKGND, all drawing is buffered.
        WM_GETMINMAXINFO if l != 0 => {
            let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as i32;
            // SAFETY: Windows specifies a writable MINMAXINFO for this message.
            let info = unsafe { &mut *(l as *mut MinMax) };
            info.min = if FLOATING.with(Cell::get) {
                Pt { x: 224, y: 202 }
            } else if SMALL.with(Cell::get) {
                Pt { x: 294, y: 465 }
            } else {
                Pt {
                    x: (708 * dpi / 96).min(930),
                    y: (538 * dpi / 96).min(675),
                }
            };
            return 0;
        }
        WM_DPICHANGED if l != 0 => {
            let r = unsafe { *(l as *const RectI) };
            unsafe {
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE_NOZORDER,
                );
            }
            return 0;
        }
        WM_SIZE => {
            if w != 1 {
                with_window(Window::resize);
            } else {
                with_window(|win| win.halt("窗口已最小化，识别已停止"));
            }
            return 0;
        }
        WM_PAINT => {
            let mut paint = Paint::default();
            let dc = unsafe { BeginPaint(hwnd, &mut paint) };
            if !dc.is_null() {
                with_window(|win| win.paint(dc));
            }
            unsafe {
                EndPaint(hwnd, &paint);
            }
            return 0;
        }
        WM_CTLCOLOREDIT => {
            let brush = with_window(|win| {
                let colors = win.frame.colors;
                let dc = w as Handle;
                unsafe {
                    SetTextColor(dc, win_color(colors.ink));
                    SetBkColor(dc, win_color(colors.input));
                }
                win.edit_brush as isize
            });
            if let Some(b) = brush {
                return b;
            }
        }
        WM_COMMAND => {
            with_window(|win| win.command(w, l));
            return 0;
        }
        WM_MOUSEACTIVATE if FLOATING.with(Cell::get) => return 3, // MA_NOACTIVATE
        WM_CAPTURECHANGED => {
            with_window(|win| {
                if let Some(f) = &mut win.floating {
                    f.drag = None;
                }
            });
            return 0;
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSELEAVE => {
            with_window(|win| win.mouse(code, w, l));
            return 0;
        }
        WM_SETCURSOR if l as u16 == 1 && w == hwnd as usize => {
            let over = with_window(|win| win.hover.is_some()).unwrap_or(false);
            unsafe {
                SetCursor(LoadCursorW(
                    null_mut(),
                    if over {
                        32649 as *const u16
                    } else if FLOATING.with(Cell::get) {
                        32646 as *const u16
                    } else {
                        32512 as *const u16
                    },
                ));
            }
            return 1;
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, code, w, l) }
}

fn create() -> Option<Handle> {
    let class = wide("Xunji.Local.Notebook");
    let title = wide("寻迹  ·  梦幻西游离线手记");
    // SAFETY: use stock cursors and a resource from this executable. Registering a
    // local window class does not register any hotkeys or touch other windows.
    unsafe {
        let module = GetModuleHandleW(null());
        let icon = LoadIconW(module, 101 as *const u16);
        let cursor = LoadCursorW(null_mut(), 32512 as *const u16);
        let wc = WndClass {
            size: size_of::<WndClass>() as u32,
            style: 3,
            proc: window_proc,
            cls_extra: 0,
            wnd_extra: 0,
            module,
            icon,
            cursor,
            background: null_mut(),
            menu: null(),
            name: class.as_ptr(),
            small_icon: icon,
        };
        if RegisterClassExW(&wc) == 0 {
            return None;
        }
        let dpi = GetDpiForSystem().max(96);
        let mut screen = RectI {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 800,
        };
        SystemParametersInfoW(0x30, 0, (&mut screen as *mut RectI).cast(), 0);
        let max_w = screen.right - screen.left;
        let max_h = screen.bottom - screen.top;
        let scale = (dpi as f32 / 96.)
            .min((max_h - 56) as f32 / 676.)
            .min((max_w - 24) as f32 / 944.)
            .max(0.5);
        let mut r = RectI {
            left: 0,
            top: 0,
            right: (944. * scale).round() as i32,
            bottom: (676. * scale).round() as i32,
        };
        AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, dpi);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            STYLE,
            screen.left + (max_w - w) / 2,
            screen.top + (max_h - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            module,
            null_mut(),
        );
        if hwnd.is_null() {
            return None;
        }
        let state = Window::new(hwnd, module)?;
        STATE.with(|slot| *slot.borrow_mut() = Some(state));
        Some(hwnd)
    }
}

pub fn run() {
    // No window is shown before the user explicitly starts this executable.
    unsafe {
        SetProcessDpiAwarenessContext(-4);
    }
    let Some(handle) = create() else {
        return;
    };
    unsafe {
        ShowWindow(handle, 1);
    }
    with_window(|w| w.request_focus(w.frame.index(Action::Input(Field::Clue)), true));
    let mut msg = Message::default();
    // GetMessageW blocks when idle. It only handles our GUI thread's queue.
    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        if msg.id == WM_KEYDOWN && with_window(|w| w.key(&msg)).unwrap_or(false) {
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    STATE.with(|s| s.borrow_mut().take());
}
