//! 给 SwiftUI 前端用的 C 接口。声明见 `include/macps.h`，两边必须保持一致。
//!
//! 内存约定：
//! - `macps_engine_refresh` 返回的快照（包括其中的字符串）由引擎持有，
//!   在下一次 refresh 或 free 之前有效。
//! - `macps_engine_query` / `macps_engine_directories` 的结果同样由引擎持有，
//!   在下一次同名调用、refresh 或 free 之前有效。
//! - 引擎不是线程安全的：同一个引擎同一时间只能在一个线程里使用
//!   （Swift 端由一个 actor 独占）。

use std::ffi::{CStr, CString, c_char};
use std::path::PathBuf;
use std::ptr;

use crate::procs::{self, Collector, Kind, ProcInfo, Query, SortKey, View};
use crate::{actions, demo};

#[repr(C)]
pub struct MacpsProcess {
    pub pid: u32,
    /// 没有父进程时为 -1
    pub ppid: i64,
    /// 读不到时为 -1
    pub uid: i64,
    pub cpu: f32,
    pub memory: u64,
    pub start_time: u64,
    pub run_time: u64,
    /// 0 = 命令行，1 = App，2 = 系统
    pub kind: u8,
    pub name: *const c_char,
    /// 完整命令行；读不到时为空字符串
    pub command: *const c_char,
    /// 以下三个可能为 NULL
    pub executable: *const c_char,
    pub cwd: *const c_char,
    pub tty: *const c_char,
    pub user: *const c_char,
    pub status: *const c_char,
}

#[repr(C)]
pub struct MacpsSnapshot {
    pub items: *const MacpsProcess,
    pub len: usize,
    pub total_memory: u64,
    pub my_uid: u32,
}

#[repr(C)]
pub struct MacpsQuery {
    /// 0 = 命令行，1 = 后台命令行，2 = 全部
    pub view: u8,
    pub only_mine: bool,
    /// 搜索关键字（UTF-8），可以为 NULL
    pub filter: *const c_char,
    /// 只看这个工作目录，可以为 NULL
    pub cwd: *const c_char,
    /// 0 = CPU，1 = 内存，2 = PID，3 = 名称，4 = 目录，5 = 运行时长
    pub sort: u8,
    pub reverse: bool,
    pub tree: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MacpsRow {
    /// 快照中的下标
    pub index: u32,
    /// 树形模式下的层级，根为 0
    pub depth: u32,
}

#[repr(C)]
pub struct MacpsRows {
    pub items: *const MacpsRow,
    pub len: usize,
    /// 在同样的“仅我的/搜索”条件下（不含工作目录），三个视图各自的进程数
    pub counts: [usize; 3],
}

#[repr(C)]
pub struct MacpsDirectory {
    pub path: *const c_char,
    pub count: u32,
}

#[repr(C)]
pub struct MacpsDirectories {
    pub items: *const MacpsDirectory,
    pub len: usize,
}

enum Source {
    Live(Box<Collector>),
    Demo(Vec<ProcInfo>),
}

pub struct MacpsEngine {
    source: Source,
    my_uid: u32,
    self_pid: u32,
    procs: Vec<ProcInfo>,
    strings: Vec<CString>,
    items: Vec<MacpsProcess>,
    rows: Vec<MacpsRow>,
    dir_strings: Vec<CString>,
    dirs: Vec<MacpsDirectory>,
}

impl MacpsEngine {
    fn new(source: Source) -> Self {
        let (my_uid, self_pid) = match &source {
            Source::Live(c) => (c.my_uid, c.self_pid),
            // 演示数据里没有本程序自己
            Source::Demo(_) => (demo::MY_UID, u32::MAX),
        };
        Self {
            source,
            my_uid,
            self_pid,
            procs: Vec::new(),
            strings: Vec::new(),
            items: Vec::new(),
            rows: Vec::new(),
            dir_strings: Vec::new(),
            dirs: Vec::new(),
        }
    }

    fn total_memory(&self) -> u64 {
        match &self.source {
            Source::Live(c) => c.total_memory(),
            Source::Demo(_) => demo::TOTAL_MEMORY,
        }
    }

    fn refresh(&mut self) -> MacpsSnapshot {
        self.procs = match &mut self.source {
            Source::Live(c) => c.refresh(),
            Source::Demo(list) => list.clone(),
        };
        // 字符串的堆内存地址在 CString 移动时不变，所以可以先收集指针再放进 Vec
        self.strings.clear();
        self.items.clear();
        let strings = &mut self.strings;
        let mut keep = |s: &str| -> *const c_char {
            let c = cstring(s);
            let p = c.as_ptr();
            strings.push(c);
            p
        };
        for p in &self.procs {
            let opt_path = |o: &Option<PathBuf>, keep: &mut dyn FnMut(&str) -> *const c_char| {
                o.as_ref()
                    .map_or(ptr::null(), |x| keep(&x.to_string_lossy()))
            };
            let item = MacpsProcess {
                pid: p.pid,
                ppid: p.ppid.map_or(-1, i64::from),
                uid: p.uid.map_or(-1, i64::from),
                cpu: p.cpu,
                memory: p.mem,
                start_time: p.start_time,
                run_time: p.run_time,
                kind: match p.kind {
                    Kind::Cli => 0,
                    Kind::Gui => 1,
                    Kind::System => 2,
                },
                name: keep(&p.name),
                command: keep(&p.cmd),
                executable: opt_path(&p.exe, &mut keep),
                cwd: opt_path(&p.cwd, &mut keep),
                tty: p.tty.as_deref().map_or(ptr::null(), &mut keep),
                user: keep(&p.user),
                status: keep(&p.status),
            };
            self.items.push(item);
        }
        MacpsSnapshot {
            items: self.items.as_ptr(),
            len: self.items.len(),
            total_memory: self.total_memory(),
            my_uid: self.my_uid,
        }
    }

    fn query(&mut self, q: &Query) -> MacpsRows {
        let rows = procs::build_rows(&self.procs, q, self.my_uid, self.self_pid);
        self.rows = rows
            .iter()
            .map(|r| MacpsRow {
                index: r.idx as u32,
                depth: r.depth as u32,
            })
            .collect();
        let mut counts = [0usize; 3];
        for (i, v) in View::ALL.iter().enumerate() {
            // 计数用于侧边栏的视图徽标，所以不受“当前选中的工作目录”影响
            let vq = Query {
                view: *v,
                tree: false,
                cwd: None,
                ..q.clone()
            };
            counts[i] = self
                .procs
                .iter()
                .filter(|p| procs::matches(p, &vq, self.my_uid, self.self_pid))
                .count();
        }
        MacpsRows {
            items: self.rows.as_ptr(),
            len: self.rows.len(),
            counts,
        }
    }

    fn directories(&mut self, only_mine: bool) -> MacpsDirectories {
        let dirs = procs::directories(&self.procs, only_mine, self.my_uid, self.self_pid);
        self.dir_strings = dirs
            .iter()
            .map(|(p, _)| cstring(&p.to_string_lossy()))
            .collect();
        self.dirs = dirs
            .iter()
            .zip(&self.dir_strings)
            .map(|((_, n), s)| MacpsDirectory {
                path: s.as_ptr(),
                count: *n as u32,
            })
            .collect();
        MacpsDirectories {
            items: self.dirs.as_ptr(),
            len: self.dirs.len(),
        }
    }
}

/// C 字符串不能包含 NUL，遇到就替换掉。
fn cstring(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new(s.replace('\0', " ")).expect("no NUL"))
}

unsafe fn opt_str(p: *const c_char) -> Option<String> {
    if p.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }
}

fn parse_query(q: &MacpsQuery) -> Query {
    Query {
        view: match q.view {
            1 => View::Bg,
            2 => View::All,
            _ => View::Cli,
        },
        only_mine: q.only_mine,
        filter: unsafe { opt_str(q.filter) }.unwrap_or_default(),
        cwd: unsafe { opt_str(q.cwd) }.map(PathBuf::from),
        sort: match q.sort {
            1 => SortKey::Mem,
            2 => SortKey::Pid,
            3 => SortKey::Name,
            4 => SortKey::Dir,
            5 => SortKey::Time,
            _ => SortKey::Cpu,
        },
        reverse: q.reverse,
        tree: q.tree,
    }
}

/// 创建读取本机真实进程的引擎；失败返回 NULL。
#[unsafe(no_mangle)]
pub extern "C" fn macps_engine_new() -> *mut MacpsEngine {
    match Collector::new() {
        Ok(c) => Box::into_raw(Box::new(MacpsEngine::new(Source::Live(Box::new(c))))),
        Err(_) => ptr::null_mut(),
    }
}

/// 创建使用固定演示数据的引擎（default / many / long / empty）；场景不存在返回 NULL。
///
/// # Safety
/// `scenario` 必须是有效的 NUL 结尾字符串或 NULL。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn macps_engine_new_demo(scenario: *const c_char) -> *mut MacpsEngine {
    let name = unsafe { opt_str(scenario) }.unwrap_or_else(|| "default".into());
    match demo::scenario(&name) {
        Some(list) => Box::into_raw(Box::new(MacpsEngine::new(Source::Demo(list)))),
        None => ptr::null_mut(),
    }
}

/// # Safety
/// `engine` 必须来自 `macps_engine_new*`，且只能释放一次。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn macps_engine_free(engine: *mut MacpsEngine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}

/// 重新采集进程。
///
/// # Safety
/// `engine` 必须有效。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn macps_engine_refresh(engine: *mut MacpsEngine) -> MacpsSnapshot {
    unsafe { &mut *engine }.refresh()
}

/// 按条件过滤、排序最近一次快照。
///
/// # Safety
/// `engine` 和 `query` 必须有效。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn macps_engine_query(
    engine: *mut MacpsEngine,
    query: *const MacpsQuery,
) -> MacpsRows {
    let q = parse_query(unsafe { &*query });
    unsafe { &mut *engine }.query(&q)
}

/// 按工作目录汇总最近一次快照中的命令行进程。
///
/// # Safety
/// `engine` 必须有效。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn macps_engine_directories(
    engine: *mut MacpsEngine,
    only_mine: bool,
) -> MacpsDirectories {
    unsafe { &mut *engine }.directories(only_mine)
}

/// 发送 SIGTERM（force = false）或 SIGKILL（force = true）。成功返回 0，否则返回 errno。
#[unsafe(no_mangle)]
pub extern "C" fn macps_kill(pid: u32, force: bool) -> i32 {
    actions::kill(pid, force)
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn s(p: *const c_char) -> String {
        unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_owned()
    }

    #[test]
    fn demo_engine_roundtrip() {
        unsafe {
            let name = CString::new("default").unwrap();
            let e = macps_engine_new_demo(name.as_ptr());
            assert!(!e.is_null());
            let snap = macps_engine_refresh(e);
            assert!(snap.len > 20);
            assert_eq!(snap.my_uid, demo::MY_UID);
            let items = std::slice::from_raw_parts(snap.items, snap.len);

            let filter = CString::new("vite").unwrap();
            let q = MacpsQuery {
                view: 1,
                only_mine: false,
                filter: filter.as_ptr(),
                cwd: ptr::null(),
                sort: 0,
                reverse: false,
                tree: false,
            };
            let rows = macps_engine_query(e, &q);
            assert_eq!(rows.len, 1);
            let row = *rows.items;
            let p = &items[row.index as usize];
            assert_eq!(s(p.name), "node");
            assert!(s(p.cwd).ends_with("/Developer/storefront"));
            assert!(p.tty.is_null());
            assert_eq!(rows.counts[1], 1);

            let dirs = macps_engine_directories(e, true);
            let dirs = std::slice::from_raw_parts(dirs.items, dirs.len);
            let storefront = dirs
                .iter()
                .find(|d| s(d.path).ends_with("/Developer/storefront"))
                .expect("storefront");
            assert_eq!(storefront.count, 5);
            assert!(dirs.windows(2).all(|w| w[0].count >= w[1].count));

            // 第二次刷新后指针依然有效（内容相同）
            let snap2 = macps_engine_refresh(e);
            assert_eq!(snap2.len, snap.len);
            macps_engine_free(e);
        }
    }

    #[test]
    fn unknown_demo_is_null() {
        let name = CString::new("nope").unwrap();
        assert!(unsafe { macps_engine_new_demo(name.as_ptr()) }.is_null());
    }

    #[test]
    fn live_engine_works() {
        let e = macps_engine_new();
        assert!(!e.is_null());
        unsafe {
            let snap = macps_engine_refresh(e);
            assert!(snap.len > 0);
            macps_engine_free(e);
        }
    }
}
