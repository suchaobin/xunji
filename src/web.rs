//! WebAssembly 接口：绘制、手动输入与明确选择的像素区域。
//! 不导入 WASI、网络或持久化接口。所有偏移只对本模块的线性内存有意义。
use crate::scanner::{Phase, ResultData};
use crate::session::{App, Field, Page};
use crate::ui::{Action, Draw, layout};
use crate::vision::{self, Image, Target};
use std::cell::RefCell;

#[link(wasm_import_module = "view")]
unsafe extern "C" {
    fn begin(
        w: i32,
        h: i32,
        bg: u32,
        ink: u32,
        dark: i32,
        page: i32,
        modal: i32,
        summary: *const u8,
        n: usize,
        label_x: i32,
        label_y: i32,
        label_w: i32,
        label_h: i32,
    );
    fn fill(x: i32, y: i32, w: i32, h: i32, radius: i32, color: u32);
    fn shade(x: i32, y: i32, w: i32, h: i32, color: u32, alpha: u32);
    fn terrain(
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        pixels: *const u8,
        iw: i32,
        ih: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        custom: i32,
    );
    fn line(x: i32, y: i32, u: i32, v: i32, width: i32, color: u32);
    fn label(
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        data: *const u8,
        len: usize,
        size: i32,
        face: u32,
        align: u32,
        color: u32,
    );
    fn control(
        i: usize,
        kind: i32,
        id: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        flags: u32,
        name: *const u8,
        len: usize,
        val: *const u8,
        n: usize,
    );
    fn end();
}

#[derive(Default)]
struct Client {
    app: App,
    actions: Vec<Option<Action>>,
    panels: Vec<crate::atlas::Panel>,
    pixels: Vec<u8>,
}
thread_local! {
    static CLIENT:RefCell<Client>=RefCell::new(Client::default());
    static INPUT:RefCell<[u8;192]>=const{RefCell::new([0;192])};
}

#[unsafe(no_mangle)]
pub extern "C" fn input_ptr() -> *mut u8 {
    INPUT.with(|v| v.borrow_mut().as_mut_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn edit(id: usize, len: usize) {
    let Some(&field) = Field::ALL.get(id) else {
        return;
    };
    if len > 192 {
        return;
    }
    let value = INPUT.with(|v| String::from_utf8_lossy(&v.borrow()[..len]).into_owned());
    CLIENT.with(|state| {
        let mut c = state.borrow_mut();
        c.app.manual_edit(field, value);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn scan_state() -> u32 {
    CLIENT.with(|slot| {
        let c = slot.borrow();
        match c.app.scan.phase {
            Phase::Picking => 1 + u32::from(c.app.scan.live),
            Phase::Reading => 3 + u32::from(c.app.scan.live),
            _ => 0,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn area_ok(w: usize, h: usize) -> bool {
    CLIENT.with(|slot| {
        let c = slot.borrow();
        c.app.scan.running()
            && c.app.target().is_some_and(|t| {
                t.check(w, h).is_ok() && (t != Target::Clue || (h <= 480 && w * h <= 380_000))
            })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn replacing_map() -> bool {
    CLIENT.with(|s| s.borrow().app.scan.backdrop)
}
#[unsafe(no_mangle)]
pub extern "C" fn scan_end(code: u32) {
    CLIENT.with(|slot| {
        let mut c = slot.borrow_mut();
        c.pixels.clear();
        if !c.app.scan.running() {
            return;
        }
        let reason = match code {
            1 => "已停止共享和识别",
            2 => "浏览器未授权或已取消共享，可用单次识别打开截图",
            3 => "无法读取画面，请检查选区或换用本地图片",
            4 => "画面尺寸已改变，请重新选择区域",
            5 => "页面不可见，已停止共享和识别",
            _ => "已取消框选",
        };
        c.app.scan.stop(reason, (2..=4).contains(&code));
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn frame_ptr(w: usize, h: usize) -> *mut u8 {
    if !area_ok(w, h) {
        return std::ptr::null_mut();
    }
    CLIENT.with(|slot| {
        let mut c = slot.borrow_mut();
        c.app.scan.begin();
        c.pixels.resize(w * h * 4, 0);
        c.pixels.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn frame_commit(w: usize, h: usize) -> bool {
    CLIENT.with(|slot| {
        let mut c = slot.borrow_mut();
        if c.app.scan.phase != Phase::Reading {
            return false;
        }
        let before = c.app.scan.clone();
        if c.app.target() == Some(Target::Map) {
            let Client { app, pixels, .. } = &mut *c;
            if let Some(img) = Image::new(w, h, pixels, true) {
                app.install_background(img);
            } else {
                app.scan.stop("选区尺寸无效", true);
            }
            pixels.fill(0);
            pixels.clear();
            return true;
        }
        let result = Image::new(w, h, &c.pixels, true)
            .ok_or("选区尺寸无效")
            .and_then(|img| match c.app.target() {
                Some(Target::Clue) => vision::clue(img, &[]).map(ResultData::Task),
                Some(Target::Board) => vision::board(img).map(ResultData::Position),
                _ => Err("没有识别目标"),
            });
        c.pixels.fill(0);
        c.pixels.clear();
        c.app.observe(result);
        c.app.scan != before
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn activate(index: usize) -> i32 {
    CLIENT.with(|slot| {
        let mut client = slot.borrow_mut();
        let Some(&Some(a)) = client.actions.get(index) else {
            return -1;
        };
        client.app.activate(a).map_or(-1, |f| f.index() as i32)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn point_at(x: f64, y: f64) -> i32 {
    CLIENT.with(|slot| {
        slot.borrow()
            .panels
            .iter()
            .find_map(|m| m.point_at(x, y))
            .map_or(-1, |p| (i32::from(p.x) << 16) | i32::from(p.y))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn render(compact: i32) {
    let (frame, dark, page, modal, invalid) = CLIENT.with(|slot| {
        let mut client = slot.borrow_mut();
        let frame = layout(&client.app, compact != 0);
        client.panels.clear();
        if frame.pointer_label.is_some() {
            client.panels.extend(frame.maps().cloned());
        }
        client.actions = frame
            .items
            .iter()
            .map(|it| it.enabled.then_some(it.action))
            .collect();
        let page = match client.app.page {
            Page::Ghost => 0,
            Page::Board => 1,
            Page::Help => 2,
            Page::Quiz => 3,
        };
        (
            frame,
            client.app.dark,
            page,
            client.app.maps_open || client.app.scan.dialog(),
            client.app.ghost.error.map(|e| e.0),
        )
    });
    // SAFETY: the host is our embedded renderer. Every string stays alive until
    // its synchronous import returns. No JS callback re-enters a borrowed state.
    unsafe {
        let marker = frame.pointer_label.unwrap_or_default();
        begin(
            frame.w,
            frame.h,
            frame.colors.bg,
            frame.colors.ink,
            dark as i32,
            page,
            modal as i32,
            frame.summary.as_ptr(),
            frame.summary.len(),
            marker.x,
            marker.y,
            marker.w,
            marker.h,
        );
        for op in &frame.ops {
            match op {
                Draw::Map(layer) => {
                    let (r, s, i) = (layer.dest, layer.src, layer.photo.image);
                    terrain(
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        layer.photo.pixels().as_ptr(),
                        i.w,
                        i.h,
                        s.x,
                        s.y,
                        s.w,
                        s.h,
                        i32::from(layer.photo.custom()),
                    );
                }
                Draw::Shade(r, c, a) => shade(r.x, r.y, r.w, r.h, *c, u32::from(*a)),
                Draw::Fill(r, rad, c) => fill(r.x, r.y, r.w, r.h, *rad, *c),
                Draw::Oval(r, c) => fill(r.x, r.y, r.w, r.h, r.w / 2, *c),
                Draw::Line(x, y, u, v, s, c) => line(*x, *y, *u, *v, *s, *c),
                Draw::Label(r, t, size, face, align, c) => label(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    t.as_ptr(),
                    t.len(),
                    *size,
                    *face as u32,
                    *align as u32,
                    *c,
                ),
            }
        }
        for (i, it) in frame.items.iter().enumerate() {
            let (kind, id) = match it.action {
                Action::Input(field) => (1, field.index() as i32),
                Action::Cell(s) if it.bounds.w == it.bounds.h => (2, s.index() as i32),
                Action::Page(p) => (3, p as i32),
                Action::Maps => (4, 0),
                Action::PickMap(k) => (5, k as i32),
                Action::Compute => (6, 0),
                Action::Record => (7, 0),
                Action::Undo => (8, 0),
                Action::Redo => (9, 0),
                Action::Mode(m) => (10, m as i32),
                Action::Scan => (11, 0),
                Action::Pick(live) => (12, i32::from(live)),
                Action::Stop => (13, 0),
                Action::Enlarge => (14, 0),
                Action::MapMode(m) => (15, m as i32),
                Action::Zone(i) => (16, i as i32),
                Action::SetBackdrop => (17, 0),
                Action::ClearBackdrop => (18, 0),
                _ => (0, i as i32),
            };
            let error = matches!(it.action,Action::Input(field) if Some(field)==invalid);
            let flags = u32::from(it.enabled) | u32::from(it.selected) << 1 | u32::from(error) << 2;
            let r = it.bounds;
            control(
                i,
                kind,
                id,
                r.x,
                r.y,
                r.w,
                r.h,
                flags,
                it.label.as_ptr(),
                it.label.len(),
                it.value.as_ptr(),
                it.value.len(),
            );
        }
        end();
    }
}
