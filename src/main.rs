#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
mod desktop;
#[cfg(target_os = "windows")]
fn main() {
    desktop::run();
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("桌面版支持 Windows。其他平台可使用离线网页，或构建 wasm32-unknown-unknown 库。");
}
