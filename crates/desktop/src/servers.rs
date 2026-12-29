//! Local address book only. Authentication belongs to the interactive client.
use super::*;
use std::net::{IpAddr, SocketAddr};
mod connect;
use connect::Action;
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Protocol {
    #[default]
    Rdp,
    Ssh,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Saved {
    name: String,
    protocol: Protocol,
    clipboard: bool,
    address: String,
}

#[derive(Default)]
pub(super) struct Book {
    pub open: bool,
    adding: bool,
    draft: Saved,
    editing: Option<usize>,
    removing: Option<usize>,
    failed: Arc<AtomicBool>,
}

fn address(raw: &str) -> Option<String> {
    let s = raw.trim();
    if let Ok(addr) = s.parse::<SocketAddr>() {
        return (addr.port() != 0 && !s.contains('%')).then(|| addr.to_string());
    }
    if let Ok(ip) = s.parse::<IpAddr>() {
        return Some(SocketAddr::new(ip, 3389).to_string());
    }
    let (host, port) = match s.split_once(':') {
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => {
            (host, port.parse::<u16>().ok()?)
        }
        Some(_) => return None,
        None => (s, 3389),
    };
    if host.len() > 253 || port == 0 || host.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    for label in host.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return None;
        }
    }
    Some(format!("{}:{port}", host.to_ascii_lowercase()))
}

impl App {
    fn store_servers(&mut self, list: Vec<Saved>) {
        let mut p = self.profile.clone();
        p.servers = list;
        if p.store(&profile_dir()).is_err() {
            self.say(t("Serverliste konnte nicht gespeichert werden.").into());
            return;
        }
        self.profile = p;
        self.book.adding = false;
        self.book.editing = None;
        self.book.removing = None;
        self.book.draft = Saved::default();
    }
    pub(super) fn server_book(&mut self, ui: &mut Ui, width: f32) {
        if self.book.failed.swap(false, Ordering::Relaxed) {
            self.say(t("Verbindung fehlgeschlagen. Prüfe den installierten Client.").into());
        }
        ui.label(title(t("Meine Server"), 26.));
        hint(
            ui,
            "Wyrmveil speichert keine Kennwörter. Die Anmeldung erfolgt im jeweiligen Client.",
        );
        ui.add_space(8.);
        let top = ui.cursor().min;
        let empty = self.profile.servers.is_empty();
        if !empty && !self.book.adding && self.book.editing.is_none() {
            if ui
                .add(btn(icons::PLUS, "Server hinzufügen", Tone::On).width(width))
                .clicked()
            {
                self.book.adding = true;
                self.book.removing = None;
            }
        } else {
            let mut save = None;
            let editing = self.book.editing;
            card(
                ui,
                width,
                icons::SERVER,
                if editing.is_some() {
                    "Server bearbeiten"
                } else {
                    "Server hinzufügen"
                },
                |ui, w| {
                    let draft = &mut self.book.draft;
                    let ssh = draft.protocol == Protocol::Ssh;
                    if let Some(tab) = segments(ui, &["RDP", "SSH/SFTP"], Some(usize::from(ssh))) {
                        let protocol = if tab == 1 {
                            Protocol::Ssh
                        } else {
                            Protocol::Rdp
                        };
                        if protocol != draft.protocol {
                            draft.protocol = protocol;
                            draft.clipboard = false;
                            draft.address.clear();
                        }
                    }
                    ui.add_space(6.);
                    let ssh = draft.protocol == Protocol::Ssh;
                    field(
                        ui,
                        "host-label",
                        icons::MONITOR,
                        &mut draft.name,
                        "Anzeigename",
                        w,
                        false,
                    );
                    field(
                        ui,
                        "host-address",
                        icons::SERVER,
                        &mut draft.address,
                        if ssh {
                            "user@server.example:22"
                        } else {
                            "server.example:3389"
                        },
                        w,
                        false,
                    );
                    if ssh {
                        hint(ui,"Benutzername und Port sind optional. SSH und SFTP nutzen denselben Eintrag.");
                    } else if cfg!(any(windows, target_os = "macos")) {
                        switch(ui, &mut draft.clipboard, "Zwischenablage teilen");
                        if draft.clipboard {
                            hint(ui,"Nur bei vertrauenswürdigen Servern einschalten. Der Server kann die Zwischenablage lesen.");
                        }
                    }
                    let dest = draft.normalized();
                    let name = draft.name.trim();
                    let duplicate = dest.as_ref().is_some_and(|dst| {
                        self.profile.servers.iter().enumerate().any(|(i, s)| {
                            Some(i) != editing
                                && s.protocol == draft.protocol
                                && s.normalized().as_ref() == Some(dst)
                        })
                    });
                    if duplicate {
                        hint(ui, "Dieser Server ist schon gespeichert.");
                    } else if dest.is_none() && !draft.address.is_empty() {
                        hint(ui, "Ungültige Serveradresse");
                    }
                    let valid = dest.is_some()
                        && !duplicate
                        && !name.is_empty()
                        && name.chars().count() <= 64
                        && !name.chars().any(char::is_control);
                    ui.add_space(6.);
                    if ui
                        .add_enabled(valid, btn(icons::CHECK, "Speichern", Tone::On).width(w))
                        .clicked()
                    {
                        save = Some(Saved {
                            name: name.to_string(),
                            address: dest.unwrap_or_default(),
                            protocol: draft.protocol,
                            clipboard: !ssh && draft.clipboard,
                        });
                    }
                    if !empty
                        && ui
                            .add(btn(icons::X, "Abbrechen", Tone::Ghost).width(w))
                            .clicked()
                    {
                        self.book.adding = false;
                        self.book.editing = None;
                        self.book.draft = Saved::default();
                    }
                },
            );
            if let Some(server) = save {
                let mut list = self.profile.servers.clone();
                if let Some(i) = editing {
                    list[i] = server;
                } else {
                    list.push(server);
                }
                self.store_servers(list);
                return;
            }
        }
        let mut remove = None;
        if self.book.adding || self.book.editing.is_some() {
            return;
        }
        for (i, server) in self.profile.servers.iter().enumerate() {
            ui.add_space(8.);
            ui.push_id(i, |ui| {
                Frame::new()
                    .fill(look().tile)
                    .corner_radius(round(12))
                    .inner_margin(14)
                    .show(ui, |ui| {
                        ui.set_width(width - 30.);
                        let ssh = server.protocol == Protocol::Ssh;
                        ui.horizontal_wrapped(|ui| {
                            eyebrow(ui, if ssh { "SSH/SFTP" } else { "RDP" });
                            ui.add(Label::new(RichText::new(&server.name).font(bold(17.))).wrap());
                        });
                        ui.add(
                            Label::new(
                                RichText::new(&server.address).monospace().color(look().dim),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.);
                        ui.horizontal_wrapped(|ui| {
                            if self.book.removing == Some(i) {
                                if ui
                                    .add(btn(icons::TRASH_2, "Server entfernen", Tone::Off))
                                    .clicked()
                                {
                                    remove = Some(i);
                                }
                                if ui.add(btn(icons::X, "Abbrechen", Tone::Ghost)).clicked() {
                                    self.book.removing = None;
                                }
                                return;
                            }
                            let valid = server.normalized().is_some();
                            let primary = if ssh { "Terminal" } else { "Verbinden" };
                            let open = ui
                                .add_enabled(valid, btn(icons::MONITOR, primary, Tone::Primary))
                                .clicked();
                            let files = ssh
                                && ui
                                    .add_enabled(
                                        valid,
                                        btn(icons::FOLDER_OPEN, "Dateien", Tone::On),
                                    )
                                    .clicked();
                            if open || files {
                                let target = server.clone();
                                let action = if files {
                                    Action::Files
                                } else if ssh {
                                    Action::Terminal
                                } else {
                                    Action::Desktop
                                };
                                let failed = self.book.failed.clone();
                                let ctx = ui.ctx().clone();
                                std::thread::spawn(move || {
                                    if !matches!(target.launch(action), Ok(true)) {
                                        failed.store(true, Ordering::Relaxed);
                                        ctx.request_repaint();
                                    }
                                });
                            }
                            if ui
                                .add(icon_btn(icons::COPY, "Kopieren", Tone::Ghost))
                                .clicked()
                            {
                                ui.ctx().copy_text(server.address.clone());
                            }
                            if ui
                                .add(icon_btn(
                                    icons::SETTINGS_2,
                                    "Server bearbeiten",
                                    Tone::Ghost,
                                ))
                                .clicked()
                            {
                                self.book.editing = Some(i);
                                self.book.removing = None;
                                self.book.draft = server.clone();
                                ui.scroll_to_rect(
                                    Rect::from_min_size(top, Vec2::ZERO),
                                    Some(Align::TOP),
                                );
                            }
                            if ui
                                .add(icon_btn(icons::TRASH_2, "Server entfernen", Tone::Ghost))
                                .clicked()
                            {
                                self.book.removing = Some(i);
                            }
                        });
                    });
            });
        }
        if let Some(i) = remove {
            let mut list = self.profile.servers.clone();
            list.remove(i);
            self.store_servers(list);
        }
        ui.add_space(8.);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_hosts_and_ports() {
        assert_eq!(address(" LAB-01.example ").unwrap(), "lab-01.example:3389");
        assert_eq!(address("192.0.2.1:3390").unwrap(), "192.0.2.1:3390");
        assert_eq!(address("::1").unwrap(), "[::1]:3389");
        assert_eq!(address("[2001:db8::1]:3391").unwrap(), "[2001:db8::1]:3391");
        for bad in [
            "",
            "-x",
            "user:pw@server",
            "rdp://host",
            "a/b",
            "a?b",
            "a#b",
            "host:0",
            "a:65536",
            "foo\nbar",
            "1.2.3.400",
            "bad name",
            "server /admin",
            "foo..bar",
        ] {
            assert!(address(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn profile_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let mut p: Profile = serde_json::from_str(r#"{"server":"relay.example"}"#).unwrap();
        assert!(p.servers.is_empty());
        p.store(dir.path()).unwrap();
        p.servers.push(Saved {
            name: "Lab".into(),
            address: "host:3389".into(),
            ..Saved::default()
        });
        p.store(dir.path()).unwrap();
        let data = std::fs::read(dir.path().join("settings.json")).unwrap();
        let stored: Profile = serde_json::from_slice(&data).unwrap();
        assert_eq!(stored.server, "relay.example");
        assert_eq!(stored.servers[0].address, "host:3389");
    }
}
