//! The app goes on while its window is closed.
use super::shell::{self, Event, Shell};
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

pub(super) const PROGRAM: shell::Program = shell::Program {
    id: "wyrmveil",
    name: "Wyrmveil",
    bundle: "dev.patimweb.wyrmveil",
};
/// At login the panel with the symbols may come later than we do.
const PANEL: Duration = Duration::from_secs(30);

/// The window. There can be several one after the other for the same app.
struct Window {
    app: Rc<RefCell<App>>,
}
impl eframe::App for Window {
    /// The window can be transparent for the sake of the overlay, but is not.
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        look().bg.to_normalized_gamma_f32()
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.app.borrow().normal.store()
    }
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.app.borrow_mut().life(ctx)
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.app.borrow_mut().frame(ui)
    }
}
pub fn open(in_tray: bool) -> anyhow::Result<()> {
    let picture = image::load_from_memory(LOGO)?.to_rgba8();
    let (w, h) = picture.dimensions();
    let shell = Shell::new(PROGRAM, picture.clone().into_raw(), w);
    if !shell.alone(&crate::profile_dir()) {
        return Ok(());
    }
    // Pictures and fonts follow with the first window.
    let app = Rc::new(RefCell::new(App::new(shell)?));
    app.borrow_mut().hidden = in_tray;
    if shell::REOPENS {
        let menu = app.borrow().menu();
        app.borrow_mut().shell.show(menu, in_tray);
    }
    loop {
        if shell::REOPENS && app.borrow().hidden && !app.borrow_mut().asleep() {
            return Ok(());
        }
        let viewport = ViewportBuilder::default()
            .with_title(PROGRAM.name)
            .with_app_id(PROGRAM.id)
            .with_inner_size(FULL.1)
            .with_min_inner_size(FULL.0)
            // Only the overlay is, but all windows share this choice.
            .with_transparent(true)
            .with_icon(IconData {
                width: w,
                height: h,
                rgba: picture.clone().into_raw(),
            });
        let options = eframe::NativeOptions {
            viewport: window::WindowState::load().apply(viewport),
            ..Default::default()
        };
        let window = Window { app: app.clone() };
        eframe::run_native(
            PROGRAM.name,
            options,
            Box::new(move |cc| {
                window.app.borrow_mut().awake(&cc.egui_ctx);
                Ok(Box::new(window))
            }),
        )
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        if !(shell::REOPENS && app.borrow().hidden) {
            return Ok(());
        }
    }
}
impl App {
    fn menu(&self) -> shell::Menu {
        let shown = self.shows();
        let show = if self.controlled().any() {
            "Dein Helfer steuert mit"
        } else {
            "Bildschirm wird gezeigt"
        };
        shell::Menu {
            show: t("Wyrmveil öffnen").into(),
            extra: shown.then(|| (t(show).into(), true)),
            quit: t("Wyrmveil beenden").into(),
            tip: if shown { t(show).into() } else { String::new() },
        }
    }
    /// Everything that belongs to the previous window is made anew.
    fn awake(&mut self, ctx: &Context) {
        if !shell::REOPENS {
            let menu = self.menu();
            self.shell.show(menu, self.hidden);
            let ctx = ctx.clone();
            self.shell.wake(move || ctx.request_repaint());
        } else {
            self.hidden = false;
        }
        style(ctx);
        let [logo, art] = pictures(ctx);
        (self.logo, self.art) = (Some(logo), Some(art));
        self.normal = window::WindowState::load();
        self.pointers = Default::default();
        self.film_texture = None;
        self.preview_texture = None;
        *self.waker.lock().unwrap() = Some(ctx.clone());
        self.frames = 0;
    }
    /// Nobody may be watched without seeing it, so a closed window shows nothing.
    fn rest(&mut self) {
        self.pause();
        self.capture = None;
        self.settings = false;
        *self.waker.lock().unwrap() = None;
        if !self.profile.tray_known {
            self.profile.tray_known = true;
            self.profile.save();
            notify(
                t("Wyrmveil läuft weiter").into(),
                t("Öffnen und beenden kannst du es über das Symbol im Tray.").into(),
            );
        }
    }
    /// Runs before every frame, and on Windows and macOS also while hidden.
    fn life(&mut self, ctx: &Context) {
        let menu = self.menu();
        self.shell.update(menu);
        while let Ok(e) = self.shell.events.try_recv() {
            match e {
                Event::Show => {
                    if std::mem::take(&mut self.hidden) {
                        shell::in_dock(true);
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                Event::Extra => self.pause(),
                Event::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quitting
            && !self.hidden
            && self.profile.tray
            && self.shell.visible()
        {
            self.hidden = true;
            self.rest();
            if !shell::REOPENS {
                self.normal.store();
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                shell::in_dock(false);
            }
        }
        // Started at login: the window library insists on showing the first frame.
        if self.hidden && !shell::REOPENS {
            if self.frames < 3 {
                self.frames += 1;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                shell::in_dock(false);
            }
            // For the menu and its tick.
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
    /// Waits without a window. False when the app shall end.
    fn asleep(&mut self) -> bool {
        let since = Instant::now();
        loop {
            match self.shell.events.recv_timeout(Duration::from_millis(500)) {
                Ok(Event::Show) => return true,
                Ok(Event::Extra) => self.pause(),
                Ok(Event::Quit) => return false,
                Err(_) => (),
            }
            let menu = self.menu();
            self.shell.update(menu);
            // Without a symbol only the window is left.
            if !self.shell.visible() && since.elapsed() > PANEL {
                return true;
            }
        }
    }
    /// In the settings, under "Allgemein".
    pub(super) fn life_settings(&mut self, ui: &mut Ui) {
        eyebrow(ui, t("Dieses Gerät"));
        if ui.input(|i| {
            i.viewport().focused == Some(true)
                && i.events
                    .iter()
                    .any(|e| matches!(e, eframe::egui::Event::WindowFocused(true)))
        }) {
            self.at_login = shell::login::on(PROGRAM);
        }
        let mut on = self.at_login;
        if switch(ui, &mut on, "Beim Anmelden starten").changed() {
            match shell::login::set(PROGRAM, on) {
                Ok(()) => {
                    self.at_login = shell::login::on(PROGRAM);
                    if on && self.at_login {
                        self.profile.tray = true;
                    }
                }
                Err(e) => self.say(tf("Autostart nicht geändert: {}", &[&e.to_string()])),
            }
        }
        switch(
            ui,
            &mut self.profile.tray,
            "Beim Schließen im Tray weiterlaufen",
        );
        ui.add_space(4.);
        let (icon, color, message) =
            startup_status(self.at_login, self.profile.tray, self.shell.visible());
        callout(ui, icon, color, message);
        hint(ui, "Jede Bildschirmfreigabe braucht deine Zustimmung.");
    }
}

fn startup_status(login: bool, tray: bool, visible: bool) -> (&'static str, Color32, &'static str) {
    match (login, tray, visible) {
        (false, _, _) => (
            icons::MONITOR,
            look().dim,
            "Autostart aus. Starte Wyrmveil nach der Anmeldung selbst.",
        ),
        (true, _, false) => (
            icons::CIRCLE_ALERT,
            look().gold,
            "Kein Tray verfügbar. Beim Schließen endet Wyrmveil.",
        ),
        (true, false, true) => (
            icons::CIRCLE_ALERT,
            look().gold,
            "Autostart aktiv. Beim Schließen endet Wyrmveil.",
        ),
        (true, true, true) => (
            icons::CHECK,
            look().mint,
            "Wyrmveil startet nach der Anmeldung im Tray.",
        ),
    }
}

#[test]
fn login_status_requires_tray_and_login() {
    for flags in [
        (false, true, true),
        (true, false, true),
        (true, true, false),
    ] {
        assert_ne!(startup_status(flags.0, flags.1, flags.2).0, icons::CHECK);
    }
    assert_eq!(startup_status(true, true, true).0, icons::CHECK);
}
