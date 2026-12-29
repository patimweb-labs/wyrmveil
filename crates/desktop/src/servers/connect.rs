//! Build direct, validated arguments. Login and host verification stay with the native clients.
use super::{address, Protocol, Saved};
use std::io::{self, ErrorKind};
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Desktop,
    Terminal,
    Files,
}

#[derive(Debug, PartialEq)]
struct Remote {
    user: String,
    host: String,
    port: Option<u16>,
}

impl Remote {
    fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let (user, dest) = match raw.split_once('@') {
            Some((user, dest))
                if !user.is_empty()
                    && !user.starts_with('-')
                    && user
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) =>
            {
                (user, dest)
            }
            Some(_) => return None,
            None => ("", raw),
        };
        if dest != dest.trim() {
            return None;
        }
        let explicit = dest.starts_with('[') || dest.matches(':').count() == 1;
        let normalized = address(dest)?;
        let (host, port) = normalized.rsplit_once(':')?;
        // Leave an omitted port to the user's OpenSSH config, including host aliases.
        Some(Self {
            user: user.into(),
            host: host.into(),
            port: if explicit {
                Some(port.parse().ok()?)
            } else {
                None
            },
        })
    }
    fn label(&self) -> String {
        let user = if self.user.is_empty() {
            String::new()
        } else {
            format!("{}@", self.user)
        };
        let port = self.port.map_or_else(String::new, |p| format!(":{p}"));
        let host = if self.port.is_none() {
            self.host.trim_matches(['[', ']'])
        } else {
            &self.host
        };
        format!("{user}{host}{port}")
    }
    fn url(&self, scheme: &str) -> String {
        let user = if self.user.is_empty() {
            String::new()
        } else {
            format!("{}@", self.user)
        };
        let port = self.port.map_or_else(String::new, |p| format!(":{p}"));
        format!("{scheme}://{user}{}{port}", self.host)
    }
    #[cfg(any(not(target_os = "macos"), test))]
    fn args(&self, files: bool) -> Vec<String> {
        let mut args = vec![];
        if let Some(port) = self.port {
            args.extend([if files { "-P" } else { "-p" }.into(), port.to_string()]);
        }
        let host = if files {
            &self.host
        } else {
            self.host.trim_matches(['[', ']'])
        };
        args.push(if self.user.is_empty() {
            host.to_owned()
        } else {
            format!("{}@{host}", self.user)
        });
        args
    }
}

impl Saved {
    pub(super) fn normalized(&self) -> Option<String> {
        match self.protocol {
            Protocol::Rdp => address(&self.address),
            Protocol::Ssh => Remote::parse(&self.address).map(|d| d.label()),
        }
    }
    pub(super) fn launch(&self, action: Action) -> io::Result<bool> {
        match (self.protocol, action) {
            (Protocol::Rdp, Action::Desktop) => desktop(&self.address, self.clipboard),
            (Protocol::Ssh, Action::Files | Action::Terminal) => {
                let remote = Remote::parse(&self.address).ok_or(ErrorKind::InvalidInput)?;
                remote.open(action == Action::Files)
            }
            _ => Err(ErrorKind::InvalidInput.into()),
        }
    }
}

#[cfg(any(windows, target_os = "macos", test))]
fn rdp_file(target: &str, clipboard: bool) -> Option<String> {
    let target = address(target)?;
    Some(format!("full address:s:{target}\r\nprompt for credentials:i:1\r\nredirectclipboard:i:{}\r\ndrivestoredirect:s:\r\n",u8::from(clipboard)))
}

#[cfg(any(windows, target_os = "macos"))]
fn desktop(target: &str, clipboard: bool) -> io::Result<bool> {
    use std::io::Write;
    let data = rdp_file(target, clipboard).ok_or(ErrorKind::InvalidInput)?;
    let mut file = tempfile::Builder::new().suffix(".rdp").tempfile()?;
    file.write_all(data.as_bytes())?;
    let path = file.into_temp_path();
    #[cfg(windows)]
    let status = Command::new("mstsc.exe")
        .arg(&*path)
        .arg("/prompt")
        .status()?;
    #[cfg(target_os = "macos")]
    let status = Command::new("/usr/bin/open")
        .arg("-W")
        .arg(&*path)
        .status()?;
    Ok(status.success())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn desktop(target: &str, _clipboard: bool) -> io::Result<bool> {
    let target = address(target).ok_or(ErrorKind::InvalidInput)?;
    Ok(Command::new("xdg-open")
        .arg(format!("rdp://{target}"))
        .status()?
        .success())
}

impl Remote {
    #[cfg(not(any(windows, target_os = "macos")))]
    fn open(&self, files: bool) -> io::Result<bool> {
        if files {
            for manager in ["dolphin", "nautilus", "thunar", "nemo", "pcmanfm-qt"] {
                match Command::new(manager).arg(self.url("sftp")).status() {
                    Err(e) if e.kind() == ErrorKind::NotFound => continue,
                    result => return result.map(|s| s.success()),
                }
            }
        }
        let program = if files { "sftp" } else { "ssh" };
        let args = self.args(files);
        for (term, flag) in [
            ("konsole", "-e"),
            ("gnome-terminal", "--"),
            ("xfce4-terminal", "-x"),
            ("x-terminal-emulator", "-e"),
            ("xterm", "-e"),
        ] {
            match Command::new(term)
                .arg(flag)
                .arg(program)
                .args(&args)
                .status()
            {
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                result => return result.map(|s| s.success()),
            }
        }
        Err(ErrorKind::NotFound.into())
    }
    #[cfg(windows)]
    fn open(&self, files: bool) -> io::Result<bool> {
        use std::os::windows::process::CommandExt;
        if files {
            for root in ["ProgramFiles(x86)", "ProgramFiles"] {
                if let Some(dir) = std::env::var_os(root) {
                    let exe = std::path::PathBuf::from(dir)
                        .join("WinSCP")
                        .join("WinSCP.exe");
                    if exe.is_file() {
                        return Ok(Command::new(exe).arg(self.url("sftp")).status()?.success());
                    }
                }
            }
        }
        const CREATE_NEW_CONSOLE: u32 = 0x10;
        let exe = if files { "sftp.exe" } else { "ssh.exe" };
        Ok(Command::new(exe)
            .args(self.args(files))
            .creation_flags(CREATE_NEW_CONSOLE)
            .status()?
            .success())
    }
    #[cfg(target_os = "macos")]
    fn open(&self, files: bool) -> io::Result<bool> {
        Ok(Command::new("/usr/bin/open")
            .arg(self.url(if files { "sftp" } else { "ssh" }))
            .status()?
            .success())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_servers_remain_rdp() {
        let old: Saved = serde_json::from_str(r#"{"name":"Lab","address":"win:3389"}"#).unwrap();
        assert_eq!(old.protocol, Protocol::Rdp);
        assert!(!old.clipboard);
        assert!(old.launch(Action::Files).is_err());
    }
    #[test]
    fn ssh_and_sftp_keep_login_and_port() {
        let d = Remote::parse("Mira@Lab.Example:2222").unwrap();
        assert_eq!(d.args(false), ["-p", "2222", "Mira@lab.example"]);
        assert_eq!(d.args(true), ["-P", "2222", "Mira@lab.example"]);
        assert_eq!(d.url("sftp"), "sftp://Mira@lab.example:2222");
        assert_eq!(Remote::parse("lab").unwrap().args(false), ["lab"]);
    }
    #[test]
    fn ipv6_roundtrips() {
        for raw in ["ops@2001:db8::1", "[2001:db8::1]:2200", "m@host", "host:22"] {
            let d = Remote::parse(raw).unwrap();
            assert_eq!(Remote::parse(&d.label()).unwrap(), d);
        }
        let d = Remote::parse("dev@[::1]:2222").unwrap();
        assert_eq!(d.args(false), ["-p", "2222", "dev@::1"]);
        assert_eq!(d.url("sftp"), "sftp://dev@[::1]:2222");
    }
    #[test]
    fn no_passwords_or_extra_arguments() {
        for bad in [
            "u:p@host",
            "@host",
            "a@@b",
            "-x@h",
            "ssh://host",
            "a@host:0",
            "a@h:65536",
            "a@ host",
            "a@-x",
            "host;echo",
            "h\nx",
            "host path",
            "a@h/path",
        ] {
            assert!(Remote::parse(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn clipboard_requires_opt_in() {
        for on in [false, true] {
            let file = rdp_file("host", on).unwrap();
            assert!(file.contains(&format!("redirectclipboard:i:{}\r\n", u8::from(on))));
            assert!(file.contains("drivestoredirect:s:\r\n"));
        }
        assert!(rdp_file("host\r\nother:i:1", true).is_none());
    }
}
