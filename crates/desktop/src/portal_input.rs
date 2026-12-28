//! Invoked only by the input worker after the local, per-session grant.
use super::*;
use crate::capture::portal::Connection;
use ashpd::desktop::remote_desktop::{Axis, KeyState};
pub struct InputDevice {
    link: Arc<Connection>,
    /// The session stays open until this is gone, so that nothing stays pressed.
    _using: Arc<()>,
}
fn state(down: bool) -> KeyState {
    if down {
        KeyState::Pressed
    } else {
        KeyState::Released
    }
}
impl InputDevice {
    pub fn new(link: Arc<Connection>) -> Self {
        Self {
            _using: link.using.clone(),
            link,
        }
    }
    /// Letting go still works while the session closes, everything else not.
    fn send(
        &self,
        down: bool,
        f: impl std::future::Future<Output = ashpd::Result<()>>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(!down || !self.link.closed.load(std::sync::atomic::Ordering::Acquire));
        self.link.runtime.block_on(async {
            tokio::time::timeout(std::time::Duration::from_millis(200), f).await
        })??;
        Ok(())
    }
    fn key(&self, key: u32, down: bool) -> anyhow::Result<()> {
        self.send(
            down,
            self.link
                .remote
                .notify_keyboard_keysym(&self.link.session, key as i32, state(down)),
        )
    }
    fn tap(&self, key: u32) -> anyhow::Result<()> {
        self.key(key, true)?;
        self.key(key, false)
    }
}
impl Driver for InputDevice {
    fn go(&mut self, x: i32, y: i32) -> anyhow::Result<()> {
        self.send(
            true,
            self.link.remote.notify_pointer_motion_absolute(
                &self.link.session,
                self.link.node,
                x.into(),
                y.into(),
            ),
        )
    }
    fn button(&mut self, b: Button, down: bool) -> anyhow::Result<()> {
        let code = match b {
            Button::Left => 0x110,
            Button::Right => 0x111,
            Button::Middle => 0x112,
        };
        self.send(
            down,
            self.link
                .remote
                .notify_pointer_button(&self.link.session, code, state(down)),
        )
    }
    fn scroll(&mut self, x: i32, y: i32) -> anyhow::Result<()> {
        for (axis, n) in [(Axis::Vertical, -y), (Axis::Horizontal, x)] {
            if n != 0 {
                self.send(
                    true,
                    self.link
                        .remote
                        .notify_pointer_axis_discrete(&self.link.session, axis, n),
                )?;
            }
        }
        Ok(())
    }
    fn modifier(&mut self, m: Mod, down: bool) -> anyhow::Result<()> {
        self.key(
            match m {
                Mod::Ctrl => 0xffe3,
                Mod::Alt => 0xffe9,
                Mod::Shift => 0xffe1,
                Mod::Meta => 0xffeb,
            },
            down,
        )
    }
    fn text(&mut self, s: &str) -> anyhow::Result<()> {
        s.chars().try_for_each(|c| self.tap(system::sym(c)))
    }
    fn press(&mut self, k: Key) -> anyhow::Result<()> {
        self.tap(system::keysym(k))
    }
}
