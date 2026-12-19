//! macps —— 面向命令行进程的 macOS 终端任务管理器。

mod app;
mod fmt;
mod procs;
mod tty;
mod ui;

use std::time::Duration;

use anyhow::Result;
use clap::Parser;

use procs::{Collector, Query, SortKey, View};

#[derive(Parser, Debug)]
#[command(
    version,
    about = "查看 Mac 上的后台进程（尤其是命令行进程）及其工作目录",
    long_about = None
)]
struct Args {
    /// 启动时的视图：cli=命令行进程，bg=只看后台（无终端）命令行进程，all=全部
    #[arg(short, long, value_enum, default_value = "cli")]
    view: View,

    /// 只显示当前用户的进程
    #[arg(short = 'u', long)]
    mine: bool,

    /// 按关键字过滤（匹配名称、命令行、工作目录或 PID）
    #[arg(short, long, default_value = "")]
    filter: String,

    /// 排序列
    #[arg(short, long, value_enum, default_value = "cpu")]
    sort: SortKey,

    /// 以树形显示父子进程
    #[arg(short, long)]
    tree: bool,

    /// 刷新间隔（秒）
    #[arg(short, long, default_value_t = 2.0)]
    interval: f64,

    /// 不进入交互界面，直接打印一次进程列表后退出（方便配合 grep 等使用）
    #[arg(short, long)]
    list: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let query = Query {
        view: args.view,
        only_mine: args.mine,
        filter: args.filter,
        sort: args.sort,
        reverse: false,
        tree: args.tree,
    };
    let collector = Collector::new()?;

    if args.list {
        return print_list(collector, &query);
    }

    let interval = Duration::from_secs_f64(args.interval.max(0.5));
    let mut terminal = ratatui::init();
    let result = app::App::new(collector, query, interval).run(&mut terminal);
    ratatui::restore();
    result
}

fn print_list(mut collector: Collector, query: &Query) -> Result<()> {
    // CPU 使用率需要两次采样才能计算
    collector.refresh();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL.max(Duration::from_millis(300)));
    let list = collector.refresh();
    let rows = procs::build_rows(&list, query, collector.my_uid, collector.self_pid);

    println!(
        "{:>7} {:<10} {:>6} {:>7} {:>9} {:<8} {:<24} {:<40} COMMAND",
        "PID", "USER", "CPU%", "MEM", "TIME", "TTY", "NAME", "CWD"
    );
    for r in rows {
        let p = &list[r.idx];
        let cwd = p
            .cwd
            .as_deref()
            .map(fmt::path)
            .unwrap_or_else(|| "-".into());
        println!(
            "{:>7} {:<10} {:>6.1} {:>7} {:>9} {:<8} {:<24} {:<40} {}",
            p.pid,
            fmt::truncate_right(&p.user, 10),
            p.cpu,
            fmt::mem(p.mem),
            fmt::duration(p.run_time),
            p.tty.as_deref().unwrap_or("-"),
            format!("{}{}", r.prefix, p.name),
            cwd,
            p.display_cmd(),
        );
    }
    Ok(())
}
