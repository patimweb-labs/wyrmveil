//! The chosen RTC stack with a made-up picture: directly and through TURN.
use futures_util::StreamExt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::time::{sleep, timeout};
use wyrmveil_rtc::libwebrtc::prelude::*;
use wyrmveil_rtc::libwebrtc::video_source::native::NativeVideoSource;
use wyrmveil_rtc::libwebrtc::video_stream::native::NativeVideoStream;
use wyrmveil_rtc::{Peer, Role, Ways};

const W: u32 = 1280;
const H: u32 = 720;
async fn pass(from: &mut Peer, to: &Peer) {
    let Some(c) = from.candidates.recv().await else {
        return std::future::pending().await;
    };
    to.add(&c).await.unwrap()
}
/// Plays the broker, which passes everything on unchanged.
async fn meet(host: &mut Peer, helper: &mut Peer) {
    let offer = host.offer().await.unwrap();
    let answer = helper.answer(&offer).await.unwrap();
    host.accept(&answer).await.unwrap();
    let mut a = std::mem::replace(
        &mut host.candidates,
        tokio::sync::mpsc::unbounded_channel().1,
    );
    let mut b = std::mem::replace(
        &mut helper.candidates,
        tokio::sync::mpsc::unbounded_channel().1,
    );
    let (host, helper) = (&*host, &*helper);
    let carry = async {
        loop {
            tokio::select! {
                Some(c) = a.recv() => helper.add(&c).await.unwrap(),
                Some(c) = b.recv() => host.add(&c).await.unwrap(),
            }
        }
    };
    let both = async { tokio::try_join!(host.connected(), helper.connected()) };
    tokio::select! {
        _ = carry => (),
        r = timeout(Duration::from_secs(15), both) => { r.expect("keine Verbindung").unwrap(); }
    }
}
/// Writes the number as light and dark fields that survive compression.
fn picture(n: u16) -> VideoFrame<I420Buffer> {
    let mut b = I420Buffer::new(W, H);
    let stride = b.strides().0 as usize;
    let (y, u, v) = b.data_mut();
    u.fill(128);
    v.fill(128);
    for (at, p) in y.iter_mut().enumerate() {
        let (x, line) = (at % stride, at / stride);
        *p = if line < 64 && x < 16 * 64 {
            if n >> (x / 64) & 1 == 1 { 220 } else { 30 }
        } else {
            (((x / 9 + line / 14 + n as usize) % 7) * 25 + 40) as u8
        };
    }
    VideoFrame::new(VideoRotation::VideoRotation0, b)
}
fn number(f: &BoxVideoFrame) -> u16 {
    let b = f.buffer.to_i420();
    let stride = b.strides().0 as usize;
    let field = b.width() as usize / 20;
    let y = b.data().0;
    (0..16).fold(0, |n, i| {
        n | ((y[field / 2 * stride + i * field + field / 2] > 125) as u16) << i
    })
}
async fn look(ways: Ways, relayed: bool) {
    let mut host = Peer::new(Role::Host, ways.clone()).unwrap();
    let mut helper = Peer::new(Role::Helper, ways).unwrap();
    meet(&mut host, &mut helper).await;
    let ids = host.identities().await.unwrap();
    assert_eq!(ids, helper.identities().await.unwrap());

    // The data channel works, and there is no picture at all.
    sleep(Duration::from_millis(1000)).await;
    helper.send(b"hallo").unwrap();
    let m = timeout(Duration::from_secs(3), host.messages.recv()).await;
    assert_eq!(m.unwrap().unwrap(), b"hallo");
    let before = helper.numbers().await.unwrap();
    assert_eq!((before.video_packets, before.frames), (0, 0));
    assert_eq!(before.relayed, relayed);

    let track = helper.track.borrow().clone().expect("Platz für das Bild");
    let mut stream = NativeVideoStream::new(track);
    let sent = Arc::new(Mutex::new(vec![]));
    let times = Arc::new(Mutex::new(vec![]));
    let watch = tokio::spawn({
        let (sent, times) = (sent.clone(), times.clone());
        async move {
            while let Some(f) = stream.next().await {
                let n = number(&f) as usize;
                let all: std::sync::MutexGuard<Vec<Instant>> = sent.lock().unwrap();
                // The first pictures are small and blurred, or black.
                if let Some(t) = all.get(n).filter(|_| n > 0) {
                    times.lock().unwrap().push((n, t.elapsed()));
                }
            }
        }
    });
    let size = VideoResolution {
        width: W,
        height: H,
    };
    let source = NativeVideoSource::new(size, true);
    host.show(source.clone()).unwrap();
    let mut tick = tokio::time::interval(Duration::from_millis(66));
    for n in 0..90 {
        tick.tick().await;
        let p = picture(n);
        sent.lock().unwrap().push(Instant::now());
        source.capture_frame(&p);
    }
    let n = helper.numbers().await.unwrap();
    let coder = host.numbers().await.unwrap().coder;
    let mut t: Vec<_> = times
        .lock()
        .unwrap()
        .iter()
        .filter(|t| t.0 > 30)
        .map(|t| t.1)
        .collect();
    t.sort();
    assert!(t.len() > 40, "nur {} Bilder", t.len());
    println!(
        "{} · {coder} · {} Bilder · Latenz Median {} ms, p95 {} ms",
        if n.relayed { "TURN" } else { "direkt" },
        n.frames,
        t[t.len() / 2].as_millis(),
        t[t.len() * 95 / 100].as_millis()
    );

    // Hidden again: what is still on its way arrives, then nothing more does.
    host.hide().unwrap();
    sleep(Duration::from_millis(300)).await;
    let mut end = [
        host.numbers().await.unwrap(),
        helper.numbers().await.unwrap(),
    ];
    // Slow computers still have a picture from before in the works. No new one
    // is offered meanwhile, so this cannot hide a leak.
    for _ in 0..20 {
        sleep(Duration::from_millis(500)).await;
        let now = [
            host.numbers().await.unwrap(),
            helper.numbers().await.unwrap(),
        ];
        let still = (end.iter().zip(&now))
            .all(|(a, b)| (a.video_bytes, a.frames) == (b.video_bytes, b.frames));
        end = now;
        if still {
            break;
        }
    }
    // Two seconds, because padding only begins after half a second.
    for n in 90..130 {
        source.capture_frame(&picture(n));
        sleep(Duration::from_millis(50)).await;
    }
    let now = [
        host.numbers().await.unwrap(),
        helper.numbers().await.unwrap(),
    ];
    for (a, b) in end.iter().zip(&now) {
        assert_eq!(
            (a.video_bytes, a.frames),
            (b.video_bytes, b.frames),
            "{a:?} {b:?}"
        );
    }
    assert!(times.lock().unwrap().iter().all(|t| t.0 < 90));
    // And shown once more.
    host.show(source.clone()).unwrap();
    let seen = times.lock().unwrap().len();
    for n in 130..160 {
        tick.tick().await;
        sent.lock().unwrap().resize(n as usize + 1, Instant::now());
        source.capture_frame(&picture(n));
    }
    assert!(times.lock().unwrap().len() > seen + 10);
    assert_eq!(helper.identities().await.unwrap(), ids);
    watch.abort();
}
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_only_after_release() {
    look(Ways::default(), false).await
}
/// tests/turn.sh starts a server and sets the variable.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "Needs a TURN server"]
async fn a_picture_through_the_relay() {
    let server = std::env::var("WYRMVEIL_TURN").unwrap();
    let mut p = server.split(' ').map(String::from);
    let mut next = || p.next().unwrap();
    let servers = vec![IceServer {
        urls: vec![next()],
        username: next(),
        password: next(),
    }];
    look(
        Ways {
            servers,
            relay_only: true,
        },
        true,
    )
    .await
}
/// The broker connects both sides with itself instead of with each other.
#[tokio::test(flavor = "multi_thread")]
async fn a_broker_in_the_middle_is_noticed() {
    let new = |r| Peer::new(r, Ways::default()).unwrap();
    let (mut host, mut false_helper) = (new(Role::Host), new(Role::Helper));
    let (mut false_host, mut helper) = (new(Role::Host), new(Role::Helper));
    meet(&mut host, &mut false_helper).await;
    meet(&mut false_host, &mut helper).await;
    let (a, b) = (
        host.identities().await.unwrap(),
        helper.identities().await.unwrap(),
    );
    assert!(a.host != b.host && a.helper != b.helper);
}
/// The broker writes another fingerprint into the offer.
#[tokio::test(flavor = "multi_thread")]
async fn a_changed_fingerprint_ends_the_connection() {
    let (mut host, mut helper) = (
        Peer::new(Role::Host, Ways::default()).unwrap(),
        Peer::new(Role::Helper, Ways::default()).unwrap(),
    );
    let offer = host.offer().await.unwrap();
    let at = offer.find("a=fingerprint:sha-256 ").unwrap() + 22;
    let other = "AA:".repeat(31) + "AA";
    let changed = offer.replace(&offer[at..at + 95], &other);
    host.accept(&helper.answer(&changed).await.unwrap())
        .await
        .unwrap();
    let wait = async {
        loop {
            tokio::select! {
                () = pass(&mut host, &helper) => (),
                () = async { sleep(Duration::from_millis(50)).await } => (),
            }
            if let Ok(c) = helper.candidates.try_recv() {
                host.add(&c).await.unwrap();
            }
        }
    };
    let _: Result<(), _> = timeout(Duration::from_secs(4), wait).await;
    assert!(helper.identities().await.is_err());
    assert!(helper.send(b"x").is_err());
}
