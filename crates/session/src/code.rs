use serde::{Deserialize, Serialize};
use std::fmt;

/// Twelve digits, usable once. Does not show itself in messages for logs.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Code(u64);
const COUNT: u64 = 1_000_000_000_000;
impl Code {
    /// None if the random number would make some codes more likely than others.
    pub fn from_random(n: u64) -> Option<Self> {
        (n < u64::MAX - u64::MAX % COUNT).then_some(Self(n % COUNT))
    }
    /// Understands what people type and paste.
    pub fn read(text: &str) -> Option<Self> {
        let mut digits = String::new();
        for c in text.trim().chars() {
            match c {
                '0'..='9' => digits.push(c),
                ' ' | '-' | '\u{a0}' | '\u{202f}' => (),
                _ => return None,
            }
        }
        (digits.len() == 12).then(|| Self(digits.parse().unwrap()))
    }
    /// In groups of four, to read aloud.
    pub fn show(&self) -> String {
        let d = format!("{:012}", self.0);
        format!("{} {} {}", &d[..4], &d[4..8], &d[8..])
    }
}
impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Code(…)")
    }
}
impl TryFrom<String> for Code {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::read(&s).ok_or("kein Code")
    }
}
impl From<Code> for String {
    fn from(c: Code) -> String {
        format!("{:012}", c.0)
    }
}
#[test]
fn codes_are_read_the_way_people_write_them() {
    let c = Code::from_random(48_217_093).unwrap();
    assert_eq!(c.show(), "0000 4821 7093");
    for t in [
        "000048217093",
        " 0000-4821-7093\n",
        "0000\u{a0}4821\u{202f}7093",
    ] {
        assert_eq!(Code::read(t), Some(c.clone()));
    }
    for t in [
        "",
        "00004821709",
        "0000482170933",
        "00004821709x",
        "٠٠٠٠48217093",
    ] {
        assert_eq!(Code::read(t), None, "{t}");
    }
    assert!(!format!("{c:?}").contains("48"));
    assert_eq!(Code::from_random(u64::MAX), None);
}
