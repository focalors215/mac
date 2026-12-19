//! 显示用的格式化小工具。

use std::path::Path;
use std::sync::OnceLock;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn mem(bytes: u64) -> String {
    const K: f64 = 1024.0;
    let b = bytes as f64;
    if b >= K * K * K {
        format!("{:.1}G", b / (K * K * K))
    } else if b >= K * K {
        format!("{:.1}M", b / (K * K))
    } else if b >= K {
        format!("{:.0}K", b / K)
    } else {
        format!("{bytes}B")
    }
}

pub fn duration(secs: u64) -> String {
    let d = secs / 86_400;
    let h = secs % 86_400 / 3600;
    let m = secs % 3600 / 60;
    let s = secs % 60;
    if d > 0 {
        format!("{d}d{h:02}h")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}

/// Unix 时间戳 → 本地时间 `YYYY-MM-DD HH:MM:SS`
pub fn local_time(ts: u64) -> String {
    let t = ts as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return ts.to_string();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

fn home() -> Option<&'static str> {
    static HOME: OnceLock<Option<String>> = OnceLock::new();
    HOME.get_or_init(|| std::env::var("HOME").ok().filter(|h| h.len() > 1))
        .as_deref()
}

/// 把 `$HOME` 前缀替换成 `~`
pub fn path(p: &Path) -> String {
    let s = p.to_string_lossy();
    if let Some(h) = home() {
        if s == h {
            return "~".into();
        }
        if let Some(rest) = s.strip_prefix(h)
            && rest.starts_with('/')
        {
            return format!("~{rest}");
        }
    }
    s.into_owned()
}

/// 截断到指定显示宽度，保留末尾（路径的末尾通常最有用）。
pub fn truncate_left(s: &str, width: usize) -> String {
    if s.width() <= width {
        return s.to_string();
    }
    if width == 0 {
        return String::new();
    }
    let mut out = Vec::new();
    let mut w = 1; // 给 '…' 留位置
    for c in s.chars().rev() {
        let cw = c.width().unwrap_or(0);
        if w + cw > width {
            break;
        }
        w += cw;
        out.push(c);
    }
    out.push('…');
    out.iter().rev().collect()
}

/// 截断到指定显示宽度，保留开头。
pub fn truncate_right(s: &str, width: usize) -> String {
    if s.width() <= width {
        return s.to_string();
    }
    if width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut w = 1;
    for c in s.chars() {
        let cw = c.width().unwrap_or(0);
        if w + cw > width {
            break;
        }
        w += cw;
        out.push(c);
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(mem(512), "512B");
        assert_eq!(mem(2048), "2K");
        assert_eq!(mem(5 * 1024 * 1024 + 1024 * 512), "5.5M");
        assert_eq!(duration(59), "00:00:59");
        assert_eq!(duration(3 * 3600 + 61), "03:01:01");
        assert_eq!(duration(2 * 86400 + 5 * 3600), "2d05h");
    }

    #[test]
    fn truncation() {
        assert_eq!(truncate_left("/a/b/c/d", 20), "/a/b/c/d");
        assert_eq!(truncate_left("/aaaa/bbbb/project", 9), "…/project");
        assert_eq!(truncate_right("hello world", 6), "hello…");
        // 中文宽度为 2
        assert_eq!(truncate_left("/用户/项目", 5), "…项目");
        assert!(truncate_left("/用户/项目", 5).width() <= 5);
    }
}
