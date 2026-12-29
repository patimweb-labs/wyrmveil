//! Wyrmveil: shows a screen to somebody who helps, after both have checked
//! that nobody is in between.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod capture;
mod control;
mod hands;
#[allow(dead_code)]
mod icons;
#[allow(dead_code)]
mod lang;
mod life;
mod servers;
mod session_ui;
mod shell;
use session_ui::{card, endpoint, step, Dashboard};
#[allow(dead_code)]
mod theme;
mod update;
#[allow(dead_code)]
mod widgets;
mod window;

use capture::{Capture, Kind, Target};
use eframe::egui::*;
use futures_util::StreamExt;
use lang::{t, tf};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use theme::{look, round, Tone};
use widgets::*;
use wyrmveil_client::{Do, Meeting, Session, View};
use wyrmveil_rtc::libwebrtc::prelude::VideoBuffer;
use wyrmveil_rtc::libwebrtc::video_stream::native::NativeVideoStream;
use wyrmveil_session::{Code, Phase, Rights, Role};

const LOGO: &[u8] = include_bytes!("../assets/icon.png");
/// Smallest and first size.
const FULL: (Vec2, Vec2) = (vec2(360., 600.), vec2(1140., 740.));

pub type Waker = Arc<Mutex<Option<Context>>>;
pub fn wake(w: &Waker) {
    // Not while the lock is held: the window may be drawing.
    let ctx = w.lock().unwrap().clone();
    if let Some(ctx) = ctx {
        ctx.request_repaint()
    }
}
pub fn profile_dir() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("WYRMVEIL_PROFILE") {
        return dir.into();
    }
    let home = if cfg!(windows) { "APPDATA" } else { "HOME" };
    std::path::PathBuf::from(std::env::var_os(home).unwrap_or_else(|| ".".into())).join(".wyrmveil")
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Profile {
    server: String,
    servers: Vec<servers::Saved>,
    theme: String,
    language: String,
    relay_only: bool,
    /// Closing the window leaves the app running.
    tray: bool,
    /// It was said once where the app has gone.
    tray_known: bool,
    /// Look for new versions.
    updates: bool,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            server: String::new(),
            servers: Vec::new(),
            theme: String::new(),
            language: String::new(),
            relay_only: false,
            tray: true,
            tray_known: false,
            updates: true,
        }
    }
}
impl Profile {
    fn load() -> Self {
        let data = std::fs::read(profile_dir().join("settings.json"));
        data.ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    fn save(&self) {
        let dir = profile_dir();
        let _ = self.store(&dir);
    }
    fn store(&self, dir: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(tmp.as_file(), self)?;
        tmp.as_file().sync_all()?;
        tmp.persist(dir.join("settings.json"))
            .map_err(|e| e.error)?;
        Ok(())
    }
}
fn notify(title: String, body: String) {
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new()
            .appname("Wyrmveil")
            .icon("wyrmveil")
            .summary(&title)
            .body(&body)
            .show();
    });
}
fn pictures(ctx: &Context) -> [TextureHandle; 2] {
    let smooth = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
    let art = include_bytes!("../assets/valley.png");
    [("Dragon", LOGO), ("Valley", art)].map(|(name, bytes)| {
        let img = image::load_from_memory(bytes).unwrap().to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let mut img = ColorImage::from_rgba_unmultiplied(size, &img);
        look().tint(&mut img);
        ctx.load_texture(name, img, smooth)
    })
}
/// Fills `area` with the picture, cutting off what does not fit.
fn cover(p: &Painter, texture: &TextureHandle, area: Rect) {
    let ratio = area.aspect_ratio() / texture.aspect_ratio();
    let size = vec2(ratio.min(1.), (1. / ratio).min(1.));
    let from = pos2((1. - size.x) * 0.3, (1. - size.y) * 0.5);
    let part = Rect::from_min_size(from, size);
    p.image(texture.id(), area, part, Color32::WHITE);
}
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    life::open(args == ["--tray"])
}

struct App {
    shell: shell::Shell,
    /// The window is closed, the app goes on.
    hidden: bool,
    quitting: bool,
    /// Frames since the start in the tray.
    frames: u8,
    /// The system starts the app at login.
    at_login: bool,
    normal: window::WindowState,
    logo: Option<TextureHandle>,
    art: Option<TextureHandle>,
    pointers: theme::Pointers,
    profile: Profile,
    dashboard: Dashboard,
    settings: bool,
    book: servers::Book,
    note: Option<(String, Instant)>,
    news: update::News,
    runtime: tokio::runtime::Runtime,
    waker: Waker,
    session: Option<(Role, Session)>,
    code: String,
    check: String,
    capture: Option<Capture>,
    kind: Kind,
    targets: Vec<Target>,
    film: Arc<Mutex<Option<ColorImage>>>,
    film_texture: Option<TextureHandle>,
    preview_texture: Option<TextureHandle>,
    /// The question what the helper may do is open.
    allow: Option<Rights>,
    duration_index: usize,
    asked: bool,
    far: control::Far,
}
impl App {
    fn new(shell: shell::Shell) -> anyhow::Result<Self> {
        let profile = Profile::load();
        theme::set(&profile.theme);
        lang::set(&profile.language);
        Ok(Self {
            shell,
            hidden: false,
            quitting: false,
            frames: 0,
            at_login: false,
            normal: window::WindowState::load(),
            logo: None,
            art: None,
            pointers: Default::default(),
            profile,
            dashboard: Dashboard::default(),
            settings: false,
            book: Default::default(),
            note: None,
            news: update::News::new(),
            runtime: tokio::runtime::Runtime::new()?,
            waker: Default::default(),
            session: None,
            code: String::new(),
            check: String::new(),
            capture: None,
            kind: Kind::Screen,
            targets: vec![],
            film: Default::default(),
            film_texture: None,
            preview_texture: None,
            allow: None,
            duration_index: 1,
            asked: false,
            far: Default::default(),
        })
    }
    fn say(&mut self, s: String) {
        self.note = Some((s, Instant::now()))
    }
    fn view(&self) -> Option<(Role, View)> {
        let (role, s) = self.session.as_ref()?;
        Some((*role, s.view.borrow().clone()))
    }
    /// Somebody sees our screen right now.
    fn shows(&self) -> bool {
        self.view()
            .is_some_and(|(r, v)| r == Role::Host && v.phase == Phase::Viewing)
    }
    fn act(&self, d: Do) {
        if let Some((_, s)) = &self.session {
            let _ = s.act.try_send(d);
        }
    }
    fn pause(&self) {
        if self.shows() {
            self.act(Do::Pause)
        }
    }
    fn begin(&mut self, code: Option<Code>) {
        let Some(broker) = endpoint(&self.profile.server) else {
            return;
        };
        self.leave();
        self.dashboard = Dashboard::default();
        self.profile.save();
        let m = Meeting {
            broker,
            relay_only: self.profile.relay_only,
        };
        let _inside = self.runtime.enter();
        let (role, s) = match code {
            Some(c) => (Role::Helper, wyrmveil_client::helper(m, c)),
            None => (Role::Host, wyrmveil_client::host(m)),
        };
        let (mut view, waker) = (s.view.clone(), self.waker.clone());
        tokio::spawn(async move {
            while view.changed().await.is_ok() {
                wake(&waker)
            }
        });
        self.film = Default::default();
        tokio::spawn(watch(
            s.track.clone(),
            self.film.clone(),
            self.waker.clone(),
        ));
        self.session = Some((role, s));
    }
    /// Dropping the session would end it as well, this is only quicker.
    fn leave(&mut self) {
        self.act(Do::End);
        self.session = None;
        self.capture = None;
        self.film_texture = None;
        self.preview_texture = None;
        self.code.clear();
        self.check.clear();
        self.allow = None;
    }
    fn look_at(&mut self, target: Target) {
        self.pause();
        self.capture = None;
        self.preview_texture = None;
        let _inside = self.runtime.enter();
        self.capture = Some(Capture::start(target, self.waker.clone()));
    }

    fn frame(&mut self, ui: &mut Ui) {
        self.normal.rescue(ui.ctx());
        self.normal.observe(ui.ctx());
        let now = self.view();
        self.dashboard
            .update(ui.ctx(), now.as_ref().map(|(_, v)| v.phase));
        let lost = |c: &Capture| c.lost.load(Ordering::Relaxed);
        if self.capture.as_ref().is_some_and(lost) {
            self.pause();
            let reason = if self
                .capture
                .as_ref()
                .is_some_and(|c| c.kind == Kind::System)
            {
                "Die Aufnahme wurde beendet"
            } else if capture::system_asks() {
                "Freigabe beendet. Bitte Systemrechte prüfen."
            } else {
                "Die Aufnahme wurde beendet"
            };
            self.capture = None;
            self.preview_texture = None;
            self.say(t(reason).into());
        }
        if now.as_ref().is_some_and(|(_, v)| v.phase == Phase::Ended) {
            self.capture = None;
            self.preview_texture = None;
            self.film_texture = None;
            self.film.lock().unwrap().take();
        }
        self.asked_for_control(ui.ctx(), now.as_ref());
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0., look().bg);
        match now {
            Some((Role::Host, v))
                if matches!(v.phase, Phase::Preview | Phase::Viewing | Phase::Paused) =>
            {
                self.sharing(ui, v)
            }
            Some((Role::Helper, v)) if matches!(v.phase, Phase::Viewing | Phase::Paused) => {
                self.watching(ui, v)
            }
            now => self.side(ui, now),
        }
        if self.settings {
            self.settings_dialog(ui.ctx())
        }
        self.control_dialog(ui.ctx());
        self.always_on_top(ui.ctx());
        self.updates(ui.ctx());
        self.toast(ui);
        let ctx = ui.ctx().clone();
        self.pointers.apply(&ctx);
    }
    fn toast(&mut self, ui: &Ui) {
        let Some((text, at)) = &self.note else { return };
        if at.elapsed() > Duration::from_secs(5) {
            self.note = None;
            return;
        }
        // An area keeps the width of the text before, so this one says its own.
        let font = TextStyle::Body.resolve(ui.style());
        let galley = (ui.painter()).layout_no_wrap(text.clone(), font, look().text);
        let width = (galley.size().x + 1.).min(ui.ctx().content_rect().width() - 64.);
        Area::new(Id::unique("note"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0., -22.))
            .order(Order::Tooltip)
            .show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(look().tile)
                    .stroke(Stroke::new(1., look().edge))
                    .corner_radius(round(10))
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.label(text.as_str())
                    })
            });
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
    /// Picture on the left, one thing to do on the right.
    fn side(&mut self, ui: &mut Ui, now: Option<(Role, View)>) {
        let area = ui.max_rect();
        let narrow = area.width() < 800.;
        let cut = if narrow {
            pos2(area.right(), area.top() + 130.)
        } else {
            pos2(
                area.left() + (area.width() * 0.54).clamp(area.width() - 580., area.width() - 430.),
                area.bottom(),
            )
        };
        let art = Rect::from_min_max(area.min, cut);
        let p = ui.painter().with_clip_rect(art);
        if let (Some(a), Some(logo)) = (&self.art, &self.logo) {
            cover(&p, a, art);
            // Darker behind the name.
            let mut mesh = Mesh::default();
            let top = art.bottom() - 220_f32.min(art.height());
            for (x, y, c) in [
                (art.left(), top, Color32::TRANSPARENT),
                (art.right(), top, Color32::TRANSPARENT),
                (art.right(), art.bottom(), look().bg),
                (art.left(), art.bottom(), look().bg),
            ] {
                mesh.colored_vertex(pos2(x, y), c);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            p.add(mesh);
            let size = if narrow { 48. } else { 66. };
            let at = art.left_bottom() + vec2(36., -size - if narrow { 14. } else { 44. });
            let whole = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
            let place = Rect::from_min_size(at, Vec2::splat(size));
            p.image(logo.id(), place, whole, Color32::WHITE);
            let x = place.right() + 18.;
            let y = place.center().y;
            let width = art.right() - x - 16.;
            line(
                &p,
                pos2(x, y - 12.),
                width,
                "Wyrmveil",
                bold(28.),
                look().text,
            );
            let under = t("Fernhilfe mit Einmalcode");
            let font = FontId::proportional(14.5);
            line(&p, pos2(x, y + 18.), width, under, font, look().text);
        }
        let rest = if narrow {
            Rect::from_min_max(pos2(area.left(), cut.y), area.max)
        } else {
            Rect::from_min_max(pos2(cut.x, area.top()), area.max)
        };
        look().backdrop(ui.painter(), rest);
        let inner = rest.shrink2(vec2(if narrow { 24. } else { 40. }, 24.));
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                let width = ui.available_width();
                ui.set_width(width);
                if !narrow {
                    ui.add_space(
                        ((inner.height() - if now.is_none() { 565. } else { 405. }) * 0.42).max(0.),
                    );
                }
                if let Some((_, v)) = &now {
                    match v.phase {
                        Phase::Verifying => step(ui, 2),
                        Phase::Ended => (),
                        _ => step(ui, 1),
                    }
                }
                match now {
                    None => self.start(ui, width),
                    Some((role, v)) => match (v.phase, role) {
                        (Phase::Verifying, Role::Host) => self.compare(ui, v, width),
                        (Phase::Verifying, _) => self.tell(ui, v, width),
                        (Phase::Ended, _) => self.over(ui, v, width),
                        _ => self.wait(ui, role, v, width),
                    },
                }
            })
        });
    }
    fn start(&mut self, ui: &mut Ui, width: f32) {
        let tabs = ["Fernhilfe", "Meine Server"];
        if let Some(tab) = segments(ui, &tabs, Some(usize::from(self.book.open))) {
            self.book.open = tab == 1;
        }
        ui.add_space(12.);
        if self.book.open {
            self.server_book(ui, width);
            self.settings_button(ui, width);
            return;
        }
        ui.label(title(t("Was möchtest du tun?"), 26.));
        ui.add_space(10.);
        ui.label(RichText::new(t("Server")).color(look().dim).size(13.));
        let server = &mut self.profile.server;
        field(
            ui,
            "server",
            icons::SERVER,
            server,
            "hilfe.example",
            width,
            false,
        );
        let ready = endpoint(&self.profile.server).is_some();
        if self.profile.server.trim().is_empty() {
            hint(ui, t("Adresse des Vermittlers, den ihr beide benutzt."));
        } else if !ready {
            callout(
                ui,
                icons::CIRCLE_ALERT,
                look().red,
                "Ungültige Serveradresse",
            );
        }
        ui.add_space(12.);
        let mut create = false;
        card(ui, width, icons::MONITOR_UP, "Hilfe erhalten", |ui, w| {
            hint(ui,t("Du zeigst deinen Bildschirm. Vorher prüfst du, wer zusieht und was zu sehen ist."));
            ui.add_space(5.);
            create = ui
                .add_enabled(
                    ready,
                    btn(icons::KEY_ROUND, "Code erzeugen", Tone::Primary).width(w),
                )
                .clicked();
        });
        if create {
            self.begin(None);
            return;
        }
        ui.add_space(8.);
        let mut connect = None;
        card(ui, width, icons::EYE, "Hilfe geben", |ui, w| {
            let code = field(
                ui,
                "code",
                icons::KEY_ROUND,
                &mut self.code,
                "Code der anderen Person",
                w,
                false,
            );
            let enter = code.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let parsed = Code::read(&self.code);
            if !self.code.is_empty() && parsed.is_none() {
                hint(ui, t("Der Code hat zwölf Ziffern."));
            }
            let give = btn(icons::EYE, "Verbinden", Tone::On).width(w);
            if (ui.add_enabled(ready && parsed.is_some(), give).clicked() || enter) && ready {
                connect = parsed;
            }
        });
        if let Some(c) = connect {
            self.begin(Some(c));
            return;
        }
        ui.add_space(8.);
        self.settings_button(ui, width);
    }
    fn settings_button(&mut self, ui: &mut Ui, width: f32) {
        let more = btn(icons::SETTINGS_2, "Einstellungen", Tone::Ghost).width(width);
        if ui.add(more).clicked() {
            self.at_login = shell::login::on(life::PROGRAM);
            self.settings = true;
        }
    }
    fn wait(&mut self, ui: &mut Ui, role: Role, v: View, width: f32) {
        let Some(code) = v.code.filter(|_| role == Role::Host) else {
            ui.horizontal(|ui| {
                ui.add(Spinner::new().color(look().mint));
                ui.label(title(t("Verbindung wird aufgebaut"), 20.));
            });
            ui.add_space(14.);
            if ui
                .add(btn(icons::X, "Abbrechen", Tone::Plain).width(width))
                .clicked()
            {
                self.leave()
            }
            return;
        };
        ui.label(title(t("Dein Code"), 26.));
        hint(ui, t("Gib ihn nur der Person, die dir helfen soll."));
        ui.add_space(8.);
        let size = (width / 9.).clamp(24., 44.);
        ui.label(
            RichText::new(code.show())
                .font(bold(size))
                .color(look().gold),
        );
        if let Some(until) = v.until {
            let s = until.saturating_duration_since(Instant::now()).as_secs();
            let left = format!("{}:{:02}", s / 60, s % 60);
            hint(ui, &tf("Noch {} gültig", &[&left]));
            let remain = until
                .saturating_duration_since(Instant::now())
                .as_secs_f32();
            ui.add(
                ProgressBar::new(remain / wyrmveil_session::CODE_LIFE.as_secs_f32())
                    .desired_width(width)
                    .desired_height(5.)
                    .fill(if s < 30 { look().gold } else { look().mint }),
            );
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
        ui.add_space(8.);
        if ui
            .add(btn(icons::COPY, "Kopieren", Tone::Primary).width(width))
            .clicked()
        {
            ui.ctx().copy_text(code.show());
            self.say(t("Kopiert").into());
        }
        if ui
            .add(btn(icons::REFRESH_CW, "Neu erzeugen", Tone::Plain).width(width))
            .clicked()
        {
            self.begin(None);
            return;
        }
        if ui
            .add(btn(icons::X, "Abbrechen", Tone::Ghost).width(width))
            .clicked()
        {
            self.leave()
        }
    }
    /// The host compares.
    fn compare(&mut self, ui: &mut Ui, v: View, width: f32) {
        ui.label(title(t("Ist das wirklich dein Helfer?"), 24.));
        ui.add_space(4.);
        ui.label(t("Dein Helfer sieht jetzt eine Nummer. Lass sie dir am Telefon vorlesen oder auf einem anderen Weg schicken, und gib sie hier ein."));
        ui.add_space(8.);
        let text = &mut self.check;
        let input = field(
            ui,
            "check",
            icons::SHIELD_CHECK,
            text,
            "Nummer oder Prüftext",
            width,
            false,
        );
        if v.unreadable && self.check.is_empty() {
            callout(
                ui,
                icons::CIRCLE_ALERT,
                look().red,
                t("Das ist unvollständig oder vertippt."),
            );
        }
        let go = btn(icons::CHECK, "Prüfen", Tone::Primary).width(width);
        let enter = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let filled = !self.check.trim().is_empty();
        if (ui.add_enabled(filled, go).clicked() || enter) && filled {
            let text = std::mem::take(&mut self.check);
            self.act(Do::Check(text));
        }
        if ui
            .add(btn(icons::X, "Beenden", Tone::Ghost).width(width))
            .clicked()
        {
            self.leave()
        }
    }
    /// The helper sends the text.
    fn tell(&mut self, ui: &mut Ui, v: View, width: f32) {
        if !v.number.is_empty() {
            ui.label(title(t("Nummer vorlesen"), 24.));
            ui.add_space(4.);
            ui.label(t("Lies diese Nummer der Person vor, der du hilfst, zum Beispiel am Telefon. Erst danach kann sie dir etwas zeigen."));
            ui.add_space(10.);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(&v.number)
                        .monospace()
                        .size(34.)
                        .color(look().mint),
                )
            });
            ui.add_space(10.);
            if ui
                .add(btn(icons::COPY, "Kopieren", Tone::Plain).width(width))
                .clicked()
            {
                ui.ctx().copy_text(v.number);
                self.say(t("Kopiert").into());
            }
            if ui
                .add(btn(icons::X, "Beenden", Tone::Ghost).width(width))
                .clicked()
            {
                self.leave()
            }
            return;
        }
        ui.label(title(t("Prüftext schicken"), 24.));
        ui.add_space(4.);
        ui.label(t("Schick diesen Text auf einem anderen Weg an die Person, der du hilfst, zum Beispiel per Messenger. Erst danach kann sie dir etwas zeigen."));
        ui.add_space(8.);
        ui.collapsing(t("Prüftext anzeigen"), |ui| {
            ui.set_max_width(ui.available_width());
            ui.add(Label::new(RichText::new(&v.check).monospace().size(12.5)).wrap());
        });
        ui.add_space(8.);
        if ui
            .add(btn(icons::COPY, "Kopieren", Tone::Primary).width(width))
            .clicked()
        {
            ui.ctx().copy_text(v.check);
            self.say(t("Kopiert").into());
        }
        if ui
            .add(btn(icons::X, "Beenden", Tone::Ghost).width(width))
            .clicked()
        {
            self.leave()
        }
    }
    fn over(&mut self, ui: &mut Ui, v: View, width: f32) {
        ui.label(title(t("Sitzung beendet"), 26.));
        ui.add_space(4.);
        ui.label(t(&v.end));
        self.dashboard.summary(ui);
        ui.add_space(10.);
        if ui
            .add(btn(icons::LOG_OUT, "Zurück", Tone::Primary).width(width))
            .clicked()
        {
            self.leave()
        }
    }
    /// A bar at the bottom, the picture above it. Returns the place for it.
    fn bar(ui: &mut Ui, area: Rect, body: impl FnOnce(&mut Ui)) -> Rect {
        let cut = area.bottom() - 72.;
        let low = Rect::from_min_max(pos2(area.left(), cut), area.max);
        ui.painter().rect_filled(low, 0., look().side);
        look().backdrop(ui.painter(), low);
        look().seam(ui.painter(), low.left_top(), low.right_top());
        let inner = low.shrink2(vec2(18., 16.));
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), body)
        });
        Rect::from_min_max(area.min, pos2(area.right(), cut))
    }
    /// Colour and words say the same.
    fn state(ui: &mut Ui, icon: &str, color: Color32, text: &str) {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            icon_label(ui, icon, 18., color);
            ui.add(Label::new(RichText::new(text).font(bold(14.5)).color(color)).truncate());
        });
    }
    fn sharing(&mut self, ui: &mut Ui, v: View) {
        let on = v.phase == Phase::Viewing;
        let have = self.preview();
        let (mut end, mut go, mut pause, mut other) = (false, false, false, false);
        let controls = v.rights.any();
        let area = self.dashboard.strip(ui, &v, false, None);
        let compact = area.width() < 820.;
        let place = Self::bar(ui, area, |ui| {
            end = ui
                .add(if compact {
                    icon_btn(icons::X, "Beenden", Tone::Off)
                } else {
                    btn(icons::X, "Beenden", Tone::Off)
                })
                .clicked();
            if on {
                pause = ui.add(btn(icons::PAUSE, "Pause", Tone::Primary)).clicked();
                if controls {
                    let b = if compact {
                        icon_btn(icons::MOUSE_POINTER_CLICK, "Steuerung beenden", Tone::Off)
                    } else {
                        btn(icons::X, "Steuerung beenden", Tone::Off)
                    };
                    if ui.add(b).clicked() {
                        self.act(Do::Forbid)
                    }
                } else if v.possible {
                    let tone = if v.asked { Tone::On } else { Tone::Plain };
                    let b = if compact {
                        icon_btn(icons::MOUSE_POINTER_CLICK, "Steuerung erlauben", tone)
                    } else {
                        btn(icons::MOUSE_POINTER_CLICK, "Steuerung erlauben", tone)
                    };
                    if v.asked
                        && ui
                            .add(icon_btn(icons::X, "Anfrage ablehnen", Tone::Off))
                            .clicked()
                    {
                        self.act(Do::Forbid);
                    }
                    if ui.add(b).clicked() {
                        self.duration_index = 1;
                        self.allow = Some(Rights {
                            mouse: true,
                            keyboard: false,
                        })
                    }
                }
            } else {
                let label = if v.phase == Phase::Paused {
                    "Fortsetzen"
                } else {
                    "Freigeben"
                };
                let b = btn(icons::EYE, label, Tone::Primary);
                go = ui.add_enabled(have, b).clicked();
                if have {
                    let b = icon_btn(icons::REFRESH_CW, "Etwas anderes zeigen", Tone::Plain);
                    other = ui.add(b).clicked();
                }
            }
            if controls {
                let (icon, text) = control::words(v.rights, true);
                Self::state(ui, icon, look().gold, t(text));
            } else if on {
                Self::state(
                    ui,
                    icons::EYE,
                    look().mint,
                    t("Dein Helfer sieht dieses Bild"),
                );
            } else {
                Self::state(
                    ui,
                    icons::EYE_OFF,
                    look().gold,
                    t("Dein Helfer sieht nichts"),
                );
            }
        });
        if end {
            return self.leave();
        }
        if pause {
            self.act(Do::Pause)
        }
        if other {
            self.capture = None;
            self.preview_texture = None;
        }
        if go {
            if let Some(c) = &self.capture {
                self.act(Do::Show {
                    source: c.source.clone(),
                    possible: c.can_control(),
                })
            }
        }
        match (&self.preview_texture, &self.capture) {
            (Some(tex), Some(_)) => {
                show(ui, tex, place.shrink(16.));
                if on {
                    let color = if controls { look().gold } else { look().mint };
                    let stroke = Stroke::new(3., color);
                    let edge = place.shrink(2.);
                    ui.painter()
                        .rect_stroke(edge, 0., stroke, StrokeKind::Inside);
                }
            }
            (_, Some(_)) => {
                let at = Rect::from_center_size(place.center(), Vec2::splat(40.));
                ui.put(at, Spinner::new().size(32.).color(look().mint));
            }
            _ => self.choose(ui, place),
        }
    }
    /// Takes over the newest picture. True if there is one to release.
    fn preview(&mut self) -> bool {
        let Some(c) = &self.capture else { return false };
        // Taken in one step, the lock is free again before anything is drawn.
        let img = c.picture.lock().unwrap().take();
        if let Some(img) = img {
            self.preview_texture = self.texture("preview", img);
        }
        self.preview_texture.is_some()
    }
    fn texture(&self, name: &str, img: ColorImage) -> Option<TextureHandle> {
        let ctx = self.waker.lock().unwrap().clone()?;
        Some(ctx.load_texture(name, img, TextureOptions::LINEAR))
    }
    fn system_picker(&mut self, ui: &mut Ui, width: f32) {
        ui.label(t("Nur ansehen"));

        let b = btn(
            icons::MONITOR_UP,
            "Bildschirm oder Fenster auswählen",
            Tone::Primary,
        );
        if ui.add(b.width(width)).clicked() {
            self.look_at(Target {
                kind: Kind::System,
                id: 0,
                title: String::new(),
            })
        }
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            ui.add_space(12.);
            ui.label(t("Bildschirm mit Steuerungsoption"));
            let label = if cfg!(target_os = "macos") {
                "Hauptbildschirm"
            } else {
                "Bildschirm auswählen"
            };
            let b = btn(icons::MOUSE_POINTER_CLICK, label, Tone::Plain);
            if ui.add(b.width(width)).clicked() {
                #[cfg(target_os = "linux")]
                self.look_at(Target {
                    kind: Kind::Portal,
                    id: 0,
                    title: String::new(),
                });
                #[cfg(target_os = "macos")]
                {
                    let access = core_graphics::access::ScreenCaptureAccess;
                    if access.preflight() || access.request() {
                        self.look_at(Target {
                            kind: Kind::Screen,
                            id: core_graphics::display::CGDisplay::main().id.into(),
                            title: String::new(),
                        });
                    } else {
                        self.say(t("Bildschirmaufnahme erlauben").into());
                    }
                }
            }
            #[cfg(target_os = "macos")]
            hint(ui, t("Hauptbildschirm · Bedienungshilfen erforderlich"));
            #[cfg(target_os = "linux")]
            hint(
                ui,
                t("Wayland · RemoteDesktop-Portal und PipeWire erforderlich"),
            );
        }
    }
    fn choose(&mut self, ui: &mut Ui, place: Rect) {
        let width = (place.width() - 48.).min(560.);
        let area = Rect::from_center_size(place.center(), vec2(width, place.height() - 48.));
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            step(ui, 3);
            ui.label(title(t("Was möchtest du zeigen?"), 24.));
            hint(ui, t("Du siehst zuerst selbst eine Vorschau. Dein Helfer kann danach nur zusehen. Steuern darf er erst, wenn du es extra erlaubst."));
            ui.add_space(10.);
            if capture::system_asks() {
                ScrollArea::vertical().max_height(ui.available_height()).show(ui,|ui|{
                    self.system_picker(ui,ui.available_width());
                });
                return;
            }
            let kinds = [Kind::Screen, Kind::Window];
            let at = kinds.iter().position(|k| *k == self.kind);
            let picked = segments(ui, &["Bildschirm", "Fenster"], at);
            if let Some(i) = picked.filter(|i| Some(*i) != at) {
                self.kind = kinds[i];
                self.targets.clear();
            }
            if self.targets.is_empty() {
                self.targets = capture::list(self.kind);
            }
            let mut wanted = None;
            ScrollArea::vertical().max_height(area.height() - 235.).show(ui, |ui| {
                for (i, target) in self.targets.iter().enumerate() {
                    let name = match target.title.trim() {
                            _ if target.kind == Kind::Screen => {
                                format!("{} {}", t("Bildschirm"), i + 1)
                            }
                        "" => format!("{} {}", t("Bildschirm"), i + 1),
                        s => s.chars().take(90).collect(),
                    };
                    if entry(ui, icons::MONITOR, &name, look().text) {
                        wanted = Some(target.clone())
                    }
                }
            });
            if ui.add(btn(icons::REFRESH_CW, "Neu suchen", Tone::Ghost)).clicked() {
                self.targets.clear();
            }
            if let Some(w) = wanted {
                self.targets.clear();
                self.look_at(w)
            }
        });
    }
    fn watching(&mut self, ui: &mut Ui, v: View) {
        if v.phase == Phase::Paused {
            self.film_texture = None;
            self.film.lock().unwrap().take();
        } else {
            let img = self.film.lock().unwrap().take();
            self.dashboard.tick(img.is_some());
            if let Some(img) = img {
                self.film_texture = self.texture("film", img);
            }
        }
        let mut end = false;
        let area = self
            .dashboard
            .strip(ui, &v, true, self.film_texture.as_ref());
        let compact = area.width() < 690.;
        let place = Self::bar(ui, area, |ui| {
            end = ui
                .add(if compact {
                    icon_btn(icons::X, "Beenden", Tone::Off)
                } else {
                    btn(icons::X, "Beenden", Tone::Off)
                })
                .clicked();
            if v.phase == Phase::Viewing && !v.rights.any() && v.possible {
                let label = if v.asked {
                    "Angefragt"
                } else {
                    "Steuerung anfragen"
                };
                let b = if compact {
                    icon_btn(icons::MOUSE_POINTER_CLICK, label, Tone::Plain)
                } else {
                    btn(icons::MOUSE_POINTER_CLICK, label, Tone::Plain)
                };
                if ui.add_enabled(!v.asked, b).clicked() {
                    self.act(Do::Ask)
                }
            }
            if v.phase == Phase::Paused {
                Self::state(ui, icons::EYE_OFF, look().gold, t("Pause"));
            } else if v.rights.any() {
                let (icon, text) = control::words(v.rights, false);
                Self::state(ui, icon, look().gold, t(text));
            } else {
                Self::state(ui, icons::EYE, look().mint, t("Du siehst nur zu"));
            }
        });
        if end {
            return self.leave();
        }
        if let Some(tex) = &self.film_texture {
            let place = show(ui, tex, place);
            if v.phase == Phase::Viewing {
                self.reach(ui, place, v.rights)
            }
            return;
        }
        let text = if v.phase == Phase::Paused {
            t("Die andere Person zeigt gerade nichts")
        } else {
            t("Das Bild kommt gleich")
        };
        let at = place.center();
        symbol(
            ui.painter(),
            at - vec2(0., 26.),
            icons::EYE_OFF,
            40.,
            look().dim,
        );
        let font = FontId::proportional(16.);
        let below = at + vec2(0., 20.);
        ui.painter()
            .text(below, Align2::CENTER_CENTER, text, font, look().dim);
    }
    fn settings_dialog(&mut self, ctx: &Context) {
        let before = serde_json::to_string(&self.profile).unwrap_or_default();
        let (closed, _) = modal(ctx, icons::SETTINGS_2, t("Einstellungen"), 460., |ui| {
            let height = (ctx.content_rect().height() - 190.).max(200.);
            ScrollArea::vertical()
                .max_height(height)
                .min_scrolled_height(height.min(520.))
                .show(ui, |ui| {
                    let width = ui.available_width() - 10.;
                    ui.set_width(width);
                    self.life_settings(ui);
                    ui.add_space(10.);
                    ui.label(RichText::new(t("Design")).color(look().dim).size(13.));
                    Grid::new("themes").spacing(vec2(8., 8.)).show(ui, |ui| {
                        for (i, th) in theme::ALL.iter().enumerate() {
                            if theme_card(ui, th, (width - 8.) / 2.) {
                                self.profile.theme = th.id.into();
                                theme::set(th.id);
                                style(ctx);
                                let [logo, art] = pictures(ctx);
                                (self.logo, self.art) = (Some(logo), Some(art));
                            }
                            if i % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                    ui.label(RichText::new(t("Sprache")).color(look().dim).size(13.));
                    let now = lang::name(&self.profile.language).to_owned();
                    choice(ui, "language", &now, |ui| {
                        for code in std::iter::once("").chain(lang::ALL.iter().map(|l| l.0)) {
                            let on = self.profile.language == code;
                            if ui.selectable_label(on, lang::name(code)).clicked() {
                                self.profile.language = code.into();
                                lang::set(code);
                            }
                        }
                    });
                    ui.add_space(4.);
                    switch(ui, &mut self.profile.relay_only, "Eigene Adresse verbergen");
                    hint(ui, t("Das Bild läuft dann immer über den Server."));
                    ui.add_space(4.);

                    ui.add_space(6.);
                    self.update_settings(ui);
                });
        });
        if before != serde_json::to_string(&self.profile).unwrap_or_default() {
            self.profile.save()
        }
        if closed {
            self.settings = false
        }
    }
}
/// The whole picture, as large as it fits. Returns where it is.
fn show(ui: &Ui, tex: &TextureHandle, area: Rect) -> Rect {
    let size = tex.size_vec2();
    let k = (area.width() / size.x).min(area.height() / size.y);
    let place = Rect::from_center_size(area.center(), size * k);
    let whole = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
    ui.painter().image(tex.id(), place, whole, Color32::WHITE);
    place
}
type Tracks =
    tokio::sync::watch::Receiver<Option<wyrmveil_rtc::libwebrtc::video_track::RtcVideoTrack>>;
/// Keeps only the newest picture, and none as soon as the track is taken away.
async fn watch(mut tracks: Tracks, film: Arc<Mutex<Option<ColorImage>>>, waker: Waker) {
    loop {
        let track = tracks.borrow_and_update().clone();
        *film.lock().unwrap() = None;
        wake(&waker);
        if let Some(track) = track {
            let mut frames = NativeVideoStream::new(track);
            loop {
                tokio::select! {
                    biased;
                    c = tracks.changed() => {
                        if c.is_err() {
                            return;
                        }
                        break;
                    }
                    Some(f) = frames.next() => {
                        let b = f.buffer.to_i420();
                        // The size is up to the other side.
                        if (2..=8192).contains(&b.width()) && (2..=8192).contains(&b.height()) {
                            *film.lock().unwrap() = Some(capture::image(&b));
                            wake(&waker);
                        }
                    }
                }
            }
        } else if tracks.changed().await.is_err() {
            return;
        }
    }
}
#[test]
fn servers_are_typed_in_many_ways() {
    let right = "wss://hilfe.example/v1/session";
    for s in ["hilfe.example", " https://hilfe.example/ ", right] {
        assert_eq!(endpoint(s).as_deref(), Some(right));
    }
    // Never quietly without encryption.
    assert!(endpoint("http://a").is_none());
}
