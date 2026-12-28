//! How the app sits in the system: symbol in the tray, start at login, and
//! only one running copy. Knows nothing about the rest of the app, so that the
//! other Wyrm programs can use the same file.
#[cfg(not(windows))]
use anyhow::Context as _;
use anyhow::Result;
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Started by the system at login: only the symbol appears.
pub const IN_TRAY: &str = "--tray";
/// Wayland cannot hide a window. On Linux it is closed and made anew instead,
/// elsewhere it is hidden.
pub const REOPENS: bool = cfg!(target_os = "linux");

#[derive(Clone, Copy)]
pub struct Program {
    /// Lower case, also the name of the icon and of the desktop file.
    pub id: &'static str,
    pub name: &'static str,
    /// Reverse domain name for macOS.
    #[cfg_attr(windows, allow(dead_code))]
    pub bundle: &'static str,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Show,
    /// The line of the app itself, such as the microphone.
    Extra,
    Quit,
}
/// What the menu shows.
#[derive(Clone, Default, PartialEq)]
pub struct Menu {
    pub show: String,
    /// Label and whether it is ticked. None hides the line.
    pub extra: Option<(String, bool)>,
    pub quit: String,
    pub tip: String,
}
type Wake = Arc<dyn Fn() + Send + Sync>;
/// Sends an event and wakes the window, which may be asleep.
#[derive(Clone)]
struct Bell(Sender<Event>, Arc<std::sync::Mutex<Option<Wake>>>);
impl Bell {
    fn ring(&self, e: Event) {
        let _ = self.0.send(e);
        let wake = self.1.lock().unwrap().clone();
        if let Some(wake) = wake {
            wake()
        }
    }
}
pub struct Shell {
    pub events: Receiver<Event>,
    bell: Bell,
    /// Whether somebody can really see the symbol.
    there: Arc<AtomicBool>,
    menu: Menu,
    symbol: Option<system::Symbol>,
    program: Program,
    icon: Icon,
}
#[derive(Clone)]
struct Icon {
    rgba: Vec<u8>,
    size: u32,
}
impl Shell {
    /// `rgba` is a square picture.
    pub fn new(program: Program, rgba: Vec<u8>, size: u32) -> Self {
        let (send, events) = unbounded();
        Self {
            events,
            bell: Bell(send, Default::default()),
            there: Default::default(),
            menu: Default::default(),
            symbol: None,
            program,
            icon: Icon { rgba, size },
        }
    }
    /// On Windows and macOS only while the window library is running.
    pub fn show(&mut self, menu: Menu, at_login: bool) {
        self.menu = menu;
        self.symbol = system::Symbol::new(self, at_login)
            .map_err(|e| eprintln!("Tray: {e:#}"))
            .ok();
    }
    pub fn wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        *self.bell.1.lock().unwrap() = Some(Arc::new(wake));
    }
    /// Without a symbol a closed window could never come back.
    pub fn visible(&self) -> bool {
        self.symbol.is_some() && self.there.load(Ordering::Relaxed)
    }
    pub fn update(&mut self, menu: Menu) {
        if menu != self.menu {
            self.menu = menu;
            if let Some(s) = &mut self.symbol {
                s.update(&self.menu)
            }
        }
    }
    /// Another start of the program shows this window instead.
    pub fn alone(&self, folder: &Path) -> bool {
        instance::alone(folder, self.bell.clone())
    }
}
#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use ksni::blocking::{Handle, TrayMethods};
    use ksni::menu::{CheckmarkItem, StandardItem};
    use ksni::MenuItem;
    pub struct Symbol(Handle<Item>);
    struct Item {
        bell: Bell,
        there: Arc<AtomicBool>,
        /// False while the symbol is being made.
        made: Arc<AtomicBool>,
        menu: Menu,
        program: Program,
        icons: Vec<ksni::Icon>,
    }
    /// The next window may come to the front with it.
    fn token(t: Option<String>) {
        if let Some(t) = t {
            std::env::set_var("XDG_ACTIVATION_TOKEN", t)
        }
    }
    impl ksni::Tray for Item {
        fn id(&self) -> String {
            self.program.id.into()
        }
        fn title(&self) -> String {
            self.program.name.into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            self.icons.clone()
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                title: self.program.name.into(),
                description: self.menu.tip.clone(),
                ..Default::default()
            }
        }
        fn activate(&mut self, _: i32, _: i32, t: Option<String>) {
            token(t);
            self.bell.ring(Event::Show)
        }
        fn menu(&self) -> Vec<MenuItem<Self>> {
            let mut all: Vec<MenuItem<Self>> = vec![StandardItem {
                label: self.menu.show.clone(),
                activate: Box::new(|s: &mut Self, t| {
                    token(t);
                    s.bell.ring(Event::Show)
                }),
                ..Default::default()
            }
            .into()];
            if let Some((label, on)) = &self.menu.extra {
                all.push(
                    CheckmarkItem {
                        label: label.clone(),
                        checked: *on,
                        activate: Box::new(|s: &mut Self, _| s.bell.ring(Event::Extra)),
                        ..Default::default()
                    }
                    .into(),
                );
            }
            all.push(MenuItem::Separator);
            all.push(
                StandardItem {
                    label: self.menu.quit.clone(),
                    activate: Box::new(|s: &mut Self, _| s.bell.ring(Event::Quit)),
                    ..Default::default()
                }
                .into(),
            );
            all
        }
        fn tray_available(&self) {
            self.there.store(true, Ordering::Relaxed)
        }
        fn tray_unavailable(&self, _: ksni::Error) -> bool {
            self.there.store(false, Ordering::Relaxed);
            // Nobody could open a hidden window any more. At login the panel
            // is only late.
            if self.made.load(Ordering::Relaxed) {
                self.bell.ring(Event::Show)
            }
            true
        }
    }
    impl Symbol {
        pub fn new(s: &Shell, at_login: bool) -> Result<Self> {
            let whole = image::RgbaImage::from_raw(s.icon.size, s.icon.size, s.icon.rgba.clone())
                .context("Symbol")?;
            let icons = [22, 32, 48, 64].map(|n| {
                let small =
                    image::imageops::resize(&whole, n, n, image::imageops::FilterType::Lanczos3);
                let mut data = small.into_raw();
                // ARGB in network order.
                for p in data.as_chunks_mut::<4>().0 {
                    p.rotate_right(1)
                }
                ksni::Icon {
                    width: n as i32,
                    height: n as i32,
                    data,
                }
            });
            // The library tells only when the panel is missing.
            s.there.store(true, Ordering::Relaxed);
            let made = Arc::new(AtomicBool::new(false));
            let item = Item {
                bell: s.bell.clone(),
                there: s.there.clone(),
                made: made.clone(),
                menu: s.menu.clone(),
                program: s.program,
                icons: icons.into(),
            };
            // At login the panel may not be there yet.
            let handle = item.assume_sni_available(at_login).spawn();
            if handle.is_err() {
                s.there.store(false, Ordering::Relaxed)
            }
            made.store(true, Ordering::Relaxed);
            Ok(Self(handle?))
        }
        pub fn update(&mut self, menu: &Menu) {
            self.0.update(|i| i.menu = menu.clone());
        }
    }
}
#[cfg(not(target_os = "linux"))]
mod system {
    use super::*;
    use tray_icon::menu::{CheckMenuItem, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
    pub struct Symbol {
        icon: TrayIcon,
        show: MenuItem,
        extra: CheckMenuItem,
        /// Whether the line is part of the menu at the moment.
        with_extra: bool,
        quit: MenuItem,
        menu: tray_icon::menu::Menu,
    }
    impl Symbol {
        pub fn new(s: &Shell, _: bool) -> Result<Self> {
            let show = MenuItem::with_id("show", &s.menu.show, true, None);
            let extra = CheckMenuItem::with_id("extra", "", true, false, None);
            let quit = MenuItem::with_id("quit", &s.menu.quit, true, None);
            let menu = tray_icon::menu::Menu::new();
            menu.append(&show)?;
            menu.append(&PredefinedMenuItem::separator())?;
            menu.append(&quit)?;
            let bell = s.bell.clone();
            MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                bell.ring(match e.id.0.as_str() {
                    "show" => Event::Show,
                    "extra" => Event::Extra,
                    _ => Event::Quit,
                })
            })));
            let bell = s.bell.clone();
            TrayIconEvent::set_event_handler(Some(move |e| {
                // On macOS the click opens the menu, as is usual there.
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = e
                {
                    if cfg!(windows) {
                        bell.ring(Event::Show)
                    }
                }
            }));
            let picture =
                tray_icon::Icon::from_rgba(s.icon.rgba.clone(), s.icon.size, s.icon.size)?;
            let icon = TrayIconBuilder::new()
                .with_icon(picture)
                .with_tooltip(s.program.name)
                .with_menu(Box::new(menu.clone()))
                .with_menu_on_left_click(cfg!(target_os = "macos"))
                .build()?;
            s.there.store(true, Ordering::Relaxed);
            let mut made = Self {
                icon,
                show,
                extra,
                with_extra: false,
                quit,
                menu,
            };
            made.update(&s.menu);
            Ok(made)
        }
        pub fn update(&mut self, m: &Menu) {
            self.show.set_text(&m.show);
            self.quit.set_text(&m.quit);
            if let Some((label, on)) = &m.extra {
                self.extra.set_text(label);
                self.extra.set_checked(*on);
            }
            if m.extra.is_some() != self.with_extra {
                self.with_extra = m.extra.is_some();
                let _ = if self.with_extra {
                    self.menu.insert(&self.extra, 1)
                } else {
                    self.menu.remove(&self.extra)
                };
            }
            let _ = self.icon.set_tooltip(Some(&m.tip));
        }
    }
}
/// A window that is only hidden keeps its place in the Dock of macOS, where a
/// click would do nothing.
pub fn in_dock(_on: bool) {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy as Policy};
        if let Some(main) = objc2::MainThreadMarker::new() {
            let policy = if _on {
                Policy::Regular
            } else {
                Policy::Accessory
            };
            NSApplication::sharedApplication(main).setActivationPolicy(policy);
        }
    }
}
/// Start at login. The system knows whether it is on, nobody else.
pub mod login {
    use super::*;
    /// After an update the running file has another name for a moment.
    fn program() -> Result<PathBuf> {
        let exe = std::env::current_exe()?;
        let text = exe.to_string_lossy();
        Ok(match text.strip_suffix(" (deleted)") {
            Some(t) => t.into(),
            None => exe,
        })
    }
    #[cfg(windows)]
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    #[cfg(windows)]
    pub fn on(p: Program) -> bool {
        windows_registry::CURRENT_USER
            .open(RUN)
            .and_then(|k| k.get_string(p.name))
            .is_ok()
    }
    #[cfg(windows)]
    pub fn set(p: Program, on: bool) -> Result<()> {
        let key = windows_registry::CURRENT_USER.create(RUN)?;
        if on {
            let line = format!("\"{}\" {IN_TRAY}", program()?.display());
            key.set_string(p.name, line)?;
        } else if self::on(p) {
            key.remove_value(p.name)?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    fn file(p: Program) -> Result<PathBuf> {
        let home = PathBuf::from(std::env::var_os("HOME").context("HOME")?);
        Ok(if cfg!(target_os = "macos") {
            home.join("Library/LaunchAgents")
                .join(format!("{}.plist", p.bundle))
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(".config"))
                .join("autostart")
                .join(format!("{}.desktop", p.id))
        })
    }
    #[cfg(not(windows))]
    pub fn on(p: Program) -> bool {
        file(p).is_ok_and(|f| f.is_file())
    }
    #[cfg(not(windows))]
    pub fn set(p: Program, on: bool) -> Result<()> {
        let file = file(p)?;
        if on {
            std::fs::create_dir_all(file.parent().context("Ordner")?)?;
            std::fs::write(&file, entry(p, &program()?.to_string_lossy()))?;
        } else if file.exists() {
            std::fs::remove_file(&file)?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    pub(super) fn entry(p: Program, exe: &str) -> String {
        if cfg!(target_os = "macos") {
            let exe = exe
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            return format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
 <key>Label</key><string>{}</string>
 <key>ProgramArguments</key><array><string>{exe}</string><string>{IN_TRAY}</string></array>
 <key>RunAtLoad</key><true/>
 <key>ProcessType</key><string>Interactive</string>
</dict></plist>
"#,
                p.bundle
            );
        }
        // Quoted for Exec, and then once more as a value of the file.
        let mut quoted = String::new();
        for c in exe.chars() {
            match c {
                '"' | '`' | '$' | '\\' => {
                    quoted.push_str(r"\\");
                    if c == '\\' {
                        quoted.push('\\');
                    }
                    quoted.push(c)
                }
                '%' => quoted.push_str("%%"),
                c => quoted.push(c),
            }
        }
        format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec=\"{quoted}\" {IN_TRAY}\nIcon={}\nTerminal=false\n",
            p.name, p.id
        )
    }
}
mod instance {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::time::Duration;
    const WAIT: Duration = Duration::from_millis(700);
    /// True if no other copy with this profile runs. Otherwise that one shows
    /// its window. The key in the file keeps other users of the computer out.
    pub fn alone(folder: &Path, bell: Bell) -> bool {
        let file = folder.join("instance");
        if call(&file).is_some() {
            return false;
        }
        // Without this the app works as well, only twice.
        if let Err(e) = listen(folder, &file, bell) {
            eprintln!("instance: {e:#}")
        }
        true
    }
    fn call(file: &Path) -> Option<()> {
        let text = std::fs::read_to_string(file).ok()?;
        let (port, key) = text.trim().split_once(' ')?;
        let address = (Ipv4Addr::LOCALHOST, port.parse().ok()?).into();
        let mut s = TcpStream::connect_timeout(&address, WAIT).ok()?;
        s.set_read_timeout(Some(WAIT)).ok()?;
        s.write_all(key.as_bytes()).ok()?;
        let mut answer = [0; 2];
        s.read_exact(&mut answer).ok()?;
        (&answer == b"ok").then_some(())
    }
    fn listen(folder: &Path, file: &Path, bell: Bell) -> Result<()> {
        let mut key = [0; 16];
        getrandom::getrandom(&mut key).map_err(|e| anyhow::anyhow!("{e}"))?;
        let key = hex::encode(key);
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        std::fs::create_dir_all(folder)?;
        let _ = std::fs::remove_file(file);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        write!(options.open(file)?, "{} {key}", door.local_addr()?.port())?;
        std::thread::spawn(move || {
            for s in door.incoming() {
                let Ok(mut s) = s else {
                    std::thread::sleep(WAIT);
                    continue;
                };
                let _ = s.set_read_timeout(Some(WAIT));
                let mut said = vec![0; key.len()];
                let right = s.read_exact(&mut said).is_ok()
                    && bool::from(subtle::ConstantTimeEq::ct_eq(&said[..], key.as_bytes()));
                if right {
                    let _ = s.write_all(b"ok");
                    bell.ring(Event::Show)
                }
            }
        });
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const P: Program = Program {
        id: "probe",
        name: "Probe",
        bundle: "dev.patimweb.probe",
    };
    #[test]
    fn a_second_start_calls_the_first() {
        let folder = std::env::temp_dir().join(format!("wyrm-instance-{}", std::process::id()));
        let (a, b) = (Shell::new(P, vec![], 0), Shell::new(P, vec![], 0));
        assert!(a.alone(&folder));
        assert!(!b.alone(&folder));
        let wait = std::time::Duration::from_secs(2);
        assert_eq!(a.events.recv_timeout(wait), Ok(Event::Show));
        // Left over from a crash, or changed by somebody.
        std::fs::write(folder.join("instance"), "1 00").unwrap();
        assert!(b.alone(&folder));
        assert!(a.events.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    #[cfg(target_os = "linux")]
    fn odd_paths_survive_in_the_login_entry() {
        let e = login::entry(P, "/home/a b/50% $x/wyrm");
        assert!(
            e.contains(r#"Exec="/home/a b/50%% \\$x/wyrm" --tray"#),
            "{e}"
        );
    }
}
