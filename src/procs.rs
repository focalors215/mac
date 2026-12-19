//! 进程采集、分类、过滤、排序和树形整理。

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, Users};

use crate::tty;

/// 进程的大致类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 命令行程序（不在 .app 包里，也不是系统守护进程）
    Cli,
    /// 图形界面 App 及其辅助进程（在 .app 包里）
    Gui,
    /// 系统进程 / 守护进程 / 内核线程
    System,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Cli => "命令行",
            Kind::Gui => "App",
            Kind::System => "系统",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProcInfo {
    pub pid: u32,
    pub ppid: Option<u32>,
    pub name: String,
    /// 完整命令行（参数用空格连接）；读不到时为空
    pub cmd: String,
    pub exe: Option<PathBuf>,
    pub cwd: Option<PathBuf>,
    pub uid: Option<u32>,
    pub user: String,
    pub cpu: f32,
    pub mem: u64,
    pub start_time: u64,
    pub run_time: u64,
    pub status: String,
    pub tty: Option<String>,
    pub kind: Kind,
}

impl ProcInfo {
    /// 命令行为空时（例如没有权限读取其他用户的进程参数）退回到进程名。
    pub fn display_cmd(&self) -> &str {
        if self.cmd.is_empty() {
            &self.name
        } else {
            &self.cmd
        }
    }

    pub fn is_background(&self) -> bool {
        self.tty.is_none()
    }
}

/// 系统守护进程常见的安装位置。
const SYSTEM_PREFIXES: &[&str] = &[
    "/System/",
    "/usr/libexec/",
    "/usr/sbin/",
    "/sbin/",
    "/Library/Apple/",
    "/Library/PrivilegedHelperTools/",
    "/usr/lib/",
    "/lib/",
];

pub fn classify(
    pid: u32,
    exe: Option<&Path>,
    cmd_empty: bool,
    has_tty: bool,
    is_kernel_thread: bool,
) -> Kind {
    // 挂在终端上的一定是命令行进程（哪怕可执行文件在 .app 里，比如 `code` 命令）
    if has_tty {
        return Kind::Cli;
    }
    if pid <= 1 || is_kernel_thread {
        return Kind::System;
    }
    let Some(exe) = exe else {
        // 拿不到可执行文件路径也拿不到命令行：多半是没有权限的系统进程
        return if cmd_empty { Kind::System } else { Kind::Cli };
    };
    let s = exe.to_string_lossy();
    if s.contains(".app/Contents/") {
        return Kind::Gui;
    }
    if SYSTEM_PREFIXES.iter().any(|p| s.starts_with(p)) {
        return Kind::System;
    }
    Kind::Cli
}

/// 负责定期刷新进程列表。
pub struct Collector {
    sys: System,
    users: HashMap<u32, String>,
    pub my_uid: u32,
    pub self_pid: u32,
}

impl Collector {
    pub fn new() -> Result<Self> {
        let sys = System::new().context("初始化 sysinfo 失败")?;
        let users = Users::new_with_refreshed_list()
            .map(|u| {
                u.iter()
                    .map(|u| (**u.id(), u.name().to_string()))
                    .collect::<HashMap<_, _>>()
            })
            .unwrap_or_default();
        Ok(Self {
            sys,
            users,
            my_uid: unsafe { libc::getuid() },
            self_pid: std::process::id(),
        })
    }

    pub fn refresh(&mut self) -> Vec<ProcInfo> {
        let kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_user(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet)
            .with_exe(UpdateKind::OnlyIfNotSet)
            // 工作目录会变（比如 shell 里 cd），所以每次都重新读
            .with_cwd(UpdateKind::Always)
            .without_tasks();
        self.sys
            .refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
        self.sys.refresh_memory();

        let mut out = Vec::with_capacity(self.sys.processes().len());
        for (pid, p) in self.sys.processes() {
            // Linux 上的线程（tasks）不当作进程显示
            if p.thread_kind()
                .is_some_and(|k| k == sysinfo::ThreadKind::Userland)
            {
                continue;
            }
            let pid = pid.as_u32();
            let cmd = p
                .cmd()
                .iter()
                .map(|s| s.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" ")
                // 换行/制表符等控制字符会打乱表格，统一换成空格
                .replace(|c: char| c.is_control(), " ");
            let tty = tty::tty_of(pid);
            let is_kernel_thread = p
                .thread_kind()
                .is_some_and(|k| k == sysinfo::ThreadKind::Kernel);
            let exe = p.exe().map(Path::to_path_buf);
            let kind = classify(
                pid,
                exe.as_deref(),
                cmd.is_empty(),
                tty.is_some(),
                is_kernel_thread,
            );
            let uid = p.user_id().map(|u| **u);
            let user = match uid {
                Some(u) => self.users.get(&u).cloned().unwrap_or_else(|| u.to_string()),
                None => "?".into(),
            };
            out.push(ProcInfo {
                pid,
                ppid: p.parent().map(|p| p.as_u32()),
                name: p.name().to_string_lossy().into_owned(),
                cmd,
                exe,
                cwd: p.cwd().map(Path::to_path_buf),
                uid,
                user,
                cpu: p.cpu_usage(),
                mem: p.memory(),
                start_time: p.start_time(),
                run_time: p.run_time(),
                status: p.status().to_string(),
                tty,
                kind,
            });
        }
        out
    }

    pub fn total_memory(&self) -> u64 {
        self.sys.total_memory()
    }
}

/// 视图：决定显示哪些进程。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// 所有命令行进程
    Cli,
    /// 只看后台命令行进程（没有控制终端）
    Bg,
    /// 全部进程
    All,
}

impl View {
    pub const ALL: [View; 3] = [View::Cli, View::Bg, View::All];

    pub fn label(self) -> &'static str {
        match self {
            View::Cli => "命令行",
            View::Bg => "后台命令行",
            View::All => "全部",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Cpu,
    Mem,
    Pid,
    Name,
    Dir,
    Time,
}

impl SortKey {
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Cpu => "CPU",
            SortKey::Mem => "内存",
            SortKey::Pid => "PID",
            SortKey::Name => "名称",
            SortKey::Dir => "目录",
            SortKey::Time => "运行时长",
        }
    }

    /// 数值类默认从大到小，文本类默认从小到大
    pub fn descending_by_default(self) -> bool {
        matches!(self, SortKey::Cpu | SortKey::Mem | SortKey::Time)
    }
}

#[derive(Clone, Debug)]
pub struct Query {
    pub view: View,
    pub only_mine: bool,
    pub filter: String,
    /// 只显示工作目录恰好是这个路径的进程（侧边栏“工作目录”分组）
    pub cwd: Option<PathBuf>,
    pub sort: SortKey,
    pub reverse: bool,
    pub tree: bool,
}

/// 表格中的一行：指向 `procs` 中的下标，以及树形模式下的层级（根为 0）。
#[derive(Clone, Debug)]
pub struct Row {
    pub idx: usize,
    pub depth: usize,
}

pub fn matches(p: &ProcInfo, q: &Query, my_uid: u32, self_pid: u32) -> bool {
    if p.pid == self_pid {
        return false;
    }
    let view_ok = match q.view {
        View::Cli => p.kind == Kind::Cli,
        View::Bg => p.kind == Kind::Cli && p.is_background(),
        View::All => true,
    };
    if !view_ok {
        return false;
    }
    if q.only_mine && p.uid != Some(my_uid) {
        return false;
    }
    if let Some(dir) = &q.cwd
        && p.cwd.as_ref() != Some(dir)
    {
        return false;
    }
    if q.filter.is_empty() {
        return true;
    }
    let needle = q.filter.to_lowercase();
    p.pid.to_string() == needle
        || p.name.to_lowercase().contains(&needle)
        || p.cmd.to_lowercase().contains(&needle)
        || p.cwd
            .as_ref()
            .is_some_and(|c| c.to_string_lossy().to_lowercase().contains(&needle))
}

fn compare(a: &ProcInfo, b: &ProcInfo, q: &Query) -> Ordering {
    let ord = match q.sort {
        SortKey::Cpu => a.cpu.total_cmp(&b.cpu),
        SortKey::Mem => a.mem.cmp(&b.mem),
        SortKey::Pid => a.pid.cmp(&b.pid),
        SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        SortKey::Dir => a.cwd.cmp(&b.cwd),
        SortKey::Time => a.run_time.cmp(&b.run_time),
    };
    let ord = if q.sort.descending_by_default() {
        ord.reverse()
    } else {
        ord
    };
    let ord = if q.reverse { ord.reverse() } else { ord };
    ord.then(a.pid.cmp(&b.pid))
}

/// 过滤 + 排序（+ 可选的树形整理），返回要显示的行。
pub fn build_rows(procs: &[ProcInfo], q: &Query, my_uid: u32, self_pid: u32) -> Vec<Row> {
    let mut idxs: Vec<usize> = (0..procs.len())
        .filter(|&i| matches(&procs[i], q, my_uid, self_pid))
        .collect();
    idxs.sort_by(|&a, &b| compare(&procs[a], &procs[b], q));

    if !q.tree {
        return idxs.into_iter().map(|idx| Row { idx, depth: 0 }).collect();
    }

    // 树形：父进程不在当前结果里的，当作根节点
    let present: HashMap<u32, usize> = idxs.iter().map(|&i| (procs[i].pid, i)).collect();
    let mut children: HashMap<u32, Vec<usize>> = HashMap::new();
    let mut roots = Vec::new();
    for &i in &idxs {
        match procs[i].ppid {
            Some(pp) if pp != procs[i].pid && present.contains_key(&pp) => {
                children.entry(pp).or_default().push(i)
            }
            _ => roots.push(i),
        }
    }

    fn walk(
        procs: &[ProcInfo],
        children: &HashMap<u32, Vec<usize>>,
        idx: usize,
        depth: usize,
        out: &mut Vec<Row>,
    ) {
        out.push(Row { idx, depth });
        if depth > 64 {
            return; // 防御：理论上不会有环
        }
        for &k in children.get(&procs[idx].pid).into_iter().flatten() {
            walk(procs, children, k, depth + 1, out);
        }
    }

    let mut out = Vec::with_capacity(idxs.len());
    for r in roots {
        walk(procs, &children, r, 0, &mut out);
    }
    out
}

/// 按工作目录汇总命令行进程，返回 (目录, 进程数)，进程多的在前。
/// 根目录 `/` 没有区分度，不计入。
pub fn directories(
    procs: &[ProcInfo],
    only_mine: bool,
    my_uid: u32,
    self_pid: u32,
) -> Vec<(PathBuf, usize)> {
    let mut map: HashMap<&Path, usize> = HashMap::new();
    for p in procs {
        if p.pid == self_pid || p.kind != Kind::Cli || (only_mine && p.uid != Some(my_uid)) {
            continue;
        }
        if let Some(c) = &p.cwd
            && c.as_os_str() != "/"
        {
            *map.entry(c.as_path()).or_default() += 1;
        }
    }
    let mut out: Vec<(PathBuf, usize)> =
        map.into_iter().map(|(k, v)| (k.to_path_buf(), v)).collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32, name: &str, cpu: f32) -> ProcInfo {
        ProcInfo {
            pid,
            ppid: Some(ppid),
            name: name.into(),
            cmd: format!("/usr/local/bin/{name} --flag"),
            exe: Some(format!("/usr/local/bin/{name}").into()),
            cwd: Some(format!("/Users/me/{name}").into()),
            uid: Some(501),
            user: "me".into(),
            cpu,
            mem: 0,
            start_time: 0,
            run_time: 0,
            status: "Sleep".into(),
            tty: None,
            kind: Kind::Cli,
        }
    }

    fn q() -> Query {
        Query {
            view: View::Cli,
            only_mine: false,
            filter: String::new(),
            cwd: None,
            sort: SortKey::Cpu,
            reverse: false,
            tree: false,
        }
    }

    #[test]
    fn classify_paths() {
        let c = |e: &str| classify(100, Some(Path::new(e)), false, false, false);
        assert_eq!(c("/opt/homebrew/bin/redis-server"), Kind::Cli);
        assert_eq!(c("/Users/me/.cargo/bin/foo"), Kind::Cli);
        assert_eq!(c("/usr/bin/python3"), Kind::Cli);
        assert_eq!(
            c("/Applications/Safari.app/Contents/MacOS/Safari"),
            Kind::Gui
        );
        assert_eq!(
            c("/System/Library/CoreServices/Dock.app/Contents/MacOS/Dock"),
            Kind::Gui
        );
        assert_eq!(c("/usr/libexec/logd"), Kind::System);
        assert_eq!(c("/usr/sbin/cfprefsd"), Kind::System);
        // 在终端里运行的一律算命令行
        assert_eq!(
            classify(100, Some(Path::new("/usr/libexec/foo")), false, true, false),
            Kind::Cli
        );
        assert_eq!(classify(1, None, false, false, false), Kind::System);
        assert_eq!(classify(50, None, true, false, true), Kind::System);
    }

    #[test]
    fn filter_and_sort() {
        let procs = vec![
            p(10, 1, "node", 1.0),
            p(11, 1, "redis", 5.0),
            p(12, 1, "python", 3.0),
        ];
        let rows = build_rows(&procs, &q(), 501, 0);
        let names: Vec<_> = rows.iter().map(|r| procs[r.idx].name.as_str()).collect();
        assert_eq!(names, ["redis", "python", "node"]);

        let mut qq = q();
        qq.filter = "PYTH".into();
        assert_eq!(build_rows(&procs, &qq, 501, 0).len(), 1);
        qq.filter = "/users/me/node".into(); // 按目录搜索
        assert_eq!(build_rows(&procs, &qq, 501, 0).len(), 1);
        qq.filter = "11".into(); // 按 PID 精确搜索
        assert_eq!(procs[build_rows(&procs, &qq, 501, 0)[0].idx].name, "redis");
    }

    #[test]
    fn background_view_and_mine() {
        let mut a = p(10, 1, "vim", 0.0);
        a.tty = Some("ttys001".into());
        let mut b = p(11, 1, "server", 0.0);
        b.uid = Some(0);
        let procs = vec![a, b];
        let mut qq = q();
        qq.view = View::Bg;
        let rows = build_rows(&procs, &qq, 501, 0);
        assert_eq!(rows.len(), 1);
        assert_eq!(procs[rows[0].idx].name, "server");
        qq.only_mine = true;
        assert!(build_rows(&procs, &qq, 501, 0).is_empty());
    }

    #[test]
    fn tree_layout() {
        let procs = vec![
            p(1, 0, "launchd", 0.0),
            p(10, 1, "zsh", 0.0),
            p(20, 10, "cargo", 2.0),
            p(21, 10, "node", 1.0),
            p(30, 20, "rustc", 9.0),
        ];
        let mut qq = q();
        qq.tree = true;
        let rows = build_rows(&procs, &qq, 501, 0);
        let lines: Vec<_> = rows
            .iter()
            .map(|r| format!("{}{}", "  ".repeat(r.depth), procs[r.idx].name))
            .collect();
        assert_eq!(
            lines,
            ["launchd", "  zsh", "    cargo", "      rustc", "    node"]
        );
    }

    #[test]
    fn cwd_filter_and_directories() {
        let mut procs = vec![
            p(10, 1, "node", 1.0),
            p(11, 1, "vite", 2.0),
            p(12, 1, "redis", 0.0),
            p(13, 1, "launchd-ish", 0.0),
        ];
        procs[1].cwd = procs[0].cwd.clone();
        procs[3].cwd = Some("/".into());
        let dirs = directories(&procs, false, 501, 0);
        assert_eq!(dirs[0], (PathBuf::from("/Users/me/node"), 2));
        assert_eq!(dirs.len(), 2, "根目录不计入");

        let mut qq = q();
        qq.cwd = Some("/Users/me/node".into());
        let rows = build_rows(&procs, &qq, 501, 0);
        let names: Vec<_> = rows.iter().map(|r| procs[r.idx].name.as_str()).collect();
        assert_eq!(names, ["vite", "node"]);
    }
}
