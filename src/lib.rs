//! macps 核心：采集 macOS 进程信息（命令行、工作目录、控制终端），
//! 并负责分类、过滤、排序和树形整理。通过 C 接口（见 `include/macps.h`）
//! 提供给 SwiftUI 前端使用。

pub mod actions;
pub mod demo;
pub mod ffi;
pub mod procs;
pub mod tty;
