//! A short number both sides see, to read out over the phone. It is made of the
//! certificates and of a random part from each side. The helper fixes its part
//! before it sees the other one, so whoever sits in between cannot search for
//! parts that give the same number twice: one try in a hundred million.
use crate::{Check, Role};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

type Part = [u8; 32];
fn mac(key: &[u8], what: &[u8], text: &str) -> Part {
    let mut m = Hmac::<Sha256>::new_from_slice(key).expect("any length");
    m.update(what);
    m.update(text.as_bytes());
    m.finalize().into_bytes().into()
}
fn read(s: &str) -> Option<Part> {
    hex::decode(s).ok()?.try_into().ok()
}
fn number(host: &Part, helper: &Part, text: &str) -> String {
    let b = mac(&[*host, *helper].concat(), b"wyrmveil/1 number", text);
    let n = u64::from_be_bytes(b[..8].try_into().expect("8 of 32"));
    let s = format!("{:08}", n % 100_000_000);
    format!("{s}{}", last(&s))
}
/// So that a slip while typing is no alarm (Luhn).
fn last(s: &str) -> u32 {
    let sum: u32 = (s.bytes().rev().enumerate())
        .map(|(i, b)| {
            let d = u32::from(b - b'0') * if i % 2 == 0 { 2 } else { 1 };
            d / 10 + d % 10
        })
        .sum();
    (10 - sum % 10) % 10
}
/// Nine digits without a slip, whatever stands between them.
pub(crate) fn typed(s: &str) -> Option<String> {
    let s: String = (s.chars())
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    let fine = s.len() == 9 && s.bytes().all(|b| b.is_ascii_digit());
    (fine && s[8..] == last(&s[..8]).to_string()).then_some(s)
}
pub fn grouped(s: &str) -> String {
    format!("{} {} {}", &s[..3], &s[3..6], &s[6..])
}
/// One side of the exchange. Every step counts once.
pub struct Number {
    role: Role,
    mine: Part,
    text: String,
    /// Host: what the helper has fixed.
    fixed: Option<Part>,
    done: bool,
}
impl Number {
    pub fn new(role: Role, mine: Part, text: String) -> Self {
        Self {
            role,
            mine,
            text,
            fixed: None,
            done: false,
        }
    }
    /// The first message of the helper.
    pub fn commit(&self) -> String {
        hex::encode(mac(&self.mine, b"wyrmveil/1 commit", &self.text))
    }
    /// Host: takes it and gives its own part away.
    pub fn fixed(&mut self, hash: &str) -> Option<String> {
        if self.role != Role::Host || self.fixed.is_some() {
            return None;
        }
        self.fixed = Some(read(hash)?);
        Some(hex::encode(self.mine))
    }
    /// Helper: opens its part, now that it knows the other. With the number.
    pub fn part(&mut self, random: &str) -> Option<(String, String)> {
        if self.role != Role::Helper || self.done {
            return None;
        }
        let host = read(random)?;
        self.done = true;
        Some((
            hex::encode(self.mine),
            number(&host, &self.mine, &self.text),
        ))
    }
    /// Host: the number. `Different` if the helper did not keep to its part or
    /// has other certificates in mind: then somebody is in between.
    pub fn open(&mut self, random: &str) -> Result<String, Check> {
        let Some(fixed) = self.fixed.filter(|_| !self.done) else {
            return Err(Check::Unreadable);
        };
        self.done = true;
        let helper = read(random).ok_or(Check::Different)?;
        let same = mac(&helper, b"wyrmveil/1 commit", &self.text).ct_eq(&fixed);
        match bool::from(same) {
            true => Ok(number(&self.mine, &helper, &self.text)),
            false => Err(Check::Different),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pair(text: &str, other: &str) -> (Number, Number) {
        (
            Number::new(Role::Host, [1; 32], text.into()),
            Number::new(Role::Helper, [2; 32], other.into()),
        )
    }
    #[test]
    fn both_see_the_same_number() {
        let (mut h, mut g) = pair("a", "a");
        let part = h.fixed(&g.commit()).unwrap();
        let (open, shown) = g.part(&part).unwrap();
        let number = h.open(&open).unwrap();
        assert_eq!(number, shown);
        assert_eq!(typed(&grouped(&shown)), Some(number));
        // Nothing counts twice.
        assert!(g.part(&part).is_none() && h.open(&open).is_err());
        assert!(h.fixed(&g.commit()).is_none());
    }
    #[test]
    fn nobody_changes_the_part_afterwards() {
        let (mut h, g) = pair("a", "a");
        let early = h.open(&hex::encode([2; 32]));
        assert_eq!(early, Err(Check::Unreadable), "ohne Festlegung");
        let (mut h2, _) = pair("a", "a");
        h2.fixed(&g.commit()).unwrap();
        assert_eq!(h2.open(&hex::encode([3; 32])), Err(Check::Different));
        // Not even with a second try.
        assert!(h2.open(&hex::encode([2; 32])).is_err());
        for bad in ["", "zz", "ab"] {
            assert!(h.fixed(bad).is_none());
        }
        // The roles do not mix.
        let (mut h, mut g) = pair("a", "a");
        assert!(h.part(&hex::encode([2; 32])).is_none());
        assert!(g.fixed(&h.commit()).is_none());
    }
    /// Somebody in between talks to both and passes the parts on.
    #[test]
    fn other_certificates_give_another_number() {
        let n = |text: &str| number(&[1; 32], &[2; 32], text);
        assert_ne!(n("a"), n("b"));
        assert_ne!(
            number(&[1; 32], &[2; 32], "a"),
            number(&[2; 32], &[1; 32], "a")
        );
        let (mut h, g) = pair("a", "b");
        h.fixed(&g.commit()).unwrap();
        assert_eq!(h.open(&hex::encode([2; 32])), Err(Check::Different));
    }
    #[test]
    fn a_slip_is_noticed() {
        let s = number(&[1; 32], &[2; 32], "a");
        for i in 0..9 {
            for d in b'0'..=b'9' {
                let mut b = s.clone().into_bytes();
                if b[i] != d {
                    b[i] = d;
                    assert_eq!(typed(std::str::from_utf8(&b).unwrap()), None);
                }
            }
        }
        assert_eq!(typed(&s[..8]), None);
        assert_eq!(typed("١٢٣٤٥٦٧٨٩"), None);
    }
}
