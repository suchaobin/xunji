//! 本地 Windows.Media.Ocr 的最小 ABI。所有对象都在同一个识别线程上创建和释放。
//! 接口顺序和 IID 对应 Windows SDK 元数据。缺少语言包时回退到 Rust 数字识别。
use std::{
    ffi::c_void,
    ptr::{NonNull, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use xunji::vision::{ClueRead, Image, combine, digits, parse_text};

pub fn read_task(
    img: Image<'_>,
    reader: Option<&Ocr>,
    cancel: &AtomicBool,
) -> Result<ClueRead, &'static str> {
    let local = digits(img);
    let mut texts = vec![];
    if let Some(engine) = reader {
        let mut n = 0;
        for (contrast, latin) in [(false, false), (true, false), (true, true), (false, true)] {
            if cancel.load(Ordering::Relaxed) || (local.is_ok() && (latin || n > 0)) || n >= 2 {
                break;
            }
            if let Some(text) = engine.read(img, contrast, cancel, latin) {
                if parse_text(&text).is_ok() {
                    n += 1;
                }
                texts.push(text);
            }
        }
    }
    combine(local, &texts)
}
type Ptr = *mut c_void;
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
impl Guid {
    const fn from(value: u128) -> Self {
        Self(
            (value >> 96) as u32,
            (value >> 80) as u16,
            (value >> 64) as u16,
            (value as u64).to_be_bytes(),
        )
    }
}
const ENGINE: Guid = Guid::from(0x5bffa85a_3384_3540_9940_699120d428a8);
const LANGUAGE: Guid = Guid::from(0x9b0252ac_0c27_44f8_b792_9793fb66c63e);
const BUFFER: Guid = Guid::from(0x71af914d_c10f_484b_bc50_14bc623b3a27);
const BYTE_ACCESS: Guid = Guid::from(0x905a0fef_bc53_11df_8c49_001e4fc686da);
const BITMAP: Guid = Guid::from(0xdf0385db_672f_4a9d_806e_c2442f343e86);
const ASYNC: Guid = Guid::from(0x00000036_0000_0000_c000_000000000046);

#[cfg_attr(target_env = "gnu", link(name = "xunji_combase"))]
#[cfg_attr(target_env = "msvc", link(name = "runtimeobject"))]
unsafe extern "system" {
    fn RoInitialize(mode: u32) -> i32;
    fn RoUninitialize();
    fn RoGetActivationFactory(name: Ptr, id: *const Guid, out: *mut Ptr) -> i32;
    fn WindowsCreateString(text: *const u16, n: u32, out: *mut Ptr) -> i32;
    fn WindowsDeleteString(h: Ptr) -> i32;
    fn WindowsGetStringRawBuffer(h: Ptr, n: *mut u32) -> *const u16;
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
struct Text(Ptr);
impl Drop for Text {
    fn drop(&mut self) {
        unsafe {
            WindowsDeleteString(self.0);
        }
    }
}
impl Text {
    fn new(s: &str) -> Option<Self> {
        let data: Vec<u16> = s.encode_utf16().collect();
        let mut out = null_mut();
        let hr = unsafe { WindowsCreateString(data.as_ptr(), data.len() as u32, &mut out) };
        (hr >= 0).then_some(Self(out))
    }
    fn read(&self) -> String {
        let mut n = 0;
        // SAFETY: Windows returns the HSTRING's UTF-16 range for its lifetime.
        let p = unsafe { WindowsGetStringRawBuffer(self.0, &mut n) };
        if p.is_null() || n == 0 || n > 4096 {
            return String::new();
        }
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n as usize) })
    }
}

struct Com(NonNull<c_void>);
impl Com {
    fn new(f: impl FnOnce(*mut Ptr) -> i32) -> Option<Self> {
        let mut out = null_mut();
        if f(&mut out) < 0 {
            return None;
        }
        Some(Self(NonNull::new(out)?))
    }
    fn factory(name: &str, iid: &Guid) -> Option<Self> {
        let name = Text::new(name)?;
        Self::new(|p| unsafe { RoGetActivationFactory(name.0, iid, p) })
    }
    // SAFETY: each caller must use the exact slot of the requested Windows interface.
    unsafe fn slot(&self, index: usize) -> Ptr {
        unsafe { (*self.0.as_ptr().cast::<*const Ptr>()).add(index).read() }
    }
    fn query(&self, iid: &Guid) -> Option<Self> {
        Self::new(|out| unsafe {
            let f: unsafe extern "system" fn(Ptr, *const Guid, *mut Ptr) -> i32 =
                std::mem::transmute(self.slot(0));
            f(self.0.as_ptr(), iid, out)
        })
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            let release: unsafe extern "system" fn(Ptr) -> u32 = std::mem::transmute(self.slot(2));
            release(self.0.as_ptr());
        }
    }
}
// All methods below return HRESULT. Base IInspectable takes the first 6 slots.
// IBufferByteAccess instead derives directly from IUnknown (3 slots).
macro_rules! invoke{
    ($obj:expr,$slot:expr $(,$ty:ty=>$arg:expr)* $(,)?)=>{{
        let obj=&$obj;
        let f: unsafe extern "system" fn(Ptr,$($ty),*)->i32 = std::mem::transmute(obj.slot($slot));
        f(obj.0.as_ptr(),$($arg),*)
    }};
}

pub struct Ocr {
    reader: Com,
    english: Option<Com>,
    buffer: Com,
    bitmap: Com,
    _apartment: Apartment,
}
impl Ocr {
    pub fn new() -> Option<Self> {
        // Called exclusively from a newly created worker thread.
        if unsafe { RoInitialize(1) } < 0 {
            return None;
        }
        let apartment = Apartment;
        let engine = Com::factory("Windows.Media.Ocr.OcrEngine", &ENGINE)?;
        let make = |tag: &str| -> Option<Com> {
            let factory = Com::factory("Windows.Globalization.Language", &LANGUAGE)?;
            let name = Text::new(tag)?;
            let lang = Com::new(|p| unsafe { invoke!(factory,6,Ptr=>name.0,*mut Ptr=>p) })?;
            Com::new(|p| unsafe { invoke!(engine,9,Ptr=>lang.0.as_ptr(),*mut Ptr=>p) })
        };
        let reader = make("zh-Hans-CN")
            .or_else(|| make("zh-CN"))
            .or_else(|| Com::new(|p| unsafe { invoke!(engine,10,*mut Ptr=>p) }))?;
        let english = make("en-US");
        let buffer = Com::factory("Windows.Storage.Streams.Buffer", &BUFFER)?;
        let bitmap = Com::factory("Windows.Graphics.Imaging.SoftwareBitmap", &BITMAP)?;
        Some(Self {
            reader,
            english,
            buffer,
            bitmap,
            _apartment: apartment,
        })
    }

    fn recognize(
        &self,
        w: usize,
        h: usize,
        gray: &[u8],
        cancel: &AtomicBool,
        latin: bool,
    ) -> Option<String> {
        if w.checked_mul(h)? != gray.len()
            || w > 4096
            || h > 2048
            || gray.is_empty()
            || cancel.load(Ordering::Relaxed)
        {
            return None;
        }
        let len = gray.len() as u32;
        let buf = Com::new(|p| unsafe { invoke!(self.buffer,6,u32=>len,*mut Ptr=>p) })?;
        let access = buf.query(&BYTE_ACCESS)?;
        let mut dst = std::ptr::null_mut::<u8>();
        // SAFETY: the private buffer was just allocated with room for exactly len bytes.
        unsafe {
            if invoke!(buf,8,u32=>len) < 0
                || invoke!(access,3,*mut *mut u8=>&mut dst) < 0
                || dst.is_null()
            {
                return None;
            }
            std::ptr::copy_nonoverlapping(gray.as_ptr(), dst, gray.len());
        }
        // ISoftwareBitmapStatics::CreateCopyFromBuffer, BitmapPixelFormat::Gray8.
        let bitmap = Com::new(|p| unsafe {
            invoke!(self.bitmap,9,Ptr=>buf.0.as_ptr(),i32=>62,i32=>w as i32,i32=>h as i32,*mut Ptr=>p)
        })?;
        let reader = if latin {
            self.english.as_ref()?
        } else {
            &self.reader
        };
        let op = Com::new(|p| unsafe { invoke!(reader,6,Ptr=>bitmap.0.as_ptr(),*mut Ptr=>p) })?;
        let info = op.query(&ASYNC)?;
        let since = Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) || since.elapsed() > Duration::from_secs(4) {
                unsafe {
                    invoke!(info, 9);
                }
                return None;
            }
            let mut status = 0;
            if unsafe { invoke!(info,7,*mut i32=>&mut status) } < 0 {
                return None;
            }
            match status {
                0 => std::thread::sleep(Duration::from_millis(10)),
                1 => break,
                _ => return None,
            }
        }
        // IAsyncOperation<OcrResult>::GetResults and IOcrResult::Text.
        let result = Com::new(|p| unsafe { invoke!(op,8,*mut Ptr=>p) })?;
        let mut out = null_mut();
        if unsafe { invoke!(result,8,*mut Ptr=>&mut out) } < 0 {
            return None;
        }
        Some(Text(out).read())
    }

    pub fn read(
        &self,
        img: Image<'_>,
        high_contrast: bool,
        cancel: &AtomicBool,
        latin: bool,
    ) -> Option<String> {
        // Preserve whole glyphs and leave a margin at all four sides for tight selections.
        let max_scale = if img.w <= 390 && img.h <= 150 {
            4
        } else if img.w <= 700 && img.h <= 260 {
            3
        } else {
            2
        };
        let mut hist = [0_usize; 256];
        let mut src = Vec::with_capacity(img.w * img.h);
        for y in 0..img.h {
            for x in 0..img.w {
                let v = img.luma(x, y) as u8;
                src.push(v);
                hist[v as usize] += 1;
            }
        }
        let percentile = |pct: usize| -> i32 {
            let mut total = 0;
            for (v, n) in hist.iter().enumerate() {
                total += *n;
                if total * 100 >= src.len() * pct {
                    return v as i32;
                }
            }
            255
        };
        let (lo, mid, hi) = (percentile(2), percentile(50), percentile(98));
        if hi - lo < 22 {
            return None;
        }
        let invert = mid < (hi + lo) / 2;
        let fg = if invert { hi } else { lo };
        let range = (fg - mid).abs().max(32);
        // Keep ordinary glyphs near 32–50 px even in a tightly cropped high DPI
        // image. A fixed large magnification causes Windows OCR to drop digits.
        let mut line_height = 0;
        let mut run = 0;
        for row in src.chunks_exact(img.w) {
            let visible = row
                .iter()
                .filter(|&&v| {
                    let value = v as i32;
                    let delta = if invert { value - mid } else { mid - value };
                    delta * 100 > range * 42
                })
                .count();
            if visible >= 2 && visible * 100 < img.w * 92 {
                run += 1;
                line_height = line_height.max(run);
            } else {
                run = 0;
            }
        }
        let scale = match line_height {
            0..=12 => 4,
            13..=18 => 3,
            19..=34 => 2,
            _ => 1,
        }
        .min(max_scale);
        let pad = 18;
        let (w, h) = (img.w * scale + pad * 2, img.h * scale + pad * 2);
        let mut gray = vec![255u8; w * h];
        for y in 0..img.h * scale {
            let y0 = y / scale;
            let y1 = (y0 + 1).min(img.h - 1);
            let ry = y % scale;
            let row = &mut gray[(y + pad) * w + pad..][..img.w * scale];
            for (x, dst) in row.iter_mut().enumerate() {
                let x0 = x / scale;
                let x1 = (x0 + 1).min(img.w - 1);
                let rx = x % scale;
                let col = |yy| {
                    src[yy * img.w + x0] as usize * (scale - rx)
                        + src[yy * img.w + x1] as usize * rx
                };
                let value = ((col(y0) * (scale - ry) + col(y1) * ry) / (scale * scale)) as i32;
                let ink = if invert { value - mid } else { mid - value };
                let k = if high_contrast {
                    (ink * 100 / range - 38) * 13
                } else {
                    ink * 285 / range
                };
                *dst = (255 - k).clamp(0, 255) as u8;
            }
        }
        self.recognize(w, h, &gray, cancel, latin)
    }
}
