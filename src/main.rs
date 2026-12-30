#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, RichText};
use psychos::setup::{self, Target, MODS_URL};
use psychos::{ping, Relay, ServerStatus, State, DEFAULT_HOST, DEFAULT_PORT};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NAME: &str = if cfg!(feature = "bandits") { "bandits" } else { "psychos" };
/// Only psychos has a modpack so far; bandits just connects.
const HAS_PACK: bool = !cfg!(feature = "bandits");
#[cfg(not(feature = "bandits"))]
const LOGO: &[u8] = include_bytes!("../assets/logo-white.png");
#[cfg(feature = "bandits")]
const LOGO: &[u8] = include_bytes!("../assets/bandits/art.png");
#[cfg(not(feature = "bandits"))]
const ICON: &[u8] = include_bytes!("../assets/icon.png");
#[cfg(feature = "bandits")]
const ICON: &[u8] = include_bytes!("../assets/bandits/icon.png");

#[derive(Clone)]
enum Check {
    Idle,
    Checking,
    Ok(ServerStatus),
    Failed(String),
}

struct App {
    rt: Arc<tokio::runtime::Runtime>,
    relay: Relay,
    host: String,
    on: bool,
    check: Arc<Mutex<Check>>,
    targets: Vec<Target>,
    logo: egui::TextureHandle,
    manifest_url: String,
    pack: Arc<Mutex<Pack>>,
    last_check: Instant,
}

/// What the background work on the modpack has to say.
#[derive(Default)]
struct Pack {
    message: String,
    busy: bool,
    /// The pack check is over: start connecting
    connect: bool,
    /// Updating failed: offer to connect with the old pack
    failed: bool,
    /// A newer pack exists than one that is installed
    update: bool,
}

/// How often to look for a new pack while connected
const RECHECK: Duration = Duration::from_secs(300);

impl App {
    fn new(rt: Arc<tokio::runtime::Runtime>, host: String, manifest_url: String, ctx: &egui::Context) -> Self {
        // psychos: white lettering, tinted to suit the theme. bandits: a picture, shown as it is
        let png = eframe::icon_data::from_png_bytes(LOGO).expect("logo");
        let image = egui::ColorImage::from_rgba_unmultiplied([png.width as usize, png.height as usize], &png.rgba);
        let logo = ctx.load_texture("logo", image, egui::TextureOptions::LINEAR);
        let relay = {
            let _g = rt.enter();
            Relay::new(host.clone())
        };
        App { rt, relay, host, on: false, check: Arc::new(Mutex::new(Check::Idle)), targets: setup::detect(), logo, manifest_url, pack: Default::default(), last_check: Instant::now() }
    }

    /// Switching on: bring an old pack up to date first, then connect.
    fn turn_on(&mut self, ctx: &egui::Context) {
        if !HAS_PACK {
            self.pack.lock().unwrap().connect = true;
            return;
        }
        let targets = self.targets.clone();
        let (pack, url, ctx) = (self.pack.clone(), self.manifest_url.clone(), ctx.clone());
        *pack.lock().unwrap() = Pack { message: "Checking your pack…".into(), busy: true, ..Default::default() };
        std::thread::spawn(move || {
            let say = |m: String| {
                pack.lock().unwrap().message = m;
                ctx.request_repaint();
            };
            let mut done = Pack { connect: true, ..Default::default() };
            match setup::latest(&url) {
                Err(e) => done.message = format!("Could not check for a new pack ({e})."),
                Ok(m) => {
                    let old = setup::outdated(&targets, m.pack);
                    if !old.is_empty() {
                        say(format!("Pack {} is out: {}. Updating. Close Minecraft if it is open.", m.pack, m.changes));
                        match setup::install(&old, &url, &say) {
                            Ok(result) => done.message = result,
                            Err(e) => done = Pack { message: e, failed: true, update: true, ..Default::default() },
                        }
                    } else if targets.iter().any(|t| setup::installed(&t.dir).is_some()) {
                        done.message = format!("Pack {} is installed, Minecraft {}.", m.pack, m.minecraft);
                    } else {
                        done.message = format!("Pack {} is ready. Click Install / update mods.", m.pack);
                    }
                }
            }
            *pack.lock().unwrap() = done;
            ctx.request_repaint();
        });
    }

    /// While connected: say when the server has moved on. The game may be running, so don't touch files.
    fn recheck(&mut self) {
        self.last_check = Instant::now();
        if !HAS_PACK {
            return;
        }
        let (targets, pack, url) = (self.targets.clone(), self.pack.clone(), self.manifest_url.clone());
        std::thread::spawn(move || {
            let Ok(m) = setup::latest(&url) else { return };
            let mut p = pack.lock().unwrap();
            if !p.busy && !setup::outdated(&targets, m.pack).is_empty() {
                p.message = format!("Pack {} is out: {}. Close Minecraft, then click Update.", m.pack, m.changes);
                p.update = true;
            }
        });
    }

    fn connect(&mut self) {
        self.last_check = Instant::now();
        // Prefer 25565; if something else holds it, walk up a few ports.
        for port in DEFAULT_PORT..DEFAULT_PORT + 10 {
            self.rt.block_on(self.relay.start(port));
            if matches!(self.relay.state(), State::Listening { .. }) {
                break;
            }
        }
        if matches!(self.relay.state(), State::Listening { .. }) {
            *self.check.lock().unwrap() = Check::Checking;
            let (check, host) = (self.check.clone(), self.host.clone());
            self.rt.spawn(async move {
                *check.lock().unwrap() = match ping(&host).await {
                    Ok(s) => Check::Ok(s),
                    Err(e) => Check::Failed(e),
                };
            });
        } else {
            self.on = false;
        }
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        let targets: Vec<Target> = self.targets.iter().filter(|t| t.selected).cloned().collect();
        let (status, url, ctx) = (self.pack.clone(), self.manifest_url.clone(), ctx.clone());
        *status.lock().unwrap() = Pack { message: "Starting…".into(), busy: true, ..Default::default() };
        std::thread::spawn(move || {
            let say = |m: String| {
                status.lock().unwrap().message = m;
                ctx.request_repaint();
            };
            let result = setup::install(&targets, &url, &say).unwrap_or_else(|e| e);
            *status.lock().unwrap() = Pack { message: result, ..Default::default() };
            ctx.request_repaint();
        });
    }

    fn setup_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Game setup").strong().size(16.0));
        if self.targets.is_empty() {
            ui.label("No launcher found. Start your launcher once, or choose the folder yourself.");
        }
        for t in &mut self.targets {
            ui.checkbox(&mut t.selected, t.label.clone()).on_hover_text(t.dir.display().to_string());
        }
        let (message, busy, update) = {
            let p = self.pack.lock().unwrap();
            (p.message.clone(), p.busy, p.update)
        };
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy, egui::Button::new(if update { "Update" } else { "Install / update mods" })).clicked() {
                self.start_install(ui.ctx());
            }
            if ui.add_enabled(!busy, egui::Button::new("Choose folder…")).clicked() {
                if let Some(dir) = rfd::FileDialog::new().set_title("Your .minecraft folder or Modrinth instance").pick_folder() {
                    let launcher = dir.join("versions").is_dir();
                    self.targets.push(Target { label: dir.display().to_string(), dir, launcher, selected: true });
                }
            }
        });
        if !message.is_empty() {
            ui.label(message);
        }
        ui.label(RichText::new("Close Minecraft and the launcher first.").weak().small());
    }

    fn turn_off(&mut self) {
        self.relay.stop();
        self.pack.lock().unwrap().connect = false;
        *self.check.lock().unwrap() = Check::Idle;
    }
}

fn switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let size = egui::vec2(120.0, 60.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let radius = 0.5 * rect.height();
    let bg = Color32::from_rgb(90, 90, 100).lerp_to_gamma(Color32::from_rgb(60, 180, 90), t);
    ui.painter().rect_filled(rect, radius, bg);
    let cx = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    ui.painter().circle_filled(egui::pos2(cx, rect.center().y), radius - 5.0, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let connect = std::mem::take(&mut self.pack.lock().unwrap().connect);
        if connect && self.on {
            self.connect();
        }
        if self.on && matches!(self.relay.state(), State::Listening { .. }) && self.last_check.elapsed() >= RECHECK {
            self.recheck();
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(14.0);
                let tint = ui.visuals().strong_text_color();
                if HAS_PACK {
                    ui.add(egui::Image::new(&self.logo).fit_to_exact_size(egui::vec2(240.0, 52.5)).tint(tint));
                } else {
                    ui.add(egui::Image::new(&self.logo).fit_to_exact_size(egui::vec2(300.0, 208.0)).corner_radius(8.0));
                }
                ui.label(RichText::new("Minecraft connector").weak());
                ui.add_space(18.0);

                let before = self.on;
                if switch(ui, &mut self.on).changed() && self.on != before {
                    if self.on { self.turn_on(ctx) } else { self.turn_off() }
                }
                ui.add_space(14.0);

                match self.relay.state() {
                    State::Listening { port } => {
                        ui.label(RichText::new("Connected").color(Color32::from_rgb(60, 180, 90)).size(18.0).strong());
                        ui.add_space(6.0);
                        ui.label("In Minecraft, add a server with this address:");
                        let addr = format!("localhost:{port}");
                        ui.horizontal(|ui| {
                            ui.add_space((ui.available_width() - 190.0).max(0.0) / 2.0);
                            ui.label(RichText::new(&addr).monospace().size(16.0));
                            if ui.small_button("Copy").clicked() {
                                ctx.copy_text(addr);
                            }
                        });
                        ui.add_space(8.0);
                        match self.check.lock().unwrap().clone() {
                            Check::Checking => { ui.label(RichText::new("Checking the server…").weak()); }
                            Check::Ok(s) => { ui.label(format!("Server is up · {}/{} players · {}", s.online, s.max, s.version)); }
                            Check::Failed(e) => { ui.colored_label(Color32::from_rgb(220, 150, 40), format!("Server did not answer ({e}). It may be offline.")); }
                            Check::Idle => {}
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new("Keep this window open while you play.").weak().small());
                    }
                    State::Error(e) => {
                        ui.colored_label(Color32::from_rgb(220, 70, 70), e);
                    }
                    State::Off if self.on => {
                        let failed = self.pack.lock().unwrap().failed;
                        if failed {
                            ui.colored_label(Color32::from_rgb(220, 150, 40), "Your pack is old and could not be updated (see below).");
                            if ui.button("Connect anyway").clicked() {
                                let mut p = self.pack.lock().unwrap();
                                p.failed = false;
                                p.connect = true;
                            }
                        } else {
                            ui.label(RichText::new("Getting ready…").size(18.0));
                        }
                    }
                    State::Off => {
                        ui.label(RichText::new("Off").size(18.0));
                        ui.label(RichText::new("Flip the switch to connect.").weak());
                    }
                }
                ui.add_space(10.0);
                ui.separator();
            });
            if HAS_PACK {
                egui::ScrollArea::vertical().show(ui, |ui| self.setup_panel(ui));
            }
        });
        if self.on {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn main() -> eframe::Result<()> {
    psychos::init_tls();
    let args: Vec<String> = std::env::args().collect();
    let host = arg(&args, "--host").unwrap_or_else(|| DEFAULT_HOST.to_string());
    let rt = Arc::new(tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime"));

    // Headless modes, for testing and for people who prefer a terminal.
    if args.iter().any(|a| a == "--ping") {
        match rt.block_on(ping(&host)) {
            Ok(s) => println!("ok {} {}/{}", s.version, s.online, s.max),
            Err(e) => { eprintln!("failed: {e}"); std::process::exit(1) }
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--detect") {
        for t in setup::detect() {
            println!("{}{} -> {}", if t.selected { "* " } else { "  " }, t.label, t.dir.display());
        }
        return Ok(());
    }
    // --setup <folder> installs into one folder (add --launcher for a .minecraft folder)
    if let Some(dir) = arg(&args, "--setup").filter(|_| HAS_PACK) {
        let target = Target { label: dir.clone(), dir: dir.into(), launcher: args.iter().any(|a| a == "--launcher"), selected: true };
        let url = arg(&args, "--manifest").unwrap_or_else(|| MODS_URL.to_string());
        match setup::install(&[target], &url, &|m| println!("{m}")) {
            Ok(m) => println!("{m}"),
            Err(e) => { eprintln!("failed: {e}"); std::process::exit(1) }
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--headless") {
        let port: u16 = arg(&args, "--port").and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT);
        let mut relay = { let _g = rt.enter(); Relay::new(host.clone()) };
        rt.block_on(relay.start(port));
        println!("{:?} -> {host}", relay.state());
        loop { std::thread::park(); }
    }

    let manifest_url = arg(&args, "--manifest").unwrap_or_else(|| MODS_URL.to_string());
    let _guard = rt.enter();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([400.0, if HAS_PACK { 560.0 } else { 440.0 }]).with_title(NAME).with_icon(eframe::icon_data::from_png_bytes(ICON).expect("icon")),
        ..Default::default()
    };
    eframe::run_native(NAME, options, Box::new(move |cc| Ok(Box::new(App::new(rt, host, manifest_url, &cc.egui_ctx)))))
}
