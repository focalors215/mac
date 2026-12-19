//! macps —— 查看 Mac 后台命令行进程及其工作目录的桌面应用。

// 发布版不弹出控制台窗口（只对 Windows 有意义，macOS 上无影响）
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod fmt;
mod gui;
mod procs;
mod sampler;
mod tty;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("macps · 后台进程与目录")
        .with_app_id("macps")
        .with_inner_size([1400.0, 840.0])
        .with_min_inner_size([820.0, 480.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    {
        options.renderer = eframe::Renderer::Glow;
    }
    eframe::run_native(
        "macps",
        options,
        Box::new(|cc| {
            let collector = procs::Collector::new()?;
            Ok(Box::new(gui::MacpsApp::new(cc, collector)))
        }),
    )
}
