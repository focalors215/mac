//! 桌面窗口界面。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Button, Color32, FontId, Id, Key, Label, Layout, Modal, RichText, Sense, TextEdit,
    TextStyle, Ui,
};
use egui_extras::{Column, TableBuilder};

use crate::actions;
use crate::fmt;
use crate::procs::{self, Collector, Kind, ProcInfo, Query, Row, SortKey, View};
use crate::sampler::{Cmd, Sampler, Snapshot};

const INTERVALS: [f32; 5] = [1.0, 2.0, 3.0, 5.0, 10.0];

/// 界面里产生的操作，渲染完一帧后统一处理（避免借用冲突）。
enum Action {
    Select(u32),
    /// 选中某个进程；如果它不在当前视图中，切换到“全部”视图
    Jump(u32),
    Sort(SortKey),
    OpenDir(PathBuf),
    OpenTerminal(PathBuf),
    Reveal(PathBuf),
    Copy(String, &'static str),
    AskKill {
        pid: u32,
        name: String,
        force: bool,
    },
}

struct KillRequest {
    pid: u32,
    name: String,
    force: bool,
}

struct Toast {
    text: String,
    error: bool,
    at: Instant,
}

pub struct MacpsApp {
    sampler: Sampler,
    procs: Vec<ProcInfo>,
    by_pid: HashMap<u32, usize>,
    children: HashMap<u32, Vec<u32>>,
    rows: Vec<Row>,
    counts: [usize; 3],
    query: Query,
    selected: Option<u32>,
    total_memory: u64,
    last_update: Option<Instant>,
    paused: bool,
    interval: f32,
    confirm: Option<KillRequest>,
    toast: Option<Toast>,
    scroll_to_selected: bool,
    focus_search: bool,
    search_has_focus: bool,
}

impl MacpsApp {
    pub fn new(cc: &eframe::CreationContext<'_>, collector: Collector) -> Self {
        let interval = 2.0;
        let sampler = Sampler::start(
            collector,
            cc.egui_ctx.clone(),
            Duration::from_secs_f32(interval),
        );
        Self {
            sampler,
            procs: Vec::new(),
            by_pid: HashMap::new(),
            children: HashMap::new(),
            rows: Vec::new(),
            counts: [0; 3],
            query: Query {
                view: View::Cli,
                only_mine: false,
                filter: String::new(),
                sort: SortKey::Cpu,
                reverse: false,
                tree: false,
            },
            selected: None,
            total_memory: 0,
            last_update: None,
            paused: false,
            interval,
            confirm: None,
            toast: None,
            scroll_to_selected: false,
            focus_search: false,
            search_has_focus: false,
        }
    }

    fn apply_snapshot(&mut self, snap: Snapshot) {
        self.procs = snap.procs;
        self.total_memory = snap.total_memory;
        self.last_update = Some(snap.taken_at);
        self.by_pid = self
            .procs
            .iter()
            .enumerate()
            .map(|(i, p)| (p.pid, i))
            .collect();
        self.children.clear();
        for p in &self.procs {
            if let Some(pp) = p.ppid {
                self.children.entry(pp).or_default().push(p.pid);
            }
        }
        for kids in self.children.values_mut() {
            kids.sort_unstable();
        }
        self.rebuild();
    }

    fn rebuild(&mut self) {
        let (uid, me) = (self.sampler.my_uid, self.sampler.self_pid);
        self.rows = procs::build_rows(&self.procs, &self.query, uid, me);
        for (i, v) in View::ALL.iter().enumerate() {
            let q = Query {
                view: *v,
                ..self.query.clone()
            };
            self.counts[i] = self
                .procs
                .iter()
                .filter(|p| procs::matches(p, &q, uid, me))
                .count();
        }
    }

    fn proc(&self, pid: u32) -> Option<&ProcInfo> {
        self.by_pid.get(&pid).map(|&i| &self.procs[i])
    }

    fn selected_row(&self) -> Option<usize> {
        let pid = self.selected?;
        self.rows.iter().position(|r| self.procs[r.idx].pid == pid)
    }

    fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            error,
            at: Instant::now(),
        });
    }

    fn report(&mut self, r: Result<(), String>, ok: &str) {
        match r {
            Ok(()) => self.toast(ok, false),
            Err(e) => self.toast(e, true),
        }
    }

    fn handle(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Select(pid) => self.selected = Some(pid),
            Action::Jump(pid) => {
                self.selected = Some(pid);
                if self.selected_row().is_none() {
                    self.query.view = View::All;
                    self.query.only_mine = false;
                    self.query.filter.clear();
                    self.rebuild();
                }
                self.scroll_to_selected = true;
            }
            Action::Sort(key) => {
                if self.query.sort == key {
                    self.query.reverse = !self.query.reverse;
                } else {
                    self.query.sort = key;
                    self.query.reverse = false;
                }
                self.rebuild();
            }
            Action::OpenDir(d) => {
                let r = actions::open_in_finder(&d);
                self.report(r, "已在访达中打开");
            }
            Action::OpenTerminal(d) => {
                let r = actions::open_in_terminal(&d);
                self.report(r, "已在终端中打开");
            }
            Action::Reveal(f) => {
                let r = actions::reveal_in_finder(&f);
                self.report(r, "已在访达中显示");
            }
            Action::Copy(text, what) => {
                ctx.copy_text(text);
                self.toast(format!("已复制{what}"), false);
            }
            Action::AskKill { pid, name, force } => {
                self.confirm = Some(KillRequest { pid, name, force });
            }
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        use egui::Modifiers;
        // consume_key 按每个按键事件自带的修饰键判断，比读取当前修饰键状态更可靠
        let (up, down, find, refresh, del, esc) = ctx.input_mut(|i| {
            (
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.consume_key(Modifiers::COMMAND, Key::F),
                i.consume_key(Modifiers::COMMAND, Key::R),
                i.key_pressed(Key::Delete) || i.consume_key(Modifiers::COMMAND, Key::Backspace),
                i.key_pressed(Key::Escape),
            )
        });
        if find {
            self.focus_search = true;
        }
        if refresh {
            self.sampler.send(Cmd::RefreshNow);
        }
        if esc && !self.query.filter.is_empty() {
            self.query.filter.clear();
            self.rebuild();
        }
        if (up || down) && !self.rows.is_empty() {
            let cur = self.selected_row();
            let next = match (cur, up) {
                (None, _) => 0,
                (Some(i), true) => i.saturating_sub(1),
                (Some(i), false) => (i + 1).min(self.rows.len() - 1),
            };
            self.selected = Some(self.procs[self.rows[next].idx].pid);
            self.scroll_to_selected = true;
        }
        if del
            && !self.search_has_focus
            && let Some(p) = self.selected.and_then(|pid| self.proc(pid))
        {
            self.confirm = Some(KillRequest {
                pid: p.pid,
                name: p.name.clone(),
                force: false,
            });
        }
    }

    // ---------------------------------------------------------------- 工具栏

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let mut changed = false;
            for (i, v) in View::ALL.iter().enumerate() {
                let text = format!("{}  {}", v.label(), self.counts[i]);
                changed |= ui
                    .selectable_value(&mut self.query.view, *v, text)
                    .on_hover_text(view_hint(*v))
                    .changed();
            }
            ui.separator();

            let search = ui.add(
                TextEdit::singleline(&mut self.query.filter)
                    .hint_text("搜索 名称 / 命令 / 目录 / PID   ⌘F")
                    .desired_width(260.0),
            );
            if self.focus_search {
                search.request_focus();
                self.focus_search = false;
            }
            self.search_has_focus = search.has_focus();
            changed |= search.changed();
            if !self.query.filter.is_empty()
                && ui.small_button("✕").on_hover_text("清除搜索").clicked()
            {
                self.query.filter.clear();
                changed = true;
            }
            ui.separator();
            changed |= ui
                .checkbox(&mut self.query.only_mine, "仅我的")
                .on_hover_text("只显示当前用户的进程")
                .changed();
            changed |= ui
                .checkbox(&mut self.query.tree, "树形")
                .on_hover_text("按父子关系缩进显示")
                .changed();
            if changed {
                self.rebuild();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("刷新").on_hover_text("立即刷新  ⌘R").clicked() {
                    self.sampler.send(Cmd::RefreshNow);
                }
                let label = if self.paused { "继续" } else { "暂停" };
                if ui
                    .button(label)
                    .on_hover_text("暂停/继续自动刷新")
                    .clicked()
                {
                    self.paused = !self.paused;
                    self.sampler.send(Cmd::SetPaused(self.paused));
                }
                let before = self.interval;
                egui::ComboBox::from_id_salt("interval")
                    .width(64.0)
                    .selected_text(format!("{} 秒", self.interval))
                    .show_ui(ui, |ui| {
                        for s in INTERVALS {
                            ui.selectable_value(&mut self.interval, s, format!("{s} 秒"));
                        }
                    });
                if self.interval != before {
                    self.sampler
                        .send(Cmd::SetInterval(Duration::from_secs_f32(self.interval)));
                }
                ui.label(RichText::new("刷新间隔").weak());
            });
        });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let arrow = if self.query.sort.descending_by_default() != self.query.reverse {
                "↓"
            } else {
                "↑"
            };
            ui.label(
                RichText::new(format!(
                    "显示 {} / 共 {} 个进程    排序：{} {}",
                    self.rows.len(),
                    self.procs.len(),
                    self.query.sort.label(),
                    arrow
                ))
                .weak(),
            );
            if let Some(t) = &self.toast {
                ui.separator();
                let color = if t.error {
                    ui.visuals().error_fg_color
                } else {
                    Color32::from_rgb(60, 170, 90)
                };
                ui.label(RichText::new(&t.text).color(color));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.paused {
                    ui.label(RichText::new("已暂停").color(ui.visuals().warn_fg_color));
                } else if let Some(t) = self.last_update {
                    ui.label(
                        RichText::new(format!("{:.0} 秒前更新", t.elapsed().as_secs_f32())).weak(),
                    );
                }
                if unsafe { libc::geteuid() } != 0 {
                    ui.label(
                        RichText::new("部分进程的目录需要 root 权限才能查看")
                            .weak()
                            .small(),
                    );
                }
            });
        });
    }

    // ---------------------------------------------------------------- 进程表

    fn table(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        if self.last_update.is_none() {
            ui.centered_and_justified(|ui| ui.spinner());
            return;
        }
        if self.rows.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(if self.query.filter.is_empty() {
                        "没有符合条件的进程"
                    } else {
                        "没有匹配搜索条件的进程"
                    })
                    .weak()
                    .size(16.0),
                );
            });
            return;
        }

        ui.style_mut().interaction.selectable_labels = false;
        let row_h = ui.text_style_height(&TextStyle::Body) + 6.0;
        let mono = FontId::monospace(ui.text_style_height(&TextStyle::Body) - 1.0);
        let weak = ui.visuals().weak_text_color();
        let gui_color = if ui.visuals().dark_mode {
            Color32::from_rgb(120, 170, 255)
        } else {
            Color32::from_rgb(40, 90, 200)
        };
        let dir_color = if ui.visuals().dark_mode {
            Color32::from_rgb(120, 210, 140)
        } else {
            Color32::from_rgb(20, 120, 50)
        };
        let bg_color = Color32::from_rgb(170, 110, 220);

        let mut builder = TableBuilder::new(ui)
            .id_salt(("table", self.query.tree))
            .striped(true)
            .resizable(true)
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::initial(56.0).at_least(40.0))
            .column(
                Column::initial(if self.query.tree { 220.0 } else { 140.0 })
                    .at_least(60.0)
                    .clip(true),
            )
            .column(Column::initial(64.0).at_least(40.0).clip(true))
            .column(Column::initial(54.0).at_least(40.0))
            .column(Column::initial(66.0).at_least(50.0))
            .column(Column::initial(76.0).at_least(50.0))
            .column(Column::initial(58.0).at_least(40.0).clip(true))
            .column(Column::initial(230.0).at_least(80.0).clip(true))
            .column(Column::remainder().at_least(160.0).clip(true));
        if self.scroll_to_selected {
            if let Some(i) = self.selected_row() {
                builder = builder.scroll_to_row(i, None);
            }
            self.scroll_to_selected = false;
        }

        let q = &self.query;
        let header = |ui: &mut Ui,
                      title: &str,
                      key: Option<SortKey>,
                      right: bool,
                      actions: &mut Vec<Action>| {
            let mut text = RichText::new(title).strong();
            if let Some(k) = key
                && q.sort == k
            {
                let down = k.descending_by_default() != q.reverse;
                text = RichText::new(format!("{title} {}", if down { "↓" } else { "↑" })).strong();
            }
            let layout = if right {
                Layout::right_to_left(Align::Center)
            } else {
                Layout::left_to_right(Align::Center)
            };
            ui.with_layout(layout, |ui| {
                let resp = ui.add(Button::new(text).frame(false));
                if let Some(k) = key
                    && resp.on_hover_text("点击排序").clicked()
                {
                    actions.push(Action::Sort(k));
                }
            });
        };

        builder
            .header(row_h + 2.0, |mut h| {
                h.col(|ui| header(ui, "PID", Some(SortKey::Pid), true, actions));
                h.col(|ui| header(ui, "名称", Some(SortKey::Name), false, actions));
                h.col(|ui| header(ui, "用户", None, false, actions));
                h.col(|ui| header(ui, "CPU%", Some(SortKey::Cpu), true, actions));
                h.col(|ui| header(ui, "内存", Some(SortKey::Mem), true, actions));
                h.col(|ui| header(ui, "运行时长", Some(SortKey::Time), true, actions));
                h.col(|ui| header(ui, "终端", None, false, actions));
                h.col(|ui| header(ui, "工作目录", Some(SortKey::Dir), false, actions));
                h.col(|ui| header(ui, "命令", None, false, actions));
            })
            .body(|body| {
                body.rows(row_h, self.rows.len(), |mut row| {
                    let r = &self.rows[row.index()];
                    let p = &self.procs[r.idx];
                    row.set_selected(self.selected == Some(p.pid));
                    let base = match p.kind {
                        Kind::Cli => None,
                        Kind::Gui => Some(gui_color),
                        Kind::System => Some(weak),
                    };
                    let colored = |t: RichText| match base {
                        Some(c) => t.color(c),
                        None => t,
                    };
                    let right = |ui: &mut Ui, t: RichText| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(t));
                    };

                    row.col(|ui| right(ui, colored(RichText::new(p.pid.to_string()))));
                    row.col(|ui| {
                        if r.depth > 0 {
                            ui.add_space(r.depth as f32 * 14.0 - 10.0);
                            ui.label(RichText::new("└").color(weak));
                        }
                        let mut name = RichText::new(&p.name);
                        if p.kind == Kind::Cli {
                            name = name.strong();
                        }
                        ui.add(Label::new(colored(name)).truncate());
                    });
                    row.col(|ui| {
                        ui.add(Label::new(colored(RichText::new(&p.user))).truncate());
                    });
                    row.col(|ui| {
                        let t = RichText::new(format!("{:.1}", p.cpu));
                        let t = if p.cpu >= 50.0 {
                            t.color(Color32::from_rgb(230, 70, 60)).strong()
                        } else if p.cpu >= 10.0 {
                            t.color(Color32::from_rgb(230, 150, 30))
                        } else {
                            colored(t)
                        };
                        right(ui, t);
                    });
                    row.col(|ui| right(ui, colored(RichText::new(fmt::mem(p.mem)))));
                    row.col(|ui| right(ui, colored(RichText::new(fmt::duration(p.run_time)))));
                    row.col(|ui| {
                        match &p.tty {
                            Some(t) => ui.label(colored(RichText::new(t))),
                            None => ui.label(RichText::new("后台").color(bg_color)),
                        };
                    });
                    row.col(|ui| match &p.cwd {
                        Some(c) => {
                            let full = fmt::path(c);
                            let w = ui.available_width();
                            let shown = truncate_left(ui, &full, &mono, w);
                            let resp =
                                ui.label(RichText::new(shown).font(mono.clone()).color(dir_color));
                            if full.len() > 1 {
                                resp.on_hover_text(c.display().to_string());
                            }
                        }
                        None => {
                            ui.label(RichText::new("—").color(weak))
                                .on_hover_text("读取不到（其他用户的进程需要 root 权限）");
                        }
                    });
                    row.col(|ui| {
                        ui.add(
                            Label::new(colored(RichText::new(p.display_cmd()).font(mono.clone())))
                                .truncate(),
                        );
                    });

                    let resp = row.response();
                    if resp.clicked() || resp.secondary_clicked() {
                        actions.push(Action::Select(p.pid));
                    }
                    if resp.double_clicked()
                        && let Some(c) = &p.cwd
                    {
                        actions.push(Action::OpenDir(c.clone()));
                    }
                    resp.context_menu(|ui| context_menu(ui, p, actions));
                });
            });
    }

    // ---------------------------------------------------------------- 详情面板

    fn details(&self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let Some(p) = self.selected.and_then(|pid| self.proc(pid)) else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("选择一个进程查看详情").weak());
            });
            return;
        };
        let mono = TextStyle::Monospace;
        let dir_color = if ui.visuals().dark_mode {
            Color32::from_rgb(120, 210, 140)
        } else {
            Color32::from_rgb(20, 120, 50)
        };

        ui.add_space(6.0);
        ui.add(Label::new(RichText::new(&p.name).heading().strong()).wrap());
        ui.horizontal_wrapped(|ui| {
            badge(ui, &format!("PID {}", p.pid), None);
            badge(ui, p.kind.label(), None);
            match &p.tty {
                Some(t) => badge(ui, &format!("终端 {t}"), None),
                None => badge(ui, "后台运行", Some(Color32::from_rgb(170, 110, 220))),
            }
            badge(ui, &p.user, None);
        });
        ui.add_space(4.0);

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            section(ui, "工作目录");
            match &p.cwd {
                Some(c) => {
                    ui.add(Label::new(RichText::new(c.display().to_string()).text_style(mono.clone()).color(dir_color)).wrap().selectable(true));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("在访达中打开").clicked() {
                            actions.push(Action::OpenDir(c.clone()));
                        }
                        if ui.button("在终端中打开").clicked() {
                            actions.push(Action::OpenTerminal(c.clone()));
                        }
                        if ui.button("复制路径").clicked() {
                            actions.push(Action::Copy(c.display().to_string(), "目录"));
                        }
                    });
                }
                None => {
                    ui.label(RichText::new("读取不到。macOS 只允许读取自己进程的工作目录，其他用户（包括 root）的进程需要以 root 身份运行本程序。").weak());
                }
            }

            section(ui, "命令行");
            // 命令行可能非常长，限制高度，在框内滚动
            egui::Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .corner_radius(4.0)
                .inner_margin(6)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("cmd")
                        .max_height(120.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.add(
                                Label::new(RichText::new(p.display_cmd()).text_style(mono.clone()))
                                    .wrap()
                                    .selectable(true),
                            );
                        });
                });
            if ui.button("复制命令").clicked() {
                actions.push(Action::Copy(p.display_cmd().to_string(), "命令"));
            }

            if let Some(exe) = &p.exe {
                section(ui, "可执行文件");
                ui.add(Label::new(RichText::new(exe.display().to_string()).text_style(mono.clone())).wrap().selectable(true));
                if ui.button("在访达中显示").clicked() {
                    actions.push(Action::Reveal(exe.clone()));
                }
            }

            section(ui, "信息");
            egui::Grid::new("info").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                let mut kv = |k: &str, v: String| {
                    ui.label(RichText::new(k).weak());
                    ui.label(v);
                    ui.end_row();
                };
                kv("状态", p.status.clone());
                kv("CPU", format!("{:.1}%", p.cpu));
                kv(
                    "内存",
                    format!(
                        "{}（{:.1}%）",
                        fmt::mem(p.mem),
                        p.mem as f64 * 100.0 / self.total_memory.max(1) as f64
                    ),
                );
                kv("启动时间", fmt::local_time(p.start_time));
                kv("已运行", fmt::duration(p.run_time));
                kv("父进程", p.ppid.map(|x| x.to_string()).unwrap_or_else(|| "—".into()));
                kv("用户 ID", p.uid.map(|x| x.to_string()).unwrap_or_else(|| "—".into()));
            });

            section(ui, "进程链");
            let chain = self.ancestors(p);
            for (depth, pid) in chain.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_space(depth as f32 * 12.0);
                    let this = *pid == p.pid;
                    let label = match self.proc(*pid) {
                        Some(x) => format!("{} ({})", x.name, x.pid),
                        None => format!("? ({pid})"),
                    };
                    if depth > 0 {
                        ui.label(RichText::new("└").weak());
                    }
                    if this {
                        ui.label(RichText::new(label).strong());
                    } else if ui.link(label).on_hover_text("跳转到这个进程").clicked() {
                        actions.push(Action::Jump(*pid));
                    }
                });
            }

            if let Some(kids) = self.children.get(&p.pid) {
                section(ui, &format!("子进程（{}）", kids.len()));
                for k in kids.iter().take(50) {
                    if let Some(c) = self.proc(*k) {
                        let text = match &c.cwd {
                            Some(d) => format!("{} ({})  {}", c.name, c.pid, fmt::path(d)),
                            None => format!("{} ({})", c.name, c.pid),
                        };
                        if ui.link(text).clicked() {
                            actions.push(Action::Jump(c.pid));
                        }
                    }
                }
            }

            ui.add_space(12.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("结束进程").on_hover_text("发送 SIGTERM，让进程正常退出  ⌦").clicked() {
                    actions.push(Action::AskKill { pid: p.pid, name: p.name.clone(), force: false });
                }
                let force = Button::new(RichText::new("强制结束").color(Color32::WHITE))
                    .fill(Color32::from_rgb(200, 60, 50));
                if ui.add(force).on_hover_text("发送 SIGKILL，立即杀死进程").clicked() {
                    actions.push(Action::AskKill { pid: p.pid, name: p.name.clone(), force: true });
                }
            });
            ui.add_space(8.0);
        });
    }

    fn ancestors(&self, p: &ProcInfo) -> Vec<u32> {
        let mut chain = vec![p.pid];
        let mut cur = p.ppid;
        while let Some(pid) = cur {
            if chain.len() > 32 || chain.contains(&pid) || pid == 0 {
                break;
            }
            chain.push(pid);
            cur = self.proc(pid).and_then(|x| x.ppid);
        }
        chain.reverse();
        chain
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(req) = &self.confirm else { return };
        let (pid, name, force) = (req.pid, req.name.clone(), req.force);
        let mut close = false;
        let mut confirmed = false;
        let resp = Modal::new(Id::unique("confirm-kill")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.heading(if force {
                "强制结束进程？"
            } else {
                "结束进程？"
            });
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{name}（PID {pid}）")).strong());
            if let Some(p) = self.proc(pid)
                && let Some(c) = &p.cwd
            {
                ui.label(RichText::new(fmt::path(c)).weak());
            }
            ui.add_space(6.0);
            ui.label(if force {
                "将发送 SIGKILL：进程会被立即终止，没有机会保存数据或清理。"
            } else {
                "将发送 SIGTERM：请求进程正常退出。"
            });
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = if force { "强制结束" } else { "结束" };
                let btn = Button::new(RichText::new(text).color(Color32::WHITE))
                    .fill(Color32::from_rgb(200, 60, 50));
                if ui.add(btn).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                    confirmed = true;
                }
                if ui.button("取消").clicked() {
                    close = true;
                }
            });
        });
        if confirmed {
            match actions::kill(pid, force) {
                Ok(()) => {
                    let sig = if force { "SIGKILL" } else { "SIGTERM" };
                    self.toast(format!("已向 {name}（{pid}）发送 {sig}"), false);
                    self.sampler.send(Cmd::RefreshNow);
                }
                Err(e) => self.toast(format!("结束 {name}（{pid}）失败：{e}"), true),
            }
            close = true;
        }
        if close || resp.should_close() {
            self.confirm = None;
        }
    }
}

impl eframe::App for MacpsApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(s) = self.sampler.take() {
            self.apply_snapshot(s);
        }
        self.handle_keys(&ctx);
        if self
            .toast
            .as_ref()
            .is_some_and(|t| t.at.elapsed() > Duration::from_secs(4))
        {
            self.toast = None;
        }
        if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        // 让“x 秒前更新”保持走动
        ctx.request_repaint_after(Duration::from_secs(1));

        let mut actions = Vec::new();
        egui::Panel::top("toolbar")
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .inner_margin(egui::Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status")
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ui, |ui| self.status_bar(ui));
        egui::Panel::right("details")
            .resizable(true)
            .default_size(340.0)
            .min_size(260.0)
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| self.details(ui, &mut actions));
        egui::CentralPanel::default().show(ui, |ui| self.table(ui, &mut actions));

        for a in actions {
            self.handle(&ctx, a);
        }
        self.confirm_dialog(&ctx);
    }
}

// ---------------------------------------------------------------- 小组件

fn view_hint(v: View) -> &'static str {
    match v {
        View::Cli => "命令行程序（排除 App 和系统守护进程）",
        View::Bg => "没有控制终端的命令行程序：关掉终端也还在运行的那些",
        View::All => "所有进程（蓝色 = App，灰色 = 系统进程）",
    }
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).strong().size(13.0));
    ui.add_space(2.0);
}

fn badge(ui: &mut Ui, text: &str, color: Option<Color32>) {
    let fill = color.unwrap_or(ui.visuals().faint_bg_color);
    let fg = if color.is_some() {
        Color32::WHITE
    } else {
        ui.visuals().text_color()
    };
    egui::Frame::new()
        .fill(fill)
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .show(ui, |ui| ui.label(RichText::new(text).color(fg).small()));
}

fn context_menu(ui: &mut Ui, p: &ProcInfo, actions: &mut Vec<Action>) {
    ui.label(RichText::new(format!("{}（{}）", p.name, p.pid)).strong());
    ui.separator();
    if let Some(c) = &p.cwd {
        if ui.button("在访达中打开工作目录").clicked() {
            actions.push(Action::OpenDir(c.clone()));
            ui.close();
        }
        if ui.button("在终端中打开工作目录").clicked() {
            actions.push(Action::OpenTerminal(c.clone()));
            ui.close();
        }
        if ui.button("复制工作目录").clicked() {
            actions.push(Action::Copy(c.display().to_string(), "目录"));
            ui.close();
        }
    }
    if ui.button("复制命令").clicked() {
        actions.push(Action::Copy(p.display_cmd().to_string(), "命令"));
        ui.close();
    }
    if ui.button("复制 PID").clicked() {
        actions.push(Action::Copy(p.pid.to_string(), " PID"));
        ui.close();
    }
    ui.separator();
    if ui.button("结束进程").clicked() {
        actions.push(Action::AskKill {
            pid: p.pid,
            name: p.name.clone(),
            force: false,
        });
        ui.close();
    }
    if ui
        .button(RichText::new("强制结束").color(Color32::from_rgb(220, 70, 60)))
        .clicked()
    {
        actions.push(Action::AskKill {
            pid: p.pid,
            name: p.name.clone(),
            force: true,
        });
        ui.close();
    }
}

/// 从左边截断文本以适应宽度（路径的末尾通常更有用）。
fn truncate_left(ui: &Ui, text: &str, font: &FontId, max_w: f32) -> String {
    let width = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width(text) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let candidate = |start: usize| -> String {
        std::iter::once('…')
            .chain(chars[start..].iter().copied())
            .collect()
    };
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if width(&candidate(mid)) <= max_w {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    candidate(lo)
}
