use eframe::egui::{self, Color32, RichText};

fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).map(|l| l.split_whitespace().nth(1).unwrap().parse::<f64>().unwrap() / 1024.0)).unwrap_or(0.0)
}
fn cpu_s() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let f: Vec<&str> = s.rsplit(')').next().unwrap_or("").split_whitespace().collect();
    (f[11].parse::<f64>().unwrap_or(0.0) + f[12].parse::<f64>().unwrap_or(0.0)) / 100.0
}

struct App { t0: std::time::Instant, started: Option<std::time::Instant>, secs: f32, cpu0: f64, tab: u8, dlg: bool }

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        if self.started.is_none() { self.started = Some(std::time::Instant::now()); self.cpu0 = cpu_s(); println!("first_tick_ms {:.0} rss_start {:.1}", self.t0.elapsed().as_millis(), rss_mb()); }
        let t = self.started.unwrap().elapsed().as_secs_f32();
        let phase = (t / (self.secs / 4.0)) as i32;
        self.tab = match phase { 0 => 0, 1 => 1, _ => 2 };
        self.dlg = phase >= 3;
        let y = (t * 400.0) % 6000.0;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| { for (i, n) in ["Home", "Instances", "Mods"].iter().enumerate() { if ui.selectable_label(self.tab as usize == i, *n).clicked() { self.tab = i as u8; } } });
            match self.tab {
                0 => { ui.add_space(12.0); ui.label(RichText::new("LAUNCH  Fabric Daily 1.21.11").size(32.0).color(Color32::from_rgb(247, 168, 48)));
                    ui.horizontal(|ui| { for (a, b) in [("Changelog", "A Home page with your last instance."), ("Accounts", "Steve_Mock, offline."), ("Health", "A checker for broken mods.")] { ui.group(|ui| { ui.vertical(|ui| { ui.heading(a); ui.label(b); }); }); } }); }
                1 => { egui::ScrollArea::vertical().vertical_scroll_offset(if phase == 1 { y } else { 0.0 }).show_rows(ui, 56.0, 200, |ui, r| { for i in r { ui.group(|ui| { ui.label(format!("Instance {i}")); ui.small("Fabric 1.21.11"); }); } }); }
                _ => { egui::ScrollArea::vertical().vertical_scroll_offset(y.min(11000.0)).show_rows(ui, 30.0, 300, |ui, r| { for i in r { ui.horizontal(|ui| { ui.checkbox(&mut (i % 5 != 0), ""); ui.label(format!("mod-number-{i}")); ui.weak("1.0.0"); }); } }); }
            }
        });
        if self.dlg { egui::Window::new("Delete 3 mods?").collapsible(false).show(ctx, |ui| { ui.label("They go to the trash and can be restored."); }); }
        if t >= self.secs { println!("rss_end {:.1} cpu_s {:.2} wall {}", rss_mb(), cpu_s() - self.cpu0, self.secs); std::process::exit(0); }
        ctx.request_repaint();
    }
}

fn main() {
    let secs: f32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(60.0);
    let o = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 800.0]), ..Default::default() };
    eframe::run_native("spike", o, Box::new(move |_| Ok(Box::new(App { t0: std::time::Instant::now(), started: None, secs, cpu0: 0.0, tab: 0, dlg: false })))).unwrap();
}
