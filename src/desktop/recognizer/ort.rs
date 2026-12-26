//! Minimum Windows ONNX Runtime C API for the two bundled, fixed OCR models.
//! The API v12 prefix is ABI-stable. Slot numbers are from OrtApi in
//! microsoft/onnxruntime v1.17.1 include/onnxruntime/core/session/onnxruntime_c_api.h.
//! A missing or incompatible system runtime is recoverable. There is no
//! downloaded or current-directory DLL, plugin, network provider or model path.
use std::{
    ffi::{c_char, c_void},
    ptr::{NonNull, null_mut},
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

type Ptr = *mut c_void;
type Table = *const Ptr;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, file: Ptr, flags: u32) -> Ptr;
    fn GetProcAddress(module: Ptr, symbol: *const u8) -> Ptr;
}

#[derive(Clone, Copy)]
struct Api(Table);
impl Api {
    fn system() -> Option<Self> {
        // Keep one module reference until process exit. It is never initialized
        // before a user-initiated task scan. Environments and sessions are
        // scoped to one worker and released when that scan stops.
        static MODULE: OnceLock<usize> = OnceLock::new();
        let module = *MODULE.get_or_init(|| {
            let name: Vec<u16> = "onnxruntime.dll\0".encode_utf16().collect();
            // SAFETY: LOAD_LIBRARY_SEARCH_SYSTEM32 and a fixed file name.
            unsafe { LoadLibraryExW(name.as_ptr(), null_mut(), 0x800) as usize }
        });
        if module == 0 {
            return None;
        }
        // SAFETY: module is Windows' packaged ONNX runtime. Validate the named
        // entry point and negotiated API before looking up any OrtApi slots.
        unsafe {
            let entry = GetProcAddress(module as Ptr, c"OrtGetApiBase".as_ptr().cast());
            if entry.is_null() {
                return None;
            }
            let base: unsafe extern "system" fn() -> Table = std::mem::transmute(entry);
            let base = base();
            if base.is_null() || (*base).is_null() {
                return None;
            }
            let get: unsafe extern "system" fn(u32) -> Table = std::mem::transmute(*base);
            let table = get(12);
            if table.is_null() {
                return None;
            }
            Some(Self(table))
        }
    }
    fn check(self, status: Ptr) -> Option<()> {
        if status.is_null() {
            Some(())
        } else {
            // Do not display library diagnostics, tensor data, or raw OCR text.
            self.release(93, status);
            None
        }
    }
    fn release(self, slot: usize, p: Ptr) {
        // SAFETY: all release slots have the single-handle, void-return ABI.
        // Each handle is paired with its matching release slot on creation.
        unsafe {
            let drop: unsafe extern "system" fn(Ptr) = std::mem::transmute(*self.0.add(slot));
            drop(p);
        }
    }
    fn owned(self, release: usize, make: impl FnOnce(*mut Ptr) -> Option<()>) -> Option<Owned> {
        let mut out = null_mut();
        make(&mut out)?;
        Some(Owned {
            p: NonNull::new(out)?,
            api: self,
            release,
        })
    }
}

struct Owned {
    p: NonNull<c_void>,
    api: Api,
    release: usize,
}
impl Owned {
    fn ptr(&self) -> Ptr {
        self.p.as_ptr()
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        self.api.release(self.release, self.ptr());
    }
}

// All calls except the release functions return a nullable OrtStatus*.
macro_rules! call {
    ($api:expr,$idx:expr,$($ty:ty => $arg:expr),*$(,)?)=>{{
        let api=$api;
        let func:unsafe extern "system" fn($($ty),*)->Ptr=std::mem::transmute(*api.0.add($idx));
        api.check(func($($arg),*))
    }}
}

pub(super) enum Graph {
    Detect,
    Read,
}
pub(super) struct Runtime {
    api: Api,
    detect: Owned,
    read: Owned,
    memory: Owned,
    _env: Owned,
}
impl Runtime {
    pub(super) fn new(stop: &AtomicBool) -> Option<Self> {
        let a = Api::system()?;
        // SAFETY: all model bytes are static, in memory, and checked at build
        // time. The output handles own a single reference each. Sessions drop
        // before the underlying environment. Inference stays on one CPU thread.
        unsafe {
            let env = a.owned(
                92,
                |p| call!(a,3,i32=>3,*const c_char=>c"Xunji".as_ptr(),*mut Ptr=>p),
            )?;
            call!(a,6,Ptr=>env.ptr())?; // DisableTelemetryEvents
            let opt = a.owned(100, |p| call!(a,10,*mut Ptr=>p))?;
            call!(a,24,Ptr=>opt.ptr(),i32=>1)?; // intra-op
            call!(a,25,Ptr=>opt.ptr(),i32=>1)?; // inter-op
            call!(a,23,Ptr=>opt.ptr(),i32=>99)?; // enable optimizations
            call!(a,17,Ptr=>opt.ptr())?; // variable shape, no memory patterns
            let memory = a.owned(94, |p| call!(a,69,i32=>1,i32=>0,*mut Ptr=>p))?;
            let session = |data: &'static [u8]| {
                if stop.load(Ordering::Relaxed) {
                    return None;
                }
                a.owned(95,|p|call!(a,8,Ptr=>env.ptr(),*const u8=>data.as_ptr(),usize=>data.len(),Ptr=>opt.ptr(),*mut Ptr=>p))
            };
            let detect = session(include_bytes!("../../../res/ocr/detect.onnx"))?;
            let read = session(include_bytes!("../../../res/ocr/recognize.onnx"))?;
            Some(Self {
                api: a,
                detect,
                read,
                memory,
                _env: env,
            })
        }
    }

    pub(super) fn run(
        &self,
        graph: Graph,
        w: usize,
        h: usize,
        data: &mut [f32],
    ) -> Option<Vec<f32>> {
        if w == 0 || h == 0 || w > 1600 || h > 1600 || w * h * 3 != data.len() {
            return None;
        }
        let (net, name) = match graph {
            Graph::Detect => (&self.detect, c"sigmoid_0.tmp_0"),
            Graph::Read => (&self.read, c"softmax_11.tmp_0"),
        };
        let a = self.api;
        let dim = [1_i64, 3, h as i64, w as i64];
        // SAFETY: this synchronous CPU session cannot outlive the input
        // buffer. Its tensor is released before returning. Check the output
        // type, rank, size and class count before borrowing the tensor data.
        unsafe {
            let input=a.owned(96,|p|call!(a,49,Ptr=>self.memory.ptr(),*mut f32=>data.as_mut_ptr(),usize=>std::mem::size_of_val(data),*const i64=>dim.as_ptr(),usize=>4,i32=>1,*mut Ptr=>p))?;
            let output=a.owned(96,|p|call!(a,9,Ptr=>net.ptr(),Ptr=>null_mut(),*const *const c_char=>&c"x".as_ptr(),*const Ptr=>&input.ptr(),usize=>1,*const *const c_char=>&name.as_ptr(),usize=>1,*mut Ptr=>p))?;
            let info = a.owned(99, |p| call!(a,65,Ptr=>output.ptr(),*mut Ptr=>p))?;
            let mut ty = 0i32;
            let mut rank = 0usize;
            call!(a,60,Ptr=>info.ptr(),*mut i32=>&mut ty)?;
            call!(a,61,Ptr=>info.ptr(),*mut usize=>&mut rank)?;
            if ty != 1 || !(3..=4).contains(&rank) {
                return None;
            }
            let mut shape = [0_i64; 4];
            call!(a,62,Ptr=>info.ptr(),*mut i64=>shape.as_mut_ptr(),usize=>rank)?;
            match graph {
                Graph::Detect if rank != 4 || shape != [1, 1, h as i64, w as i64] => return None,
                Graph::Read
                    if rank != 3
                        || shape[0] != 1
                        || !(1..=512).contains(&shape[1])
                        || shape[2] != 6625 =>
                {
                    return None;
                }
                _ => {}
            }
            let n = shape[..rank].iter().product::<i64>() as usize;
            let mut p = null_mut();
            call!(a,51,Ptr=>output.ptr(),*mut Ptr=>&mut p)?;
            let data = NonNull::new(p)?.cast::<f32>();
            Some(std::slice::from_raw_parts(data.as_ptr(), n).to_vec())
        }
    }
}
