use crate::{Input, Rights, SILENCE, Sight};
use std::time::{Duration, Instant};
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
    /// The short number, once both sides have made it.
    number: Option<String>,
    alive: Option<Instant>,
    /// Does this source allow more than watching?
    possible: bool,
    rights: Rights,
    /// Changes with every permission and every end of one. Input that is still
    /// on its way then carries an old number.
    turn: u32,
    last: Option<Instant>,
    /// Start of the present second and what has arrived in it.
    flood: Option<(Instant, u32)>,
}
/// After the last input of the helper, for this long nothing can be allowed: a
/// click that is still in a queue of the system must not press our buttons.
const SETTLE: Duration = Duration::from_secs(1);
/// More in one second is no human.
const FLOOD: u32 = 400;
impl Default for Host {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            expected: String::new(),
            number: None,
            alive: None,
            possible: false,
            rights: Rights::default(),
            turn: 0,
            last: None,
            flood: None,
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
    /// Only while nothing has been compared yet, and once.
    pub fn numbered(&mut self, number: String) {
        if self.phase == Phase::Verifying && self.number.is_none() {
            self.number = Some(number)
        }
    }
    /// Takes the short number or the whole text.
    pub fn check(&mut self, pasted: &str) -> Result<Check, Refused> {
        if self.phase != Phase::Verifying {
            return Err(Refused);
        }
        if let (Some(typed), Some(number)) = (crate::number::typed(pasted), &self.number) {
            let same = typed.as_bytes().ct_eq(number.as_bytes());
            return Ok(self.compared(bool::from(same)));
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
        let same = text.as_bytes().ct_eq(self.expected.as_bytes());
        Ok(self.compared(bool::from(same)))
    }
    fn compared(&mut self, same: bool) -> Check {
        let (phase, check) = match same {
            true => (Phase::Preview, Check::Same),
            false => (Phase::Ended, Check::Different),
        };
        self.phase = phase;
        check
    }
    /// Shows the chosen source, for watching only. The connection must still be
    /// the checked one.
    pub fn release(&mut self, now_text: &str, possible: bool, now: Instant) -> Result<(), Refused> {
        if now_text != self.expected {
            self.phase = Phase::Ended;
            return Err(Refused);
        }
        if !self.settled(now) {
            return Err(Refused);
        }
        self.go(&[Phase::Preview, Phase::Paused], Phase::Viewing)?;
        self.forbid();
        self.possible = possible;
        Ok(())
    }
    pub fn pause(&mut self) -> Result<(), Refused> {
        self.go(&[Phase::Viewing], Phase::Paused)?;
        self.forbid();
        Ok(())
    }
    /// What the helper may do right now. Nothing without a visible picture.
    pub fn rights(&self) -> Rights {
        match self.phase {
            Phase::Viewing => self.rights,
            _ => Rights::default(),
        }
    }
    pub fn turn(&self) -> u32 {
        self.turn
    }
    pub fn possible(&self) -> bool {
        self.phase == Phase::Viewing && self.possible
    }
    fn settled(&self, now: Instant) -> bool {
        self.last
            .is_none_or(|t| now.saturating_duration_since(t) >= SETTLE)
    }
    /// Only from none to some. So whoever already controls cannot get more, not
    /// even by clicking on our own window.
    pub fn allow(&mut self, rights: Rights, now: Instant) -> Result<(), Refused> {
        if !self.possible() || !rights.any() || self.rights().any() || !self.settled(now) {
            return Err(Refused);
        }
        self.rights = rights;
        self.turn += 1;
        Ok(())
    }
    pub fn forbid(&mut self) {
        self.rights = Rights::default();
        self.turn += 1;
    }
    /// True if this may be carried out.
    pub fn takes(&mut self, turn: u32, input: &Input, now: Instant) -> bool {
        let rights = self.rights();
        if !rights.any() || turn != self.turn {
            return false;
        }
        let (since, n) = self.flood.unwrap_or((now, 0));
        let fresh = now.saturating_duration_since(since) >= Duration::from_secs(1);
        let (since, n) = if fresh { (now, 1) } else { (since, n + 1) };
        self.flood = Some((since, n));
        if n > FLOOD {
            self.forbid();
            return false;
        }
        let ok = input.sound() && input.allowed(rights);
        if ok {
            self.last = Some(now)
        }
        ok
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
    use crate::{Button, Key, Mods};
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
        assert_eq!(h.release(&good, true, t), Err(Refused));
        assert_eq!(h.check(&good[..60]), Ok(Check::Unreadable));
        assert_eq!(h.check(""), Ok(Check::Unreadable));
        // Messengers break lines.
        let broken = format!(" {}\n{} ", &good[..70], &good[70..]).to_uppercase();
        assert_eq!(h.check(&broken), Ok(Check::Same));
        assert_eq!((h.phase(), h.sight()), (Phase::Preview, Sight::Nothing));
        h.release(&good, true, t).unwrap();
        assert_eq!(h.sight(), Sight::Picture);
        h.pause().unwrap();
        assert_eq!(h.sight(), Sight::Pause);
        h.release(&good, true, t).unwrap();
        h.end();
        assert_eq!(h.release(&good, true, t), Err(Refused));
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
        assert_eq!(h.release(&bad, true, t), Err(Refused));
        assert_eq!(h.phase(), Phase::Ended);
    }
    #[test]
    fn a_short_number_is_enough_and_a_wrong_one_ends_it() {
        let t = Instant::now();
        let (right, wrong) = ("123456782", "876543216");
        let mut h = verifying(t);
        // Not known yet, so it says nothing.
        assert_eq!(h.check(right), Ok(Check::Unreadable));
        h.numbered(right.into());
        h.numbered(wrong.into());
        assert_eq!(h.check("123456783"), Ok(Check::Unreadable), "vertippt");
        assert_eq!(h.check(" 123 456-782\n"), Ok(Check::Same));
        assert_eq!(h.phase(), Phase::Preview);
        let mut h = verifying(t);
        h.numbered(right.into());
        assert_eq!(h.check(wrong), Ok(Check::Different));
        assert_eq!(h.phase(), Phase::Ended);
        assert_eq!(h.check(right), Err(Refused));
        // The whole text still works.
        let mut h = verifying(t);
        h.numbered(right.into());
        assert_eq!(h.check(&texts().0), Ok(Check::Same));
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
    fn viewing(t: Instant, possible: bool) -> Host {
        let mut h = verifying(t);
        h.check(&texts().0).unwrap();
        h.release(&texts().0, possible, t).unwrap();
        h
    }
    const BOTH: Rights = Rights {
        mouse: true,
        keyboard: true,
    };
    const MOUSE: Rights = Rights {
        mouse: true,
        keyboard: false,
    };
    fn key() -> Input {
        Input::Press {
            key: Key::Enter,
            mods: Mods::default(),
        }
    }
    const MOVE: Input = Input::Move { x: 1, y: 2 };
    #[test]
    fn only_what_is_allowed_counts() {
        let t = Instant::now();
        let mut h = viewing(t, true);
        assert!((0..9).all(|n| !h.takes(n, &MOVE, t)));
        h.allow(MOUSE, t).unwrap();
        let n = h.turn();
        assert!(h.takes(n, &MOVE, t));
        assert!(!h.takes(n, &key(), t));
        assert!(!h.takes(n, &Input::Text { text: "a".into() }, t));
        // A click with Ctrl held would be a way around it.
        let click = |ctrl| Input::Button {
            x: 0,
            y: 0,
            button: Button::Left,
            down: true,
            mods: Mods {
                ctrl,
                ..Mods::default()
            },
        };
        assert!(h.takes(n, &click(false), t) && !h.takes(n, &click(true), t));
        for bad in [
            Input::Scroll { x: 0, y: 99 },
            Input::Scroll { x: -128, y: 0 },
        ] {
            assert!(!h.takes(n, &bad, t));
        }
        let mut h = viewing(t, true);
        h.allow(BOTH, t).unwrap();
        let n = h.turn();
        assert!(h.takes(n, &key(), t));
        for text in [
            String::new(),
            "x".repeat(33),
            "ls\n".into(),
            "\u{1b}[A".into(),
        ] {
            assert!(!h.takes(n, &Input::Text { text }, t));
        }
        for key in [Key::F(0), Key::F(13), Key::Char('\r')] {
            let mods = Mods::default();
            assert!(!h.takes(n, &Input::Press { key, mods }, t));
        }
    }
    #[test]
    fn a_permission_ends_at_once_and_for_good() {
        let t = Instant::now();
        let later = t + SETTLE;
        let good = texts().0;
        for stop in [
            |h: &mut Host| h.forbid(),
            |h: &mut Host| h.pause().unwrap(),
            |h: &mut Host| h.end(),
        ] {
            let mut h = viewing(t, true);
            h.allow(BOTH, t).unwrap();
            let old = h.turn();
            assert!(h.takes(old, &key(), t));
            stop(&mut h);
            assert_eq!(h.rights(), Rights::default());
            assert!(!h.takes(old, &key(), t) && !h.takes(h.turn(), &key(), t));
            // Shown again, it is watching only.
            if h.phase() == Phase::Paused {
                assert_eq!(h.release(&good, true, t), Err(Refused));
                h.release(&good, true, later).unwrap();
            }
            assert!(!h.rights().any());
            // A new permission does not bring old input back.
            if h.allow(BOTH, later).is_ok() {
                assert!(!h.takes(old, &key(), later));
                assert!(h.takes(h.turn(), &key(), later));
            }
        }
    }
    #[test]
    fn the_helper_cannot_click_itself_more() {
        let t = Instant::now();
        let mut h = viewing(t, true);
        h.allow(MOUSE, t).unwrap();
        assert!(h.takes(h.turn(), &MOVE, t));
        assert_eq!(h.allow(BOTH, t + SETTLE * 5), Err(Refused));
        h.forbid();
        assert_eq!(h.allow(BOTH, t + SETTLE / 2), Err(Refused));
        h.allow(BOTH, t + SETTLE).unwrap();
    }
    #[test]
    fn a_flood_ends_it() {
        let t = Instant::now();
        let mut h = viewing(t, true);
        h.allow(MOUSE, t).unwrap();
        let n = h.turn();
        for s in 0..3 {
            let t = t + Duration::from_secs(s);
            assert!((0..FLOOD).all(|_| h.takes(n, &MOVE, t)));
        }
        assert!(!h.takes(n, &MOVE, t + Duration::from_secs(2)));
        assert!(!h.rights().any());
    }
    #[test]
    fn some_sources_are_only_for_watching() {
        let t = Instant::now();
        let mut h = viewing(t, false);
        assert_eq!(h.allow(MOUSE, t), Err(Refused));
        let mut h = verifying(t);
        assert_eq!(h.allow(MOUSE, t), Err(Refused));
    }
}
