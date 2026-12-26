//! 将原生图标、版本和普通用户清单编成一个只读 .rsrc 资源对象。
//! 仅用 Rust 标准库，不依赖 Windows SDK、rc.exe 或外部风格文件。
use std::{env, fs, path::PathBuf};

fn word(v: &mut Vec<u8>, x: u16) {
    v.extend(x.to_le_bytes());
}
fn dword(v: &mut Vec<u8>, x: u32) {
    v.extend(x.to_le_bytes());
}
fn patch32(v: &mut [u8], pos: usize, x: u32) {
    v[pos..pos + 4].copy_from_slice(&x.to_le_bytes());
}
fn align(v: &mut Vec<u8>) {
    v.resize(v.len().next_multiple_of(4), 0);
}
fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

// North-pointing compass, moon-green dial and amber needle. Original vector geometry.
fn pixel(x: f64, y: f64) -> Option<[u8; 3]> {
    let d = x.hypot(y);
    if d > 0.995 {
        return None;
    }
    if (x - 0.19).hypot(y + 0.44) < 0.153 {
        return Some([249, 194, 95]);
    }
    if (d - 0.715).abs() < 0.046 || (x.abs().min(y.abs()) < 0.04 && (0.60..=0.84).contains(&d)) {
        return Some([158, 229, 200]);
    }
    let stroke = |a: f64, b: f64, c: f64, d: f64| {
        let u = c - a;
        let v = d - b;
        let t = (((x - a) * u + (y - b) * v) / (u * u + v * v)).clamp(0., 1.);
        (x - a - t * u).hypot(y - b - t * v) < 0.066
    };
    if stroke(-0.34, 0.39, 0.16, -0.43) || stroke(0.16, -0.43, 0.34, 0.26) {
        return Some([250, 252, 248]);
    }
    Some([18, 57, 69])
}

fn icon(n: usize) -> Vec<u8> {
    let mut data = Vec::new();
    let mask = n.div_ceil(32) * 4;
    for v in [
        40,
        n as u32,
        (2 * n) as u32,
        0x0020_0001,
        0,
        (n * n * 4) as u32,
        0,
        0,
        0,
        0,
    ] {
        dword(&mut data, v);
    }
    for y in (0..n).rev() {
        for x in 0..n {
            let mut sum = [0u32; 3];
            let mut count = 0;
            for j in 0..4 {
                for i in 0..4 {
                    let norm = |a: usize| (a as f64 + 0.5) / (n * 2) as f64 - 1.;
                    if let Some(col) = pixel(norm(4 * x + i), norm(4 * y + j)) {
                        for k in 0..3 {
                            sum[k] += u32::from(col[k]);
                        }
                        count += 1;
                    }
                }
            }
            for val in sum.iter().rev() {
                data.push((val / count.max(1)) as u8);
            }
            data.push((count * 255 / 16) as u8);
        }
    }
    let offset = data.len();
    data.resize(offset + n * mask, 0);
    for y in 0..n {
        for x in 0..n {
            if data[40 + 4 * (y * n + x) + 3] == 0 {
                data[offset + y * mask + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    data
}

fn block(name: &str, text: bool, value: &[u8], sub: Vec<Vec<u8>>) -> Vec<u8> {
    let mut v = vec![0, 0];
    word(
        &mut v,
        if text {
            value.len() as u16 / 2
        } else {
            value.len() as u16
        },
    );
    word(&mut v, u16::from(text));
    v.extend(utf16(name));
    align(&mut v);
    v.extend(value);
    for ch in sub {
        align(&mut v);
        v.extend(ch);
    }
    let len = v.len() as u16;
    v[..2].copy_from_slice(&len.to_le_bytes());
    v
}

fn version() -> Vec<u8> {
    let name = env!("CARGO_PKG_VERSION");
    let string = |k: &str, s: &str| block(k, true, &utf16(s), vec![]);
    let strings = block(
        "080404B0",
        true,
        &[],
        vec![
            string("FileDescription", "寻迹 · 悬浮地图与答题知识库"),
            string("FileVersion", name),
            string("ProductName", "寻迹"),
            string("ProductVersion", name),
            string("InternalName", "xunji"),
            string("OriginalFilename", "xunji.exe"),
        ],
    );
    let translate = block("Translation", false, &[4, 8, 176, 4], vec![]);
    let mut fixed = Vec::new();
    let hi = (env!("CARGO_PKG_VERSION_MAJOR").parse::<u32>().unwrap() << 16)
        | env!("CARGO_PKG_VERSION_MINOR").parse::<u32>().unwrap();
    let lo = env!("CARGO_PKG_VERSION_PATCH").parse::<u32>().unwrap() << 16;
    for v in [
        0xfeef04bd, 0x10000, hi, lo, hi, lo, 0x3f, 0, 0x40004, 1, 0, 0, 0,
    ] {
        dword(&mut fixed, v);
    }
    block(
        "VS_VERSION_INFO",
        false,
        &fixed,
        vec![
            block("StringFileInfo", true, &[], vec![strings]),
            block("VarFileInfo", true, &[], vec![translate]),
        ],
    )
}

fn directory(raw: &mut Vec<u8>, ids: &[u32]) -> usize {
    let start = raw.len();
    raw.resize(start + 14, 0);
    word(raw, ids.len() as u16);
    for &id in ids {
        dword(raw, id);
        dword(raw, 0);
    }
    start
}
fn next_entry(raw: &mut [u8], start: usize, index: usize, dir: bool) {
    let offset = raw.len() as u32 | if dir { 0x80000000 } else { 0 };
    patch32(raw, start + 20 + 8 * index, offset);
}
fn resources() -> (Vec<u8>, Vec<u32>) {
    let mut icons = vec![];
    let sizes = [16, 24, 32, 48, 64, 128];
    let mut group = vec![];
    word(&mut group, 0);
    word(&mut group, 1);
    word(&mut group, sizes.len() as u16);
    for (i, size) in sizes.into_iter().enumerate() {
        let bytes = icon(size);
        group.extend([size as u8, size as u8, 0, 0]);
        word(&mut group, 1);
        word(&mut group, 32);
        dword(&mut group, bytes.len() as u32);
        word(&mut group, i as u16 + 1);
        icons.push((i as u32 + 1, bytes));
    }
    let tree = [
        icons,
        vec![(101, group)],
        vec![(1, version())],
        vec![(1, include_bytes!("res/app.manifest").to_vec())],
    ];
    let mut raw = vec![];
    let root = directory(&mut raw, &[3, 14, 16, 24]);
    let mut refs = Vec::new();
    for (i, group) in tree.into_iter().enumerate() {
        next_entry(&mut raw, root, i, true);
        let dir = directory(&mut raw, &group.iter().map(|e| e.0).collect::<Vec<_>>());
        for (j, (_, data)) in group.into_iter().enumerate() {
            next_entry(&mut raw, dir, j, true);
            let language = directory(&mut raw, &[0]);
            next_entry(&mut raw, language, 0, false);
            refs.push((raw.len(), data));
            raw.resize(raw.len() + 16, 0);
        }
    }
    let mut relocs = Vec::new();
    for (pos, data) in refs {
        let offset = raw.len() as u32;
        relocs.push(pos as u32);
        patch32(&mut raw, pos, offset);
        patch32(&mut raw, pos + 4, data.len() as u32);
        raw.extend(data);
        align(&mut raw);
    }
    (raw, relocs)
}

// PE/COFF x64. One initialized, read-only data section and its image-relative
// offsets. All resource content is linked normally by the system linker.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=res/app.manifest");
    let target = env::var("TARGET").unwrap();
    if !target.starts_with("x86_64-pc-windows-") {
        return;
    }
    if target.ends_with("-gnu") {
        // Standalone Rust GNU supplies rust-lld but may not ship dlltool.
        // Build the import library from six documented WinRT entry points.
        println!("cargo:rerun-if-changed=res/combase.def");
        let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        let sysroot = std::process::Command::new(env::var_os("RUSTC").unwrap())
            .args(["--print", "sysroot"])
            .output()
            .unwrap();
        let bundled = PathBuf::from(String::from_utf8(sysroot.stdout).unwrap().trim())
            .join("lib/rustlib")
            .join(env::var_os("HOST").unwrap())
            .join("bin/rust-lld")
            .with_extension(env::consts::EXE_EXTENSION);
        let status = std::process::Command::new(bundled)
            .args([
                "-flavor",
                "link",
                "/dll",
                "/noentry",
                "/machine:x64",
                "/def:res/combase.def",
            ])
            .arg(format!(
                "/implib:{}",
                dir.join("libxunji_combase.a").display()
            ))
            .arg(format!("/out:{}", dir.join("import-stub.dll").display()))
            .status()
            .unwrap();
        assert!(status.success());
        println!("cargo:rustc-link-search=native={}", dir.display());
    }
    let (raw, relocs) = resources();
    let mut obj = vec![];
    let pos = 60 + raw.len() as u32;
    word(&mut obj, 0x8664);
    word(&mut obj, 1);
    dword(&mut obj, 0);
    dword(&mut obj, pos + 10 * relocs.len() as u32);
    dword(&mut obj, 1);
    dword(&mut obj, 0);
    obj.extend(b".rsrc\0\0\0");
    obj.extend([0; 8]);
    dword(&mut obj, raw.len() as u32);
    dword(&mut obj, 60);
    dword(&mut obj, pos);
    dword(&mut obj, 0);
    word(&mut obj, relocs.len() as u16);
    word(&mut obj, 0);
    dword(&mut obj, 0x40300040);
    obj.extend(raw);
    for off in relocs {
        dword(&mut obj, off);
        dword(&mut obj, 0);
        word(&mut obj, 3);
    }
    obj.extend(b".rsrc\0\0\0");
    dword(&mut obj, 0);
    word(&mut obj, 1);
    word(&mut obj, 0);
    obj.extend([3, 0]);
    dword(&mut obj, 4);
    let p = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app-resources.obj");
    fs::write(&p, obj).unwrap();
    println!("cargo:rustc-link-arg-bin=xunji={}", p.display());
    if target.ends_with("-msvc") {
        println!("cargo:rustc-link-arg-bin=xunji=/MANIFEST:NO");
    }
}
