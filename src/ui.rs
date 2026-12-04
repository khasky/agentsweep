//! The window: a list of findings to tick, and the buttons that act on them.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::rules::{self, Action, Ctx, Finding, Report, Risk};

// -- assets -------------------------------------------------------------------

struct Assets;

const SPINNER: &str = "spinner.svg";
const CHEVRON: &str = "chevron.svg";
const BOX_CHECK: &str = "box-check.svg";
const SUN: &str = "sun.svg";
const MOON: &str = "moon.svg";
const MONITOR: &str = "monitor.svg";
const GITHUB: &str = "github.svg";

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

fn stroke(path: &str) -> Cow<'static, [u8]> {
    Cow::Owned(
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="{path}"/></svg>"##
        )
        .into_bytes(),
    )
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Some(Cow::Borrowed(match path {
            SPINNER => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><circle opacity="0.25" cx="12" cy="12" r="10" stroke="#000" stroke-width="4"/><path opacity="0.9" fill="#000" d="M4 12a8 8 0 0 1 8-8V0C5.4 0 0 5.4 0 12h4z"/></svg>"##,
            CHEVRON => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg>"##,
            BOX_CHECK => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M3.2 8.4 6.4 11.4 12.8 4.8" fill="none" stroke="#000" stroke-width="2.2"/></svg>"##,
            GITHUB => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="#000"><path d="M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 0-.27.01-1.13.01-2.2 0-.75-.25-1.23-.54-1.48 1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02-.08-2.12 0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 3.95-.23.2-.44.55-.51 1.07-.46.21-1.61.55-2.33-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 1.31 2.69.94 0 .67.01 1.3.01 1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z"/></svg>"##,
            SUN => return Ok(Some(stroke("M12 3v1m0 16v1m9-9h-1M4 12H3m15.364 6.364l-.707-.707M6.343 6.343l-.707-.707m12.728 0l-.707.707M6.343 17.657l-.707.707M16 12a4 4 0 11-8 0 4 4 0 018 0z"))),
            MOON => return Ok(Some(stroke("M20.354 15.354A9 9 0 018.646 3.646 9.003 9.003 0 0012 21a9.003 9.003 0 008.354-5.646z"))),
            MONITOR => return Ok(Some(stroke("M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z"))),
            _ => return Ok(None),
        })))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

// -- colours and type ---------------------------------------------------------

const UI_FONT: &str = ".SystemUIFont";

#[cfg(target_os = "windows")]
const MONO_FONT: &str = "Consolas";
#[cfg(target_os = "macos")]
const MONO_FONT: &str = "Menlo";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MONO_FONT: &str = "Liberation Mono";

const EMERALD_600: u32 = 0x009966;
const RED_500: u32 = 0xfb2c36;
const RED_600: u32 = 0xe7000b;

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn hexa(value: u32) -> Hsla {
    rgba(value).into()
}

#[derive(Clone, Copy, PartialEq)]
enum Theme {
    Light,
    Dark,
    System,
}

const THEMES: [(Theme, &str, &str); 3] = [
    (Theme::Light, "light", SUN),
    (Theme::Dark, "dark", MOON),
    (Theme::System, "system", MONITOR),
];

/// Where the chosen theme is remembered between runs.
fn theme_file(home: &Path) -> PathBuf {
    let config = if cfg!(target_os = "windows") {
        "AppData/Roaming"
    } else if cfg!(target_os = "macos") {
        "Library/Application Support"
    } else {
        ".config"
    };
    home.join(config).join("agentsweep/theme")
}

fn load_theme(home: &Path) -> Theme {
    let saved = std::fs::read_to_string(theme_file(home)).unwrap_or_default();
    THEMES
        .iter()
        .find(|(_, name, _)| *name == saved.trim())
        .map_or(Theme::System, |(theme, ..)| *theme)
}

fn save_theme(home: &Path, theme: Theme) {
    let file = theme_file(home);
    let name = THEMES.iter().find(|(t, ..)| *t == theme).map(|t| t.1);
    if let (Some(dir), Some(name)) = (file.parent(), name) {
        // A theme that cannot be saved still applies until the window closes.
        let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&file, name));
    }
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Hsla,
    raised: Hsla,
    subtle: Hsla,
    hover: Hsla,
    fg: Hsla,
    fg2: Hsla,
    fg3: Hsla,
    fg4: Hsla,
    border: Hsla,
    scrollbar: Hsla,
    overlay: Hsla,
    link: Hsla,
    safe_bg: Hsla,
    safe_fg: Hsla,
    review_bg: Hsla,
    review_fg: Hsla,
    check_bg: Hsla,
    check_border: Hsla,
}

impl Palette {
    fn of(theme: Theme, window: &Window) -> Self {
        let dark = match theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        if dark {
            Self {
                bg: hex(0x0d1117),
                raised: hex(0x161b22),
                subtle: hex(0x21262d),
                hover: hex(0x30363d),
                fg: hex(0xe6edf3),
                fg2: hex(0xc9d1d9),
                fg3: hex(0xb1bac4),
                fg4: hex(0x8b949e),
                border: hex(0x30363d),
                scrollbar: hex(0x30363d),
                overlay: hexa(0x00000099),
                link: hex(0x58a6ff),
                safe_bg: hexa(0x065f4699),
                safe_fg: hex(0x6ee7b7),
                review_bg: hexa(0x78350f80),
                review_fg: hex(0xffb900),
                check_bg: hex(0x3b3b3b),
                check_border: hex(0x858585),
            }
        } else {
            Self {
                bg: hex(0xffffff),
                raised: hex(0xf6f8fa),
                subtle: hex(0xe1e4e8),
                hover: hex(0xd0d7de),
                fg: hex(0x1f2328),
                fg2: hex(0x32383f),
                fg3: hex(0x57606a),
                fg4: hex(0x656d76),
                border: hex(0xd0d7de),
                scrollbar: hex(0xc0c8d0),
                overlay: hexa(0x0000004d),
                link: hex(0x0969da),
                safe_bg: hex(0xd1fae5),
                safe_fg: hex(0x065f46),
                review_bg: hex(0xfef3c6),
                review_fg: hex(0xbb4d00),
                check_bg: hex(0xffffff),
                check_border: hex(0x767676),
            }
        }
    }
}

/// Font size and line height in pixels.
#[derive(Clone, Copy)]
struct Size(f32, f32);

const XS: Size = Size(12., 16.);
const SM: Size = Size(14., 20.);
const BASE: Size = Size(16., 24.);
const LG: Size = Size(18., 28.);

trait TextSize: Styled + Sized {
    fn ts(self, size: Size) -> Self {
        self.text_size(px(size.0)).line_height(px(size.1))
    }
}

impl<T: Styled> TextSize for T {}

// -- widgets ------------------------------------------------------------------

fn icon(path: &'static str, size: f32, color: Hsla) -> Svg {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color)
}

fn spinner(size: f32, color: Hsla) -> impl IntoElement {
    icon(SPINNER, size, color).with_animation(
        ElementId::from(SharedString::from("spinner")),
        Animation::new(Duration::from_secs(1)).repeat(),
        |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))),
    )
}

/// A focusable control with a keyboard focus ring.
fn control(id: impl Into<ElementId>, p: &Palette) -> Stateful<Div> {
    let ring = p.link;
    div()
        .id(id)
        .tab_index(0)
        .role(Role::Button)
        .cursor_pointer()
        .focus_visible(move |style| {
            style.shadow(vec![BoxShadow {
                color: ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(2.),
                inset: false,
            }])
        })
}

fn button(id: impl Into<ElementId>, p: &Palette) -> Stateful<Div> {
    let hover = p.hover;
    control(id, p)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .bg(p.subtle)
        .px(px(12.))
        .py(px(6.))
        .ts(SM)
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.fg2)
        .hover(move |s| s.bg(hover))
}

/// The button that deletes; inert while nothing is ticked.
fn danger_button(id: impl Into<ElementId>, p: &Palette, disabled: bool) -> Stateful<Div> {
    control(id, p)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .bg(hex(RED_600))
        .px(px(16.))
        .py(px(8.))
        .ts(SM)
        .font_weight(FontWeight::MEDIUM)
        .text_color(white())
        .when(disabled, |b| b.opacity(0.5).cursor_default())
        .when(!disabled, |b| b.hover(|s| s.bg(hex(RED_500))))
}

fn checkbox(id: impl Into<ElementId>, checked: bool, p: &Palette) -> Stateful<Div> {
    let accent = hex(EMERALD_600);
    control(id, p)
        .role(Role::CheckBox)
        .aria_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex_none()
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .border_1()
        .when(checked, |b| {
            b.bg(accent)
                .border_color(accent)
                .child(icon(BOX_CHECK, 14., white()))
        })
        .when(!checked, |b| b.bg(p.check_bg).border_color(p.check_border))
}

fn pill(risk: Risk, p: &Palette) -> Div {
    let (label, bg, fg) = match risk {
        Risk::Safe => ("safe", p.safe_bg, p.safe_fg),
        Risk::Review => ("review", p.review_bg, p.review_fg),
    };
    div()
        .flex_none()
        .w(px(56.))
        .flex()
        .justify_center()
        .rounded(px(4.))
        .bg(bg)
        .py(px(2.))
        .ts(XS)
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(label)
}

/// A scrolling pane with a thin scrollbar thumb.
fn scroll_area(id: &'static str, handle: &ScrollHandle, p: &Palette, content: Div) -> Div {
    let viewport = handle.bounds().size.height;
    let max = handle.max_offset().y;
    let thumb = (max > px(0.) && viewport > px(0.)).then(|| {
        let height = (viewport * (viewport / (viewport + max))).max(px(24.));
        let top = (-handle.offset().y).clamp(px(0.), max) / max * (viewport - height);
        div()
            .absolute()
            .right_0()
            .top(top)
            .w(px(6.))
            .h(height)
            .rounded(px(3.))
            .bg(p.scrollbar)
    });
    div()
        .flex_1()
        .min_h_0()
        .relative()
        .child(
            content
                .id(id)
                .size_full()
                .overflow_y_scroll()
                .track_scroll(handle),
        )
        .children(thumb)
}

/// A modal card over a backdrop that swallows the pointer.
fn dialog(title: &str, p: &Palette, body: Div, actions: Div) -> Stateful<Div> {
    div()
        .id("backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(p.overlay)
        .child(
            div()
                .id("dialog")
                .role(Role::Dialog)
                .mx(px(16.))
                .w_full()
                .max_w(px(520.))
                .max_h(px(480.))
                .flex()
                .flex_col()
                .rounded(px(8.))
                .border_1()
                .border_color(p.border)
                .bg(p.bg)
                .child(
                    div()
                        .border_b_1()
                        .border_color(p.border)
                        .px(px(20.))
                        .py(px(16.))
                        .ts(BASE)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_string()),
                )
                .child(body.px(px(20.)).py(px(16.)).ts(SM).text_color(p.fg3))
                .child(
                    actions
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .border_t_1()
                        .border_color(p.border)
                        .px(px(20.))
                        .py(px(12.)),
                ),
        )
}

// -- logic the window calls ---------------------------------------------------

pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Runs the ticked findings and says what happened.
fn clean(home: &Path, findings: &[Finding], selected: &[bool]) -> String {
    let mut chosen: Vec<&Finding> = findings
        .iter()
        .zip(selected)
        .filter(|(_, on)| **on)
        .map(|(f, _)| f)
        .collect();
    let freed: u64 = chosen.iter().map(|f| f.bytes).sum();
    // The history prune keeps only threads whose rollout file still exists, so it runs last.
    chosen.sort_by_key(|f| matches!(f.action, Action::PruneCodexHistory { .. }));
    let mut report = Report::default();
    for f in chosen {
        rules::clean(home, f, &mut report);
    }
    let mut summary = format!(
        "Removed {} item(s), about {} freed.",
        report.removed,
        size(freed)
    );
    if !report.failed.is_empty() {
        summary += &format!("\n\n{} failed:", report.failed.len());
        for (path, error) in report.failed.iter().take(15) {
            summary += &format!("\n{}: {error}", path.display());
        }
    }
    summary
}

// -- the view -----------------------------------------------------------------

/// How many paths an opened group lists before it summarizes the rest.
const PATHS_SHOWN: usize = 200;

struct AppView {
    home: PathBuf,
    theme: Theme,
    keep_days: u64,
    findings: Vec<Finding>,
    selected: Vec<bool>,
    /// The group whose paths are listed.
    open: Option<usize>,
    /// What the background thread is doing, while it is doing it.
    busy: Option<&'static str>,
    confirming: bool,
    result: Option<String>,
    scroll: ScrollHandle,
}

impl AppView {
    fn new(home: PathBuf, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            theme: load_theme(&home),
            home,
            keep_days: 1,
            findings: Vec::new(),
            selected: Vec::new(),
            open: None,
            busy: None,
            confirming: false,
            result: None,
            scroll: ScrollHandle::new(),
        };
        view.rescan(cx);
        view
    }

    fn rescan(&mut self, cx: &mut Context<Self>) {
        self.busy = Some("Scanning…");
        cx.notify();
        let (home, days) = (self.home.clone(), self.keep_days);
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { rules::scan(&Ctx::new(home, days)) })
                .await;
            let _ = this.update(cx, |this, cx| this.loaded(found, cx));
        })
        .detach();
    }

    fn loaded(&mut self, found: Vec<Finding>, cx: &mut Context<Self>) {
        // Only leftovers nobody reads start ticked; history needs a deliberate choice.
        self.selected = found.iter().map(|f| f.risk == Risk::Safe).collect();
        self.findings = found;
        self.open = None;
        self.busy = None;
        cx.notify();
    }

    fn clean(&mut self, cx: &mut Context<Self>) {
        self.confirming = false;
        self.busy = Some("Cleaning…");
        cx.notify();
        let findings = std::mem::take(&mut self.findings);
        let selected = std::mem::take(&mut self.selected);
        let (home, days) = (self.home.clone(), self.keep_days);
        cx.spawn(async move |this, cx| {
            let (summary, found) = cx
                .background_executor()
                .spawn(async move {
                    let summary = clean(&home, &findings, &selected);
                    (summary, rules::scan(&Ctx::new(home, days)))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.result = Some(summary);
                this.loaded(found, cx);
            });
        })
        .detach();
    }

    fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        save_theme(&self.home, theme);
        cx.notify();
    }

    /// Three icons, the chosen one raised.
    fn theme_switch(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let hover = p.hover;
        div()
            .flex()
            .flex_none()
            .gap(px(2.))
            .rounded(px(6.))
            .bg(p.subtle)
            .p(px(2.))
            .mr(px(12.))
            .children(THEMES.map(|(theme, name, glyph)| {
                let chosen = self.theme == theme;
                control(name, p)
                    .aria_label(format!("{name} theme"))
                    .rounded(px(4.))
                    .p(px(6.))
                    .when(chosen, |b| b.bg(p.bg))
                    .when(!chosen, |b| b.hover(move |s| s.bg(hover)))
                    .child(icon(glyph, 16., if chosen { p.fg } else { p.fg4 }))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_theme(theme, cx)))
            }))
    }

    fn set_days(&mut self, days: u64, cx: &mut Context<Self>) {
        self.keep_days = days;
        self.rescan(cx);
    }

    fn select(&mut self, pick: impl Fn(&Finding) -> bool, cx: &mut Context<Self>) {
        self.selected = self.findings.iter().map(pick).collect();
        cx.notify();
    }

    fn selected_bytes(&self) -> u64 {
        self.findings
            .iter()
            .zip(&self.selected)
            .filter(|(_, on)| **on)
            .map(|(f, _)| f.bytes)
            .sum()
    }

    fn header(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let days = self.keep_days;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(p.border)
            .px(px(24.))
            .py(px(14.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .ts(LG)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("agentsweep"),
                    )
                    .child(
                        div()
                            .ts(XS)
                            .text_color(p.fg4)
                            .truncate()
                            .child(self.home.display().to_string()),
                    ),
            )
            .child(
                control("github", p)
                    .role(Role::Link)
                    .aria_label("GitHub repository")
                    .flex_none()
                    .rounded(px(6.))
                    .bg(p.subtle)
                    .p(px(8.))
                    .hover({
                        let hover = p.hover;
                        move |s| s.bg(hover)
                    })
                    .child(icon(GITHUB, 16., p.fg4))
                    .on_click(|_, _, cx| cx.open_url(REPOSITORY)),
            )
            .child(self.theme_switch(p, cx))
            .child(div().ts(SM).text_color(p.fg3).child("Keep the last"))
            .child(
                button("days-less", p)
                    .w(px(30.))
                    .px(px(0.))
                    .child("−")
                    .on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.set_days(days.saturating_sub(1), cx)
                        }),
                    ),
            )
            .child(
                div()
                    .w(px(64.))
                    .flex()
                    .justify_center()
                    .ts(SM)
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!("{days} day(s)")),
            )
            .child(
                button("days-more", p)
                    .w(px(30.))
                    .px(px(0.))
                    .child("+")
                    .on_click(cx.listener(move |this, _, _, cx| this.set_days(days + 1, cx))),
            )
            .child(
                button("rescan", p)
                    .ml(px(8.))
                    .child("Rescan")
                    .on_click(cx.listener(|this, _, _, cx| this.rescan(cx))),
            )
    }

    fn toolbar(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let total: u64 = self.findings.iter().map(|f| f.bytes).sum();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .px(px(24.))
            .py(px(10.))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .gap(px(6.))
                    .ts(SM)
                    .text_color(p.fg3)
                    .child("Selected")
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.safe_fg)
                            .child(size(self.selected_bytes())),
                    )
                    .child(format!(
                        "of {} found in {} group(s)",
                        size(total),
                        self.findings.len()
                    )),
            )
            .child(
                button("pick-safe", p).child("Safe only").on_click(
                    cx.listener(|this, _, _, cx| this.select(|f| f.risk == Risk::Safe, cx)),
                ),
            )
            .child(
                button("pick-all", p)
                    .child("All")
                    .on_click(cx.listener(|this, _, _, cx| this.select(|_| true, cx))),
            )
            .child(
                button("pick-none", p)
                    .child("None")
                    .on_click(cx.listener(|this, _, _, cx| this.select(|_| false, cx))),
            )
    }

    fn row(&self, i: usize, f: &Finding, p: &Palette, cx: &mut Context<Self>) -> Div {
        let on = self.selected[i];
        let open = self.open == Some(i);
        let hover = p.raised;
        let toggle = cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.selected[i] = !this.selected[i];
            cx.stop_propagation();
            cx.notify();
        });
        let line = div()
            .id(("row", i))
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .py(px(10.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected[i] = !this.selected[i];
                cx.notify();
            }))
            .child(checkbox(("check", i), on, p).on_click(toggle))
            .child(pill(f.risk, p))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().ts(SM).truncate().child(f.title.clone()))
                    .child(
                        div()
                            .ts(XS)
                            .text_color(p.fg4)
                            .truncate()
                            .child(f.note.clone()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .ts(SM)
                    .font_weight(FontWeight::MEDIUM)
                    .child(size(f.bytes)),
            )
            .child(
                control(("paths", i), p)
                    .flex_none()
                    .rounded(px(6.))
                    .p(px(6.))
                    .hover(move |s| s.bg(p.hover))
                    .child(icon(CHEVRON, 14., p.fg4).when(open, |svg| {
                        svg.with_transformation(Transformation::rotate(percentage(0.5)))
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open = (this.open != Some(i)).then_some(i);
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        div()
            .flex_none()
            .rounded(px(8.))
            .border_1()
            .border_color(p.border)
            .overflow_hidden()
            .child(line)
            .when(open, |row| row.child(self.paths(f, p)))
    }

    fn paths(&self, f: &Finding, p: &Palette) -> Div {
        let paths = f.paths();
        let rest = paths.len().saturating_sub(PATHS_SHOWN);
        div()
            .border_t_1()
            .border_color(p.border)
            .bg(p.raised)
            .px(px(12.))
            .py(px(10.))
            .font_family(MONO_FONT)
            .ts(XS)
            .text_color(p.fg3)
            .children(
                paths
                    .iter()
                    .take(PATHS_SHOWN)
                    // Rules join with `/`; rebuilding the path shows the platform's separator.
                    .map(|path| path.components().collect::<PathBuf>())
                    .map(|path| div().truncate().child(path.display().to_string())),
            )
            .when(rest > 0, |list| {
                list.child(div().pt(px(6.)).child(format!("… and {rest} more")))
            })
    }

    fn list(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        if self.findings.is_empty() && self.busy.is_none() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .ts(SM)
                .text_color(p.fg4)
                .child("Nothing to clean.");
        }
        let rows: Vec<Div> = self
            .findings
            .iter()
            .enumerate()
            .map(|(i, f)| self.row(i, f, p, cx))
            .collect();
        scroll_area(
            "list",
            &self.scroll,
            p,
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(24.))
                .pb(px(16.))
                .children(rows),
        )
    }

    fn footer(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let bytes = self.selected_bytes();
        let none = !self.selected.contains(&true);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .border_t_1()
            .border_color(p.border)
            .px(px(24.))
            .py(px(12.))
            .child(div().flex_1().ts(XS).text_color(p.fg4).child(
                "Deletion is permanent. Close Codex and Claude Code before cleaning their data.",
            ))
            .child(
                danger_button("clean", p, none)
                    .child(format!("Clean selected · {}", size(bytes)))
                    .when(!none, |b| {
                        b.on_click(cx.listener(|this, _, _, cx| {
                            this.confirming = true;
                            cx.notify();
                        }))
                    }),
            )
    }

    fn overlay(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        if let Some(what) = self.busy {
            return Some(
                div()
                    .id("busy")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(10.))
                    .bg(p.overlay)
                    .ts(BASE)
                    .text_color(white())
                    .child(spinner(18., white()))
                    .child(what),
            );
        }
        if self.confirming {
            let groups = self.selected.iter().filter(|on| **on).count();
            let body = div()
                .child(format!(
                    "{groups} group(s), about {}.",
                    size(self.selected_bytes())
                ))
                .child("Files are deleted, not moved to the Recycle Bin or the Trash.");
            let actions = div()
                .child(button("cancel", p).child("Cancel").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.confirming = false;
                        cx.notify();
                    },
                )))
                .child(
                    danger_button("confirm", p, false)
                        .child("Delete")
                        .on_click(cx.listener(|this, _, _, cx| this.clean(cx))),
                );
            return Some(dialog("Delete permanently?", p, body, actions));
        }
        let result = self.result.as_ref()?;
        let body = div()
            .id("result")
            .overflow_y_scroll()
            .children(result.lines().map(|line| {
                // An empty line keeps its height as a paragraph gap.
                div().min_h(px(8.)).child(line.to_string())
            }));
        let body = div().flex_1().min_h_0().flex().flex_col().child(body);
        let actions = div().child(button("close", p).child("Close").on_click(cx.listener(
            |this, _, _, cx| {
                this.result = None;
                cx.notify();
            },
        )));
        Some(dialog("Done", p, body, actions))
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(self.theme, window);
        div()
            .id("root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.fg)
            .font_family(UI_FONT)
            .ts(SM)
            .child(self.header(&p, cx))
            .child(self.toolbar(&p, cx))
            .child(self.list(&p, cx))
            .child(self.footer(&p, cx))
            .children(self.overlay(&p, cx))
    }
}

pub fn run() {
    let Some(home) = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
    else {
        eprintln!("cannot find the home folder (USERPROFILE / HOME)");
        std::process::exit(1);
    };
    application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        cx.set_quit_mode(QuitMode::LastWindowClosed);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                gpui_kit::size(px(920.), px(660.)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some("agentsweep".into()),
                ..Default::default()
            }),
            window_min_size: Some(gpui_kit::size(px(640.), px(420.))),
            app_id: Some("com.khasky.agentsweep".into()),
            ..Default::default()
        };
        let opened = gpui_kit::open_window(options, cx, |window, cx| {
            let view = cx.new(|cx| AppView::new(home, cx));
            view.update(cx, |_, cx| {
                cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                    .detach();
            });
            view
        });
        if let Err(error) = opened {
            eprintln!("{error}");
            cx.quit();
        }
    });
}

#[cfg(test)]
mod tests {
    // Not `super::*`: the GPUI glob brings its own `test` attribute into scope.
    use super::clean;
    use crate::rules::{Action, Finding, Risk};
    use std::path::Path;

    #[test]
    fn cleans_only_ticked_groups_and_reports_them() {
        let tmp = tempfile::tempdir().unwrap();
        let (kept, gone) = (tmp.path().join("kept"), tmp.path().join("gone"));
        std::fs::write(&kept, "x").unwrap();
        std::fs::write(&gone, "x").unwrap();
        let finding = |path: &Path, bytes| Finding {
            title: String::new(),
            note: String::new(),
            risk: Risk::Safe,
            bytes,
            action: Action::Remove {
                paths: vec![path.to_path_buf()],
                tidy: None,
            },
        };
        let findings = [finding(&kept, 4096), finding(&gone, 2048)];

        let summary = clean(tmp.path(), &findings, &[false, true]);

        assert!(kept.exists() && !gone.exists());
        assert_eq!(summary, "Removed 1 item(s), about 2.0 KB freed.");
    }
}
