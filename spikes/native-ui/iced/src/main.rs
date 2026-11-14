use iced::widget::{button, column, container, row, scrollable, text, Column, Space};
use iced::{Element, Length, Subscription, Task, Theme};
use std::time::{Duration, Instant};

fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).map(|l| l.split_whitespace().nth(1).unwrap().parse::<f64>().unwrap() / 1024.0)).unwrap_or(0.0)
}
fn cpu_s() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let f: Vec<&str> = s.rsplit(')').next().unwrap_or("").split_whitespace().collect();
    (f[11].parse::<f64>().unwrap_or(0.0) + f[12].parse::<f64>().unwrap_or(0.0)) / 100.0
}

#[derive(Debug, Clone)]
enum Msg { Tick(Instant) }
struct App { t0: Instant, started: Option<Instant>, secs: f32, cpu0: f64, tab: u8, dlg: bool, y: f32 }

fn secs_arg() -> f32 { std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(60.0) }

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    let Msg::Tick(now) = m;
    if a.started.is_none() { a.started = Some(now); a.cpu0 = cpu_s(); println!("first_tick_ms {:.0} rss_start {:.1}", a.t0.elapsed().as_millis(), rss_mb()); }
    let t = (now - a.started.unwrap()).as_secs_f32();
    let phase = (t / (a.secs / 4.0)) as i32;
    a.tab = match phase { 0 => 0, 1 => 1, _ => 2 };
    a.dlg = phase >= 3;
    a.y = (t * 400.0) % 6000.0;
    if t >= a.secs { println!("rss_end {:.1} cpu_s {:.2} wall {}", rss_mb(), cpu_s() - a.cpu0, a.secs); std::process::exit(0); }
    if a.tab == 1 { return scrollable::scroll_to(scrollable::Id::new("i"), scrollable::AbsoluteOffset { x: 0.0, y: a.y }); }
    if a.tab == 2 { return scrollable::scroll_to(scrollable::Id::new("m"), scrollable::AbsoluteOffset { x: 0.0, y: a.y.min(11000.0) }); }
    Task::none()
}

fn view(a: &App) -> Element<'_, Msg> {
    let body: Element<Msg> = match a.tab {
        0 => column![text("LAUNCH  Fabric Daily 1.21.11").size(32),
            row![card("Changelog", "A Home page with your last instance."), card("Accounts", "Steve_Mock, offline."), card("Health", "A checker for broken mods.")].spacing(12)].spacing(12).into(),
        1 => scrollable(Column::with_children((0..200).map(|i| container(column![text(format!("Instance {i}")), text("Fabric 1.21.11").size(12)]).padding(10).width(Length::Fill).style(container::rounded_box).into())).spacing(8)).id(scrollable::Id::new("i")).height(Length::Fill).into(),
        _ => scrollable(Column::with_children((0..300).map(|i| row![text(format!("mod-number-{i}")), Space::with_width(Length::Fill), text("1.0.0")].padding(6).height(30).into()))).id(scrollable::Id::new("m")).height(Length::Fill).into(),
    };
    let ui = column![row![button("Home"), button("Instances"), button("Mods")].spacing(8), body].spacing(12).padding(16);
    if a.dlg { iced::widget::stack![ui, container(container(text("Delete 3 mods?").size(18)).padding(20).style(container::rounded_box)).center(Length::Fill)].into() } else { ui.into() }
}
fn card<'a>(t: &'a str, b: &'a str) -> Element<'a, Msg> { container(column![text(t).size(16), text(b).size(13)].spacing(6)).padding(16).style(container::rounded_box).into() }

fn main() -> iced::Result {
    let secs = secs_arg();
    iced::application("spike", update, view)
        .subscription(|_| iced::time::every(Duration::from_millis(16)).map(Msg::Tick))
        .theme(|_| Theme::Dark).window_size((1100.0, 800.0))
        .run_with(move || (App { t0: Instant::now(), started: None, secs, cpu0: 0.0, tab: 0, dlg: false, y: 0.0 }, Task::none()))
}
