//! 本地计算与界面模型。识别只接收经用户选择的像素，库中无屏幕、文件、游戏或网络接口。
#![cfg_attr(not(target_arch = "wasm32"), forbid(unsafe_code))]

pub mod atlas;
pub mod board;
pub mod engine;
pub mod ghost;
pub mod places;
pub mod quiz;
pub mod scanner;
pub mod session;
pub mod ui;
pub mod vision;

#[cfg(target_arch = "wasm32")]
mod web;
