//! Whole sessions: broker, host and helper on this computer.
use futures_util::{SinkExt, StreamExt};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use wyrmveil_broker::{Settings, router};
use wyrmveil_client::{Do, Hands, Meeting, Session, View, helper, host};
use wyrmveil_rtc::libwebrtc::prelude::*;
use wyrmveil_rtc::libwebrtc::video_source::native::NativeVideoSource;
use wyrmveil_rtc::libwebrtc::video_stream::native::NativeVideoStream;
use wyrmveil_rtc::{Peer, Role, Ways};
use wyrmveil_session::{Button, Code, Input, Mods, Note, Phase, Rights, ToClient, check_text};

async fn broker(settings: Settings) -> Meeting {
    let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let broker = format!("ws://{}/v1/session", door.local_addr().unwrap());
    let service = router(settings).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(door, service).await });
    Meeting {
        broker,
        relay_only: false,
    }
}
async fn until(s: &mut Session, what: impl FnMut(&View) -> bool) -> View {
    let wait = s.view.wait_for(what);
    let v = timeout(Duration::from_secs(12), wait).await;
    v.expect("kommt nicht").unwrap().clone()
}
async fn code(h: &mut Session) -> Code {
    until(h, |v| v.code.is_some()).await.code.unwrap()
}
async fn pair(m: &Meeting) -> (Session, Session, Code) {
    let mut h = host(m.clone());
    let c = code(&mut h).await;
    let mut g = helper(m.clone(), c.clone());
    until(&mut h, |v| v.phase == Phase::Verifying).await;
    until(&mut g, |v| !v.check.is_empty() && !v.number.is_empty()).await;
    // The host learns it right after the helper.
    sleep(Duration::from_millis(100)).await;
    (h, g, c)
}
fn source() -> NativeVideoSource {
    let (width, height) = (640, 360);
    let source = NativeVideoSource::new(VideoResolution { width, height }, true);
    let s = source.clone();
    tokio::spawn(async move {
        for n in 0..400u32 {
            let mut b = I420Buffer::new(width, height);
            let (y, u, v) = b.data_mut();
            y.fill(60 + (n % 100) as u8);
            u.fill(128);
            v.fill(128);
            s.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, b));
            sleep(Duration::from_millis(40)).await;
        }
    });
    source
}
fn show_it() -> Do {
    Do::Show {
        source: source(),
        possible: true,
    }
}
/// Writes down what would have been done.
#[derive(Clone, Default)]
struct Paper(Arc<Mutex<Vec<Input>>>, Duration);
impl Hands for Paper {
    fn act(&mut self, i: &Input) -> anyhow::Result<()> {
        std::thread::sleep(self.1);
        self.0.lock().unwrap().push(i.clone());
        Ok(())
    }
}
impl Paper {
    fn all(&self) -> Vec<Input> {
        self.0.lock().unwrap().clone()
    }
    async fn has(&self, n: usize) {
        for _ in 0..100 {
            if self.all().len() >= n {
                return;
            }
            sleep(Duration::from_millis(30)).await;
        }
        panic!("nur {:?}", self.all());
    }
}
const BOTH: Rights = Rights {
    mouse: true,
    keyboard: true,
};
fn click(down: bool) -> Input {
    Input::Button {
        x: 9,
        y: 7,
        button: Button::Left,
        down,
        mods: Mods::default(),
    }
}
fn typed(s: &str) -> Input {
    Input::Text { text: s.into() }
}
#[tokio::test(flavor = "multi_thread")]
async fn the_helper_controls_only_while_allowed() {
    let m = broker(Settings::default()).await;
    let (mut h, mut g, _) = pair(&m).await;
    let check = g.view.borrow().check.clone();
    h.act.send(Do::Check(check)).await.unwrap();
    until(&mut h, |v| v.phase == Phase::Preview).await;
    h.act.send(show_it()).await.unwrap();
    until(&mut g, |v| v.phase == Phase::Viewing && v.possible).await;
    // Asking alone changes nothing.
    g.act.send(Do::Input(typed("zu früh"))).await.unwrap();
    g.act.send(Do::Ask).await.unwrap();
    until(&mut h, |v| v.asked).await;
    assert!(!h.view.borrow().rights.any());
    h.act.send(Do::Forbid).await.unwrap();
    let declined = until(&mut g, |v| !v.asked).await;
    assert!(!declined.rights.any() && declined.phase == Phase::Viewing);
    g.act.send(Do::Ask).await.unwrap();
    until(&mut h, |v| v.asked).await;
    let paper = Paper::default();
    let allow = Do::Allow(BOTH, Box::new(paper.clone()), Duration::from_secs(600));
    h.act.send(allow).await.unwrap();
    let v = until(&mut g, |v| v.rights == BOTH).await;
    assert!(!v.asked && !h.view.borrow().asked);
    for i in [typed("Grüße"), click(true)] {
        g.act.send(Do::Input(i)).await.unwrap()
    }
    paper.has(2).await;
    // Taken back in the middle of a drag: the button is let go at once.
    let at = Instant::now();
    h.act.send(Do::Forbid).await.unwrap();
    paper.has(3).await;
    assert!(at.elapsed() < Duration::from_millis(250));
    assert_eq!(paper.all(), [typed("Grüße"), click(true), click(false)]);
    until(&mut g, |v| !v.rights.any()).await;
    assert_eq!(g.view.borrow().phase, Phase::Viewing);
    g.act.send(Do::Input(typed("zu spät"))).await.unwrap();
    sleep(Duration::from_millis(1100)).await;
    // Slow hands with a full queue stop as fast.
    let slow = Paper(Default::default(), Duration::from_millis(40));
    let allow = Do::Allow(BOTH, Box::new(slow.clone()), Duration::from_secs(600));
    h.act.send(allow).await.unwrap();
    until(&mut g, |v| v.rights == BOTH).await;
    for _ in 0..60 {
        g.act.send(Do::Input(typed("x"))).await.unwrap()
    }
    slow.has(3).await;
    h.act.send(Do::Pause).await.unwrap();
    until(&mut h, |v| v.phase == Phase::Paused).await;
    let paused = until(&mut g, |v| v.phase == Phase::Paused).await;
    assert!(!paused.rights.any() && !paused.asked && !paused.possible);
    assert!(g.track.borrow().is_none());
    let n = slow.all().len();
    sleep(Duration::from_millis(400)).await;
    assert!(slow.all().len() <= n + 1, "{n} {}", slow.all().len());
    assert_eq!(paper.all().len(), 3);
    // Back after the pause, it is watching only.
    sleep(Duration::from_millis(800)).await;
    h.act.send(show_it()).await.unwrap();
    let v = until(&mut g, |v| v.phase == Phase::Viewing && v.possible).await;
    assert!(!v.rights.any());
}
#[tokio::test(flavor = "multi_thread")]
async fn somebody_is_helped() {
    let m = broker(Settings::default()).await;
    let (mut h, mut g, used) = pair(&m).await;
    let check = g.view.borrow().check.clone();
    assert!(
        h.view.borrow().check.is_empty(),
        "nur der Helfer kennt ihn hier"
    );
    // Neither too early nor with half of the text.
    h.act.send(show_it()).await.unwrap();
    h.act.send(Do::Check(check[..80].into())).await.unwrap();
    until(&mut h, |v| v.unreadable).await;
    assert_eq!(h.view.borrow().phase, Phase::Verifying);
    h.act.send(Do::Check(check)).await.unwrap();
    until(&mut h, |v| v.phase == Phase::Preview).await;
    sleep(Duration::from_millis(300)).await;
    assert!(g.track.borrow().is_none());
    h.act.send(show_it()).await.unwrap();
    until(&mut g, |v| v.phase == Phase::Viewing).await;
    let track = g.track.borrow().clone().unwrap();
    let mut frames = NativeVideoStream::new(track);
    for _ in 0..10 {
        let f = timeout(Duration::from_secs(5), frames.next()).await;
        assert!(f.unwrap().unwrap().buffer.width() > 0);
    }
    // Pause, and back only by the host.
    h.act.send(Do::Pause).await.unwrap();
    until(&mut g, |v| v.phase == Phase::Paused).await;
    assert!(g.track.borrow().is_none());
    g.act.send(show_it()).await.unwrap();
    sleep(Duration::from_millis(300)).await;
    assert_eq!(h.view.borrow().phase, Phase::Paused);
    h.act.send(show_it()).await.unwrap();
    until(&mut g, |v| v.phase == Phase::Viewing).await;
    let at = Instant::now();
    h.act.send(Do::End).await.unwrap();
    until(&mut h, |v| v.phase == Phase::Ended).await;
    assert!(
        at.elapsed() < Duration::from_millis(250),
        "{:?}",
        at.elapsed()
    );
    assert!(
        until(&mut g, |v| v.phase == Phase::Ended)
            .await
            .end
            .contains("Gastgeber")
    );
    // The old code is worth nothing now.
    let mut again = helper(m, used);
    let v = until(&mut again, |v| v.phase == Phase::Ended).await;
    assert_eq!(v.end, "Code ungültig oder abgelaufen");
}
#[tokio::test(flavor = "multi_thread")]
async fn a_text_from_another_connection_ends_it() {
    let m = broker(Settings::default()).await;
    let ((mut h, mut g, _), (_x, other, _)) = tokio::join!(pair(&m), pair(&m));
    let wrong = other.view.borrow().check.clone();
    h.act.send(Do::Check(wrong)).await.unwrap();
    let v = until(&mut h, |v| v.phase == Phase::Ended).await;
    assert!(v.end.starts_with("Achtung"), "{}", v.end);
    until(&mut g, |v| v.phase == Phase::Ended).await;
}
#[tokio::test(flavor = "multi_thread")]
async fn a_number_read_out_is_enough() {
    let m = broker(Settings::default()).await;
    let ((mut h, mut g, _), (mut x, other, _)) = tokio::join!(pair(&m), pair(&m));
    let number = g.view.borrow().number.clone();
    assert!(h.view.borrow().number.is_empty(), "nur beim Helfer");
    // A slip is no alarm.
    let last = number.chars().last().unwrap().to_digit(10).unwrap();
    let slip = format!("{}{}", &number[..number.len() - 1], (last + 1) % 10);
    h.act.send(Do::Check(slip)).await.unwrap();
    until(&mut h, |v| v.unreadable).await;
    h.act.send(Do::Check(number.clone())).await.unwrap();
    until(&mut h, |v| v.phase == Phase::Preview).await;
    h.act.send(show_it()).await.unwrap();
    until(&mut g, |v| v.phase == Phase::Viewing && v.number.is_empty()).await;
    // The number of another connection ends it.
    assert_ne!(number, other.view.borrow().number);
    x.act.send(Do::Check(number)).await.unwrap();
    let v = until(&mut x, |v| v.phase == Phase::Ended).await;
    assert!(v.end.starts_with("Achtung"), "{}", v.end);
}
#[tokio::test(flavor = "multi_thread")]
async fn codes_are_single_and_short_lived() {
    let m = broker(Settings {
        code_life: Duration::from_secs(1),
        ..Default::default()
    })
    .await;
    // Two at the same moment.
    let mut h = host(m.clone());
    let c = code(&mut h).await;
    let (mut a, mut b) = (helper(m.clone(), c.clone()), helper(m.clone(), c));
    let done = |v: &View| matches!(v.phase, Phase::Ended | Phase::Verifying);
    let (a, b) = tokio::join!(until(&mut a, done), until(&mut b, done));
    let won = [a, b]
        .iter()
        .filter(|v| v.phase == Phase::Verifying)
        .count();
    assert_eq!(won, 1);
    // Expired, and taken back by the host.
    let mut late = host(m.clone());
    let c = code(&mut late).await;
    assert_eq!(until(&mut late, done).await.end, "Code abgelaufen");
    assert_eq!(
        until(&mut helper(m.clone(), c), done).await.phase,
        Phase::Ended
    );
    let mut gone = host(m.clone());
    let c = code(&mut gone).await;
    gone.act.send(Do::End).await.unwrap();
    until(&mut gone, done).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(until(&mut helper(m, c), done).await.phase, Phase::Ended);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_helper_who_leaves_ends_the_session() {
    let m = broker(Settings::default()).await;
    let (mut h, g, _) = pair(&m).await;
    let check = g.view.borrow().check.clone();
    h.act.send(Do::Check(check)).await.unwrap();
    drop(g);
    until(&mut h, |v| v.phase == Phase::Ended).await;
}
/// Speaks to the broker by hand, like a changed app would.
#[tokio::test]
async fn the_broker_accepts_only_what_fits() {
    let m = broker(Settings::default()).await;
    for first in [
        r#"{"type":"offer","sdp":"x"}"#.to_owned(),
        r#"{"type":"create","more":1}"#.into(),
        r#"{"type":"claim","code":"12"}"#.into(),
        "{".into(),
        "x".repeat(40_000),
    ] {
        let (mut s, _) = connect_async(&m.broker).await.unwrap();
        s.send(Message::text(first)).await.unwrap();
        let mut told = String::new();
        while let Ok(Some(Ok(Message::Text(t)))) = timeout(Duration::from_secs(3), s.next()).await {
            told.push_str(&t)
        }
        assert!(!told.contains("code\""), "{told}");
    }
    // A helper cannot play the host.
    let (mut a, _) = connect_async(&m.broker).await.unwrap();
    a.send(Message::text(r#"{"type":"create"}"#)).await.unwrap();
    let t = a.next().await.unwrap().unwrap().into_text().unwrap();
    let digits: String = t.split("code\":\"").nth(1).unwrap()[..12].into();
    let (mut b, _) = connect_async(&m.broker).await.unwrap();
    b.send(Message::text(format!(
        r#"{{"type":"claim","code":"{digits}"}}"#
    )))
    .await
    .unwrap();
    assert!(
        b.next()
            .await
            .unwrap()
            .unwrap()
            .into_text()
            .unwrap()
            .contains("matched")
    );
    b.send(Message::text(r#"{"type":"offer","sdp":"x"}"#))
        .await
        .unwrap();
    assert!(
        b.next()
            .await
            .unwrap()
            .unwrap()
            .into_text()
            .unwrap()
            .contains("closed")
    );
    let mut told = String::new();
    while let Some(Ok(Message::Text(t))) = a.next().await {
        told.push_str(&t)
    }
    assert!(told.contains("closed") && !told.contains("offer"), "{told}");
}
/// A helper with a changed app sends keys and clicks, and claims to be allowed.
#[tokio::test(flavor = "multi_thread")]
async fn input_has_no_effect() {
    let m = broker(Settings::default()).await;
    let mut h = host(m.clone());
    let c = String::from(code(&mut h).await);
    let (mut s, _) = connect_async(&m.broker).await.unwrap();
    let mut peer = Peer::new(Role::Helper, Ways::default()).unwrap();
    let say = |t: &str| Message::text(t.to_owned());
    s.send(say(&format!(r#"{{"type":"claim","code":"{c}"}}"#)))
        .await
        .unwrap();
    while !peer.is_connected().unwrap() {
        tokio::select! {
            Some(c) = peer.candidates.recv() => {
                let c = wyrmveil_session::Candidate { mid: c.mid, line: c.line, text: c.text };
                let m = wyrmveil_session::ToBroker::Candidate { candidate: c };
                s.send(say(&serde_json::to_string(&m).unwrap())).await.unwrap();
            }
            Some(Ok(Message::Text(t))) = s.next() => match serde_json::from_str(&t).unwrap() {
                ToClient::Offer { sdp } => {
                    let sdp = peer.answer(&sdp).await.unwrap();
                    let m = wyrmveil_session::ToBroker::Answer { sdp };
                    s.send(say(&serde_json::to_string(&m).unwrap())).await.unwrap();
                }
                ToClient::Candidate { candidate: c } => {
                    let c = wyrmveil_rtc::Candidate { mid: c.mid, line: c.line, text: c.text };
                    peer.add(&c).await.unwrap()
                }
                _ => (),
            },
            _ = sleep(Duration::from_millis(50)) => (),
        }
    }
    until(&mut h, |v| v.phase == Phase::Verifying).await;
    let tricks: [&[u8]; 6] = [
        br#"{"type":"key","code":28,"down":true}"#,
        br#"{"type":"mouse","x":5,"y":5,"button":1}"#,
        br#"{"type":"check","text":"ok"}"#,
        br#"{"type":"show"}"#,
        br#"{"type":"alive","key":"Enter"}"#,
        &[0xff; 64],
    ];
    for t in tricks {
        peer.send(t).unwrap();
    }
    // Knows the messages of the host, and may say them, without any effect.
    peer.send(br#"{"type":"sight","sight":"picture"}"#).unwrap();
    until(&mut h, |v| v.ignored == 7).await;
    assert_eq!(h.view.borrow().phase, Phase::Verifying);
    // The same while the picture is released.
    let ids = peer.identities().await.unwrap();
    let text = check_text(&ids.host, &ids.helper);
    h.act.send(Do::Check(text)).await.unwrap();
    until(&mut h, |v| v.phase == Phase::Preview).await;
    peer.send(tricks[3]).unwrap();
    until(&mut h, |v| v.ignored == 8).await;
    assert_eq!(h.view.borrow().phase, Phase::Preview);
    assert_eq!(peer.numbers().await.unwrap().frames, 0);
    // Well formed input, but nobody has allowed it.
    let say = |turn, input| serde_json::to_vec(&Note::Input { turn, input }).unwrap();
    h.act.send(show_it()).await.unwrap();
    until(&mut h, |v| v.phase == Phase::Viewing).await;
    for turn in 0..5 {
        peer.send(&say(turn, typed("rm"))).unwrap();
    }
    let more =
        br#"{"type":"rights","rights":{"mouse":true,"keyboard":true},"turn":1,"possible":true}"#;
    peer.send(more).unwrap();
    until(&mut h, |v| v.ignored == 14).await;
    assert!(!h.view.borrow().rights.any());
    // Only the mouse is allowed. Every number is tried, the right one as well.
    let paper = Paper::default();
    let mouse = Rights {
        mouse: true,
        keyboard: false,
    };
    let allow = Do::Allow(mouse, Box::new(paper.clone()), Duration::from_secs(600));
    h.act.send(allow).await.unwrap();
    until(&mut h, |v| v.rights == mouse).await;
    for turn in 0..9 {
        peer.send(&say(turn, typed("rm"))).unwrap();
        peer.send(&say(turn, click(true))).unwrap();
    }
    until(&mut h, |v| v.ignored == 14 + 17).await;
    paper.has(1).await;
    assert_eq!(paper.all(), [click(true)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn control_expires_mid_drag_without_stopping_video() {
    let m = broker(Settings::default()).await;
    let (mut h, mut g, _) = pair(&m).await;
    let check = g.view.borrow().check.clone();
    h.act.send(Do::Check(check)).await.unwrap();
    until(&mut h, |v| v.phase == Phase::Preview).await;
    h.act.send(show_it()).await.unwrap();
    until(&mut g, |v| v.phase == Phase::Viewing && v.possible).await;
    let paper = Paper::default();
    h.act
        .send(Do::Allow(
            BOTH,
            Box::new(paper.clone()),
            Duration::from_secs(1),
        ))
        .await
        .unwrap();
    until(&mut g, |v| v.rights == BOTH).await;
    let end = h.view.borrow().control_until.unwrap();
    g.act.send(Do::Input(click(true))).await.unwrap();
    paper.has(1).await;
    until(&mut g, |v| !v.rights.any()).await;
    assert!(Instant::now() >= end);
    paper.has(2).await;
    assert_eq!(paper.all(), [click(true), click(false)]);
    assert!(h.view.borrow().control_until.is_none());
    assert_eq!(g.view.borrow().phase, Phase::Viewing);
    assert!(g.track.borrow().is_some());
}
