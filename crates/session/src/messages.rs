use crate::Code;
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
pub enum ToBroker {
    Create,
    Claim { code: Code },
    Offer { sdp: String },
    Answer { sdp: String },
    Candidate { candidate: Candidate },
    Cancel,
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
/// Goes straight to the other side, encrypted. There is no message for input:
/// whatever else arrives has no effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Note {
    Alive,
    Sight { sight: Sight },
    End,
}
