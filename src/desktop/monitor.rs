//! 单个工作线程。它只处理主窗口发来的选区像素，没有屏幕、窗口、输入设备或游戏句柄。
use super::{ffi::*, ocr::Ocr, recognizer::Reader, region::Region};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    ptr::null_mut,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    time::{Duration, Instant},
};
use xunji::{
    ghost::Kind,
    scanner::{Reading, ResultData},
    vision::{self, Image, Target, board},
};
pub const TIMER: usize = 512;
pub const INTERVAL: Duration = Duration::from_millis(1500);

struct Worker {
    send: SyncSender<Vec<u8>>,
    receive: Receiver<Reading>,
    cancelled: Arc<AtomicBool>,
}

fn analyze(
    img: Image<'_>,
    target: Target,
    reader: &mut Option<Ocr>,
    panel: Option<&Reader>,
    preferred: Kind,
    cancel: &AtomicBool,
) -> Reading {
    if target == Target::Board {
        return board(img).map(ResultData::Position);
    }
    if target == Target::Skill {
        return xunji::quiz::recognize(img).map(ResultData::Skill);
    }
    if target == Target::Question {
        let engine = panel.ok_or("无法启动中文识别，请在答题页手动输入关键词")?;
        return engine.question(img, cancel).map(ResultData::Question);
    }
    let cropped = img.h <= 35 || img.h <= 65 && img.w >= img.h * 3;
    if let Some(engine) = panel {
        let result = engine.read(img, preferred, cancel);
        if result.is_ok()
            || !cropped
            || cancel.load(Ordering::Relaxed)
            || matches!(
                result,
                Err(vision::TASK_CONFLICT | super::recognizer::UNCERTAIN)
            )
        {
            return result.map(ResultData::Task);
        }
    } else if !cropped {
        return Err("本机缺少整栏识别组件，请框坐标或手动输入");
    }
    // Preserve the old numeric crop reader on Windows installations without
    // ONNX Runtime. A whole panel is never flattened into a bag of numbers.
    if reader.is_none() {
        *reader = Ocr::new();
    }
    super::ocr::read_task(img, reader.as_ref(), cancel).map(ResultData::Task)
}

impl Worker {
    fn new(area: Region, target: Target, preferred: Kind) -> Option<Self> {
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(1);
        let (answers, receive) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::Builder::new()
            .name("本地选区识别".into())
            .spawn(move || {
                // SAFETY: this pseudo handle refers only to this worker.
                unsafe {
                    SetThreadPriority(GetCurrentThread(), -1);
                }
                let mut reader = None;
                let mut panel = None;
                let mut initialized = false;
                let mut previous: Option<(u64, Reading)> = None;
                while let Ok(pixels) = rx.recv() {
                    if flag.load(Ordering::Relaxed) {
                        break;
                    }
                    let Some(img) = Image::new(area.w, area.h, &pixels, false) else {
                        break;
                    };
                    let mut hasher = DefaultHasher::new();
                    pixels.hash(&mut hasher);
                    let digest = hasher.finish();
                    // Two matching independently sampled frames need only one OCR run.
                    let value = if let Some((key, old)) = previous
                        && digest == key
                    {
                        old
                    } else {
                        if !initialized && matches!(target, Target::Clue | Target::Question) {
                            panel = Reader::new(&flag);
                            initialized = true;
                        }
                        let v = analyze(img, target, &mut reader, panel.as_ref(), preferred, &flag);
                        previous = Some((digest, v));
                        v
                    };
                    drop(pixels);
                    if flag.load(Ordering::Relaxed) || answers.send(value).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            send: tx,
            receive,
            cancelled: cancel,
        })
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

pub struct Monitor {
    owner: Handle,
    worker: Option<Worker>,
    area: Region,
    target: Target,
    pub first: bool,
    working: bool,
    due: Instant,
}

impl Monitor {
    pub fn selection(&self) -> Region {
        self.area
    }
    pub fn new(owner: Handle, area: Region, target: Target, preferred: Kind) -> Option<Self> {
        target.check(area.w, area.h).ok()?;
        let worker = if target == Target::Map {
            None
        } else {
            Some(Worker::new(area, target, preferred)?)
        };
        if unsafe { SetTimer(owner, TIMER, 110, null_mut()) } == 0 {
            return None;
        }
        Some(Self {
            owner,
            worker,
            area,
            target,
            first: true,
            working: false,
            due: Instant::now(),
        })
    }

    /// A replacement backdrop is a single explicit selection. It never enters OCR.
    pub fn take_map(&mut self, app: &mut xunji::session::App) -> Result<(), &'static str> {
        if self.target != Target::Map || !self.first {
            return Err("地图选区已失效");
        }
        self.first = false;
        let a = self.area;
        let mut pixels = a.read(Target::Map)?;
        let img = Image::new(a.w, a.h, &pixels, false).ok_or("地图选区有误")?;
        app.install_background(img);
        pixels.fill(0);
        Ok(())
    }
    /// Only the window thread can initiate a bounded capture. Never queue a backlog.
    pub fn tick(&mut self) -> Result<Option<Reading>, &'static str> {
        let worker = self.worker.as_ref().ok_or("请重新选择任务区域")?;
        if self.working {
            match worker.receive.try_recv() {
                Ok(reading) => {
                    self.working = false;
                    return Ok(Some(reading));
                }
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => return Err("本地识别已中断，请重选"),
            }
        }
        if Instant::now() < self.due {
            return Ok(None);
        }
        self.due = Instant::now() + INTERVAL;
        if !self.first {
            if unsafe { IsIconic(self.owner) != 0 || IsWindowVisible(self.owner) == 0 } {
                return Err("窗口已收起，连续识别已停止");
            }
            let mut bounds = RectI::default();
            if unsafe { GetWindowRect(self.owner, &mut bounds) } == 0 {
                return Err("无法确认窗口位置，已停止");
            }
            if self.area.overlaps(bounds) {
                return Ok(Some(Err("选区被挡，请移开寻迹窗口")));
            }
        }
        self.first = false;
        let pixels = self.area.read(self.target)?;
        worker
            .send
            .try_send(pixels)
            .map_err(|_| "识别线程不可用，请重选")?;
        self.working = true;
        Ok(None)
    }
    pub fn compact_bounds(&self, old: RectI) -> Option<RectI> {
        let mut info = MonitorInfo {
            size: size_of::<MonitorInfo>() as u32,
            ..Default::default()
        };
        // Use only the monitor of our own window. Leave the other windows untouched.
        unsafe {
            let mon = MonitorFromWindow(self.owner, 2);
            if mon.is_null() || GetMonitorInfoW(mon, &mut info) == 0 {
                return None;
            }
            let screen = info.work;
            let dpi = GetDpiForWindow(self.owner).max(96);
            let a = self.area;
            let available = (a.x - screen.left).max(screen.right - a.x - a.w as i32);
            let scale = (dpi as f32 / 96.)
                .min((screen.bottom - screen.top - 70) as f32 / 666.)
                .min((available - 32) as f32 / 400.)
                .clamp(0.7, 1.4);
            let mut border = RectI {
                right: (400. * scale) as i32,
                bottom: (666. * scale) as i32,
                ..Default::default()
            };
            if AdjustWindowRectExForDpi(&mut border, super::STYLE, 0, 0, dpi) == 0 {
                return None;
            }
            Some(compact_place(
                a,
                old,
                screen,
                border.right - border.left,
                border.bottom - border.top,
            ))
        }
    }
    pub fn reveal(&self, live: bool) {
        if super::FLOATING.with(std::cell::Cell::get) {
            // The popup was placed while hidden. Showing it must not take
            // focus or move it a second time after the first capture.
            unsafe {
                ShowWindow(self.owner, 4);
            }
            return;
        }
        let mut app = RectI::default();
        let mut screen = RectI::default();
        // Move only our own notebook, and only when a new region would be obscured.
        unsafe {
            if live
                && GetWindowRect(self.owner, &mut app) != 0
                && self.area.overlaps(app)
                && SystemParametersInfoW(0x30, 0, (&mut screen as *mut RectI).cast(), 0) != 0
            {
                let w = app.right - app.left;
                let h = app.bottom - app.top;
                let a = self.area;
                let candidates = [
                    (a.x - w - 10, app.top),
                    (a.x + a.w as i32 + 10, app.top),
                    (app.left, a.y - h - 10),
                    (app.left, a.y + a.h as i32 + 10),
                ];
                if let Some((x, y)) = candidates
                    .into_iter()
                    .filter(|&(x, y)| {
                        x >= screen.left
                            && y >= screen.top
                            && x + w <= screen.right
                            && y + h <= screen.bottom
                    })
                    .min_by_key(|&(x, y)| x.abs_diff(app.left) + y.abs_diff(app.top))
                {
                    SetWindowPos(self.owner, null_mut(), x, y, 0, 0, 0x15);
                }
            }
            ShowWindow(self.owner, 1);
        }
    }
}

fn compact_place(a: Region, old: RectI, screen: RectI, w: i32, h: i32) -> RectI {
    let right = (screen.right - w).max(screen.left);
    let top = old
        .top
        .clamp(screen.top, (screen.bottom - h).max(screen.top));
    let left = [screen.left, right]
        .into_iter()
        .min_by_key(|&x| {
            let rect = RectI {
                left: x,
                top,
                right: x + w,
                bottom: top + h,
            };
            (a.overlaps(rect), x.abs_diff(old.left))
        })
        .unwrap();
    RectI {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.owner, TIMER);
        }
    }
}

#[cfg(test)]
#[path = "../../training/tracker.rs"]
mod tracker;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{font, raster::Surface, win_color};
    use xunji::{ghost::Point, ui::Face};

    #[test]
    fn quiz_preview_goes_through_the_worker_into_the_answer_panel() {
        use crate::desktop::raster::Viewport;
        use xunji::session::{App, Page};
        use xunji::ui::{Action, desktop};
        let mut app = App::default();
        app.activate(Action::Page(Page::Quiz));
        let frame = desktop(&app, false);
        let mut canvas = Surface::new(frame.w, frame.h).unwrap();
        canvas.draw(
            Viewport::fit(frame.w, frame.h, &frame),
            &frame,
            None,
            None,
            None,
        );
        let raw = canvas.to_bytes();
        // Same two lines shown in the guide. Only this off-screen bitmap is read.
        let (x, y, w, h) = (589, 198, 247, 68);
        let mut pixels = Vec::with_capacity(w * h * 4);
        for row in y..y + h {
            let start = (row * frame.w as usize + x) * 4;
            pixels.extend_from_slice(&raw[start..start + w * 4]);
        }
        app.activate(Action::Scan);
        app.activate(Action::Pick(false));
        app.scan.begin();
        let worker =
            Worker::new(Region { x: 0, y: 0, w, h }, Target::Question, Kind::Small).unwrap();
        worker.send.send(pixels).unwrap();
        let item = worker
            .receive
            .recv_timeout(Duration::from_secs(15))
            .unwrap();
        app.observe(item);
        assert_eq!(
            app.quiz.current().map(|e| e.answer.as_str()),
            Some("解元"),
            "{:?} {}",
            item,
            app.quiz.query
        );
        assert!(!app.scan.running());
        eprintln!("[quiz] guide sample {}", app.quiz.query);
        assert!(desktop(&app, false).summary.contains("解元"));
    }

    #[test]
    fn quiz_reads_wrapped_questions_in_memory() {
        let stop = AtomicBool::new(false);
        let engine = Reader::new(&stop).expect("requires Windows ONNX Runtime");
        let mut quiz = xunji::quiz::Quiz::default();
        for (font, px, quality, bg, fg, parts, want) in [
            (
                "SimSun",
                16,
                3,
                0x1c2939,
                0xffedb0,
                vec!["请问大唐官府的", "师父是谁？"],
                "程咬金",
            ),
            (
                "Microsoft YaHei",
                18,
                5,
                0xc1cce6,
                0x132646,
                vec!["乡试第一名称什么？"],
                "解元",
            ),
            (
                "SimSun",
                14,
                3,
                0x192230,
                0xffeeee,
                vec!["我国古代的弱冠", "是指男子多少岁？"],
                "20岁",
            ),
            (
                "Microsoft YaHei",
                17,
                4,
                0x192230,
                0xecf8ea,
                vec!["《西游记》的作者是谁？"],
                "吴承恩",
            ),
        ] {
            let mut canvas =
                tracker::render::Canvas::new(14 * px as usize, (px + 5) as usize * parts.len() + 4);
            canvas.clear(bg);
            for (i, line) in parts.iter().enumerate() {
                canvas.draw(
                    line,
                    (font, px, 400, quality),
                    5,
                    3 + i as i32 * (px + 5),
                    fg,
                );
            }
            let img = Image::new(canvas.w, canvas.h, canvas.data(), false).unwrap();
            let result = analyze(
                img,
                Target::Question,
                &mut None,
                Some(&engine),
                Kind::Small,
                &stop,
            )
            .unwrap();
            let ResultData::Question(q) = result else {
                panic!("question expected")
            };
            quiz.edit(&q.text());
            eprintln!(
                "[quiz] {px} {} -> {:?}",
                q.text(),
                quiz.current().map(|e| &e.answer)
            );
            assert_eq!(
                quiz.current().map(|e| e.answer.as_str()),
                Some(want),
                "{}",
                q.text()
            );
        }
        let bytes = vec![150; 200 * 50 * 4];
        let blank = Image::new(200, 50, &bytes, false).unwrap();
        assert!(engine.question(blank, &stop).is_err());
        stop.store(true, Ordering::Relaxed);
        assert!(engine.question(blank, &stop).is_err());
    }

    #[test]
    fn tracker_handles_green_text_a_tile_boundary_and_cancellation() {
        let stop = AtomicBool::new(false);
        let engine = Reader::new(&stop).expect("requires Windows ONNX Runtime");
        let screen = tracker::colors("SimSun", 14, 3, true, 0x25fd48);
        let (w, h) = (screen.w, 920);
        // The detector doubles the width and handles the tall image in
        // overlapping tiles. Place the line wrap at their shared boundary.
        let mut data = vec![0; w * h * 4];
        let start = 326 * w * 4;
        data[start..start + screen.data().len()].copy_from_slice(screen.data());
        let img = Image::new(w, h, &data, false).unwrap();
        let small = engine.read(img, Kind::Small, &stop).unwrap();
        assert_eq!(
            (small.kind, small.map, small.point),
            (Some(Kind::Small), Some(1), Point::new(438, 96))
        );
        let big = engine.read(img, Kind::King, &stop).unwrap();
        assert_eq!(
            (big.kind, big.map, big.point),
            (Some(Kind::King), Some(13), Point::new(175, 60))
        );
        stop.store(true, Ordering::Relaxed);
        assert!(engine.read(img, Kind::Small, &stop).is_err());
        assert!(Reader::new(&stop).is_none());
    }

    #[test]
    fn full_column_with_wrapping_and_other_quests_runs_on_the_worker() {
        let image = tracker::panel("SimSun", 16, 3, true);
        let region = Region {
            x: 0,
            y: 0,
            w: image.w,
            h: image.h,
        };
        let worker = Worker::new(region, Target::Clue, Kind::Small).unwrap();
        worker.send.send(image.data().to_vec()).unwrap();
        let output = worker
            .receive
            .recv_timeout(Duration::from_secs(15))
            .unwrap()
            .unwrap();
        let ResultData::Task(reading) = output else {
            panic!("expected coordinates");
        };
        assert_eq!(reading.point, Point::new(438, 96));
        assert_eq!(reading.map, Some(1));
        assert_eq!(reading.kind, Some(xunji::ghost::Kind::Small));
        let mut app = xunji::session::App::default();
        app.scan.open();
        app.scan.pick(true);
        app.scan.begin();
        app.observe(Ok(output));
        assert!(!app.scan.has_reading());
        worker.send.send(image.data().to_vec()).unwrap();
        app.observe(
            worker
                .receive
                .recv_timeout(Duration::from_secs(15))
                .unwrap(),
        );
        assert!(app.scan.has_reading());
        let plan = app.ghost.plan.as_ref().unwrap();
        assert_eq!(plan.query.clue, reading.point);
        assert_eq!(plan.range.lo, Point::new(388, 46));
        assert_eq!(plan.range.hi, Point::new(488, 118));
        let overlay = xunji::ui::desktop(&app, true);
        assert!(overlay.items.is_empty() && overlay.summary.contains("438, 96"));
        assert_eq!(overlay.maps().count(), 2);
        if let Some(dir) = std::env::var_os("XUNJI_TEST_OUTPUT") {
            for (name, mut frame) in [
                ("tracker-result.bmp", xunji::ui::desktop(&app, false)),
                ("tracker-float.bmp", overlay),
            ] {
                crate::desktop::tests::render_edits(&mut frame);
                let view = crate::desktop::Viewport::fit(frame.w, frame.h, &frame);
                let mut canvas = Surface::new(view.w, view.h).unwrap();
                canvas.draw(view, &frame, None, None, None);
                canvas.export(&std::path::PathBuf::from(&dir).join(name));
            }
        }
        let no_task = tracker::panel("SimSun", 16, 3, false);
        worker.send.send(no_task.data().to_vec()).unwrap();
        let empty = worker
            .receive
            .recv_timeout(Duration::from_secs(15))
            .unwrap();
        assert!(empty.is_err());
        app.observe(empty);
        assert!(app.scan.failed);
        assert_eq!(xunji::ui::desktop(&app, true).maps().count(), 0);
        assert_eq!(app.ghost.plan.as_ref().unwrap().query.clue, reading.point);
        drop(worker);
        let other = Worker::new(region, Target::Clue, Kind::King).unwrap();
        other.send.send(image.data().to_vec()).unwrap();
        let output = other
            .receive
            .recv_timeout(Duration::from_secs(15))
            .unwrap()
            .unwrap();
        let ResultData::Task(reading) = output else {
            panic!("expected ghost king");
        };
        assert_eq!(reading.point, Point::new(175, 60));
        assert_eq!(reading.map, Some(13));
        assert_eq!(reading.kind, Some(Kind::King));
        app.observe(Ok(output));
        app.observe(Ok(output));
        let plan = app.ghost.plan.as_ref().unwrap();
        assert_eq!(plan.query.clue, reading.point);
        assert_eq!(plan.range.lo, Point::new(125, 10));
        assert_eq!(plan.range.hi, Point::new(159, 110));
    }

    #[test]
    fn own_window_can_fit_beside_centered_board() {
        for origin in [-1366, 0, 1920] {
            let screen = RectI {
                left: origin,
                right: origin + 1366,
                top: 0,
                bottom: 728,
            };
            let a = Region {
                x: origin + 560,
                y: 220,
                w: 246,
                h: 246,
            };
            let place = compact_place(a, screen, screen, 416, 700);
            assert!(!a.overlaps(place));
            assert!(place.left >= screen.left && place.right <= screen.right);
            assert!(place.top >= screen.top && place.bottom <= screen.bottom);
        }
    }
    #[test]
    fn synthetic_frames_go_through_worker_then_stop() {
        let area = Region {
            x: 0,
            y: 0,
            w: 304,
            h: 54,
        };
        let worker = Worker::new(area, Target::Clue, Kind::Small).unwrap();
        let cancelled = worker.cancelled.clone();
        let surface = Surface::new(304, 54).unwrap();
        let dc = surface.memory_dc();
        for (line, value) in [
            ("大唐境外（266，113）", Point::new(266, 113)),
            ("大唐境外（266，113）", Point::new(266, 113)),
            ("傲来国 (84,76)", Point::new(84, 76)),
        ] {
            let mut b = RectI {
                left: 0,
                top: 0,
                right: 304,
                bottom: 54,
            };
            unsafe {
                let fill = CreateSolidBrush(win_color(0x172633));
                FillRect(dc, &b, fill);
                DeleteObject(fill);
                let f = font(23, Face::Normal);
                let prev = SelectObject(dc, f);
                SetTextColor(dc, win_color(0xffff91));
                b.left = 11;
                b.top = 8;
                DrawTextW(dc, wide(line).as_ptr(), -1, &mut b, 0x820);
                SelectObject(dc, prev);
                DeleteObject(f);
            }
            worker.send.send(surface.to_bytes()).unwrap();
            let r = worker
                .receive
                .recv_timeout(Duration::from_secs(12))
                .unwrap()
                .unwrap();
            let ResultData::Task(item) = r else {
                panic!("unexpected result")
            };
            assert_eq!(item.point, value);
        }
        worker.send.send(vec![0; 304 * 54 * 4]).unwrap();
        assert!(
            worker
                .receive
                .recv_timeout(Duration::from_secs(6))
                .unwrap()
                .is_err()
        );
        drop(worker);
        assert!(cancelled.load(Ordering::Relaxed));
    }
}
