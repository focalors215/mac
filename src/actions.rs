//! 对进程的操作：结束进程、打开目录等。

use std::path::Path;
use std::process::{Command, Stdio};

/// 发送信号结束进程。
pub fn kill(pid: u32, force: bool) -> Result<(), String> {
    let sig = if force { libc::SIGKILL } else { libc::SIGTERM };
    if unsafe { libc::kill(pid as libc::pid_t, sig) } == 0 {
        return Ok(());
    }
    let err = std::io::Error::last_os_error();
    if err.raw_os_error() == Some(libc::EPERM) {
        Err("没有权限（这是其他用户或系统的进程）".into())
    } else if err.raw_os_error() == Some(libc::ESRCH) {
        Err("进程已经不存在".into())
    } else {
        Err(err.to_string())
    }
}

fn spawn(cmd: &mut Command) -> Result<(), String> {
    cmd.stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 在访达（Finder）中打开目录。
pub fn open_in_finder(dir: &Path) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        spawn(Command::new("open").arg(dir))
    } else {
        spawn(Command::new("xdg-open").arg(dir))
    }
}

/// 在“终端”App 中打开目录。
pub fn open_in_terminal(dir: &Path) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        spawn(Command::new("open").args(["-a", "Terminal"]).arg(dir))
    } else {
        spawn(Command::new("x-terminal-emulator").current_dir(dir))
    }
}

/// 在访达中选中可执行文件。
pub fn reveal_in_finder(file: &Path) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        spawn(Command::new("open").arg("-R").arg(file))
    } else {
        match file.parent() {
            Some(p) => open_in_finder(p),
            None => Err("没有上级目录".into()),
        }
    }
}
