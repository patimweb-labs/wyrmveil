//! Rules of a session, without network and without window.
mod code;
mod host;
mod input;
mod messages;
mod number;
pub use code::Code;
pub use host::{Check, Host, Phase, Refused, check_text};
pub use input::{Button, Input, Key, Mods, Rights, TEXT};
pub use messages::{Candidate, Ice, Note, Role, Sight, ToBroker, ToClient};
pub use number::{Number, grouped};
use std::time::Duration;

/// How long a code can be used.
pub const CODE_LIFE: Duration = Duration::from_secs(300);
/// Without a sign of life for this long, a session ends.
pub const SILENCE: Duration = Duration::from_secs(5);
/// Largest message through the broker. An offer has a few kilobytes.
pub const LARGEST: usize = 32 << 10;
