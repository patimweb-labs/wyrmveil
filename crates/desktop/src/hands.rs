//! The real mouse and the real keys of this computer, for a helper who was
//! allowed to use them. Works with the rights of the person who is logged in:
//! windows of the administrator and the login stay out of reach.
use std::sync::{Arc, Mutex};
use wyrmveil_session::{Button, Input, Key, Mods};

/// Where the shown screen lies among all screens, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}
impl Area {
    fn point(self, x: u16, y: u16) -> (i32, i32) {
        let on = |v: u16, n: i32| (v as i64 * (n.max(1) as i64 - 1) + 32767) / 65535;
        (
            self.left + on(x, self.width) as i32,
            self.top + on(y, self.height) as i32,
        )
    }
}
/// Follows the capture, so a changed resolution does not lead astray.
pub type Place = Arc<Mutex<Option<Area>>>;

pub struct Hands {
    place: Place,
    system: Box<dyn Driver>,
    /// Held together with a mouse button.
    mods: Mods,
}
trait Driver: Send {
    fn go(&mut self, x: i32, y: i32) -> anyhow::Result<()>;
    fn button(&mut self, b: Button, down: bool) -> anyhow::Result<()>;
    fn scroll(&mut self, x: i32, y: i32) -> anyhow::Result<()>;
    fn modifier(&mut self, m: Mod, down: bool) -> anyhow::Result<()>;
    fn text(&mut self, s: &str) -> anyhow::Result<()>;
    fn press(&mut self, k: Key) -> anyhow::Result<()>;
}
#[cfg(target_os = "linux")]
#[path = "portal_input.rs"]
mod portal;
impl Hands {
    pub fn new(c: &crate::capture::Capture) -> anyhow::Result<Self> {
        anyhow::ensure!(c.can_control());
        #[cfg(target_os = "linux")]
        if crate::capture::system_asks() {
            let connection = c.portal.get().ok_or_else(|| anyhow::anyhow!("portal"))?;
            return Ok(Self {
                place: c.place.clone(),
                system: Box::new(portal::InputDevice::new(connection.clone())),
                mods: Mods::default(),
            });
        }
        Ok(Self {
            place: c.place.clone(),
            system: Box::new(system::System::new()?),
            mods: Mods::default(),
        })
    }
    fn go(&mut self, x: u16, y: u16) -> anyhow::Result<()> {
        let area = *self.place.lock().unwrap();
        let (x, y) = area
            .ok_or_else(|| anyhow::anyhow!("{}", crate::lang::t("Kein Bild")))?
            .point(x, y);
        self.system.go(x, y)
    }
    fn hold(&mut self, mods: Mods) -> anyhow::Result<()> {
        for (now, new, which) in [
            (self.mods.ctrl, mods.ctrl, Mod::Ctrl),
            (self.mods.shift, mods.shift, Mod::Shift),
            (self.mods.alt, mods.alt, Mod::Alt),
            (self.mods.meta, mods.meta, Mod::Meta),
        ] {
            if now != new {
                self.system.modifier(which, new)?
            }
        }
        self.mods = mods;
        Ok(())
    }
}
impl Drop for Hands {
    fn drop(&mut self) {
        let _ = self.hold(Mods::default());
    }
}
impl wyrmveil_client::Hands for Hands {
    fn act(&mut self, i: &Input) -> anyhow::Result<()> {
        match i {
            Input::Move { x, y } => self.go(*x, *y),
            Input::Button {
                x,
                y,
                button,
                down,
                mods,
            } => {
                self.go(*x, *y)?;
                if *down {
                    self.hold(*mods)?
                }
                self.system.button(*button, *down)?;
                if !*down {
                    self.hold(Mods::default())?
                }
                Ok(())
            }
            Input::Scroll { x, y } => self.system.scroll(*x as i32, *y as i32),
            Input::Text { text } => self.system.text(text),
            Input::Press { key, mods } => {
                let before = self.mods;
                self.hold(*mods)?;
                let done = self.system.press(*key);
                self.hold(before)?;
                done
            }
        }
    }
}
#[derive(Clone, Copy)]
enum Mod {
    Ctrl,
    Shift,
    Alt,
    Meta,
}

#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use std::time::Duration;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        ConnectionExt as _, ModMask, Window, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT,
        KEY_PRESS_EVENT, KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT,
    };
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;

    const SHIFT: u32 = 0xffe1;
    pub struct System {
        x: RustConnection,
        root: Window,
        first: u8,
        per: usize,
        /// `per` characters for each key.
        map: Vec<u32>,
        /// Keys without a meaning. They lend themselves to characters that the
        /// layout does not have, the oldest one first.
        spare: Vec<(u8, u32)>,
    }
    impl Drop for System {
        fn drop(&mut self) {
            // Programs look up the last characters only now.
            std::thread::sleep(Duration::from_millis(150));
            for i in 0..self.spare.len() {
                if self.spare[i].1 != 0 {
                    let _ = self.lend(i, 0);
                }
            }
        }
    }
    impl System {
        pub fn new() -> anyhow::Result<Self> {
            let (x, screen) = x11rb::connect(None)?;
            let s = x.setup();
            let (first, last) = (s.min_keycode, s.max_keycode);
            let root = s.roots[screen].root;
            x.xtest_get_version(2, 2)?.reply()?;
            let m = x.get_keyboard_mapping(first, last - first + 1)?.reply()?;
            let per = m.keysyms_per_keycode as usize;
            let spare = m
                .keysyms
                .chunks(per)
                .zip(first..=last)
                .filter(|(k, _)| k.iter().all(|k| *k == 0))
                .map(|(_, code)| (code, 0))
                .collect();
            Ok(Self {
                x,
                root,
                first,
                per,
                map: m.keysyms,
                spare,
            })
        }
        fn fake(&self, kind: u8, detail: u8, x: i32, y: i32) -> anyhow::Result<()> {
            let (x, y) = (x as i16, y as i16);
            self.x
                .xtest_fake_input(kind, detail, 0, self.root, x, y, 0)?
                .check()?;
            Ok(())
        }
        fn code(&self, code: u8, down: bool) -> anyhow::Result<()> {
            let kind = if down {
                KEY_PRESS_EVENT
            } else {
                KEY_RELEASE_EVENT
            };
            self.fake(kind, code, 0, 0)
        }
        fn lend(&mut self, i: usize, sym: u32) -> anyhow::Result<()> {
            let code = self.spare[i].0;
            self.x
                .change_keyboard_mapping(1, code, 2, &[sym, sym])?
                .check()?;
            self.spare[i].1 = sym;
            Ok(())
        }
        /// The key for a character, and whether it needs Shift.
        fn find(&mut self, sym: u32) -> anyhow::Result<(u8, bool)> {
            let state = u16::from(self.x.query_pointer(self.root)?.reply()?.mask);
            // Another layout or Caps Lock change what the usual keys mean.
            let plain = state & (u16::from(ModMask::LOCK) | 3 << 13) == 0;
            let letter = sym > 0x20 && sym < 0xff00 || sym >= 0x0100_0000;
            if plain || !letter {
                for level in 0..2.min(self.per) {
                    let mut keys = self.map.chunks(self.per);
                    if let Some(i) = keys.position(|k| k[level] == sym) {
                        return Ok((self.first + i as u8, level == 1));
                    }
                }
            }
            let i = match self.spare.iter().position(|s| s.1 == sym) {
                Some(i) => i,
                None => {
                    anyhow::ensure!(
                        !self.spare.is_empty(),
                        "{}",
                        crate::lang::t("Keine freie Taste")
                    );
                    self.lend(0, sym)?;
                    0
                }
            };
            let s = self.spare.remove(i);
            self.spare.push(s);
            Ok((s.0, false))
        }
        fn tap(&mut self, sym: u32) -> anyhow::Result<()> {
            let (code, shift) = self.find(sym)?;
            if shift {
                self.modifier(Mod::Shift, true)?
            }
            self.code(code, true)?;
            self.code(code, false)?;
            if shift {
                self.modifier(Mod::Shift, false)?
            }
            Ok(())
        }
    }
    impl Driver for System {
        fn go(&mut self, x: i32, y: i32) -> anyhow::Result<()> {
            self.fake(MOTION_NOTIFY_EVENT, 0, x, y)
        }
        fn button(&mut self, b: Button, down: bool) -> anyhow::Result<()> {
            let kind = if down {
                BUTTON_PRESS_EVENT
            } else {
                BUTTON_RELEASE_EVENT
            };
            let n = match b {
                Button::Left => 1,
                Button::Middle => 2,
                Button::Right => 3,
            };
            self.fake(kind, n, 0, 0)
        }
        fn scroll(&mut self, x: i32, y: i32) -> anyhow::Result<()> {
            for (n, more, less) in [(y, 4, 5), (x, 7, 6)] {
                for _ in 0..n.abs() {
                    let b = if n > 0 { more } else { less };
                    self.fake(BUTTON_PRESS_EVENT, b, 0, 0)?;
                    self.fake(BUTTON_RELEASE_EVENT, b, 0, 0)?;
                }
            }
            Ok(())
        }
        fn modifier(&mut self, m: Mod, down: bool) -> anyhow::Result<()> {
            let (code, _) = self.find(match m {
                Mod::Ctrl => 0xffe3,
                Mod::Shift => SHIFT,
                Mod::Alt => 0xffe9,
                Mod::Meta => 0xffeb,
            })?;
            self.code(code, down)
        }
        fn text(&mut self, s: &str) -> anyhow::Result<()> {
            s.chars().try_for_each(|c| self.tap(sym(c)))
        }
        fn press(&mut self, key: Key) -> anyhow::Result<()> {
            self.tap(keysym(key))
        }
    }
    pub(super) fn keysym(key: Key) -> u32 {
        match key {
            Key::Enter => 0xff0d,
            Key::Tab => 0xff09,
            Key::Escape => 0xff1b,
            Key::Backspace => 0xff08,
            Key::Delete => 0xffff,
            Key::Insert => 0xff63,
            Key::Left => 0xff51,
            Key::Up => 0xff52,
            Key::Right => 0xff53,
            Key::Down => 0xff54,
            Key::Home => 0xff50,
            Key::End => 0xff57,
            Key::PageUp => 0xff55,
            Key::PageDown => 0xff56,
            Key::F(n) => 0xffbd + n as u32,
            Key::Char(c) => sym(c),
        }
    }
    pub(super) fn sym(c: char) -> u32 {
        match c as u32 {
            n @ (0x20..=0x7e | 0xa0..=0xff) => n,
            n => 0x0100_0000 + n,
        }
    }
}
#[cfg(windows)]
mod system {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub struct System;
    fn send(all: &[INPUT]) -> anyhow::Result<()> {
        // SAFETY: a valid slice, and its elements have the size given.
        let n = unsafe {
            SendInput(
                all.len() as u32,
                all.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        // Respect UIPI. A partial batch must not be reported as a successful action.
        anyhow::ensure!(n as usize == all.len());
        Ok(())
    }
    fn mouse(flags: u32, dx: i32, dy: i32, data: i32) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: data as _,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }
    fn key(vk: u16, scan: u16, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }
    fn metric(which: SYSTEM_METRICS_INDEX) -> i32 {
        // SAFETY: only reads a number.
        unsafe { GetSystemMetrics(which) }
    }
    impl System {
        pub fn new() -> anyhow::Result<Self> {
            Ok(Self)
        }
    }
    impl Driver for System {
        fn go(&mut self, x: i32, y: i32) -> anyhow::Result<()> {
            // Across all screens, also those left of the first one.
            let on = |v: i32, start: i32, n: i32| {
                let n = n.max(1) as i64;
                (((v - start) as i64 * 65536 + n - 1) / n) as i32
            };
            let x = on(x, metric(SM_XVIRTUALSCREEN), metric(SM_CXVIRTUALSCREEN));
            let y = on(y, metric(SM_YVIRTUALSCREEN), metric(SM_CYVIRTUALSCREEN));
            let how = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
            send(&[mouse(how, x, y, 0)])
        }
        fn button(&mut self, b: Button, down: bool) -> anyhow::Result<()> {
            // Left-handed people have them swapped.
            let b = match b {
                Button::Left if metric(SM_SWAPBUTTON) != 0 => Button::Right,
                Button::Right if metric(SM_SWAPBUTTON) != 0 => Button::Left,
                b => b,
            };
            let what = match (b, down) {
                (Button::Left, true) => MOUSEEVENTF_LEFTDOWN,
                (Button::Left, false) => MOUSEEVENTF_LEFTUP,
                (Button::Right, true) => MOUSEEVENTF_RIGHTDOWN,
                (Button::Right, false) => MOUSEEVENTF_RIGHTUP,
                (Button::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
                (Button::Middle, false) => MOUSEEVENTF_MIDDLEUP,
            };
            send(&[mouse(what, 0, 0, 0)])
        }
        fn scroll(&mut self, x: i32, y: i32) -> anyhow::Result<()> {
            for (n, what) in [(y, MOUSEEVENTF_WHEEL), (x, MOUSEEVENTF_HWHEEL)] {
                if n != 0 {
                    send(&[mouse(what, 0, 0, n * WHEEL_DELTA as i32)])?
                }
            }
            Ok(())
        }
        fn modifier(&mut self, m: Mod, down: bool) -> anyhow::Result<()> {
            let vk = match m {
                Mod::Ctrl => VK_CONTROL,
                Mod::Shift => VK_SHIFT,
                Mod::Alt => VK_MENU,
                Mod::Meta => VK_LWIN,
            };
            send(&[key(vk, 0, if down { 0 } else { KEYEVENTF_KEYUP })])
        }
        fn text(&mut self, s: &str) -> anyhow::Result<()> {
            let both = |c| {
                let u = KEYEVENTF_UNICODE;
                [key(0, c, u), key(0, c, u | KEYEVENTF_KEYUP)]
            };
            send(&s.encode_utf16().flat_map(both).collect::<Vec<_>>())
        }
        fn press(&mut self, k: Key) -> anyhow::Result<()> {
            let (vk, far) = match k {
                Key::Enter => (VK_RETURN, false),
                Key::Tab => (VK_TAB, false),
                Key::Escape => (VK_ESCAPE, false),
                Key::Backspace => (VK_BACK, false),
                Key::Delete => (VK_DELETE, true),
                Key::Insert => (VK_INSERT, true),
                Key::Left => (VK_LEFT, true),
                Key::Right => (VK_RIGHT, true),
                Key::Up => (VK_UP, true),
                Key::Down => (VK_DOWN, true),
                Key::Home => (VK_HOME, true),
                Key::End => (VK_END, true),
                Key::PageUp => (VK_PRIOR, true),
                Key::PageDown => (VK_NEXT, true),
                Key::F(n) => (VK_F1 + n as u16 - 1, false),
                Key::Char(c) => {
                    let mut two = [0; 2];
                    let unit = c.encode_utf16(&mut two)[0];
                    // SAFETY: only asks the present layout.
                    let found = unsafe { VkKeyScanW(unit) };
                    if found == -1 {
                        return Ok(());
                    }
                    (found as u16 & 0xff, false)
                }
            };
            let flags = if far { KEYEVENTF_EXTENDEDKEY } else { 0 };
            send(&[key(vk, 0, flags), key(vk, 0, flags | KEYEVENTF_KEYUP)])
        }
    }
}
#[cfg(target_os = "macos")]
#[path = "mac_input.rs"]
mod system;
#[test]
fn every_corner_is_reached() {
    let a = Area {
        left: -1920,
        top: 40,
        width: 1920,
        height: 1080,
    };
    assert_eq!(a.point(0, 0), (-1920, 40));
    assert_eq!(a.point(65535, 65535), (-1, 1119));
    assert_eq!(a.point(32768, 32768), (-960, 580));
}
/// Moves the real mouse of this computer.
#[cfg(any(windows, target_os = "linux"))]
#[test]
#[ignore = "needs a screen of its own"]
fn the_mouse_goes_where_it_should() {
    let mut s = system::System::new().unwrap();
    for at in [(0, 0), (13, 7), (399, 299), (501, 333)] {
        s.go(at.0, at.1).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(where_is_it(), at);
    }
}
#[cfg(all(test, target_os = "linux"))]
fn where_is_it() -> (i32, i32) {
    use x11rb::{connection::Connection, protocol::xproto::ConnectionExt};
    let (x, n) = x11rb::connect(None).unwrap();
    let root = x.setup().roots[n].root;
    let p = x.query_pointer(root).unwrap().reply().unwrap();
    (p.root_x as i32, p.root_y as i32)
}
#[cfg(all(test, windows))]
fn where_is_it() -> (i32, i32) {
    let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    // SAFETY: writes to a point that lives long enough.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
    (p.x, p.y)
}
