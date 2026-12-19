//! 固定的脱敏演示数据，用于截图测试和界面开发。
//!
//! 场景：
//! - `default`：一台典型开发机（Web 服务、数据库、隧道、终端里的编辑器、App、系统进程）
//! - `many`：在 default 基础上再加 1500 个进程，测试大数据量
//! - `long`：超长命令行、超长路径、超长进程名
//! - `empty`：没有任何命令行进程（只有 App 和系统进程）

use std::path::PathBuf;

use crate::procs::{Kind, ProcInfo, classify};

pub const HOME: &str = "/Users/demo";
pub const MY_UID: u32 = 501;
pub const TOTAL_MEMORY: u64 = 24 * 1024 * 1024 * 1024;
/// 演示数据里“现在”的时间（2026-12-19 10:30 UTC），让截图里的启动时间固定不变。
const NOW: u64 = 1_797_676_200;

struct Spec<'a> {
    pid: u32,
    ppid: u32,
    name: &'a str,
    exe: &'a str,
    cmd: &'a str,
    cwd: Option<&'a str>,
    user: &'a str,
    cpu: f32,
    mem_mb: u64,
    run_secs: u64,
    tty: Option<&'a str>,
}

fn expand(s: &str) -> String {
    s.replace('~', HOME)
}

fn build(s: &Spec) -> ProcInfo {
    let uid = match s.user {
        "root" => 0,
        "_windowserver" => 88,
        "_mdnsresponder" => 65,
        _ => MY_UID,
    };
    let exe = (!s.exe.is_empty()).then(|| PathBuf::from(expand(s.exe)));
    let cmd = expand(s.cmd);
    let kind = classify(
        s.pid,
        exe.as_deref(),
        cmd.is_empty(),
        s.tty.is_some(),
        false,
    );
    // 其他用户的进程，普通权限读不到工作目录
    let cwd = if uid == MY_UID {
        s.cwd.map(|c| PathBuf::from(expand(c)))
    } else {
        None
    };
    ProcInfo {
        pid: s.pid,
        ppid: Some(s.ppid),
        name: s.name.into(),
        cmd,
        exe,
        cwd,
        uid: Some(uid),
        user: s.user.into(),
        cpu: s.cpu,
        mem: s.mem_mb * 1024 * 1024,
        start_time: NOW - s.run_secs,
        run_time: s.run_secs,
        status: if s.cpu > 5.0 {
            "Runnable".into()
        } else {
            "Sleeping".into()
        },
        tty: s.tty.map(Into::into),
        kind,
    }
}

const H: u64 = 3600;
const D: u64 = 86_400;

#[rustfmt::skip]
fn base() -> Vec<Spec<'static>> {
    vec![
        // ---- 系统 ----
        Spec { pid: 0, ppid: 0, name: "kernel_task", exe: "", cmd: "", cwd: None, user: "root", cpu: 4.1, mem_mb: 1840, run_secs: 6 * D, tty: None },
        Spec { pid: 1, ppid: 0, name: "launchd", exe: "/sbin/launchd", cmd: "/sbin/launchd", cwd: None, user: "root", cpu: 0.6, mem_mb: 42, run_secs: 6 * D, tty: None },
        Spec { pid: 112, ppid: 1, name: "logd", exe: "/usr/libexec/logd", cmd: "/usr/libexec/logd", cwd: None, user: "root", cpu: 0.4, mem_mb: 31, run_secs: 6 * D, tty: None },
        Spec { pid: 158, ppid: 1, name: "WindowServer", exe: "/System/Library/PrivateFrameworks/SkyLight.framework/Resources/WindowServer", cmd: "/System/Library/PrivateFrameworks/SkyLight.framework/Resources/WindowServer -daemon", cwd: None, user: "_windowserver", cpu: 7.9, mem_mb: 612, run_secs: 6 * D, tty: None },
        Spec { pid: 203, ppid: 1, name: "mds_stores", exe: "/System/Library/Frameworks/CoreServices.framework/Frameworks/Metadata.framework/Support/mds_stores", cmd: "", cwd: None, user: "root", cpu: 1.2, mem_mb: 96, run_secs: 6 * D, tty: None },
        Spec { pid: 341, ppid: 1, name: "coreaudiod", exe: "/usr/sbin/coreaudiod", cmd: "/usr/sbin/coreaudiod", cwd: None, user: "root", cpu: 0.3, mem_mb: 18, run_secs: 6 * D, tty: None },
        Spec { pid: 522, ppid: 1, name: "cfprefsd", exe: "/usr/sbin/cfprefsd", cmd: "/usr/sbin/cfprefsd agent", cwd: Some("/"), user: "demo", cpu: 0.0, mem_mb: 9, run_secs: 6 * D, tty: None },
        Spec { pid: 618, ppid: 1, name: "mDNSResponder", exe: "/usr/sbin/mDNSResponder", cmd: "/usr/sbin/mDNSResponder", cwd: None, user: "_mdnsresponder", cpu: 0.1, mem_mb: 12, run_secs: 6 * D, tty: None },
        // ---- App ----
        Spec { pid: 701, ppid: 1, name: "Finder", exe: "/System/Library/CoreServices/Finder.app/Contents/MacOS/Finder", cmd: "/System/Library/CoreServices/Finder.app/Contents/MacOS/Finder", cwd: Some("/"), user: "demo", cpu: 0.2, mem_mb: 148, run_secs: 6 * D, tty: None },
        Spec { pid: 1204, ppid: 1, name: "Safari", exe: "/Applications/Safari.app/Contents/MacOS/Safari", cmd: "/Applications/Safari.app/Contents/MacOS/Safari", cwd: Some("/"), user: "demo", cpu: 2.4, mem_mb: 512, run_secs: 2 * D + 3 * H, tty: None },
        Spec { pid: 1310, ppid: 1, name: "Terminal", exe: "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal", cmd: "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal", cwd: Some("/"), user: "demo", cpu: 0.8, mem_mb: 126, run_secs: 2 * D, tty: None },
        Spec { pid: 1422, ppid: 1, name: "Code", exe: "/Applications/Visual Studio Code.app/Contents/MacOS/Electron", cmd: "/Applications/Visual Studio Code.app/Contents/MacOS/Electron", cwd: Some("/"), user: "demo", cpu: 1.6, mem_mb: 284, run_secs: 9 * H, tty: None },
        Spec { pid: 1431, ppid: 1422, name: "Code Helper (Renderer)", exe: "/Applications/Visual Studio Code.app/Contents/Frameworks/Code Helper (Renderer).app/Contents/MacOS/Code Helper (Renderer)", cmd: "/Applications/Visual Studio Code.app/Contents/Frameworks/Code Helper (Renderer).app/Contents/MacOS/Code Helper (Renderer) --type=renderer", cwd: Some("/"), user: "demo", cpu: 6.3, mem_mb: 731, run_secs: 9 * H, tty: None },
        // ---- 终端里的进程 ----
        Spec { pid: 1320, ppid: 1310, name: "zsh", exe: "/bin/zsh", cmd: "-zsh", cwd: Some("~/Developer/storefront"), user: "demo", cpu: 0.0, mem_mb: 6, run_secs: 2 * D, tty: Some("ttys000") },
        Spec { pid: 1321, ppid: 1310, name: "zsh", exe: "/bin/zsh", cmd: "-zsh", cwd: Some("~/Developer/orders-api"), user: "demo", cpu: 0.0, mem_mb: 6, run_secs: 2 * D, tty: Some("ttys001") },
        Spec { pid: 1322, ppid: 1310, name: "zsh", exe: "/bin/zsh", cmd: "-zsh", cwd: Some("~"), user: "demo", cpu: 0.0, mem_mb: 5, run_secs: 5 * H, tty: Some("ttys002") },
        Spec { pid: 2210, ppid: 1320, name: "nvim", exe: "/opt/homebrew/bin/nvim", cmd: "nvim src/routes/checkout.tsx", cwd: Some("~/Developer/storefront"), user: "demo", cpu: 0.4, mem_mb: 64, run_secs: 3 * H + 12 * 60, tty: Some("ttys000") },
        Spec { pid: 2304, ppid: 1321, name: "pytest", exe: "/Users/demo/Developer/orders-api/.venv/bin/python3", cmd: "python3 -m pytest -x tests/test_refunds.py", cwd: Some("~/Developer/orders-api"), user: "demo", cpu: 38.5, mem_mb: 212, run_secs: 47, tty: Some("ttys001") },
        Spec { pid: 2390, ppid: 1322, name: "btop", exe: "/opt/homebrew/bin/btop", cmd: "btop", cwd: Some("~"), user: "demo", cpu: 1.1, mem_mb: 14, run_secs: 26 * 60, tty: Some("ttys002") },
        // ---- 后台命令行进程 ----
        Spec { pid: 1802, ppid: 1, name: "node", exe: "/opt/homebrew/bin/node", cmd: "npm run dev", cwd: Some("~/Developer/storefront"), user: "demo", cpu: 0.1, mem_mb: 58, run_secs: 5 * H + 40 * 60, tty: None },
        Spec { pid: 1815, ppid: 1802, name: "node", exe: "/opt/homebrew/bin/node", cmd: "node ~/Developer/storefront/node_modules/.bin/vite --port 5173 --host", cwd: Some("~/Developer/storefront"), user: "demo", cpu: 3.2, mem_mb: 186, run_secs: 5 * H + 40 * 60, tty: None },
        Spec { pid: 1820, ppid: 1815, name: "esbuild", exe: "~/Developer/storefront/node_modules/@esbuild/darwin-arm64/bin/esbuild", cmd: "~/Developer/storefront/node_modules/@esbuild/darwin-arm64/bin/esbuild --service=0.24.2 --ping", cwd: Some("~/Developer/storefront"), user: "demo", cpu: 0.0, mem_mb: 22, run_secs: 5 * H + 40 * 60, tty: None },
        Spec { pid: 1902, ppid: 1, name: "python3", exe: "~/Developer/orders-api/.venv/bin/python3", cmd: "python3 -m uvicorn app.main:app --reload --port 8000", cwd: Some("~/Developer/orders-api"), user: "demo", cpu: 0.7, mem_mb: 96, run_secs: 7 * H, tty: None },
        Spec { pid: 1910, ppid: 1902, name: "python3", exe: "~/Developer/orders-api/.venv/bin/python3", cmd: "python3 -c from multiprocessing.spawn import spawn_main; spawn_main(tracker_fd=5, pipe_handle=7)", cwd: Some("~/Developer/orders-api"), user: "demo", cpu: 0.2, mem_mb: 88, run_secs: 7 * H, tty: None },
        Spec { pid: 1408, ppid: 1, name: "redis-server", exe: "/opt/homebrew/opt/redis/bin/redis-server", cmd: "/opt/homebrew/opt/redis/bin/redis-server 127.0.0.1:6379", cwd: Some("/opt/homebrew/var/db/redis"), user: "demo", cpu: 0.3, mem_mb: 11, run_secs: 6 * D, tty: None },
        Spec { pid: 1412, ppid: 1, name: "postgres", exe: "/opt/homebrew/opt/postgresql@17/bin/postgres", cmd: "/opt/homebrew/opt/postgresql@17/bin/postgres -D /opt/homebrew/var/postgresql@17", cwd: Some("/opt/homebrew/var/postgresql@17"), user: "demo", cpu: 0.0, mem_mb: 24, run_secs: 6 * D, tty: None },
        Spec { pid: 1440, ppid: 1412, name: "postgres", exe: "/opt/homebrew/opt/postgresql@17/bin/postgres", cmd: "postgres: checkpointer", cwd: Some("/opt/homebrew/var/postgresql@17"), user: "demo", cpu: 0.0, mem_mb: 9, run_secs: 6 * D, tty: None },
        Spec { pid: 1441, ppid: 1412, name: "postgres", exe: "/opt/homebrew/opt/postgresql@17/bin/postgres", cmd: "postgres: background writer", cwd: Some("/opt/homebrew/var/postgresql@17"), user: "demo", cpu: 0.0, mem_mb: 8, run_secs: 6 * D, tty: None },
        Spec { pid: 1442, ppid: 1412, name: "postgres", exe: "/opt/homebrew/opt/postgresql@17/bin/postgres", cmd: "postgres: walwriter", cwd: Some("/opt/homebrew/var/postgresql@17"), user: "demo", cpu: 0.0, mem_mb: 8, run_secs: 6 * D, tty: None },
        Spec { pid: 1515, ppid: 1, name: "ollama", exe: "/opt/homebrew/bin/ollama", cmd: "/opt/homebrew/bin/ollama serve", cwd: Some("~"), user: "demo", cpu: 12.4, mem_mb: 4210, run_secs: 3 * D + 2 * H, tty: None },
        Spec { pid: 1630, ppid: 1, name: "ssh", exe: "/usr/bin/ssh", cmd: "ssh -N -L 5433:db.internal:5432 bastion", cwd: Some("~"), user: "demo", cpu: 0.0, mem_mb: 7, run_secs: 4 * H + 18 * 60, tty: None },
        Spec { pid: 1702, ppid: 1, name: "caddy", exe: "/opt/homebrew/bin/caddy", cmd: "caddy run --config Caddyfile --watch", cwd: Some("~/Developer/storefront/deploy"), user: "demo", cpu: 0.1, mem_mb: 33, run_secs: 5 * H + 38 * 60, tty: None },
        Spec { pid: 1760, ppid: 1, name: "cargo-watch", exe: "~/.cargo/bin/cargo-watch", cmd: "cargo watch -x \"run -- --listen 0.0.0.0:9090\"", cwd: Some("~/Developer/telemetry-agent"), user: "demo", cpu: 0.5, mem_mb: 19, run_secs: 2 * H + 5 * 60, tty: None },
        Spec { pid: 1771, ppid: 1760, name: "telemetry-agent", exe: "~/Developer/telemetry-agent/target/debug/telemetry-agent", cmd: "target/debug/telemetry-agent --listen 0.0.0.0:9090", cwd: Some("~/Developer/telemetry-agent"), user: "demo", cpu: 2.1, mem_mb: 41, run_secs: 9 * 60, tty: None },
        Spec { pid: 1866, ppid: 1, name: "jupyter-lab", exe: "/opt/homebrew/bin/python3.13", cmd: "/opt/homebrew/bin/python3.13 /opt/homebrew/bin/jupyter-lab --no-browser", cwd: Some("~/Notebooks"), user: "demo", cpu: 0.2, mem_mb: 142, run_secs: D + 6 * H, tty: None },
        Spec { pid: 1950, ppid: 1, name: "syncthing", exe: "/opt/homebrew/opt/syncthing/bin/syncthing", cmd: "/opt/homebrew/opt/syncthing/bin/syncthing serve --no-browser --no-restart", cwd: Some("~"), user: "demo", cpu: 0.9, mem_mb: 67, run_secs: 6 * D, tty: None },
        Spec { pid: 1433, ppid: 1431, name: "rust-analyzer", exe: "~/.vscode/extensions/rust-lang.rust-analyzer-0.3.2400-darwin-arm64/server/rust-analyzer", cmd: "~/.vscode/extensions/rust-lang.rust-analyzer-0.3.2400-darwin-arm64/server/rust-analyzer", cwd: Some("~/Developer/telemetry-agent"), user: "demo", cpu: 0.6, mem_mb: 1180, run_secs: 9 * H, tty: None },
    ]
}

/// 生成某个场景的进程列表；未知场景返回 `None`。
pub fn scenario(name: &str) -> Option<Vec<ProcInfo>> {
    let specs = base();
    let mut procs: Vec<ProcInfo> = match name {
        "default" | "many" | "long" => specs.iter().map(build).collect(),
        "empty" => specs
            .iter()
            .map(build)
            .filter(|p| p.kind != Kind::Cli)
            .collect(),
        _ => return None,
    };
    if name == "many" {
        const TOOLS: [(&str, &str); 6] = [
            ("node", "/opt/homebrew/bin/node"),
            ("python3", "/opt/homebrew/bin/python3.13"),
            ("ruby", "/opt/homebrew/opt/ruby/bin/ruby"),
            ("java", "/opt/homebrew/opt/openjdk/bin/java"),
            ("deno", "/opt/homebrew/bin/deno"),
            ("go", "/opt/homebrew/bin/go"),
        ];
        for i in 0..1500u32 {
            let (name, exe) = TOOLS[i as usize % TOOLS.len()];
            let project = format!("~/Developer/workspace-{:02}", i % 40);
            procs.push(build(&Spec {
                pid: 20_000 + i,
                ppid: 1,
                name,
                exe,
                cmd: &format!(
                    "{name} worker.{} --shard {}",
                    ["js", "py", "rb", "jar", "ts", "go"][i as usize % 6],
                    i
                ),
                cwd: Some(&project),
                user: "demo",
                cpu: ((i * 37) % 200) as f32 / 10.0,
                mem_mb: 8 + (i as u64 * 13) % 900,
                run_secs: 60 + (i as u64 * 977) % (3 * D),
                tty: None,
            }));
        }
    }
    if name == "long" {
        let long_args: String = (0..120)
            .map(|i| format!("--feature-flag-{i}=enabled"))
            .collect::<Vec<_>>()
            .join(" ");
        procs.push(build(&Spec {
            pid: 3001,
            ppid: 1,
            name: "com.example.data-pipeline.ingestion-worker-production",
            exe: "~/Developer/infrastructure/services/data-pipeline/ingestion/bin/ingestion-worker",
            cmd: &format!("~/Developer/infrastructure/services/data-pipeline/ingestion/bin/ingestion-worker {long_args}"),
            cwd: Some("~/Developer/infrastructure/services/data-pipeline/ingestion/workers/production/eu-central-1/shard-0042"),
            user: "demo",
            cpu: 64.8,
            mem_mb: 2380,
            run_secs: 14 * D + 3 * H,
            tty: None,
        }));
        procs.push(build(&Spec {
            pid: 3002,
            ppid: 1320,
            name: "node",
            exe: "/opt/homebrew/bin/node",
            cmd: "node 项目文件/客户端/构建脚本/生成静态资源与多语言文案.mjs --输出目录 发布产物/2026年12月版本",
            cwd: Some("~/文稿/客户项目/2026 年第四季度/门户网站改版（最终版）"),
            user: "demo",
            cpu: 8.0,
            mem_mb: 320,
            run_secs: 3 * 60,
            tty: Some("ttys000"),
        }));
    }
    Some(procs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenarios() {
        let d = scenario("default").unwrap();
        assert!(d.iter().any(|p| p.kind == Kind::Cli && p.tty.is_none()));
        assert!(d.iter().any(|p| p.kind == Kind::Gui));
        assert!(d.iter().any(|p| p.kind == Kind::System));
        // 其他用户的进程没有工作目录
        assert!(
            d.iter()
                .filter(|p| p.uid != Some(MY_UID))
                .all(|p| p.cwd.is_none())
        );
        assert!(
            scenario("empty")
                .unwrap()
                .iter()
                .all(|p| p.kind != Kind::Cli)
        );
        assert!(scenario("many").unwrap().len() > 1500);
        assert!(scenario("nope").is_none());
        // PID 不重复
        let mut pids: Vec<_> = scenario("long").unwrap().iter().map(|p| p.pid).collect();
        let n = pids.len();
        pids.sort_unstable();
        pids.dedup();
        assert_eq!(pids.len(), n);
    }
}
