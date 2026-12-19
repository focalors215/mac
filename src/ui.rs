//! 界面渲染。

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Cell, Clear, Paragraph, Row, Table, Wrap};

use unicode_width::UnicodeWidthStr;

use crate::app::{App, Mode};
use crate::fmt;
use crate::procs::{Kind, ProcInfo, View};

const ACCENT: Color = Color::Cyan;
const DIM: Style = Style::new().fg(Color::DarkGray);

pub fn draw(f: &mut Frame, app: &mut App) {
    let detail_h = if app.show_detail { 9 } else { 0 };
    let [header, search, body, detail, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(detail_h),
        Constraint::Length(1),
    ])
    .areas(f.area());

    draw_header(f, app, header);
    draw_search(f, app, search);
    draw_table(f, app, body);
    if app.show_detail {
        draw_detail(f, app, detail);
    }
    draw_footer(f, app, footer);

    match &app.mode {
        Mode::ConfirmKill { pid, name, force } => draw_confirm(f, *pid, name, *force),
        Mode::Help => draw_help(f),
        _ => {}
    }
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let q = &app.query;
    let mut spans = vec![
        Span::styled(" macps ", Style::new().bold().black().bg(ACCENT)),
        " ".into(),
    ];
    for (i, v) in View::ALL.iter().enumerate() {
        let label = format!(" {} {} ", i + 1, v.label());
        if *v == q.view {
            spans.push(Span::styled(
                label,
                Style::new().bold().fg(Color::Black).bg(Color::White),
            ));
        } else {
            spans.push(Span::styled(label, DIM));
        }
    }
    spans.push(Span::styled("  │ ", DIM));
    let flag = |on: bool, s: &'static str| {
        if on {
            Span::styled(s, Style::new().fg(Color::Green).bold())
        } else {
            Span::styled(s, DIM)
        }
    };
    spans.push(flag(q.only_mine, "仅我的"));
    spans.push(" ".into());
    spans.push(flag(q.tree, "树形"));
    spans.push(Span::styled(" │ 排序 ", DIM));
    let arrow = if q.sort.descending_by_default() != q.reverse {
        "↓"
    } else {
        "↑"
    };
    spans.push(Span::styled(
        format!("{}{}", q.sort.label(), arrow),
        Style::new().fg(ACCENT),
    ));
    spans.push(Span::styled(
        format!(" │ {}/{} 个进程", app.rows.len(), app.procs.len()),
        DIM,
    ));
    if app.paused {
        spans.push(Span::styled(
            "  ⏸ 已暂停",
            Style::new().fg(Color::Yellow).bold(),
        ));
    }
    f.render_widget(Line::from(spans), area);
}

fn draw_search(f: &mut Frame, app: &App, area: Rect) {
    let searching = app.mode == Mode::Search;
    let mut spans = Vec::new();
    if searching || !app.query.filter.is_empty() {
        spans.push(Span::styled(
            " 搜索: ",
            Style::new().fg(Color::Yellow).bold(),
        ));
        spans.push(Span::raw(app.query.filter.clone()));
        if searching {
            spans.push(Span::styled("▏", Style::new().fg(Color::Yellow)));
            spans.push(Span::styled(
                "  (匹配名称/命令/目录/PID，回车确认，Esc 清除)",
                DIM,
            ));
        }
        spans.push(Span::raw("   "));
    }
    if let Some((msg, _)) = &app.message {
        spans.push(Span::styled(
            format!(" {msg}"),
            Style::new().fg(Color::Green),
        ));
    } else if spans.is_empty() {
        spans.push(Span::styled(
            " 按 / 搜索，Tab 切换视图，t 树形，Enter 详情，x 结束进程，? 帮助",
            DIM,
        ));
    }
    f.render_widget(Line::from(spans), area);
}

fn draw_table(f: &mut Frame, app: &mut App, area: Rect) {
    let q = &app.query;
    // 固定列宽
    const W_PID: u16 = 7;
    const W_USER: u16 = 10;
    const W_CPU: u16 = 6;
    const W_MEM: u16 = 7;
    const W_TIME: u16 = 9;
    const W_TTY: u16 = 8;
    let w_name: u16 = if q.tree { 30 } else { 18 };
    let highlight_w = 2;
    let spacing = 1;
    let n_cols = 9;
    let fixed = W_PID + W_USER + W_CPU + W_MEM + W_TIME + W_TTY + w_name;
    let inner = area
        .width
        .saturating_sub(2 + highlight_w + spacing * (n_cols - 1));
    let rest = inner.saturating_sub(fixed);
    let w_dir = (rest * 2 / 5).max(12).min(rest);
    let w_cmd = rest.saturating_sub(w_dir);

    let header = Row::new(
        [
            "PID",
            "用户",
            "CPU%",
            "内存",
            "运行时长",
            "TTY",
            "名称",
            "工作目录",
            "命令",
        ]
        .map(|h| Cell::from(h).style(Style::new().bold().fg(ACCENT))),
    )
    .bottom_margin(0);

    let rows = app.rows.iter().map(|r| {
        let p = &app.procs[r.idx];
        let cpu_style = if p.cpu >= 50.0 {
            Style::new().fg(Color::Red).bold()
        } else if p.cpu >= 10.0 {
            Style::new().fg(Color::Yellow)
        } else {
            Style::new()
        };
        let row_style = match p.kind {
            Kind::Cli => Style::new(),
            Kind::Gui => Style::new().fg(Color::Blue),
            Kind::System => DIM,
        };
        let tty = match &p.tty {
            Some(t) => Cell::from(fmt::truncate_right(t, W_TTY as usize)),
            None => Cell::from("后台").style(Style::new().fg(Color::Magenta)),
        };
        let cwd = match &p.cwd {
            Some(c) => Cell::from(fmt::truncate_left(&fmt::path(c), w_dir as usize))
                .style(Style::new().fg(Color::Green)),
            None => Cell::from("-").style(DIM),
        };
        let name = format!("{}{}", r.prefix, p.name);
        Row::new(vec![
            Cell::from(p.pid.to_string()),
            Cell::from(fmt::truncate_right(&p.user, W_USER as usize)),
            Cell::from(format!("{:.1}", p.cpu)).style(cpu_style),
            Cell::from(fmt::mem(p.mem)),
            Cell::from(fmt::duration(p.run_time)),
            tty,
            Cell::from(fmt::truncate_left(&name, w_name as usize)).style(Style::new().bold()),
            cwd,
            Cell::from(fmt::truncate_right(p.display_cmd(), w_cmd as usize)),
        ])
        .style(row_style)
    });

    let title = Line::from(vec![
        Span::raw(" 进程 "),
        Span::styled(
            format!("({}) ", app.query.view.label()),
            Style::new().fg(ACCENT),
        ),
    ]);
    let table = Table::new(
        rows,
        [
            Constraint::Length(W_PID),
            Constraint::Length(W_USER),
            Constraint::Length(W_CPU),
            Constraint::Length(W_MEM),
            Constraint::Length(W_TIME),
            Constraint::Length(W_TTY),
            Constraint::Length(w_name),
            Constraint::Length(w_dir),
            Constraint::Length(w_cmd),
        ],
    )
    .header(header)
    .column_spacing(spacing)
    .block(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .title(title),
    )
    .row_highlight_style(
        Style::new()
            .bg(Color::Rgb(40, 60, 90))
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("▶ ");

    f.render_stateful_widget(table, area, &mut app.table);

    if app.rows.is_empty() {
        let msg = if app.query.filter.is_empty() {
            "没有符合条件的进程"
        } else {
            "没有匹配搜索条件的进程（Esc 清除搜索）"
        };
        let r = Rect {
            y: area.y + 3,
            height: 1,
            ..area.inner(ratatui::layout::Margin::new(2, 0))
        };
        f.render_widget(Line::from(Span::styled(msg, DIM)).centered(), r);
    }
}

fn parent_chain(app: &App, p: &ProcInfo) -> String {
    let mut chain = vec![format!("{}({})", p.name, p.pid)];
    let mut cur = p.ppid;
    let mut guard = 0;
    while let Some(pid) = cur {
        guard += 1;
        if guard > 32 || pid == 0 {
            break;
        }
        match app.procs.iter().find(|x| x.pid == pid) {
            Some(pp) => {
                chain.push(format!("{}({})", pp.name, pp.pid));
                if pp.ppid == Some(pid) {
                    break;
                }
                cur = pp.ppid;
            }
            None => {
                chain.push(format!("?({pid})"));
                break;
            }
        }
    }
    chain.reverse();
    chain.join(" → ")
}

fn draw_detail(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(" 详情 ");
    let Some(p) = app.selected() else {
        f.render_widget(block, area);
        return;
    };
    let k = |s: &'static str| Span::styled(s, Style::new().fg(ACCENT).bold());
    let v = |s: String| Span::raw(s);
    let tty = match &p.tty {
        Some(t) => t.clone(),
        None => "无（后台运行）".into(),
    };
    let cwd = match &p.cwd {
        Some(c) => Span::styled(
            c.display().to_string(),
            Style::new().fg(Color::Green).bold(),
        ),
        None => Span::styled("读取不到（其他用户的进程需要 sudo）", DIM),
    };
    let exe = p
        .exe
        .as_ref()
        .map(|e| e.display().to_string())
        .unwrap_or_else(|| "-".into());
    let lines = vec![
        Line::from(vec![
            k("PID "),
            v(p.pid.to_string()),
            k("   PPID "),
            v(p.ppid.map(|x| x.to_string()).unwrap_or("-".into())),
            k("   用户 "),
            v(p.user.clone()),
            k("   状态 "),
            v(p.status.clone()),
            k("   终端 "),
            v(tty),
            k("   类别 "),
            v(p.kind.label().into()),
        ]),
        Line::from(vec![
            k("启动 "),
            v(fmt::local_time(p.start_time)),
            k("   已运行 "),
            v(fmt::duration(p.run_time)),
            k("   CPU "),
            v(format!("{:.1}%", p.cpu)),
            k("   内存 "),
            v(format!(
                "{} ({:.1}%)",
                fmt::mem(p.mem),
                p.mem as f64 * 100.0 / app.collector.total_memory().max(1) as f64
            )),
        ]),
        Line::from(vec![k("目录 "), cwd]),
        Line::from(vec![k("程序 "), v(exe)]),
        Line::from(vec![k("进程链 "), v(parent_chain(app, p))]),
        Line::from(vec![k("命令 "), v(p.display_cmd().to_string())]),
    ];
    f.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn draw_footer(f: &mut Frame, _app: &App, area: Rect) {
    let keys: &[(&str, &str)] = &[
        ("↑↓", "选择"),
        ("/", "搜索"),
        ("Tab", "视图"),
        ("u", "仅我的"),
        ("t", "树形"),
        ("s", "排序"),
        ("r", "反序"),
        ("Enter", "详情"),
        ("o", "打开目录"),
        ("c", "复制目录"),
        ("x/X", "结束/强杀"),
        ("?", "帮助"),
        ("q", "退出"),
    ];
    let mut spans = vec![Span::raw(" ")];
    for (key, desc) in keys {
        spans.push(Span::styled(*key, Style::new().fg(Color::Black).bg(ACCENT)));
        spans.push(Span::styled(format!(" {desc}  "), DIM));
    }
    f.render_widget(Line::from(spans), area);
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    }
}

fn draw_confirm(f: &mut Frame, pid: u32, name: &str, force: bool) {
    let area = centered(f.area(), 56, 7);
    f.render_widget(Clear, area);
    let (sig, color) = if force {
        ("SIGKILL（强制结束，进程无法清理）", Color::Red)
    } else {
        ("SIGTERM（正常结束）", Color::Yellow)
    };
    let text = vec![
        Line::from(vec![
            Span::raw("结束进程 "),
            Span::styled(format!("{name} ({pid})"), Style::new().bold()),
            Span::raw("？"),
        ]),
        Line::from(vec![
            Span::raw("信号："),
            Span::styled(sig, Style::new().fg(color)),
        ]),
        Line::raw(""),
        Line::from(Span::styled("y / Enter 确认    其他任意键取消", DIM)),
    ];
    f.render_widget(
        Paragraph::new(text).centered().block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(color))
                .title(" 确认 "),
        ),
        area,
    );
}

fn draw_help(f: &mut Frame) {
    let rows: &[(&str, &str)] = &[
        ("↑/↓ j/k", "上下移动"),
        ("PgUp/PgDn", "翻页"),
        ("g / G", "跳到开头 / 结尾"),
        ("/", "搜索（名称、命令、工作目录、PID）"),
        ("Esc", "清除搜索 / 退出"),
        ("Tab / v", "切换视图：命令行 → 后台命令行 → 全部"),
        ("1 2 3", "直接切换到对应视图"),
        ("u", "只看当前用户的进程"),
        ("t", "树形显示父子关系"),
        ("s / r", "切换排序列 / 反转顺序"),
        ("Enter / d", "显示/隐藏详情面板"),
        ("o", "在访达(Finder)中打开工作目录"),
        ("c", "复制工作目录到剪贴板"),
        ("x", "结束进程（SIGTERM）"),
        ("X", "强制结束进程（SIGKILL）"),
        ("空格 / p", "暂停/恢复自动刷新"),
        ("R / F5", "立即刷新"),
        ("q", "退出"),
    ];
    let mut lines: Vec<Line> = rows
        .iter()
        .map(|(k, d)| {
            Line::from(vec![
                Span::styled(
                    format!("{}{k}  ", " ".repeat(12usize.saturating_sub(k.width()))),
                    Style::new().fg(ACCENT).bold(),
                ),
                Span::raw(*d),
            ])
        })
        .collect();
    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(
        "  颜色：白=命令行  蓝=App  灰=系统   TTY 列“后台”=没有控制终端",
        DIM,
    )));
    lines.push(Line::from(Span::styled("  按任意键关闭", DIM)));
    let area = centered(f.area(), 66, lines.len() as u16 + 2);
    f.render_widget(Clear, area);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .title(" 帮助 "),
        ),
        area,
    );
}
