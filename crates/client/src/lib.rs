//! Runs one session: meets the other side through the broker, then talks to it
//! directly. The window only shows the `View` and says what the person does.
mod hands;
use anyhow::{Context, Result, bail, ensure};
use futures_util::{SinkExt, StreamExt};
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::{Message, protocol::WebSocketConfig};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async_with_config};
use wyrmveil_rtc::libwebrtc::peer_connection_factory::IceServer;
use wyrmveil_rtc::libwebrtc::video_source::native::NativeVideoSource;
use wyrmveil_rtc::libwebrtc::video_track::RtcVideoTrack;
use wyrmveil_rtc::{Peer, Ways};
use wyrmveil_session::{
    Candidate, Check, Code, Host, Input, LARGEST, Note, Number, Phase, Rights, Role, SILENCE,
    Sight, ToBroker, ToClient, check_text, grouped,
};

pub use hands::Hands;
use hands::Worker;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// What the person at this device does. Nothing else leads forward.
pub enum Do {
    /// The text the helper sent over another way.
    Check(String),
    /// Releases this source for watching, also after a pause.
    Show {
        source: NativeVideoSource,
        /// Could the helper control it, if the person allows that later?
        possible: bool,
    },
    Pause,
    /// Lets the helper control, through these hands.
    Allow(Rights, Box<dyn Hands>, Duration),
    /// Back to watching.
    Forbid,
    /// The helper would like to control.
    Ask,
    /// The helper does something.
    Input(Input),
    End,
}
#[derive(Clone)]
pub struct View {
    pub phase: Phase,
    /// For the host, to pass on. Gone as soon as somebody used it.
    pub code: Option<Code>,
    pub until: Option<Instant>,
    /// For the helper, to send to the host over another way.
    pub check: String,
    /// The same in short, to read out. Empty if the host has an old version.
    pub number: String,
    /// The pasted text was not complete.
    pub unreadable: bool,
    pub relayed: bool,
    pub rights: Rights,
    /// Local deadline, independent of the window and of the remote peer.
    pub control_until: Option<Instant>,
    /// Only watching works with this source.
    pub possible: bool,
    /// The helper has asked for control and got no answer yet.
    pub asked: bool,
    /// Why it ended, for people.
    pub end: String,
    /// Messages of the other side that had no meaning and no effect.
    pub ignored: u32,
}
pub struct Session {
    pub view: watch::Receiver<View>,
    pub act: mpsc::Sender<Do>,
    /// The picture for the helper, as soon as its place exists.
    pub track: watch::Receiver<Option<RtcVideoTrack>>,
}
#[derive(Clone)]
pub struct Meeting {
    /// `wss://…/v1/session`
    pub broker: String,
    /// Do not show our address to the other side.
    pub relay_only: bool,
}
pub fn host(m: Meeting) -> Session {
    start(m, None)
}
pub fn helper(m: Meeting, code: Code) -> Session {
    start(m, Some(code))
}
fn start(m: Meeting, code: Option<Code>) -> Session {
    let (show, view) = watch::channel(View {
        phase: Phase::Idle,
        code: None,
        until: None,
        check: String::new(),
        number: String::new(),
        unreadable: false,
        relayed: false,
        rights: Rights::default(),
        control_until: None,
        possible: false,
        asked: false,
        end: String::new(),
        ignored: 0,
    });
    let (act, acts) = mpsc::channel(256);
    let (put, track) = watch::channel(None);
    tokio::spawn(async move {
        let end = match run(m, code, &show, acts, put).await {
            Ok(why) => why.to_owned(),
            Err(e) => e.to_string(),
        };
        show.send_modify(|v| {
            v.phase = Phase::Ended;
            v.code = None;
            v.check.clear();
            v.number.clear();
            v.rights = Rights::default();
            v.control_until = None;
            v.asked = false;
            v.end = end;
        });
    });
    Session { view, act, track }
}
/// Without encryption only to this very computer, for tests.
fn allowed(url: &str) -> bool {
    url.starts_with("wss://")
        || url
            .strip_prefix("ws://")
            .is_some_and(|r| r.starts_with("127.0.0.1:"))
}
async fn dial(url: &str) -> Result<Socket> {
    ensure!(
        allowed(url),
        "Die Adresse des Servers muss mit wss:// beginnen"
    );
    let mut c = WebSocketConfig::default();
    c.max_message_size = Some(LARGEST);
    c.max_frame_size = Some(LARGEST);
    let go = connect_async_with_config(url, Some(c), false);
    let (socket, _) = timeout(Duration::from_secs(10), go)
        .await
        .ok()
        .and_then(Result::ok)
        .context("Server nicht erreichbar")?;
    Ok(socket)
}
async fn tell(s: &mut Socket, m: &ToBroker) -> Result<()> {
    let text = serde_json::to_string(m)?;
    timeout(Duration::from_secs(5), s.send(Message::text(text)))
        .await
        .ok()
        .and_then(Result::ok)
        .context("Server nicht erreichbar")
}
async fn hear(s: &mut Socket) -> Result<ToClient> {
    loop {
        match s.next().await {
            Some(Ok(Message::Text(t))) => {
                let m = serde_json::from_str(&t).context("Unerwartete Antwort des Servers")?;
                if let ToClient::Closed { reason } = m {
                    bail!(short(&reason))
                }
                return Ok(m);
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => (),
            _ => bail!("Der Server hat die Verbindung beendet"),
        }
    }
}
/// The text comes from outside and is shown to people.
fn short(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(120).collect()
}
const LEFT: &str = "Beendet";
const IN_BETWEEN: &str =
    "Achtung: Die Verbindung führt nicht direkt zu deinem Helfer. Zur Sicherheit beendet.";
type Track = watch::Sender<Option<RtcVideoTrack>>;
async fn run(
    m: Meeting,
    code: Option<Code>,
    show: &watch::Sender<View>,
    mut acts: mpsc::Receiver<Do>,
    track: Track,
) -> Result<&'static str> {
    let role = if code.is_some() {
        Role::Helper
    } else {
        Role::Host
    };
    let mut host = Host::default();
    let mut socket = tokio::select! {
        s = dial(&m.broker) => s?,
        _ = ended(&mut acts) => return Ok(LEFT),
    };
    tell(
        &mut socket,
        &match code {
            Some(code) => ToBroker::Claim { code },
            None => ToBroker::Create {},
        },
    )
    .await?;
    let _ = host.wait();
    show.send_modify(|v| v.phase = Phase::Waiting);
    let ice = loop {
        let m = tokio::select! {
            m = hear(&mut socket) => m?,
            _ = ended(&mut acts) => return Ok(LEFT),
        };
        match m {
            ToClient::Code { code, seconds } if role == Role::Host => show.send_modify(|v| {
                v.code = Some(code);
                v.until = Some(Instant::now() + Duration::from_secs(seconds.min(3600)));
            }),
            ToClient::Matched { ice } => break ice,
            _ => bail!("Unerwartete Antwort des Servers"),
        }
    };
    show.send_modify(|v| {
        v.code = None;
        v.until = None;
    });
    let servers = if ice.urls.is_empty() {
        vec![]
    } else {
        vec![IceServer {
            urls: ice.urls,
            username: ice.user,
            password: ice.password,
        }]
    };
    let ways = Ways {
        servers,
        relay_only: m.relay_only,
    };
    let mut peer = Peer::new(
        match role {
            Role::Host => wyrmveil_rtc::Role::Host,
            Role::Helper => wyrmveil_rtc::Role::Helper,
        },
        ways,
    )?;
    tokio::select! {
        r = timeout(Duration::from_secs(30), meet(role, &mut peer, &mut socket)) => {
            r.ok().context("Keine Verbindung zur Gegenstelle")??
        }
        _ = ended(&mut acts) => return Ok(LEFT),
    }
    // From here on the broker is out of it.
    let _ = tell(&mut socket, &ToBroker::Cancel {}).await;
    drop(socket);
    let ids = peer.identities().await?;
    let text = check_text(&ids.host, &ids.helper);
    let relayed = peer.numbers().await?.relayed;
    show.send_modify(|v| {
        v.phase = Phase::Verifying;
        v.relayed = relayed;
    });
    let mut random = [0; 32];
    getrandom::fill(&mut random).map_err(|e| anyhow::anyhow!("{e}"))?;
    let number = Number::new(role, random, text.clone());
    match role {
        Role::Host => {
            host.connected(text, Instant::now())
                .ok()
                .context("Unerwarteter Zustand")?;
            show_screen(host, number, peer, show, acts).await
        }
        Role::Helper => {
            show.send_modify(|v| v.check = text);
            watch_screen(number, peer, show, acts, track).await
        }
    }
}
/// Returns when the person ends it or the window is gone.
async fn ended(acts: &mut mpsc::Receiver<Do>) {
    while let Some(a) = acts.recv().await {
        if matches!(a, Do::End) {
            return;
        }
    }
}
async fn meet(role: Role, peer: &mut Peer, socket: &mut Socket) -> Result<()> {
    if role == Role::Host {
        let sdp = peer.offer().await?;
        tell(socket, &ToBroker::Offer { sdp }).await?;
    }
    // Candidates may arrive before the description they belong to.
    let (mut described, mut early) = (false, vec![]);
    let mut look = tokio::time::interval(Duration::from_millis(50));
    loop {
        tokio::select! {
            Some(c) = peer.candidates.recv() => {
                let candidate = Candidate { mid: c.mid, line: c.line, text: c.text };
                tell(socket, &ToBroker::Candidate { candidate }).await?
            }
            m = hear(socket) => match (role, m) {
                (Role::Helper, Ok(ToClient::Offer { sdp })) if !described => {
                    let sdp = peer.answer(&sdp).await?;
                    described = true;
                    tell(socket, &ToBroker::Answer { sdp }).await?;
                }
                (Role::Host, Ok(ToClient::Answer { sdp })) if !described => {
                    peer.accept(&sdp).await?;
                    described = true;
                }
                (_, Ok(ToClient::Candidate { candidate: c })) => {
                    early.push(wyrmveil_rtc::Candidate { mid: c.mid, line: c.line, text: c.text })
                }
                (_, Ok(_)) => bail!("Unerwartete Antwort des Servers"),
                // The other side was faster and has already left the broker.
                (_, Err(e)) => return match timeout(Duration::from_secs(5), peer.connected()).await {
                    Ok(Ok(())) => Ok(()),
                    _ => Err(e),
                },
            },
            _ = look.tick() => if peer.is_connected()? { return Ok(()) },
        }
        if described {
            for c in early.drain(..) {
                peer.add(&c).await?
            }
        }
    }
}
fn note(peer: &Peer, n: &Note) {
    if let Ok(m) = serde_json::to_vec(n) {
        let _ = peer.send(&m);
    }
}
async fn show_screen(
    mut host: Host,
    mut number: Number,
    mut peer: Peer,
    show: &watch::Sender<View>,
    mut acts: mpsc::Receiver<Do>,
) -> Result<&'static str> {
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    let mut worker: Option<Worker> = None;
    let mut deadline: Option<Instant> = None;
    let mut told = (host.sight(), host.rights(), host.possible());
    let end = loop {
        tokio::select! {
            // A busy input stream must never extend permission.
            biased;
            _ = async {
                if let Some(end) = deadline {
                    tokio::time::sleep_until(end.into()).await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => host.forbid(),
            a = acts.recv() => match a {
                Some(Do::Check(text)) => match host.check(&text) {
                    Ok(Check::Same) => show.send_modify(|v| v.unreadable = false),
                    Ok(Check::Unreadable) => show.send_modify(|v| v.unreadable = true),
                    Ok(Check::Different) => {
                        break IN_BETWEEN
                    }
                    Err(_) => (),
                },
                Some(Do::Show { source, possible }) => {
                    // Asked once more right before anything is shown.
                    let ids = peer.identities().await?;
                    let text = check_text(&ids.host, &ids.helper);
                    if host.release(&text, possible, Instant::now()).is_ok() {
                        peer.show(source)?
                    }
                }
                Some(Do::Pause) => if host.pause().is_ok() { peer.hide()? },
                Some(Do::Allow(rights, hands, duration)) => {
                    let now = Instant::now();
                    if !duration.is_zero() && duration <= Duration::from_secs(1800)
                        && host.allow(rights, now).is_ok() {
                        let end = now + duration;
                        deadline = Some(end);
                        worker = Some(Worker::start(hands, end))
                    }
                }
                Some(Do::Forbid) => {
                    let declining = show.borrow().asked && !host.rights().any();
                    host.forbid();
                    show.send_modify(|v| v.asked = false);
                    if declining {
                        // No rights changed, but the requester needs a reply.
                        note(&peer, &Note::Rights {
                            rights: host.rights(), turn: host.turn(), possible: host.possible(),
                        });
                    }
                }
                Some(Do::Ask | Do::Input(_)) => (),
                Some(Do::End) | None => break LEFT,
            },
            _ = tick.tick() => {
                if host.silent(Instant::now()) {
                    break "Die Gegenstelle antwortet nicht mehr"
                }
                note(&peer, &Note::Alive {});
            }
            m = peer.messages.recv() => match m.as_deref().map(serde_json::from_slice) {
                Some(Ok(Note::Alive {})) => host.alive(Instant::now()),
                Some(Ok(Note::End {})) => break "Der Helfer hat beendet",
                Some(Ok(Note::Commit { hash })) => if let Some(random) = number.fixed(&hash) {
                    note(&peer, &Note::Part { random })
                }
                Some(Ok(Note::Open { random })) => match number.open(&random) {
                    Ok(n) => host.numbered(n),
                    Err(Check::Different) => break IN_BETWEEN,
                    Err(_) => (),
                },
                Some(Ok(Note::Ask {})) if host.possible() && !host.rights().any() => {
                    show.send_if_modified(|v| !std::mem::replace(&mut v.asked, true));
                }
                Some(Ok(Note::Input { turn, input })) if host.takes(turn, &input, Instant::now()) => {
                    // Hands that no longer work must not look as if they did.
                    if !worker.as_ref().is_some_and(|w| w.give(input)) {
                        host.forbid()
                    }
                }
                // Whatever this was meant to be, it does nothing.
                Some(_) => show.send_modify(|v| v.ignored = v.ignored.saturating_add(1)),
                None => break "Die Verbindung ist abgebrochen",
            },
        }
        if host.phase() == Phase::Ended {
            break "Zur Sicherheit beendet";
        }
        if !host.rights().any() {
            // Stops in the middle of the queue and lets go of everything.
            deadline = None;
            worker = None
        }
        let now = (host.sight(), host.rights(), host.possible());
        if show.borrow().phase != host.phase() || told != now {
            show.send_modify(|v| {
                v.phase = host.phase();
                (v.rights, v.possible) = (now.1, now.2);
                v.control_until = deadline;
                v.asked &= now.2 && !now.1.any();
            });
            if told.0 != now.0 {
                note(&peer, &Note::Sight { sight: now.0 });
            }
            note(
                &peer,
                &Note::Rights {
                    rights: now.1,
                    turn: host.turn(),
                    possible: now.2,
                },
            );
            told = now;
        }
    };
    drop(worker);
    host.end();
    let _ = peer.hide();
    leave(&peer).await;
    Ok(end)
}
/// Gives the last message a moment, and not more.
async fn leave(peer: &Peer) {
    note(peer, &Note::End {});
    tokio::time::sleep(Duration::from_millis(100)).await;
}
async fn watch_screen(
    mut number: Number,
    mut peer: Peer,
    show: &watch::Sender<View>,
    mut acts: mpsc::Receiver<Do>,
    track: Track,
) -> Result<&'static str> {
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    let mut alive = Instant::now();
    let (mut may, mut turn) = (Rights::default(), 0);
    let hash = number.commit();
    note(&peer, &Note::Commit { hash });
    let end = loop {
        tokio::select! {
            biased;
            a = acts.recv() => match a {
                Some(Do::Ask) if show.borrow().possible && !may.any() => {
                    note(&peer, &Note::Ask {});
                    show.send_modify(|v| v.asked = true)
                }
                Some(Do::Input(input)) if may.any() => note(&peer, &Note::Input { turn, input }),
                Some(Do::End) | None => break LEFT,
                Some(_) => (),
            },
            _ = tick.tick() => {
                if alive.elapsed() >= SILENCE {
                    break "Die Gegenstelle antwortet nicht mehr"
                }
                note(&peer, &Note::Alive {});
            }
            m = peer.messages.recv() => match m.as_deref().map(serde_json::from_slice) {
                Some(Ok(Note::Alive {})) => alive = Instant::now(),
                Some(Ok(Note::Sight { sight })) => {
                    // Without a release there is not even a place for the picture.
                    let place = if sight == Sight::Picture { peer.track.borrow().clone() } else { None };
                    track.send_replace(place);
                    // Sight and Rights arrive separately. Revoke locally before
                    // publishing a pause, even if the rights message is delayed.
                    if sight != Sight::Picture {
                        may = Rights::default();
                    }
                    show.send_modify(|v| {
                        if sight != Sight::Picture {
                            v.rights = Rights::default();
                            v.possible = false;
                            v.asked = false;
                        }
                        v.phase = match sight {
                            Sight::Picture => Phase::Viewing,
                            Sight::Pause => Phase::Paused,
                            Sight::Nothing => v.phase,
                        };
                        if sight != Sight::Nothing {
                            v.check.clear();
                            v.number.clear()
                        }
                    });
                }
                Some(Ok(Note::Rights { rights, turn: n, possible })) => {
                    let possible = possible && show.borrow().phase == Phase::Viewing;
                    let rights = if possible { rights } else { Rights::default() };
                    (may, turn) = (rights, n);
                    show.send_modify(|v| {
                        (v.rights, v.possible, v.asked) = (rights, possible, false)
                    });
                }
                Some(Ok(Note::End {})) => break "Der Gastgeber hat beendet",
                Some(Ok(Note::Part { random })) => if let Some((random, n)) = number.part(&random) {
                    note(&peer, &Note::Open { random });
                    show.send_modify(|v| if !v.check.is_empty() { v.number = grouped(&n) })
                }
                Some(_) => (),
                None => break "Die Verbindung ist abgebrochen",
            },
        }
    };
    track.send_replace(None);
    leave(&peer).await;
    Ok(end)
}
#[test]
fn only_encrypted_servers_are_used() {
    assert!(allowed("wss://hilfe.example/v1/session"));
    assert!(allowed("ws://127.0.0.1:8080/v1/session"));
    for u in [
        "ws://hilfe.example/",
        "http://x",
        "ws://127.0.0.1.example:1/",
        "",
    ] {
        assert!(!allowed(u), "{u}");
    }
}
