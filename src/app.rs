//! 交互界面的状态和按键处理。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::DefaultTerminal;
use ratatui::widgets::TableState;

use crate::procs::{self, Collector, ProcInfo, Query, Row};
use crate::ui;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal,
    /// 正在输入搜索关键字
    Search,
    /// 等待确认结束进程
    ConfirmKill {
        pid: u32,
        name: String,
        force: bool,
    },
    Help,
}

pub struct App {
    pub collector: Collector,
    pub procs: Vec<ProcInfo>,
    pub rows: Vec<Row>,
    pub query: Query,
    pub table: TableState,
    pub mode: Mode,
    pub show_detail: bool,
    pub paused: bool,
    pub interval: Duration,
    pub message: Option<(String, Instant)>,
    /// 当前选中的 PID，刷新后据此恢复选中行
    selected_pid: Option<u32>,
    last_refresh: Instant,
    quit: bool,
}

impl App {
    pub fn new(collector: Collector, query: Query, interval: Duration) -> Self {
        Self {
            collector,
            procs: Vec::new(),
            rows: Vec::new(),
            query,
            table: TableState::default(),
            mode: Mode::Normal,
            show_detail: true,
            paused: false,
            interval,
            message: None,
            selected_pid: None,
            last_refresh: Instant::now(),
            quit: false,
        }
    }

    pub fn selected(&self) -> Option<&ProcInfo> {
        let i = self.table.selected()?;
        self.rows.get(i).map(|r| &self.procs[r.idx])
    }

    pub fn refresh(&mut self) {
        self.procs = self.collector.refresh();
        self.last_refresh = Instant::now();
        self.rebuild();
    }

    /// 重新过滤/排序，并尽量保持之前选中的进程。
    pub fn rebuild(&mut self) {
        self.rows = procs::build_rows(
            &self.procs,
            &self.query,
            self.collector.my_uid,
            self.collector.self_pid,
        );
        let pos = self
            .selected_pid
            .and_then(|pid| self.rows.iter().position(|r| self.procs[r.idx].pid == pid));
        let sel = match (pos, self.table.selected()) {
            (Some(p), _) => Some(p),
            _ if self.rows.is_empty() => None,
            (None, Some(old)) => Some(old.min(self.rows.len() - 1)),
            (None, None) => Some(0),
        };
        self.table.select(sel);
        self.selected_pid = self.selected().map(|p| p.pid);
    }

    fn select(&mut self, i: usize) {
        if self.rows.is_empty() {
            self.table.select(None);
            self.selected_pid = None;
            return;
        }
        let i = i.min(self.rows.len() - 1);
        self.table.select(Some(i));
        self.selected_pid = Some(self.procs[self.rows[i].idx].pid);
    }

    fn move_by(&mut self, delta: isize) {
        let cur = self.table.selected().unwrap_or(0) as isize;
        self.select((cur + delta).max(0) as usize);
    }

    pub fn flash(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), Instant::now()));
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        self.refresh();
        while !self.quit {
            terminal.draw(|f| ui::draw(f, &mut self))?;
            let timeout = self.interval.saturating_sub(self.last_refresh.elapsed());
            if event::poll(timeout)? {
                match event::read()? {
                    Event::Key(k) if k.kind != KeyEventKind::Release => self.on_key(k),
                    _ => {}
                }
            }
            if !self.paused && self.last_refresh.elapsed() >= self.interval {
                self.refresh();
            }
            if self
                .message
                .as_ref()
                .is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(4))
            {
                self.message = None;
            }
        }
        Ok(())
    }

    fn on_key(&mut self, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        match self.mode.clone() {
            Mode::Search => self.on_search_key(k),
            Mode::ConfirmKill { pid, name, force } => {
                if matches!(
                    k.code,
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter
                ) {
                    self.kill(pid, &name, force);
                }
                self.mode = Mode::Normal;
            }
            Mode::Help => self.mode = Mode::Normal,
            Mode::Normal => self.on_normal_key(k),
        }
    }

    fn on_search_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Enter => self.mode = Mode::Normal,
            KeyCode::Esc => {
                self.query.filter.clear();
                self.mode = Mode::Normal;
                self.rebuild();
            }
            KeyCode::Backspace => {
                self.query.filter.pop();
                self.rebuild();
            }
            KeyCode::Up => self.move_by(-1),
            KeyCode::Down => self.move_by(1),
            KeyCode::Char(c) => {
                self.query.filter.push(c);
                self.rebuild();
            }
            _ => {}
        }
    }

    fn on_normal_key(&mut self, k: KeyEvent) {
        let page = 10;
        match k.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc => {
                if !self.query.filter.is_empty() {
                    self.query.filter.clear();
                    self.rebuild();
                } else {
                    self.quit = true;
                }
            }
            KeyCode::Char('?') | KeyCode::Char('h') | KeyCode::F(1) => self.mode = Mode::Help,
            KeyCode::Up | KeyCode::Char('k') => self.move_by(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_by(1),
            KeyCode::PageUp => self.move_by(-page),
            KeyCode::PageDown => self.move_by(page),
            KeyCode::Home | KeyCode::Char('g') => self.select(0),
            KeyCode::End | KeyCode::Char('G') => self.select(usize::MAX),
            KeyCode::Char('/') => self.mode = Mode::Search,
            KeyCode::Tab | KeyCode::Char('v') => {
                self.query.view = self.query.view.next();
                self.rebuild();
            }
            KeyCode::Char('1') => self.set_view(procs::View::Cli),
            KeyCode::Char('2') => self.set_view(procs::View::Bg),
            KeyCode::Char('3') => self.set_view(procs::View::All),
            KeyCode::Char('u') => {
                self.query.only_mine = !self.query.only_mine;
                self.rebuild();
            }
            KeyCode::Char('t') => {
                self.query.tree = !self.query.tree;
                self.rebuild();
            }
            KeyCode::Char('s') => {
                self.query.sort = self.query.sort.next();
                self.query.reverse = false;
                self.rebuild();
            }
            KeyCode::Char('r') => {
                self.query.reverse = !self.query.reverse;
                self.rebuild();
            }
            KeyCode::Enter | KeyCode::Char('d') => self.show_detail = !self.show_detail,
            KeyCode::Char(' ') | KeyCode::Char('p') => {
                self.paused = !self.paused;
                self.flash(if self.paused {
                    "已暂停自动刷新"
                } else {
                    "已恢复自动刷新"
                });
            }
            KeyCode::Char('R') | KeyCode::F(5) => self.refresh(),
            KeyCode::Char('x') | KeyCode::Char('X') => {
                if let Some(p) = self.selected() {
                    self.mode = Mode::ConfirmKill {
                        pid: p.pid,
                        name: p.name.clone(),
                        force: k.code == KeyCode::Char('X'),
                    };
                }
            }
            KeyCode::Char('o') => self.open_cwd(),
            KeyCode::Char('c') => self.copy_cwd(),
            _ => {}
        }
    }

    fn set_view(&mut self, v: procs::View) {
        self.query.view = v;
        self.rebuild();
    }

    fn kill(&mut self, pid: u32, name: &str, force: bool) {
        let (sig, sig_name) = if force {
            (libc::SIGKILL, "SIGKILL")
        } else {
            (libc::SIGTERM, "SIGTERM")
        };
        let ret = unsafe { libc::kill(pid as libc::pid_t, sig) };
        if ret == 0 {
            self.flash(format!("已向 {name} ({pid}) 发送 {sig_name}"));
            self.refresh();
        } else {
            let err = std::io::Error::last_os_error();
            let hint = if err.raw_os_error() == Some(libc::EPERM) {
                "（没有权限，可以用 sudo 运行）"
            } else {
                ""
            };
            self.flash(format!("结束 {name} ({pid}) 失败：{err}{hint}"));
        }
    }

    fn selected_cwd(&mut self) -> Option<PathBuf> {
        let cwd = self.selected().and_then(|p| p.cwd.clone());
        if cwd.is_none() {
            self.flash("读取不到该进程的工作目录（可能需要 sudo）");
        }
        cwd
    }

    fn open_cwd(&mut self) {
        let Some(cwd) = self.selected_cwd() else {
            return;
        };
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        match std::process::Command::new(opener)
            .arg(&cwd)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(_) => self.flash(format!("已打开 {}", cwd.display())),
            Err(e) => self.flash(format!("打开失败：{e}")),
        }
    }

    fn copy_cwd(&mut self) {
        let Some(cwd) = self.selected_cwd() else {
            return;
        };
        let text = cwd.to_string_lossy().into_owned();
        match copy_to_clipboard(&text) {
            Ok(()) => self.flash(format!("已复制：{text}")),
            Err(e) => self.flash(format!("复制失败：{e}")),
        }
    }
}

fn copy_to_clipboard(text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = if cfg!(target_os = "macos") {
        Command::new("pbcopy")
    } else {
        let mut c = Command::new("xclip");
        c.args(["-selection", "clipboard"]);
        c
    }
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()?;
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())?;
    child.wait()?;
    Ok(())
}
