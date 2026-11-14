use slint::{ModelRc, VecModel};
slint::include_modules!();

fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).map(|l| l.split_whitespace().nth(1).unwrap().parse::<f64>().unwrap() / 1024.0)).unwrap_or(0.0)
}
fn cpu_s() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let f: Vec<&str> = s.rsplit(')').next().unwrap_or("").split_whitespace().collect();
    (f[11].parse::<f64>().unwrap_or(0.0) + f[12].parse::<f64>().unwrap_or(0.0)) / 100.0
}

fn main() {
    let t0 = std::time::Instant::now();
    let secs: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(60);
    let app = App::new().unwrap();
    app.set_insts(ModelRc::new(VecModel::from((0..200).map(|i| Inst { name: format!("Instance {i}").into(), sub: "Fabric 1.21.11".into() }).collect::<Vec<_>>())));
    app.set_mods(ModelRc::new(VecModel::from((0..300).map(|i| Mod { name: format!("mod-number-{i}").into(), ver: "1.0.0".into(), on: i % 5 != 0 }).collect::<Vec<_>>())));
    let w = app.as_weak();
    let first = std::rc::Rc::new(std::cell::Cell::new(true));
    let tick = slint::Timer::default();
    let mut step = 0u64;
    let cpu0 = std::cell::Cell::new(0.0);
    let first2 = first.clone();
    tick.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(16), move || {
        let a = w.unwrap();
        if first2.replace(false) { println!("first_tick_ms {:.0} rss_start {:.1}", t0.elapsed().as_millis(), rss_mb()); cpu0.set(cpu_s()); }
        step += 1;
        let t = step as f32 * 16.0 / 1000.0;
        // 0-1/3 home idle, then instances scroll, then mods scroll, then dialog open
        let phase = (t / (secs as f32 / 4.0)) as i32;
        a.set_tab(match phase { 0 => 0, 1 => 1, _ => 2 });
        if phase == 3 { a.set_dlg(true); }
        let y = -(((t * 400.0) % 6000.0) as f32);
        if phase == 1 { a.set_inst_y(y); }
        if phase >= 2 { a.set_mods_y(y.max(-11000.0)); }
        if t >= secs as f32 { println!("rss_end {:.1} cpu_s {:.2} wall {}", rss_mb(), cpu_s() - cpu0.get(), secs); slint::quit_event_loop().unwrap(); }
    });
    app.run().unwrap();
}
