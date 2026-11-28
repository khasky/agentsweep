mod rules;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};
use rules::{Action, Ctx, Finding, Report, Risk};
use std::io;
use std::path::PathBuf;

enum Mode {
    Browse,
    Details,
    Confirm,
    Done(String),
}

struct App {
    home: PathBuf,
    keep_days: u64,
    findings: Vec<Finding>,
    selected: Vec<bool>,
    list: ListState,
    mode: Mode,
}

fn main() -> io::Result<()> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("cannot find the home folder (USERPROFILE / HOME)"))?;
    let mut app = App {
        home,
        keep_days: 1,
        findings: Vec::new(),
        selected: Vec::new(),
        list: ListState::default(),
        mode: Mode::Browse,
    };
    ratatui::run(|t| app.run(t))
}

impl App {
    fn run(&mut self, t: &mut DefaultTerminal) -> io::Result<()> {
        self.rescan(t)?;
        loop {
            t.draw(|f| self.draw(f))?;
            let Event::Key(k) = event::read()? else {
                continue;
            };
            if k.kind != KeyEventKind::Press {
                continue;
            }
            match (&self.mode, k.code) {
                (Mode::Browse, KeyCode::Char('q') | KeyCode::Esc) => return Ok(()),
                (Mode::Browse, KeyCode::Down | KeyCode::Char('j')) => self.list.select_next(),
                (Mode::Browse, KeyCode::Up | KeyCode::Char('k')) => self.list.select_previous(),
                (Mode::Browse, KeyCode::Char(' ')) => {
                    if let Some(i) = self.list.selected().filter(|i| *i < self.selected.len()) {
                        self.selected[i] = !self.selected[i];
                    }
                }
                (Mode::Browse, KeyCode::Char('a')) => {
                    let all = self.selected.iter().all(|s| *s);
                    self.selected.iter_mut().for_each(|s| *s = !all);
                }
                (Mode::Browse, KeyCode::Char('+' | '=')) => {
                    self.keep_days += 1;
                    self.rescan(t)?;
                }
                (Mode::Browse, KeyCode::Char('-')) => {
                    self.keep_days = self.keep_days.saturating_sub(1);
                    self.rescan(t)?;
                }
                (Mode::Browse, KeyCode::Char('r')) => self.rescan(t)?,
                (Mode::Browse, KeyCode::Enter) if self.list.selected().is_some() => {
                    self.mode = Mode::Details
                }
                (Mode::Browse, KeyCode::Char('c')) if self.selected.contains(&true) => {
                    self.mode = Mode::Confirm
                }
                (Mode::Confirm, KeyCode::Char('y')) => {
                    self.mode = Mode::Done("Cleaning…".into());
                    t.draw(|f| self.draw(f))?;
                    let summary = self.clean();
                    self.rescan(t)?;
                    self.mode = Mode::Done(summary);
                }
                (Mode::Details | Mode::Confirm | Mode::Done(_), _) => self.mode = Mode::Browse,
                _ => {}
            }
        }
    }

    fn rescan(&mut self, t: &mut DefaultTerminal) -> io::Result<()> {
        let back = std::mem::replace(&mut self.mode, Mode::Done("Scanning…".into()));
        t.draw(|f| self.draw(f))?;
        self.findings = rules::scan(&Ctx::new(self.home.clone(), self.keep_days));
        // Only leftovers nobody reads start ticked; history needs a deliberate choice.
        self.selected = self.findings.iter().map(|f| f.risk == Risk::Safe).collect();
        self.list.select((!self.findings.is_empty()).then_some(0));
        self.mode = back;
        Ok(())
    }

    fn clean(&mut self) -> String {
        let freed = self.selected_bytes();
        let mut report = Report::default();
        // The history prune keeps only threads whose rollout file still exists, so it runs last.
        let mut order: Vec<&Finding> = self.chosen().collect();
        order.sort_by_key(|f| matches!(f.action, Action::PruneCodexHistory { .. }));
        for f in order {
            rules::clean(&self.home, f, &mut report);
        }
        let mut s = format!(
            "Removed {} item(s), about {} freed.",
            report.removed,
            size(freed)
        );
        if !report.failed.is_empty() {
            s += &format!("\n\n{} failed:", report.failed.len());
            for (p, e) in report.failed.iter().take(15) {
                s += &format!("\n{}: {e}", p.display());
            }
        }
        s
    }

    fn chosen(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(f, _)| f)
    }

    fn selected_bytes(&self) -> u64 {
        self.chosen().map(|f| f.bytes).sum()
    }

    fn draw(&mut self, f: &mut Frame) {
        let [head, body, foot] = Layout::vertical([
            Constraint::Length(4),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .areas(f.area());

        let total: u64 = self.findings.iter().map(|x| x.bytes).sum();
        let header = Paragraph::new(vec![
            Line::from(vec![
                Span::raw(format!("{}  ·  keep last ", self.home.display())),
                Span::raw(format!("{} day(s)", self.keep_days)).bold(),
            ]),
            Line::from(vec![
                Span::raw("Selected: "),
                Span::raw(size(self.selected_bytes())).bold().green(),
                Span::raw(format!(" of {} found", size(total))),
            ]),
        ])
        .block(Block::bordered().title(" agentsweep "));
        f.render_widget(header, head);

        let items: Vec<ListItem> = self
            .findings
            .iter()
            .zip(&self.selected)
            .map(|(x, on)| {
                let (risk, color) = match x.risk {
                    Risk::Safe => ("safe  ", Color::Green),
                    Risk::Review => ("review", Color::Yellow),
                };
                ListItem::new(Line::from(vec![
                    Span::raw(if *on { "[x] " } else { "[ ] " }),
                    Span::styled(risk, Style::new().fg(color)),
                    Span::raw(format!(" {:>10}  ", size(x.bytes))),
                    Span::raw(x.title.clone()),
                    Span::raw(format!("  ({})", x.note)).dark_gray(),
                ]))
            })
            .collect();
        let empty = items.is_empty();
        let list = List::new(items)
            .block(Block::bordered().title(" Found "))
            .highlight_style(Style::new().add_modifier(Modifier::REVERSED));
        f.render_stateful_widget(list, body, &mut self.list);
        if empty {
            f.render_widget(
                Paragraph::new("Nothing to clean."),
                body.inner(Margin::new(2, 1)),
            );
        }

        f.render_widget(
            Paragraph::new(
                "↑↓ move  space toggle  a all  enter paths  +/- days  r rescan  c clean  q quit",
            )
            .dark_gray(),
            foot,
        );

        match &self.mode {
            Mode::Browse => {}
            Mode::Details => {
                if let Some(x) = self.list.selected().and_then(|i| self.findings.get(i)) {
                    let paths = x.paths();
                    let mut lines: Vec<Line> = paths
                        .iter()
                        .take(200)
                        .map(|p| Line::raw(p.display().to_string()))
                        .collect();
                    if paths.len() > 200 {
                        lines.push(Line::raw(format!("… and {} more", paths.len() - 200)));
                    }
                    popup(f, &x.title, lines);
                }
            }
            Mode::Confirm => {
                let n = self.chosen().count();
                popup(
                    f,
                    "Delete permanently?",
                    vec![
                        Line::raw(format!(
                            "{n} group(s), about {}.",
                            size(self.selected_bytes())
                        )),
                        Line::raw("Files are deleted, not moved to the Recycle Bin."),
                        Line::raw("Close Codex and Claude Code first if their data is selected."),
                        Line::raw(""),
                        Line::from("y = delete, any other key = cancel").bold(),
                    ],
                );
            }
            Mode::Done(msg) => popup(
                f,
                "agentsweep",
                msg.lines().map(|l| Line::raw(l.to_string())).collect(),
            ),
        }
    }
}

fn popup(f: &mut Frame, title: &str, lines: Vec<Line>) {
    let area = centered(f.area(), 80, 60);
    f.render_widget(Clear, area);
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(format!(" {title} "))),
        area,
    );
}

fn centered(r: Rect, pct_x: u16, pct_y: u16) -> Rect {
    let [_, v, _] = Layout::vertical([
        Constraint::Percentage((100 - pct_y) / 2),
        Constraint::Percentage(pct_y),
        Constraint::Percentage((100 - pct_y) / 2),
    ])
    .areas(r);
    let [_, h, _] = Layout::horizontal([
        Constraint::Percentage((100 - pct_x) / 2),
        Constraint::Percentage(pct_x),
        Constraint::Percentage((100 - pct_x) / 2),
    ])
    .areas(v);
    h
}

fn size(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{b} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}
