//! New versions of the app: a note at the top, one click, done. A signed list
//! names version, size and checksum of every file, so neither the network nor
//! the download page has to be trusted. The other Wyrm programs use the same
//! file, only `REPO` and `KEY` differ.
use super::*;
use anyhow::{bail, ensure, Context as _, Result};
use ring::{digest, signature};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const REPO: &str = "https://github.com/patimweb-labs/wyrmveil/releases";
/// The private half signs releases and exists in the build pipeline only.
const KEY: &str = "c960c796721cbffc320eec58e713305858ad7fc2b3c7a3ee1fbe5afcc4440386";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const LARGEST: u64 = 400 << 20;
const AGAIN: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone, Debug, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    Searching,
    /// Nothing newer.
    Current,
    Found(String),
    /// Percent.
    Loading(u8),
    /// The system asks and installs.
    Installing,
    /// Installed, starts with the next launch.
    Ready,
    /// The Windows setup waits for us to go and starts the new version.
    Leave,
    Failed(&'static str),
}
#[derive(Clone, Debug, Deserialize)]
struct Item {
    name: String,
    size: u64,
    sha256: String,
}
#[derive(Clone, Debug, Deserialize)]
struct List {
    version: String,
    files: HashMap<String, Item>,
}
/// How this copy came onto the computer, and so how it is replaced.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Setup,
    Bundle,
    Deb,
    Rpm,
    /// Unpacked by hand. Only the download page helps.
    Loose,
}
impl Way {
    fn here() -> Self {
        if cfg!(windows) {
            return Way::Setup;
        }
        if cfg!(target_os = "macos") {
            return Way::Bundle;
        }
        let packaged = std::env::current_exe().is_ok_and(|p| p.starts_with("/usr/bin"));
        match () {
            _ if !packaged => Way::Loose,
            _ if Path::new("/var/lib/dpkg/status").exists() => Way::Deb,
            _ => Way::Rpm,
        }
    }
    /// Name of the file in the list.
    fn key(self) -> String {
        let kind = match self {
            Way::Deb => "-deb",
            Way::Rpm => "-rpm",
            _ => "",
        };
        format!("{}-{}{kind}", std::env::consts::OS, std::env::consts::ARCH)
    }
}
/// Where to look and whom to believe.
struct Source {
    page: String,
    key: Vec<u8>,
    http: ureq::Agent,
}
impl Source {
    fn official() -> Self {
        Self::new(REPO.into(), hex::decode(KEY).unwrap(), true)
    }
    fn new(page: String, key: Vec<u8>, encrypted: bool) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(20)))
            .timeout_global(Some(Duration::from_secs(1800)))
            .https_only(encrypted)
            .user_agent(life::PROGRAM.name)
            .build();
        Self {
            page,
            key,
            http: config.into(),
        }
    }
    /// The newest version, if it is newer than `than`, and the file for `way`.
    fn search(&self, than: &str, way: Way) -> Result<Option<(String, Option<Item>)>> {
        let url = format!("{}/latest/download/update.txt", self.page);
        let mut answer = self.http.get(&url).call()?;
        let mut text = Vec::new();
        let body = answer.body_mut().as_reader();
        body.take(64 << 10).read_to_end(&mut text)?;
        let list = self.read(&text)?;
        if number(&list.version)? <= number(than)? {
            return Ok(None);
        }
        let mine = list.files.get(&way.key()).cloned();
        Ok(Some((list.version, mine)))
    }
    /// First line: signature. The rest: what was signed.
    fn read(&self, text: &[u8]) -> Result<List> {
        let end = text.iter().position(|b| *b == b'\n').context("signature")?;
        let (sign, body) = (&text[..end], &text[end + 1..]);
        let sign = hex::decode(sign).unwrap_or_default();
        if signature::UnparsedPublicKey::new(&signature::ED25519, &self.key)
            .verify(body, &sign)
            .is_err()
        {
            bail!("signature")
        }
        Ok(serde_json::from_slice(body)?)
    }
    fn load(&self, version: &str, item: &Item, to: &Path, step: &dyn Fn(u8)) -> Result<()> {
        ensure!(item.size > 0 && item.size <= LARGEST, "size");
        let mut new = std::fs::OpenOptions::new();
        let mut file = new.write(true).create_new(true).open(to)?;
        let url = format!("{}/download/v{version}/{}", self.page, item.name);
        let mut answer = self.http.get(&url).call()?;
        let mut body = answer.body_mut().as_reader().take(item.size + 1);
        let mut sum = digest::Context::new(&digest::SHA256);
        let (mut done, mut shown) = (0u64, 0);
        let mut part = vec![0; 128 << 10];
        loop {
            let n = body.read(&mut part)?;
            if n == 0 {
                break;
            }
            sum.update(&part[..n]);
            file.write_all(&part[..n])?;
            done += n as u64;
            let percent = (done * 100 / item.size).min(100) as u8;
            if percent != shown {
                shown = percent;
                step(percent);
            }
        }
        ensure!(done == item.size, "size");
        ensure!(hex::encode(sum.finish()) == item.sha256, "checksum");
        file.sync_all()?;
        Ok(())
    }
    /// The checked file, in a folder that nothing else uses.
    fn fetch(&self, way: Way, than: &str, dir: &Path, step: &dyn Fn(u8)) -> Result<PathBuf> {
        let (version, item) = self.search(than, way)?.context("nothing newer")?;
        let item = item.context("no file for this system")?;
        let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        ensure!(
            !item.name.starts_with('.') && item.name.chars().all(plain),
            "name"
        );
        remove(dir);
        std::fs::create_dir_all(dir)?;
        let file = dir.join(&item.name);
        self.load(&version, &item, &file, step)?;
        Ok(file)
    }
}
fn number(v: &str) -> Result<semver::Version> {
    Ok(semver::Version::parse(v)?)
}
fn remove(path: &Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir_all(path);
}
fn folder() -> PathBuf {
    crate::profile_dir().join("update")
}
/// The whole package this program runs from.
fn bundle() -> Result<PathBuf> {
    let exe = std::env::current_exe()?.canonicalize()?;
    let app = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"));
    Ok(app.context("no bundle")?.to_owned())
}
/// Puts the new package in the place of the old one, or leaves the old one.
fn exchange(new: &Path, target: &Path) -> Result<()> {
    let old = target.with_extension("alt");
    remove(&old);
    std::fs::rename(target, &old)?;
    if let Err(e) = std::fs::rename(new, target) {
        std::fs::rename(&old, target)?;
        bail!(e)
    }
    remove(&old);
    Ok(())
}
fn run(c: &mut Command) -> Result<()> {
    ensure!(c.status()?.success(), "refused or failed");
    Ok(())
}
/// The command a person would type, behind the password window of the system.
fn package_command(way: Way, file: &Path) -> Vec<std::ffi::OsString> {
    let exists = |p: &&str| Path::new(p).exists();
    let tools: &[&str] = match way {
        Way::Deb => &["/usr/bin/apt-get"],
        _ => &["/usr/bin/dnf", "/usr/bin/zypper"],
    };
    let tool = tools.iter().find(|p| exists(p)).unwrap_or(&tools[0]);
    let mut c: Vec<std::ffi::OsString> = vec![tool.into()];
    if tool.ends_with("zypper") {
        c.push("--non-interactive".into());
    }
    c.push("install".into());
    c.push(
        if tool.ends_with("zypper") {
            "--allow-unsigned-rpm"
        } else {
            "-y"
        }
        .into(),
    );
    c.push(file.into());
    c
}
fn install(way: Way, file: &Path) -> Result<State> {
    match way {
        Way::Setup => {
            Command::new(file)
                .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
                .spawn()?;
            return Ok(State::Leave);
        }
        Way::Bundle => {
            let target = bundle()?;
            // Same folder, so the exchange is a rename and never half done.
            let fresh = target.with_extension("neu");
            remove(&fresh);
            let done = run(Command::new("/usr/bin/ditto")
                .args(["-x", "-k"])
                .arg(file)
                .arg(&fresh))
            .and_then(|_| exchange(&fresh.join(target.file_name().context("name")?), &target));
            remove(&fresh);
            done?
        }
        Way::Deb | Way::Rpm => run(Command::new("pkexec").args(package_command(way, file)))?,
        Way::Loose => bail!("by hand"),
    }
    remove(&folder());
    Ok(State::Ready)
}
/// Starts the new version. The caller closes this one.
fn restart(way: Way) -> Result<()> {
    if way == Way::Bundle {
        Command::new("/usr/bin/open")
            .arg("-n")
            .arg(bundle()?)
            .spawn()?;
    } else {
        // The running file may already be gone, its name is not.
        Command::new(Path::new("/usr/bin").join(life::PROGRAM.id)).spawn()?;
    }
    Ok(())
}

pub(super) struct News {
    state: Arc<Mutex<State>>,
    search_at: Instant,
    /// Version or problem whose note was closed.
    later: String,
}
impl News {
    pub fn new() -> Self {
        // What the setup of the last update left behind.
        remove(&folder());
        Self {
            state: Default::default(),
            search_at: Instant::now(),
            later: String::new(),
        }
    }
    fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }
    fn busy(&self) -> bool {
        use State::*;
        matches!(
            self.state(),
            Searching | Loading(_) | Installing | Ready | Leave
        )
    }
    /// `quiet` keeps problems to itself: nobody asked.
    fn search(&mut self, quiet: bool, ctx: &Context) {
        self.search_at = Instant::now() + AGAIN;
        if self.busy() {
            return;
        }
        *self.state.lock().unwrap() = State::Searching;
        let (state, ctx) = (self.state.clone(), ctx.clone());
        std::thread::spawn(move || {
            let new = match Source::official().search(VERSION, Way::here()) {
                Ok(Some((version, _))) => State::Found(version),
                Ok(None) => State::Current,
                Err(_) if quiet => State::Idle,
                Err(_) => State::Failed("Suche nach Updates fehlgeschlagen"),
            };
            *state.lock().unwrap() = new;
            ctx.request_repaint();
        });
    }
    fn install(&mut self, ctx: &Context) {
        if self.busy() {
            return;
        }
        *self.state.lock().unwrap() = State::Loading(0);
        let (state, ctx) = (self.state.clone(), ctx.clone());
        std::thread::spawn(move || {
            let set = |s| {
                *state.lock().unwrap() = s;
                ctx.request_repaint();
            };
            let way = Way::here();
            let step = |p| set(State::Loading(p));
            let done = Source::official().fetch(way, VERSION, &folder(), &step);
            let done = done.and_then(|file| {
                set(State::Installing);
                install(way, &file)
            });
            set(done.unwrap_or(State::Failed("Update fehlgeschlagen")));
        });
    }
}
impl App {
    /// The note at the top. Never in the middle of a session.
    pub(super) fn updates(&mut self, ctx: &Context) {
        if self.profile.updates && Instant::now() >= self.news.search_at {
            self.news.search(true, ctx)
        }
        let state = self.news.state();
        if state == State::Leave {
            self.close(ctx);
            return;
        }
        let (icon, color) = match &state {
            State::Found(v) if *v != self.news.later => (icons::DOWNLOAD, look().gold),
            State::Loading(_) | State::Installing => (icons::DOWNLOAD, look().gold),
            State::Ready => (icons::CHECK, look().mint),
            State::Failed(e) if **e != self.news.later => (icons::CIRCLE_ALERT, look().red),
            _ => return,
        };
        if self.session.is_some() || self.settings {
            return;
        }
        let text = news(&state);
        let width = (ctx.content_rect().width() - 24.).min(560.);
        Area::new(Id::unique("update"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, vec2(0., 12.))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(look().side)
                    .stroke(Stroke::new(1., color))
                    .corner_radius(round(11))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.set_width(width - 28.);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.update_buttons(ui, &state);
                            let size = vec2(ui.available_width(), 40.);
                            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                            let p = ui.painter();
                            symbol(p, r.left_center() + vec2(9., 0.), icon, 18., color);
                            let at = r.left_center() + vec2(28., 0.);
                            let font = FontId::proportional(14.);
                            line(p, at, r.width() - 28., &text, font, look().text);
                            ui.interact(r, ui.scope_id().with("text"), Sense::hover())
                                .on_hover_text(text);
                        });
                    });
            });
    }
    fn close(&mut self, ctx: &Context) {
        self.quitting = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
    fn update_buttons(&mut self, ui: &mut Ui, state: &State) {
        let key = match state {
            State::Found(v) => v.as_str(),
            State::Failed(e) => e,
            _ => "",
        };
        if !key.is_empty() && ui.add(icon_btn(icons::X, "Später", Tone::Ghost)).clicked() {
            self.news.later = key.into();
        }
        let page = matches!(state, State::Failed(_)) || Way::here() == Way::Loose;
        match state {
            State::Found(_) | State::Failed(_) if page => {
                let b = btn(icons::EXTERNAL_LINK, "Download-Seite", Tone::Primary);
                if ui.add(b).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(REPO));
                }
            }
            State::Found(_) => {
                let b = btn(icons::DOWNLOAD, "Jetzt aktualisieren", Tone::Primary);
                if ui.add(b).clicked() {
                    self.news.install(ui.ctx());
                }
            }
            State::Ready => {
                let b = btn(icons::REFRESH_CW, "Neu starten", Tone::Primary);
                if ui.add(b).clicked() {
                    // The new copy must not take us for the running one.
                    let _ = std::fs::remove_file(crate::profile_dir().join("instance"));
                    match restart(Way::here()) {
                        Ok(()) => self.close(ui.ctx()),
                        Err(e) => self.say(e.to_string()),
                    }
                }
            }
            _ => (),
        }
    }
    /// In the settings, at the end.
    pub(super) fn update_settings(&mut self, ui: &mut Ui) {
        switch(
            ui,
            &mut self.profile.updates,
            "Automatisch nach Updates suchen",
        );
        let state = self.news.state();
        ui.horizontal(|ui| match &state {
            State::Found(_) | State::Ready if self.session.is_none() => {
                self.update_buttons(ui, &state)
            }
            _ => {
                let b = btn(icons::REFRESH_CW, "Nach Updates suchen", Tone::Plain);
                if ui.add_enabled(!self.news.busy(), b).clicked() {
                    self.news.later.clear();
                    self.news.search(false, ui.ctx());
                }
            }
        });
        let text = news(&state);
        if !text.is_empty() {
            hint(ui, &text);
        }
        hint(ui, &format!("{} {VERSION} · GPL-3.0", life::PROGRAM.name));
    }
}
fn news(state: &State) -> String {
    match state {
        State::Current => t("Du hast die neueste Version.").into(),
        State::Found(v) => tf("Version {} ist da", &[v]),
        State::Loading(p) => tf("Update wird geladen: {} %", &[&p.to_string()]),
        State::Installing => t("Update wird installiert").into(),
        State::Ready => t("Update installiert").into(),
        State::Failed(e) => t(e).into(),
        State::Idle | State::Searching | State::Leave => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::net::TcpListener;
    fn signed(key: &Ed25519KeyPair, body: &str) -> Vec<u8> {
        let sign = hex::encode(key.sign(body.as_bytes()));
        format!("{sign}\n{body}").into_bytes()
    }
    /// Answers every request with the file of that name.
    fn serve(files: Vec<(&'static str, Vec<u8>)>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut head = [0; 4096];
                let n = s.read(&mut head).unwrap();
                let head = String::from_utf8_lossy(&head[..n]).into_owned();
                let path = head.split(' ').nth(1).unwrap_or_default();
                let found = files.iter().find(|(name, _)| path.ends_with(name));
                let (code, body) = found.map_or((404, &[][..]), |f| (200, &f.1));
                let (proto, size) = ("HTTP/1.1", body.len());
                let _ = write!(
                    s,
                    "{proto} {code} X\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
                );
                let _ = s.write_all(body);
            }
        });
        at
    }
    fn list(version: &str, name: &str, program: &[u8]) -> String {
        let sum = hex::encode(digest::digest(&digest::SHA256, program));
        let (key, size) = (Way::Rpm.key(), program.len());
        format!(
            r#"{{"version":"{version}","files":{{"{key}":{{"name":"{name}","size":{size},"sha256":"{sum}"}}}}}}"#
        )
    }
    fn pair(seed: u8) -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
    }
    fn source(files: Vec<(&'static str, Vec<u8>)>) -> Source {
        let key = pair(7).public_key().as_ref().to_vec();
        Source::new(serve(files), key, false)
    }
    #[test]
    fn only_newer_and_signed_versions_count() {
        let body = list("1.10.0", "app.rpm", b"neu");
        let s = source(vec![("update.txt", signed(&pair(7), &body))]);
        let (version, item) = s.search("1.9.3", Way::Rpm).unwrap().unwrap();
        assert_eq!((version.as_str(), item.is_some()), ("1.10.0", true));
        // Said, although there is nothing to install.
        assert!(s.search("1.9.3", Way::Loose).unwrap().unwrap().1.is_none());
        assert!(s.search("1.10.0", Way::Rpm).unwrap().is_none());
        assert!(s.search("2.0.0", Way::Rpm).unwrap().is_none());
        let mut changed = signed(&pair(7), &body);
        let end = changed.len() - 5;
        changed[end] ^= 1;
        for bad in [signed(&pair(8), &body), vec![], body.into_bytes(), changed] {
            let s = source(vec![("update.txt", bad)]);
            assert!(s.search("1.0.0", Way::Rpm).is_err());
        }
        assert_eq!(hex::decode(KEY).unwrap().len(), 32);
    }
    #[test]
    fn only_the_right_file_is_kept_for_the_installer() {
        let home =
            std::env::temp_dir().join(format!("{}-{}", life::PROGRAM.id, std::process::id()));
        let dir = home.join("update");
        let good = b"neues Programm".to_vec();
        let fetch = |name: &str, body: &[u8]| {
            let text = signed(&pair(7), &list("2.0.0", name, &good));
            let s = source(vec![("update.txt", text), ("app.rpm", body.to_vec())]);
            s.fetch(Way::Rpm, "1.0.0", &dir, &|_| ())
        };
        for bad in [&b"falsches Programm"[..], b"neues", b"neues Programn", b""] {
            assert!(fetch("app.rpm", bad).is_err());
        }
        for name in ["../app.rpm", ".app.rpm", "a/app.rpm", "-y app.rpm"] {
            assert!(fetch(name, &good).is_err(), "{name}");
        }
        let file = fetch("app.rpm", &good).unwrap();
        assert_eq!(file, dir.join("app.rpm"));
        assert_eq!(std::fs::read(file).unwrap(), good);
        std::fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn a_package_is_exchanged_whole_or_not_at_all() {
        let home =
            std::env::temp_dir().join(format!("{}-x{}", life::PROGRAM.id, std::process::id()));
        let (new, old) = (home.join("neu"), home.join("A.app"));
        for (d, text) in [(&new, "neu"), (&old, "alt")] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("x"), text).unwrap();
        }
        assert!(exchange(&home.join("fehlt"), &old).is_err());
        assert_eq!(std::fs::read(old.join("x")).unwrap(), b"alt");
        exchange(&new, &old).unwrap();
        assert_eq!(std::fs::read(old.join("x")).unwrap(), b"neu");
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 1);
        std::fs::remove_dir_all(home).unwrap();
    }
}
