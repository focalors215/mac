//! 对进程的操作。打开目录等界面相关操作由 SwiftUI 前端用 NSWorkspace 完成。

/// 发送信号结束进程。成功返回 0，失败返回 errno。
pub fn kill(pid: u32, force: bool) -> i32 {
    let sig = if force { libc::SIGKILL } else { libc::SIGTERM };
    if unsafe { libc::kill(pid as libc::pid_t, sig) } == 0 {
        0
    } else {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
    }
}
