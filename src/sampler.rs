//! 后台采样线程：定时刷新进程列表，避免界面卡顿。

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::procs::{Collector, ProcInfo};

pub struct Snapshot {
    pub procs: Vec<ProcInfo>,
    pub total_memory: u64,
    pub taken_at: Instant,
}

pub enum Cmd {
    RefreshNow,
    SetInterval(Duration),
    SetPaused(bool),
}

pub struct Sampler {
    pub latest: Arc<Mutex<Option<Snapshot>>>,
    tx: Sender<Cmd>,
    pub my_uid: u32,
    pub self_pid: u32,
}

impl Sampler {
    pub fn start(mut collector: Collector, ctx: egui::Context, interval: Duration) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let (tx, rx) = mpsc::channel();
        let my_uid = collector.my_uid;
        let self_pid = collector.self_pid;
        let slot = latest.clone();
        std::thread::Builder::new()
            .name("sampler".into())
            .spawn(move || run(&mut collector, &slot, &rx, &ctx, interval))
            .expect("启动采样线程失败");
        Self {
            latest,
            tx,
            my_uid,
            self_pid,
        }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    /// 取走最新的快照（如果有）。
    pub fn take(&self) -> Option<Snapshot> {
        self.latest.lock().ok()?.take()
    }
}

fn run(
    collector: &mut Collector,
    slot: &Mutex<Option<Snapshot>>,
    rx: &Receiver<Cmd>,
    ctx: &egui::Context,
    mut interval: Duration,
) {
    let mut paused = false;
    // 第一次采样拿不到 CPU 使用率，先预热一次
    collector.refresh();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    loop {
        let procs = collector.refresh();
        let snap = Snapshot {
            procs,
            total_memory: collector.total_memory(),
            taken_at: Instant::now(),
        };
        if let Ok(mut s) = slot.lock() {
            *s = Some(snap);
        }
        ctx.request_repaint();

        // 等待下一次刷新：到时间、或收到“立即刷新”命令
        let deadline = Instant::now() + interval;
        loop {
            let wait = if paused {
                Duration::from_secs(3600)
            } else {
                deadline.saturating_duration_since(Instant::now())
            };
            match rx.recv_timeout(wait) {
                Ok(Cmd::RefreshNow) => break,
                Ok(Cmd::SetInterval(d)) => {
                    interval = d;
                    break;
                }
                Ok(Cmd::SetPaused(p)) => paused = p,
                Err(RecvTimeoutError::Timeout) if !paused => break,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}
