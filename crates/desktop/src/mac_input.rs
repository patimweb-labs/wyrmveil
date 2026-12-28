//! Input in Quartz display points, never Retina frame pixels.
use super::*;
use enigo::{Axis, Coordinate, Direction, Enigo, Key as K, Keyboard, Mouse, Settings};
pub struct System(Enigo);
fn direction(down: bool) -> Direction {
    if down {
        Direction::Press
    } else {
        Direction::Release
    }
}
impl System {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self(Enigo::new(&Settings {
            open_prompt_to_get_permissions: true,
            ..Default::default()
        })?))
    }
}
impl Driver for System {
    fn go(&mut self, x: i32, y: i32) -> anyhow::Result<()> {
        Ok(self.0.move_mouse(x, y, Coordinate::Abs)?)
    }
    fn button(&mut self, b: Button, down: bool) -> anyhow::Result<()> {
        let button = match b {
            Button::Left => enigo::Button::Left,
            Button::Right => enigo::Button::Right,
            Button::Middle => enigo::Button::Middle,
        };
        Ok(self.0.button(button, direction(down))?)
    }
    fn scroll(&mut self, x: i32, y: i32) -> anyhow::Result<()> {
        if x != 0 {
            self.0.scroll(x, Axis::Horizontal)?;
        }
        if y != 0 {
            self.0.scroll(-y, Axis::Vertical)?;
        }
        Ok(())
    }
    fn modifier(&mut self, m: Mod, down: bool) -> anyhow::Result<()> {
        // The helper sends the platform shortcut modifier as Ctrl.
        let key = match m {
            Mod::Ctrl => K::Meta,
            Mod::Alt => K::Alt,
            Mod::Shift => K::Shift,
            Mod::Meta => K::Control,
        };
        Ok(self.0.key(key, direction(down))?)
    }
    fn text(&mut self, s: &str) -> anyhow::Result<()> {
        Ok(self.0.text(s)?)
    }
    fn press(&mut self, k: Key) -> anyhow::Result<()> {
        let key = match k {
            Key::Enter => K::Return,
            Key::Escape => K::Escape,
            Key::Tab => K::Tab,
            Key::Backspace => K::Backspace,
            Key::Delete => K::Delete,
            Key::Insert => K::Help,
            Key::Left => K::LeftArrow,
            Key::Right => K::RightArrow,
            Key::Up => K::UpArrow,
            Key::Down => K::DownArrow,
            Key::Home => K::Home,
            Key::End => K::End,
            Key::PageUp => K::PageUp,
            Key::PageDown => K::PageDown,
            Key::Char(c) => {
                // This asks for the keyboard layout. macOS ends programs that do
                // so outside of the main thread, and we are on the worker's.
                let system = &mut self.0;
                let mut done = Ok(());
                dispatch2::DispatchQueue::main()
                    .exec_sync(|| done = system.key(K::Unicode(c), Direction::Click));
                return Ok(done?);
            }
            Key::F(n) => *[
                K::F1,
                K::F2,
                K::F3,
                K::F4,
                K::F5,
                K::F6,
                K::F7,
                K::F8,
                K::F9,
                K::F10,
                K::F11,
                K::F12,
            ]
            .get(n.wrapping_sub(1) as usize)
            .ok_or_else(|| anyhow::anyhow!("F{n}"))?,
        };
        Ok(self.0.key(key, Direction::Click)?)
    }
}
