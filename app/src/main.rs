// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

#![windows_subsystem = "windows"]

#[cfg(test)]
mod fake;
mod kit;
mod look;
mod meter;
mod net;
mod panel;
mod setup;
mod strip;
mod tray;
mod update;

use eframe::egui::{self, RichText, Ui, vec2};
use kit::{Kit, Settings};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use wry::{NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder};

const BRIDGE: &str = include_str!("bridge.js");

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Install,
    Loading,
    Ready,
    Home,
    Remove,
    Removed,
}

enum Msg {
    Step(String, Option<f32>),
    Checks(bool, u64),
    Installed(Result<(), String>),
    Up(Result<(), String>),
    Asked(Value),
    Answer(u64, Result<Value, String>),
    Found(u64, Result<Option<update::New>, String>),
    Fresh(Option<update::New>),
    News(Option<update::New>),
    Offered(bool),
    Swapped(Result<(), String>),
    Removed(Result<(), String>),
}

struct App {
    page: Page,
    kit: Kit,
    settings: Settings,
    up: bool,
    web: Option<WebView>,
    window: HWND,
    seen: bool,
    tuck: bool,
    leaving: bool,
    pages: WebContext,
    size: egui::Vec2,
    busy: bool,
    step: (String, Option<f32>),
    problem: String,
    fresh: Option<update::New>,
    asked_update: bool,
    offering: bool,
    docker: Option<bool>,
    free: u64,
    icon: bool,
    wipe: bool,
    logo: egui::TextureHandle,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

fn port_for(dir: &Path, s: &Settings) -> u16 {
    let set = std::env::var("PANEL_PORT").ok().or_else(|| std::fs::read(dir.join("port.txt")).ok().map(|b| String::from_utf8_lossy(&b).into_owned()));
    set.and_then(|t| t.replace(['\0', '\u{feff}', '\u{fffd}'], "").trim().parse().ok()).filter(|p| *p > 0).unwrap_or(s.port)
}

#[cfg(test)]
use fake::show as open;

#[cfg(not(test))]
fn open(what: &str) {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0]).collect() };
    unsafe { ShellExecuteW(std::ptr::null_mut(), w("open").as_ptr(), w(what).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

fn open_outside(address: &str) {
    if address.starts_with("https://") || address.starts_with("http://") {
        open(address);
    }
}

fn asked_for(flag: &str) -> bool {
    std::env::args().any(|a| a == flag)
}

impl App {
    fn new(cc: &eframe::CreationContext, dir: PathBuf, page: Page) -> App {
        look::setup(&cc.egui_ctx);
        let settings = Settings::load(&dir);
        look::paint(&cc.egui_ctx, page == Page::Home && settings.dark);
        let art = image::load_from_memory(include_bytes!("../assets/logo.png")).map(|i| i.to_rgba8()).unwrap_or_default();
        let size = [art.width() as usize, art.height() as usize];
        let logo = cc.egui_ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied(size, &art), egui::TextureOptions::LINEAR);
        let (tx, rx) = channel();
        let kit = Kit { port: port_for(&dir, &settings), dir };
        let pages = WebContext::new(Some(kit.dir.join("web")));
        let mut app = App {
            page,
            kit,
            settings,
            up: false,
            web: None,
            window: match cc.window_handle().map(|h| h.as_raw()) {
                Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as HWND,
                _ => std::ptr::null_mut(),
            },
            seen: true,
            tuck: page == Page::Home && asked_for("--background"),
            leaving: false,
            pages,
            size: egui::Vec2::ZERO,
            busy: false,
            step: (String::new(), None),
            problem: String::new(),
            fresh: None,
            asked_update: false,
            offering: false,
            docker: None,
            free: 0,
            icon: true,
            wipe: false,
            logo,
            tx,
            rx,
        };
        if page == Page::Install {
            app.look_around(&cc.egui_ctx);
        }
        if page == Page::Home {
            tray::start(app.kit.clone(), app.window);
            app.watch(&cc.egui_ctx);
            app.begin(&cc.egui_ctx);
        }
        app
    }

    fn work(&self, ctx: &egui::Context, job: impl FnOnce(&Sender<Msg>) -> Msg + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let m = job(&tx);
            let _ = tx.send(m);
            ctx.request_repaint();
        });
    }

    fn stepper(tx: &Sender<Msg>, ctx: &egui::Context) -> impl Fn(&str, Option<f32>) + use<> {
        let (tx, ctx) = (tx.clone(), ctx.clone());
        move |t: &str, p: Option<f32>| {
            let _ = tx.send(Msg::Step(t.into(), p));
            ctx.request_repaint();
        }
    }

    fn look_around(&mut self, ctx: &egui::Context) {
        let dir = self.kit.dir.clone();
        self.work(ctx, move |_| Msg::Checks(kit::docker_exe().is_some(), setup::free_gb(&dir)));
    }

    fn watch(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            loop {
                if let Ok(new) = update::find() {
                    let _ = tx.send(Msg::News(new));
                    ctx.request_repaint();
                }
                std::thread::sleep(Duration::from_secs(6 * 3600));
            }
        });
    }

    fn news(&self) -> Option<String> {
        self.fresh.as_ref().filter(|_| self.up || (!self.problem.is_empty() && !self.busy)).map(|n| n.tag.clone())
    }

    fn offer(&mut self, ctx: &egui::Context) {
        if !std::mem::replace(&mut self.offering, true) {
            let kit = self.kit.clone();
            self.work(ctx, move |_| Msg::Offered(!(kit.running() && kit.testing()) || tray::sure("A test is not finished. The update interrupts it, and it goes on afterwards.\n\nUpdate now?")));
        }
    }

    fn update_now(&mut self, ctx: &egui::Context) {
        if let Some(new) = self.fresh.clone().filter(|_| !self.busy) {
            self.problem.clear();
            (self.web, self.up, self.asked_update) = (None, false, true);
            self.step = ("Downloading".into(), None);
            self.renew(ctx, new, false);
        }
    }

    fn begin(&mut self, ctx: &egui::Context) {
        if self.settings.auto_update && !asked_for("--updated") && !asked_for("--background") {
            self.busy = true;
            self.step = ("Looking for a new version".into(), None);
            self.work(ctx, |_| Msg::Fresh(update::find().ok().flatten()));
        } else {
            self.power_on(ctx);
        }
    }

    fn power_on(&mut self, ctx: &egui::Context) {
        self.busy = true;
        self.problem.clear();
        self.step = ("Starting DuckyProbe".into(), None);
        let (kit, c) = (self.kit.clone(), ctx.clone());
        self.work(ctx, move |tx| Msg::Up(setup::unpack(&kit.dir).and_then(|_| kit.start(&App::stepper(tx, &c))).and_then(|_| panel::wait(&kit))));
    }

    fn hear(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Step(t, p) => self.step = (t, p),
                Msg::Checks(d, f) => (self.docker, self.free) = (Some(d), f),
                Msg::Installed(r) => {
                    self.busy = false;
                    match r {
                        Ok(()) => self.page = Page::Ready,
                        Err(e) => self.problem = e,
                    }
                }
                Msg::Up(r) => {
                    self.busy = false;
                    match r {
                        Ok(()) => self.up = true,
                        Err(e) => self.problem = e,
                    }
                }
                Msg::Asked(v) => self.asked(ctx, &v),
                Msg::Answer(id, r) => self.answer(id, r),
                Msg::Found(id, r) => {
                    if let Ok(n) = &r {
                        self.fresh = n.clone();
                    }
                    let words = "Could not look for a new version. Check your internet connection.";
                    self.answer(id, r.map(|n| json!(n.map(|n| n.tag))).map_err(|_| words.into()));
                }
                Msg::News(new) => self.fresh = new,
                Msg::Fresh(Some(new)) => self.renew(ctx, new, true),
                Msg::Fresh(None) => self.power_on(ctx),
                Msg::Offered(yes) => {
                    self.offering = false;
                    if yes && !self.busy {
                        self.update_now(ctx);
                    }
                }
                Msg::Swapped(Ok(())) => {
                    let exe = self.kit.dir.join(update::FILE);
                    let same = self.kit.dir.to_string_lossy().into_owned();
                    match std::process::Command::new(exe).args(["--updated", "--dir", &same]).args((!tray::shown(self.window)).then_some("--background")).spawn() {
                        Ok(_) => {
                            self.leaving = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(e) => {
                            self.asked_update = false;
                            let old = if update::put_back(&self.kit.dir) { "The old one was put back." } else { "If DuckyProbe does not open next time, download it again. Your tests stay." };
                            tell(format!("The update was not installed. Windows did not open the new version. {old} {e}"));
                            self.power_on(ctx);
                        }
                    }
                }
                Msg::Swapped(Err(e)) => {
                    if std::mem::take(&mut self.asked_update) {
                        tell(format!("The update was not installed. {e}"));
                    }
                    self.power_on(ctx);
                }
                Msg::Removed(r) => {
                    self.busy = false;
                    match r {
                        Ok(()) => self.page = Page::Removed,
                        Err(e) => self.problem = e,
                    }
                }
            }
        }
    }

    fn renew(&mut self, ctx: &egui::Context, new: update::New, opening: bool) {
        self.busy = true;
        let (kit, c) = (self.kit.clone(), ctx.clone());
        self.work(ctx, move |tx| {
            if opening && kit.running() && kit.testing() {
                return Msg::Up(kit.start(&App::stepper(tx, &c)).and_then(|_| panel::wait(&kit)));
            }
            Msg::Swapped(update::fetch(&new, &kit.dir, &App::stepper(tx, &c)))
        });
    }

    fn asked(&mut self, ctx: &egui::Context, v: &Value) {
        let id = v["id"].as_u64().unwrap_or(0);
        let value = &v["value"];
        match v["ask"].as_str().unwrap_or("") {
            "settings" => {}
            "set" => {
                self.settings.auto_update = value["auto_update"].as_bool().unwrap_or(self.settings.auto_update);
                self.settings.background = value["background"].as_bool().unwrap_or(self.settings.background);
                self.settings.save(&self.kit.dir);
            }
            "setup_token" => {
                let kit = self.kit.clone();
                return self.work(ctx, move |_| Msg::Answer(id, panel::setup_token(&kit).map(Value::from)));
            }
            "theme" => {
                let dark = value.as_bool().unwrap_or(false);
                if dark != self.settings.dark {
                    self.settings.dark = dark;
                    self.settings.save(&self.kit.dir);
                    look::paint(ctx, dark);
                }
                return self.answer(id, Ok(Value::Null));
            }
            "practice" => return self.answer(id, Ok(Value::from(self.kit.practice()))),
            "local_ai" => {
                let (kit, port) = (self.kit.clone(), value.as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(0));
                if port == 0 {
                    return self.answer(id, Err("This port is not valid.".into()));
                }
                return self.work(ctx, move |_| Msg::Answer(id, panel::open_local_ai(&kit, port).map(|_| Value::Null)));
            }
            "look" => return self.work(ctx, move |_| Msg::Found(id, update::find())),
            "update" if self.fresh.is_none() => return self.answer(id, Err("There is no new version.".into())),
            "update" => return self.update_now(ctx),
            _ => return self.answer(id, Err("Unknown request.".into())),
        }
        let s = &self.settings;
        self.answer(id, Ok(json!({ "auto_update": s.auto_update, "background": s.background })));
    }

    fn answer(&self, id: u64, r: Result<Value, String>) {
        let (good, v) = match r {
            Ok(v) => (true, v),
            Err(e) => (false, json!(e)),
        };
        if let Some(w) = &self.web {
            let _ = w.evaluate_script(&format!("window.duckyprobe.hear({id}, {good}, {v})"));
        }
    }

    fn show_pages(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let top = if self.news().is_some() { strip::HIGH } else { 0.0 };
        let size = ctx.content_rect().size() - vec2(0.0, top);
        let real = size * ctx.pixels_per_point();
        let area = Rect { position: LogicalPosition::new(0.0, top as f64).into(), size: LogicalSize::new(size.x as f64, size.y as f64).into() };
        if let Some(w) = &self.web {
            if real != self.size {
                self.size = real;
                let _ = w.set_bounds(area);
            }
            return;
        }
        if !self.problem.is_empty() {
            return;
        }
        let home = format!("{}/", self.kit.address());
        let (tx, c, own, own_too, asker) = (self.tx.clone(), ctx.clone(), home.clone(), home.clone(), home.clone());
        let [r, g, b, _] = look::page().to_array();
        let back = (r, g, b, 255);
        let made = setup::load_web_view(&self.kit.dir).then(|| {
            WebViewBuilder::new_with_web_context(&mut self.pages)
                .with_bounds(area)
                .with_background_color(back)
                .with_initialization_script(BRIDGE.replace("VERSION", update::MINE.trim_start_matches('v')))
                .with_ipc_handler(move |r| {
                    if !r.uri().to_string().starts_with(&asker) {
                        return;
                    }
                    if let Ok(v) = serde_json::from_str(r.body()) {
                        let _ = tx.send(Msg::Asked(v));
                        c.request_repaint();
                    }
                })
                .with_navigation_handler(move |to| {
                    let mine = to.starts_with(&own) || to.starts_with("about:") || to.starts_with("blob:");
                    if !mine {
                        open_outside(&to);
                    }
                    mine
                })
                .with_new_window_req_handler(move |to, _| {
                    if to.starts_with(&own_too) || to.starts_with("blob:") {
                        return NewWindowResponse::Allow;
                    }
                    open_outside(&to);
                    NewWindowResponse::Deny
                })
                .with_url(format!("{home}function/tasks/"))
                .build_as_child(frame)
        });
        match made {
            Some(Ok(w)) => (self.web, self.size) = (Some(w), real),
            _ => self.problem = "This PC cannot show the pages in this window. Install the Microsoft Edge WebView2 Runtime, or use the button below.".into(),
        }
    }

    fn closing(&mut self, ctx: &egui::Context) {
        if self.page != Page::Home || self.leaving || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if !self.settings.background || !self.problem.is_empty() {
            return tray::quit();
        }
        tray::hide(self.window);
        if !self.settings.told {
            self.settings.told = true;
            self.settings.save(&self.kit.dir);
            tray::say_where();
        }
    }

    fn rest(&mut self, ctx: &egui::Context) {
        if self.tuck {
            if tray::shown(self.window) {
                self.tuck = false;
                tray::tuck_away(self.window);
            } else {
                ctx.request_repaint();
            }
        }
        let seen = tray::shown(self.window);
        if seen != self.seen {
            self.seen = seen;
            if let Some(w) = &self.web {
                let _ = w.set_visible(seen);
            }
        }
    }

    fn install_page(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            ui.image((self.logo.id(), vec2(120.0, 120.0)));
            ui.add_space(6.0);
            ui.label(RichText::new("DuckyProbe").font(look::bold(31.0)));
            look::soft(ui, "Finds security weaknesses in your own website.");
        });
        look::rule(ui);
        let again = self.kit.dir.join(update::FILE).exists();
        let docker = self.docker.unwrap_or(false);
        if self.docker.is_some() {
            ui.horizontal(|ui| {
                look::dot(ui, if docker { look::green() } else { look::red() });
                ui.label(if docker { "Docker Desktop is installed" } else { "Docker Desktop is missing. DuckyProbe needs it." });
            });
            if !docker {
                ui.horizontal(|ui| {
                    if look::side(ui, "Get Docker Desktop", true) {
                        open("https://www.docker.com/products/docker-desktop/");
                    }
                    if look::side(ui, "Check again", true) {
                        self.look_around(ui.ctx());
                    }
                });
            }
            let room = self.free >= 10;
            ui.horizontal(|ui| {
                look::dot(ui, if room { look::green() } else { look::red() });
                ui.label(if room { "Enough free space (needs about 10 GB)".into() } else { format!("Only {} GB of free space. It needs about 10 GB.", self.free) });
            });
        }
        ui.add_space(10.0);
        look::tick(ui, &mut self.icon, "Put an icon on the desktop");
        look::tick(ui, &mut self.settings.auto_update, "Install new versions automatically");
        look::soft(ui, "You can change this later in the app.");
        if !self.problem.is_empty() {
            ui.add_space(8.0);
            look::bad(ui, &self.problem);
        }
        self.foot(ui, |a, ui| {
            if look::go(ui, if again { "Install again" } else { "Install" }, docker && !a.busy) {
                a.install(ui.ctx());
            }
            if look::side(ui, "Cancel", true) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn install(&mut self, ctx: &egui::Context) {
        self.page = Page::Loading;
        self.busy = true;
        self.problem.clear();
        self.step = ("Copying files".into(), None);
        let (kit, icon, settings, c) = (self.kit.clone(), self.icon, self.settings.clone(), ctx.clone());
        self.work(ctx, move |tx| {
            close_other_window(&kit.dir);
            let r = setup::install(&kit.dir, icon).and_then(|_| {
                settings.save(&kit.dir);
                kit.start(&App::stepper(tx, &c))
            });
            Msg::Installed(r)
        });
    }

    fn loading_page(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(70.0);
            ui.image((self.logo.id(), vec2(96.0, 96.0)));
            ui.add_space(10.0);
            look::title(ui, if self.problem.is_empty() { "Installing DuckyProbe" } else { "The installation stopped" });
        });
        ui.add_space(26.0);
        if self.problem.is_empty() {
            look::bar(ui, &self.step.0, self.step.1);
            ui.add_space(4.0);
            look::soft(ui, "You can close this window. It continues when you open DuckyProbe again.");
        } else {
            look::bad(ui, &self.problem.clone());
            self.foot(ui, |a, ui| {
                if look::go(ui, "Try again", true) {
                    a.install(ui.ctx());
                }
            });
        }
    }

    fn ready_page(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(70.0);
            ui.image((self.logo.id(), vec2(96.0, 96.0)));
            ui.add_space(10.0);
            look::title(ui, "DuckyProbe is installed");
            look::soft(ui, if self.icon { "Next time, open it from the desktop or the Start menu." } else { "Next time, open it from the Start menu." });
        });
        self.foot(ui, |a, ui| {
            if look::go(ui, "Open DuckyProbe", true) {
                let same = a.kit.dir.to_string_lossy().into_owned();
                let _ = std::process::Command::new(a.kit.dir.join(update::FILE)).args(["--updated", "--dir", &same]).spawn();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn foot(&mut self, ui: &mut Ui, buttons: impl FnOnce(&mut App, &mut Ui)) {
        ui.add_space((ui.available_height() - 50.0).max(18.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            buttons(self, ui);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| look::soft(ui, &format!("Version {}", update::MINE.trim_start_matches('v'))));
        });
    }

    fn home_page(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 190.0).max(40.0));
            ui.image((self.logo.id(), vec2(96.0, 96.0)));
            ui.add_space(10.0);
            look::title(ui, if self.problem.is_empty() { "Starting DuckyProbe" } else { "DuckyProbe did not start" });
            ui.add_space(18.0);
            if self.problem.is_empty() {
                let wide = ui.available_width().min(460.0);
                ui.allocate_ui(vec2(wide, 60.0), |ui| ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| look::bar(ui, &self.step.0, self.step.1)));
                return;
            }
            look::bad(ui, &self.problem.clone());
            ui.add_space(14.0);
            if self.up {
                if look::go(ui, "Open in the browser", true) {
                    open(&self.kit.address());
                }
            } else if look::go(ui, "Try again", !self.busy) {
                self.power_on(ui.ctx());
            }
        });
    }

    fn remove_page(&mut self, ui: &mut Ui) {
        look::title(ui, "Remove DuckyProbe");
        ui.add_space(8.0);
        ui.label("This removes the program and its icons from this PC.");
        look::tick(ui, &mut self.wipe, "Also delete my tests and findings, and the 10 GB they use");
        look::soft(ui, if self.wipe { "They cannot be brought back." } else { "Your tests and findings stay in Docker, for when you install DuckyProbe again." });
        if self.busy {
            ui.add_space(14.0);
            look::bar(ui, "Removing", None);
        }
        if !self.problem.is_empty() {
            look::bad(ui, &self.problem.clone());
        }
        self.foot(ui, |a, ui| {
            if look::go(ui, "Remove", !a.busy) {
                a.busy = true;
                a.problem.clear();
                let (kit, wipe) = (a.kit.clone(), a.wipe);
                a.work(ui.ctx(), move |_| {
                    close_other_window(&kit.dir);
                    Msg::Removed(setup::remove(&kit, wipe))
                });
            }
            if look::side(ui, "Cancel", !a.busy) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.hear(ctx);
        self.closing(ctx);
        self.rest(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.up && !self.tuck && tray::shown(self.window) {
            self.show_pages(&ctx, frame);
        }
        if let Some(tag) = self.news() {
            let whole = ui.max_rect();
            let bar = egui::Rect::from_min_size(whole.min, vec2(whole.width(), strip::HIGH));
            if strip::show(ui, bar, &tag) {
                self.offer(&ctx);
            }
            ui.advance_cursor_after_rect(bar);
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(look::page()).inner_margin(egui::Margin::symmetric(32, 24))).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_min_height(ui.available_height());
                match self.page {
                    Page::Install => self.install_page(ui),
                    Page::Loading => self.loading_page(ui),
                    Page::Ready => self.ready_page(ui),
                    Page::Home => self.home_page(ui),
                    Page::Remove => self.remove_page(ui),
                    Page::Removed => {
                        look::title(ui, "DuckyProbe is removed");
                        self.foot(ui, |_, ui| {
                            if look::go(ui, "Close", true) {
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    }
                }
            });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        tray::gone();
        if self.page == Page::Removed {
            setup::remove_self(&self.kit.dir);
        }
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

#[cfg(test)]
fn tell(text: String) {
    fake::show(&text);
}

#[cfg(not(test))]
fn tell(text: String) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_SETFOREGROUND, MessageBoxW};
    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0]).collect() };
    std::thread::spawn(move || unsafe { MessageBoxW(std::ptr::null_mut(), w(&text).as_ptr(), w(tray::BOX).as_ptr(), MB_ICONWARNING | MB_SETFOREGROUND) });
}

fn app_window(dir: &Path, class: Option<&str>) -> HWND {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    let title: Vec<u16> = "DuckyProbe\0".encode_utf16().collect();
    let class: Option<Vec<u16>> = class.map(|c| c.encode_utf16().chain([0]).collect());
    let (class, title) = class.as_ref().map_or((std::ptr::null(), title.as_ptr()), |c| (c.as_ptr(), std::ptr::null()));
    let Ok(ours) = dir.join("DuckyProbe.exe").canonicalize() else { return std::ptr::null_mut() };
    let mut window = std::ptr::null_mut();
    loop {
        window = unsafe { FindWindowExW(std::ptr::null_mut(), window, class, title) };
        if window.is_null() {
            return window;
        }
        let (mut pid, mut path, mut size) = (0, [0u16; 1024], 1024);
        let found = unsafe {
            GetWindowThreadProcessId(window, &mut pid);
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            let read = !process.is_null() && QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut size) != 0;
            if !process.is_null() {
                CloseHandle(process);
            }
            read
        };
        if found && Path::new(&String::from_utf16_lossy(&path[..size as usize])).canonicalize().is_ok_and(|p| p == ours) {
            return window;
        }
    }
}

fn close_other_window(dir: &Path) {
    use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;
    for _ in 0..30 {
        let window = app_window(dir, Some(tray::CLASS));
        if window.is_null() {
            return;
        }
        unsafe { PostMessageW(window, tray::QUIT, 1, 0) };
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn already_open(dir: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name = format!("Local\\DuckyProbe-{}", dir.to_string_lossy().to_lowercase().replace('\\', "/"));
    let w = |s: &str| -> Vec<u16> { std::ffi::OsStr::new(s).encode_wide().chain([0]).collect() };
    let (updated, quiet) = (asked_for("--updated"), asked_for("--background"));
    for turn in 0..120 {
        let h = unsafe { CreateMutexW(std::ptr::null(), 0, w(&name).as_ptr()) };
        if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            return false;
        }
        unsafe { windows_sys::Win32::Foundation::CloseHandle(h) };
        let window = app_window(dir, None);
        if !window.is_null() && (!updated || turn > 11) {
            if !quiet {
                tray::bring(window);
            }
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    true
}

fn other_installer(title: &str) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0]).collect() };
    unsafe { CreateMutexW(std::ptr::null(), 0, w("Local\\DuckyProbe-setup").as_ptr()) };
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return false;
    }
    for _ in 0..20 {
        let window = unsafe { FindWindowW(std::ptr::null(), w(title).as_ptr()) };
        if !window.is_null() {
            tray::bring(window);
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    true
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let here = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    let given = args.iter().position(|a| a == "--dir").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let settled = here.join("files.txt").exists() && here.join("compose.yml").exists();
    let dir = given.unwrap_or_else(|| if settled { here.clone() } else { setup::usual_dir() });
    let page = if args.iter().any(|a| a == "--uninstall") {
        Page::Remove
    } else if settled {
        Page::Home
    } else {
        Page::Install
    };
    if page == Page::Home && already_open(&dir) {
        return Ok(());
    }
    if page == Page::Install
        && let Some(exe) = setup::installed(&dir, update::MINE)
        && std::process::Command::new(exe).spawn().is_ok()
    {
        return Ok(());
    }
    let title = match page {
        Page::Install => "Install DuckyProbe",
        Page::Remove => "Remove DuckyProbe",
        _ => "DuckyProbe",
    };
    if page == Page::Install && other_installer(title) {
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).unwrap_or_default();
    let quiet = page == Page::Home && asked_for("--background");
    let viewport = egui::ViewportBuilder::default().with_title(title).with_icon(icon).with_inner_size(if page == Page::Home { [1560.0, 920.0] } else { [640.0, 620.0] }).with_min_inner_size([520.0, 480.0]).with_resizable(page == Page::Home).with_maximize_button(page == Page::Home);
    let options = eframe::NativeOptions {
        viewport: if quiet { viewport.with_position([-20000.0, -20000.0]).with_active(false) } else { viewport },
        centered: !quiet,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native("DuckyProbe", options, Box::new(move |cc| Ok(Box::new(App::new(cc, dir, page)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, PointerButton, Pos2, RawInput, Shape, ViewportCommand, ViewportEvent, ViewportId};
    use std::sync::atomic::Ordering::Relaxed;

    struct Screen {
        ctx: egui::Context,
        app: App,
        frame: eframe::Frame,
        at: f64,
        orders: Vec<ViewportCommand>,
    }

    fn walk(s: &Shape, to: &mut Vec<(String, Pos2)>) {
        match s {
            Shape::Text(t) => to.push((t.galley.text().into(), t.visual_bounding_rect().center())),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, to)),
            _ => {}
        }
    }

    impl Screen {
        fn new(dir: &Path, page: Page) -> Screen {
            let ctx = egui::Context::default();
            let app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), dir.into(), if page == Page::Home { Page::Remove } else { page });
            let mut s = Screen { ctx, app, frame: eframe::Frame::_new_kittest(), at: 0.0, orders: Vec::new() };
            s.app.page = page;
            s.pass(vec![], false);
            s
        }

        fn pass(&mut self, events: Vec<Event>, close: bool) -> Vec<(String, Pos2)> {
            self.at += 0.1;
            let mut input = RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(640.0, 620.0))), time: Some(self.at), events, ..Default::default() };
            if close {
                input.viewports.entry(ViewportId::ROOT).or_default().events.push(ViewportEvent::Close);
            }
            let (app, frame) = (&mut self.app, &mut self.frame);
            let mut out = self.ctx.run_ui(input, |ui| {
                let ctx = ui.ctx().clone();
                eframe::App::logic(app, &ctx, frame);
                eframe::App::ui(app, ui, frame);
            });
            out.textures_delta.clear();
            self.orders = out.viewport_output.values_mut().flat_map(|v| std::mem::take(&mut v.commands)).collect();
            let mut texts = Vec::new();
            out.shapes.iter().for_each(|s| walk(&s.shape, &mut texts));
            texts
        }

        fn see(&mut self) -> String {
            self.pass(vec![], false);
            self.pass(vec![], false).into_iter().map(|t| t.0 + "\n").collect()
        }

        fn click(&mut self, what: &str) {
            let all = self.pass(vec![], false);
            let pos = all.iter().find(|t| t.0 == what).unwrap_or_else(|| panic!("no {what} in {all:?}")).1;
            self.pass(vec![Event::PointerMoved(pos)], false);
            let mut orders = Vec::new();
            for pressed in [true, false] {
                self.pass(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }], false);
                orders.append(&mut self.orders);
            }
            self.orders = orders;
        }

        fn until(&mut self, what: &str) -> String {
            for _ in 0..200 {
                let text = self.see();
                if text.contains(what) {
                    return text;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("never saw {what}: {}", self.see());
        }

        fn wait(&mut self, done: impl Fn(&Screen) -> bool) {
            for _ in 0..300 {
                self.see();
                if done(self) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("waited too long: {} {:?}", self.see(), self.app.step);
        }

        fn hear(&mut self, m: Msg) {
            self.app.tx.send(m).unwrap();
            self.pass(vec![], false);
        }

        fn closes(&self) -> bool {
            self.orders.contains(&ViewportCommand::Close)
        }
    }

    #[test]
    fn the_port_file_is_read_however_it_was_saved() {
        let _env = fake::ENV.write().unwrap_or_else(|e| e.into_inner());
        let d = fake::folder("port");
        let s = Settings::default();
        assert_eq!(port_for(&d, &s), 8790);
        let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain("8795\r\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        for (bytes, port) in [(b"8795".to_vec(), 8795), (b" 8795\r\n".to_vec(), 8795), (b"\xef\xbb\xbf8795\r\n".to_vec(), 8795), (wide, 8795), (b"0".to_vec(), 8790), (b"99999".to_vec(), 8790), (b"abc".to_vec(), 8790), (vec![], 8790)] {
            std::fs::write(d.join("port.txt"), &bytes).unwrap();
            assert_eq!(port_for(&d, &s), port, "{bytes:?}");
        }
        std::fs::write(d.join("port.txt"), "8795").unwrap();
        unsafe { std::env::set_var("PANEL_PORT", "8801") };
        let set = port_for(&d, &s);
        unsafe { std::env::remove_var("PANEL_PORT") };
        assert_eq!(set, 8801);
    }

    #[test]
    fn only_web_addresses_are_opened() {
        for a in ["https://a.example/ok", "http://b.example/ok", "file:///c:/x-ok", "calc.exe", "javascript:ok", "ms-settings:ok", ""] {
            open_outside(a);
        }
        assert_eq!((fake::shown("a.example/ok"), fake::shown("b.example/ok")), (1, 1));
        assert_eq!(fake::shown("x-ok") + fake::shown("calc") + fake::shown("javascript") + fake::shown("ms-settings"), 0);
    }

    #[test]
    fn the_install_page_says_what_is_missing() {
        let d = fake::folder("page");
        let mut s = Screen::new(&d, Page::Install);
        let t = s.until("free space");
        assert!(t.contains("DuckyProbe") && t.contains("Version 2.") && t.contains("Install\n"));
        s.hear(Msg::Checks(false, 3));
        let t = s.see();
        assert!(t.contains("Docker Desktop is missing") && t.contains("Only 3 GB of free space"), "{t}");
        s.click("Install");
        assert!(s.app.page == Page::Install && !s.app.busy);
        s.click("Get Docker Desktop");
        assert_eq!(fake::shown("docker.com/products/docker-desktop"), 1);
        s.click("Check again");
        s.until("Enough free space");
        s.hear(Msg::Checks(true, 10));
        assert!(s.see().contains("Docker Desktop is installed\n"));
        for _ in 0..2 {
            let (icon, auto) = (s.app.icon, s.app.settings.auto_update);
            s.click("Put an icon on the desktop");
            s.click("Install new versions automatically");
            assert_eq!((s.app.icon, s.app.settings.auto_update), (!icon, !auto));
        }
        std::fs::write(d.join(update::FILE), "x").unwrap();
        s.app.problem = "It went wrong".into();
        let t = s.see();
        assert!(t.contains("Install again") && t.contains("It went wrong"));
        s.click("Cancel");
        assert!(s.closes());
    }

    #[test]
    fn the_steps_of_an_installation_are_shown() {
        let d = fake::folder("steps");
        let mut s = Screen::new(&d, Page::Loading);
        s.app.busy = true;
        s.hear(Msg::Step("Downloading, 1 / 2".into(), Some(0.5)));
        let t = s.see();
        assert!(t.contains("Installing DuckyProbe") && t.contains("Downloading, 1 / 2") && t.contains("50%"), "{t}");
        s.hear(Msg::Installed(Err("No room".into())));
        let t = s.see();
        assert!(t.contains("The installation stopped") && t.contains("No room") && t.contains("Try again") && !s.app.busy);
        s.app.problem.clear();
        s.hear(Msg::Installed(Ok(())));
        assert!(s.see().contains("open it from the desktop or the Start menu"));
        s.app.icon = false;
        let t = s.see();
        assert!(t.contains("open it from the Start menu") && !t.contains("desktop"), "{t}");
    }

    #[test]
    fn the_remove_page_says_what_stays() {
        let d = fake::folder("removing");
        let mut s = Screen::new(&d, Page::Remove);
        assert!(s.see().contains("Your tests and findings stay in Docker"));
        s.click("Also delete my tests and findings, and the 10 GB they use");
        assert!(s.app.wipe && s.see().contains("They cannot be brought back"));
        s.app.busy = true;
        assert!(s.see().contains("Removing"));
        s.click("Cancel");
        assert!(!s.closes());
        s.hear(Msg::Removed(Err("Docker Desktop must be running".into())));
        assert!(s.see().contains("Docker Desktop must be running") && s.app.page == Page::Remove);
        s.click("Cancel");
        assert!(s.closes());
        s.hear(Msg::Removed(Ok(())));
        assert!(s.see().contains("DuckyProbe is removed"));
        s.click("Close");
        assert!(s.closes());
    }

    fn panel() -> fake::Web {
        fake::web(|_, _| fake::page(200, b"{}"))
    }

    fn home(name: &str, rules: &str, port: u16) -> (fake::Rig, Screen) {
        let r = fake::docker_at(name, &format!("{rules}\nps -q|0|abc\npsql|0|0\nport engine|0|127.0.0.1:{port}"), port);
        let mut s = Screen::new(&r.dir, Page::Home);
        s.app.kit = r.kit.clone();
        (r, s)
    }

    #[test]
    fn a_start_that_fails_can_be_tried_again() {
        let w = panel();
        let (r, mut s) = home("again", "compose up -d --no-build|1||no memory|1", w.port);
        s.app.power_on(&s.ctx.clone());
        assert!(s.app.busy);
        let t = s.until("DuckyProbe did not start");
        assert!(t.contains("no memory"));
        assert_eq!(std::fs::read_to_string(r.dir.join("version.txt")).unwrap(), update::MINE);
        s.click("Try again");
        s.wait(|s| s.app.up);
        assert!(s.app.up && !s.app.busy && s.app.problem.is_empty());
        s.app.problem = "This PC cannot show the pages".into();
        s.click("Open in the browser");
        assert_eq!(fake::shown(&r.kit.address()), 1);
    }

    fn next(port: u16, data: &'static [u8]) -> update::New {
        use sha2::Digest;
        let file = json!({ "name": update::FILE, "size": data.len(), "digest": format!("sha256:{}", update::hex(&sha2::Sha256::digest(data))), "browser_download_url": format!("http://127.0.0.1:{port}/f") });
        update::New::of("v9.9.09", &file)
    }

    #[test]
    fn an_update_that_windows_blocks_puts_the_old_program_back() {
        let w = fake::web(|head, _| fake::page(200, if head.contains(" /f ") { b"not a program" } else { b"{}" }));
        let (r, mut s) = home("blocked", "", w.port);
        std::fs::write(r.dir.join(update::FILE), "old").unwrap();
        s.app.up = true;
        s.hear(Msg::News(Some(next(w.port, b"not a program"))));
        assert!(s.see().contains("DuckyProbe 9.9.09 is ready"));
        s.click("Update");
        s.wait(|s| s.app.leaving || (fake::shown("Windows did not open the new version") == 1 && s.app.up));
        assert!(!s.app.leaving && s.app.up);
        assert_eq!(std::fs::read(r.dir.join(update::FILE)).unwrap(), b"old");
        assert_eq!(fake::shown("The update was not installed. Windows did not open the new version"), 1);
    }

    #[test]
    fn a_test_that_runs_is_asked_about_and_not_interrupted() {
        let w = fake::web(|head, _| fake::page(if head.contains(" /f ") { 404 } else { 200 }, b"{}"));
        let (r, mut s) = home("open test", "psql|0|1", w.port);
        s.app.up = true;
        s.hear(Msg::News(Some(next(w.port, b"new"))));
        s.click("Update");
        s.wait(|s| !s.app.offering);
        assert_eq!(fake::shown("The update interrupts it"), 1);
        assert!(s.app.up && !s.app.busy);
        fake::YES.store(true, Relaxed);
        s.click("Update");
        s.wait(|s| fake::shown("The update was not installed. The download was refused (code 404).") == 1 && s.app.up);
        r.rules(&format!("psql|0|1\nps -q|0|abc\nport engine|0|127.0.0.1:{}", w.port));
        s.app.up = false;
        let hits = w.hits.load(Relaxed);
        s.hear(Msg::Fresh(Some(next(w.port, b"new"))));
        s.wait(|s| s.app.up);
        assert!(s.app.up && w.hits.load(Relaxed) == hits + 1);
    }

    #[test]
    fn a_second_press_on_update_does_nothing() {
        let w = fake::web(|_, _| {
            std::thread::sleep(Duration::from_millis(500));
            fake::page(404, b"")
        });
        let (_r, mut s) = home("twice", "", w.port);
        s.app.up = true;
        s.hear(Msg::News(Some(next(w.port, b"new"))));
        for id in [1, 2] {
            s.app.tx.send(Msg::Asked(json!({ "id": id, "ask": "update" }))).unwrap();
        }
        s.see();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(w.hits.load(Relaxed), 1);
    }

    #[test]
    fn the_panel_can_change_the_settings() {
        let (r, mut s) = home("ask", "", fake::free_port());
        let ask = |s: &mut Screen, what: &str, value: Value| s.hear(Msg::Asked(json!({ "id": 1, "ask": what, "value": value })));
        ask(&mut s, "set", json!({ "auto_update": false }));
        ask(&mut s, "set", json!({ "background": false, "auto_update": "x" }));
        ask(&mut s, "theme", json!(true));
        let now = Settings::load(&r.dir);
        assert!(!now.auto_update && !now.background && now.dark);
        assert_eq!(s.ctx.theme(), egui::Theme::Dark);
        ask(&mut s, "theme", Value::Null);
        assert!(!Settings::load(&r.dir).dark);
        assert_eq!(s.ctx.theme(), egui::Theme::Light);
        for (what, value) in [("settings", Value::Null), ("practice", Value::Null), ("local_ai", json!(0)), ("local_ai", json!(70000)), ("local_ai", json!("x")), ("update", Value::Null), ("what", Value::Null), ("", Value::Null)] {
            ask(&mut s, what, value);
        }
        s.app.tx.send(Msg::Asked(json!("odd"))).unwrap();
        s.see();
        assert_eq!(r.asked("local-ai.sh"), 0);
        assert!(!s.app.busy);
        ask(&mut s, "setup_token", Value::Null);
        s.wait(|_| r.asked("logs") == 1);
    }

    #[test]
    fn a_failed_look_keeps_the_version_that_was_found() {
        let (_r, mut s) = home("found", "", fake::free_port());
        s.app.up = true;
        s.hear(Msg::Found(1, Ok(Some(next(1, b"new")))));
        assert!(s.see().contains("9.9.09 is ready"));
        s.hear(Msg::Found(2, Err("offline".into())));
        assert!(s.see().contains("9.9.09 is ready"));
        s.hear(Msg::Found(3, Ok(None)));
        assert!(!s.see().contains("is ready"));
    }

    #[test]
    fn closing_the_window_hides_it_and_says_so_once() {
        let (r, mut s) = home("close", "", fake::free_port());
        s.app.up = true;
        s.pass(vec![], true);
        assert!(s.orders.contains(&ViewportCommand::CancelClose));
        assert!(Settings::load(&r.dir).told);
        s.app.leaving = true;
        s.pass(vec![], true);
        assert!(!s.orders.contains(&ViewportCommand::CancelClose));
        let mut s = Screen::new(&r.dir, Page::Install);
        s.pass(vec![], true);
        assert!(!s.orders.contains(&ViewportCommand::CancelClose));
    }

    #[test]
    fn a_second_start_is_noticed_by_folder() {
        let (a, b) = (fake::folder("one"), fake::folder("two"));
        assert!(!already_open(&a) && !already_open(&b));
        assert!(app_window(&a, None).is_null() && app_window(&a, Some(tray::CLASS)).is_null());
        std::fs::write(a.join(update::FILE), "x").unwrap();
        assert!(app_window(&a, None).is_null());
        close_other_window(&a);
        assert!(!asked_for("--background"));
    }
}
