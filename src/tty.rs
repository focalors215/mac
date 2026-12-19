//! 查询进程的控制终端（TTY）。
//!
//! 有 TTY 的进程是挂在某个终端窗口上的；没有 TTY 的命令行进程
//! 通常就是真正在后台运行的（nohup、launchd 启动的服务、守护进程等）。

/// 返回进程控制终端的名字，例如 `ttys003`；没有控制终端时返回 `None`。
#[cfg(target_os = "macos")]
pub fn tty_of(pid: u32) -> Option<String> {
    use std::ffi::CStr;
    use std::mem::{MaybeUninit, size_of};

    unsafe extern "C" {
        // macOS libc 提供；libc crate 里没有绑定。
        fn devname(dev: libc::dev_t, kind: libc::mode_t) -> *mut libc::c_char;
    }

    let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let n = unsafe {
        libc::proc_pidinfo(
            pid as libc::c_int,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if n != size {
        return None;
    }
    let info = unsafe { info.assume_init() };
    let dev = info.e_tdev;
    // NODEV == -1；0 也视为没有终端
    if dev == u32::MAX || dev == 0 {
        return None;
    }
    let name = unsafe { devname(dev as libc::dev_t, libc::S_IFCHR) };
    if name.is_null() {
        return Some(format!("dev{dev}"));
    }
    let name = unsafe { CStr::from_ptr(name) }
        .to_string_lossy()
        .into_owned();
    if name.is_empty() || name == "??" {
        None
    } else {
        Some(name)
    }
}

/// Linux 实现（主要用于在 Linux 上开发和测试）。
#[cfg(target_os = "linux")]
pub fn tty_of(pid: u32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // comm 字段可能包含空格和括号，所以从最后一个 ')' 之后开始解析
    let rest = &stat[stat.rfind(')')? + 2..];
    // rest: state ppid pgrp session tty_nr ...
    let tty_nr: u64 = rest.split_whitespace().nth(4)?.parse().ok()?;
    if tty_nr == 0 {
        return None;
    }
    let major = (tty_nr >> 8) & 0xfff;
    let minor = (tty_nr & 0xff) | ((tty_nr >> 12) & 0xfff00);
    Some(match major {
        136..=143 => format!("pts/{}", minor + (major - 136) * 256),
        4 if minor < 64 => format!("tty{minor}"),
        4 => format!("ttyS{}", minor - 64),
        _ => format!("{major}:{minor}"),
    })
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn tty_of(_pid: u32) -> Option<String> {
    None
}
