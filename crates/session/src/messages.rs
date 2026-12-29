use crate::{Code, Input, Rights};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Host,
    Helper,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub mid: String,
    pub line: i32,
    pub text: String,
}
/// Short-lived access to the TURN server.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Ice {
    pub urls: Vec<String>,
    pub user: String,
    pub password: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
// Braces, because serde lets extra fields pass for variants without.
pub enum ToBroker {
    Create {},
    Claim { code: Code },
    Offer { sdp: String },
    Answer { sdp: String },
    Candidate { candidate: Candidate },
    Cancel {},
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToClient {
    Code {
        code: Code,
        seconds: u64,
    },
    Matched {
        ice: Ice,
    },
    Offer {
        sdp: String,
    },
    Answer {
        sdp: String,
    },
    Candidate {
        candidate: Candidate,
    },
    /// Says the same for wrong, used and expired codes.
    Closed {
        reason: String,
    },
}
/// What the helper is allowed to see at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sight {
    #[default]
    Nothing,
    Picture,
    Pause,
}
/// Goes straight to the other side, encrypted. Whatever else arrives has no
/// effect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Note {
    Alive {},
    /// For the short number: first the helper fixes its part without showing
    /// it, then the host says its own, then the helper opens it.
    Commit {
        hash: String,
    },
    Part {
        random: String,
    },
    Open {
        random: String,
    },
    Sight {
        sight: Sight,
    },
    /// The helper would like to control.
    Ask {},
    /// From the host. `possible` is false where only watching works.
    Rights {
        rights: Rights,
        turn: u32,
        possible: bool,
    },
    /// Counts only with the number of the present permission.
    Input {
        turn: u32,
        input: Input,
    },
    End {},
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_exact_messages_count() {
        let note = |s: &str| serde_json::from_str::<Note>(s);
        assert!(matches!(note(r#"{"type":"alive"}"#), Ok(Note::Alive {})));
        for s in [
            r#"{"type":"alive","key":"Enter"}"#,
            r#"{"type":"key","code":28}"#,
            r#"{"type":"sight","sight":"control"}"#,
            r#"{"type":"input","turn":1,"input":{"do":"move","x":70000,"y":1}}"#,
            r#"{"type":"input","turn":1,"input":{"do":"move","x":-1,"y":1}}"#,
            r#"{"type":"input","turn":1,"input":{"do":"run","text":"ls"}}"#,
            r#"{"type":"input","input":{"do":"move","x":1,"y":1}}"#,
            r#"{"type":"rights","rights":{"mouse":true,"keyboard":true,"admin":true},"turn":1,"possible":true}"#,
            "[]",
            "",
        ] {
            assert!(note(s).is_err(), "{s}");
        }
        let m = r#"{"type":"cancel","sdp":"x"}"#;
        assert!(serde_json::from_str::<ToBroker>(m).is_err());
    }
}
