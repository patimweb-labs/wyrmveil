use serde::{Deserialize, Serialize};

/// What the host lets the helper do besides watching.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rights {
    pub mouse: bool,
    pub keyboard: bool,
}
impl Rights {
    pub fn any(self) -> bool {
        self.mouse || self.keyboard
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    Left,
    Right,
    Middle,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    Enter,
    Tab,
    Escape,
    Backspace,
    Delete,
    Insert,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// F1 to F12.
    F(u8),
    /// Only together with other keys, such as Ctrl+C.
    Char(char),
}
/// One thing the helper does. Positions go from 0 to 65535 across the shown
/// picture, so none can lie outside of it. Keys are always pressed and released
/// in one go: none can get stuck.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Input {
    Move {
        x: u16,
        y: u16,
    },
    Button {
        x: u16,
        y: u16,
        button: Button,
        down: bool,
        mods: Mods,
    },
    /// In notches, positive is right and up.
    Scroll {
        x: i8,
        y: i8,
    },
    /// Characters as the layout of the helper makes them.
    Text {
        text: String,
    },
    Press {
        key: Key,
        mods: Mods,
    },
}
/// Longest text in one message, in characters.
pub const TEXT: usize = 32;
impl Input {
    pub(crate) fn sound(&self) -> bool {
        match self {
            Input::Text { text } => {
                let n = text.chars().take(TEXT + 1).count();
                (1..=TEXT).contains(&n) && !text.chars().any(char::is_control)
            }
            Input::Press { key: Key::F(n), .. } => (1..=12).contains(n),
            Input::Press {
                key: Key::Char(c), ..
            } => !c.is_control(),
            Input::Scroll { x, y } => (-20..=20).contains(x) && (-20..=20).contains(y),
            _ => true,
        }
    }
    pub(crate) fn allowed(&self, r: Rights) -> bool {
        match self {
            Input::Text { .. } | Input::Press { .. } => r.keyboard,
            // Held keys are keys as well.
            Input::Button { mods, .. } => r.mouse && (r.keyboard || *mods == Mods::default()),
            _ => r.mouse,
        }
    }
}
