use crate::{SILENCE, Sight};
use std::time::Instant;
use subtle::ConstantTimeEq;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Waiting,
    Verifying,
    Preview,
    Viewing,
    Paused,
    Ended,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Check {
    /// Both sides are connected directly with each other.
    Same,
    /// Not a complete check text, for example only a part was pasted.
    Unreadable,
    /// Somebody else is in between. The session is over.
    Different,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Refused;

/// Both complete fingerprints in a fixed order. To be compared over another way
/// than ours, such as a messenger or mail.
pub fn check_text(host: &str, helper: &str) -> String {
    let plain = |s: &str| s.replace(':', "").to_lowercase();
    format!("wyrmveil1-{}-{}", plain(host), plain(helper))
}
/// Decides on the host's side. Only what the person there does leads forward,
/// nothing that arrives from outside does.
pub struct Host {
    phase: Phase,
    expected: String,
    alive: Option<Instant>,
}
impl Default for Host {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            expected: String::new(),
            alive: None,
        }
    }
}
impl Host {
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn sight(&self) -> Sight {
        match self.phase {
            Phase::Viewing => Sight::Picture,
            Phase::Paused => Sight::Pause,
            _ => Sight::Nothing,
        }
    }
    fn go(&mut self, from: &[Phase], to: Phase) -> Result<(), Refused> {
        if !from.contains(&self.phase) {
            return Err(Refused);
        }
        self.phase = to;
        Ok(())
    }
    pub fn wait(&mut self) -> Result<(), Refused> {
        self.go(&[Phase::Idle], Phase::Waiting)
    }
    /// The encrypted connection stands. The text comes from its certificates.
    pub fn connected(&mut self, expected: String, now: Instant) -> Result<(), Refused> {
        if expected.is_empty() {
            return Err(Refused);
        }
        self.go(&[Phase::Waiting], Phase::Verifying)?;
        self.expected = expected;
        self.alive = Some(now);
        Ok(())
    }
    pub fn check(&mut self, pasted: &str) -> Result<Check, Refused> {
        if self.phase != Phase::Verifying {
            return Err(Refused);
        }
        let text: String = pasted
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_lowercase();
        let hex = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        let whole = text
            .strip_prefix("wyrmveil1-")
            .and_then(|t| t.split_once('-'))
            .is_some_and(|(a, b)| hex(a) && hex(b));
        if !whole {
            return Ok(Check::Unreadable);
        }
        if bool::from(text.as_bytes().ct_eq(self.expected.as_bytes())) {
            self.phase = Phase::Preview;
            Ok(Check::Same)
        } else {
            self.phase = Phase::Ended;
            Ok(Check::Different)
        }
    }
    /// Shows the chosen source. The connection must still be the checked one.
    pub fn release(&mut self, now_text: &str) -> Result<(), Refused> {
        if now_text != self.expected {
            self.phase = Phase::Ended;
            return Err(Refused);
        }
        self.go(&[Phase::Preview, Phase::Paused], Phase::Viewing)
    }
    pub fn pause(&mut self) -> Result<(), Refused> {
        self.go(&[Phase::Viewing], Phase::Paused)
    }
    pub fn end(&mut self) {
        self.phase = Phase::Ended;
    }
    pub fn alive(&mut self, now: Instant) {
        if self.alive.is_some() {
            self.alive = Some(now)
        }
    }
    /// True if the session has just ended because the other side is silent.
    pub fn silent(&mut self, now: Instant) -> bool {
        let over = self.phase != Phase::Ended
            && self
                .alive
                .is_some_and(|t| now.saturating_duration_since(t) >= SILENCE);
        if over {
            self.phase = Phase::Ended
        }
        over
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn texts() -> (String, String) {
        let fp = |c: &str| vec![c; 32].join(":");
        (
            check_text(&fp("AB"), &fp("01")),
            check_text(&fp("AB"), &fp("02")),
        )
    }
    fn verifying(t: Instant) -> Host {
        let mut h = Host::default();
        h.wait().unwrap();
        h.connected(texts().0, t).unwrap();
        h
    }
    #[test]
    fn nothing_is_seen_before_the_release() {
        let t = Instant::now();
        let (good, _) = texts();
        let mut h = verifying(t);
        assert_eq!(h.sight(), Sight::Nothing);
        assert_eq!(h.release(&good), Err(Refused));
        assert_eq!(h.check(&good[..60]), Ok(Check::Unreadable));
        assert_eq!(h.check(""), Ok(Check::Unreadable));
        // Messengers break lines.
        let broken = format!(" {}\n{} ", &good[..70], &good[70..]).to_uppercase();
        assert_eq!(h.check(&broken), Ok(Check::Same));
        assert_eq!((h.phase(), h.sight()), (Phase::Preview, Sight::Nothing));
        h.release(&good).unwrap();
        assert_eq!(h.sight(), Sight::Picture);
        h.pause().unwrap();
        assert_eq!(h.sight(), Sight::Pause);
        h.release(&good).unwrap();
        h.end();
        assert_eq!(h.release(&good), Err(Refused));
        assert_eq!((h.wait(), h.pause()), (Err(Refused), Err(Refused)));
        assert_eq!(h.sight(), Sight::Nothing);
    }
    #[test]
    fn another_certificate_ends_it() {
        let t = Instant::now();
        let (good, bad) = texts();
        let mut h = verifying(t);
        assert_eq!(h.check(&bad), Ok(Check::Different));
        assert_eq!(h.phase(), Phase::Ended);
        assert_eq!(h.check(&good), Err(Refused));
        let mut h = verifying(t);
        h.check(&good).unwrap();
        assert_eq!(h.release(&bad), Err(Refused));
        assert_eq!(h.phase(), Phase::Ended);
    }
    #[test]
    fn silence_ends_it() {
        let t = Instant::now();
        let mut h = Host::default();
        h.wait().unwrap();
        // Waiting for somebody may take longer.
        assert!(!h.silent(t + SILENCE * 9));
        let mut h = verifying(t);
        h.alive(t + SILENCE / 2);
        assert!(!h.silent(t + SILENCE));
        assert!(h.silent(t + SILENCE * 2));
        assert_eq!(h.phase(), Phase::Ended);
    }
}
