//! A single, non-persistent portal session binds the input node to its pixels.
use super::*;
use anyhow::{ensure, Context};
use ashpd::desktop::{
    remote_desktop::{DeviceType, RemoteDesktop},
    screencast::{CursorMode, Screencast, SourceType},
    PersistMode, Session,
};
use futures_util::StreamExt;
use std::process::Stdio;
use tokio::{io::AsyncReadExt, process::Command};

pub struct Connection {
    pub remote: RemoteDesktop<'static>,
    pub session: Arc<Session<'static, RemoteDesktop<'static>>>,
    pub node: u32,
    pub runtime: tokio::runtime::Handle,
    pub closed: Arc<AtomicBool>,
    /// Held by whoever sends input.
    pub using: Arc<()>,
}
pub fn start(c: &Capture, waker: Waker) {
    let (source, picture, place, portal) = (
        c.source.clone(),
        c.picture.clone(),
        c.place.clone(),
        c.portal.clone(),
    );
    let (stop, lost) = (c.stop.clone(), c.lost.clone());
    tokio::spawn(async move {
        let mut opened = None;
        let using = Arc::new(());
        let run = async {
            let remote = RemoteDesktop::new().await?;
            let screen = Screencast::new().await?;
            let session = Arc::new(remote.create_session().await?);
            opened = Some(session.clone());
            let devices = DeviceType::Pointer | DeviceType::Keyboard;
            remote
                .select_devices(&session, devices, None, PersistMode::DoNot)
                .await?
                .response()?;
            screen
                .select_sources(
                    &session,
                    CursorMode::Embedded,
                    SourceType::Monitor.into(),
                    false,
                    None,
                    PersistMode::DoNot,
                )
                .await?
                .response()?;
            let grant = remote.start(&session, None).await?.response()?;
            ensure!(grant.devices().contains(devices));
            let [stream] = grant.streams().unwrap_or_default() else {
                anyhow::bail!("stream")
            };
            ensure!(stream.source_type() == Some(SourceType::Monitor));
            let (width, height) = logical_size(stream.size())?;
            let node = stream.pipe_wire_node_id();
            let fd = screen.open_pipe_wire_remote(&session).await?;
            let link = Arc::new(Connection {
                remote,
                session,
                node,
                runtime: tokio::runtime::Handle::current(),
                closed: stop.clone(),
                using: using.clone(),
            });
            let mut closed = link.session.receive_closed().await?;
            let (w, h) = fit((width as u32, height as u32), LARGEST);
            let mut child = Command::new("gst-launch-1.0")
                .stdin(Stdio::from(fd))
                .stdout(Stdio::piped())
                .kill_on_drop(true)
                .args([
                    "-q",
                    "pipewiresrc",
                    "fd=0",
                    &format!("path={node}"),
                    "do-timestamp=true",
                    // A screen where nothing moves sends nothing, and a helper
                    // who comes later would see nothing.
                    "keepalive-time=500",
                    "!",
                    "queue",
                    "max-size-buffers=1",
                    "leaky=downstream",
                    "!",
                    "videoconvert",
                    "!",
                    "videoscale",
                    "add-borders=false",
                    "!",
                    &format!("video/x-raw,format=BGRA,width={w},height={h}"),
                    "!",
                    "fdsink",
                    "fd=1",
                    "sync=false",
                ])
                .spawn()?;
            let mut output = child.stdout.take().context("stdout")?;
            let mut buf = vec![0; (w * h * 4) as usize];
            *place.lock().unwrap() = Some(Area {
                left: 0,
                top: 0,
                width,
                height,
            });
            let _ = portal.set(link.clone());
            let mut next = Instant::now();
            let frames = async {
                let mut first = true;
                loop {
                    if first {
                        tokio::time::timeout(Duration::from_secs(12), output.read_exact(&mut buf))
                            .await??;
                        first = false;
                    } else if output.read_exact(&mut buf).await.is_err() {
                        break;
                    }
                    if Instant::now() < next {
                        continue;
                    }
                    next = Instant::now() + EVERY;
                    let mut b = I420Buffer::new(w, h);
                    let (sy, su, sv) = b.strides();
                    let (y, u, v) = b.data_mut();
                    argb_to_i420(&buf, w * 4, y, sy, u, su, v, sv, w as i32, h as i32);
                    publish(&source, &picture, &waker, b);
                }

                Ok::<(), anyhow::Error>(())
            };
            tokio::select! {r=frames=>r,_=closed.next()=>Ok(())}
        };
        let cancelled = async {
            while !stop.load(Ordering::Acquire) {
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
        };
        tokio::select! {_=run=>(),_=cancelled=>()}
        stop.store(true, Ordering::Release);
        *place.lock().unwrap() = None;
        lost.store(true, Ordering::Release);
        wake(&waker);
        if let Some(session) = opened {
            // One reference is ours, one is in the connection.
            for _ in 0..25 {
                if Arc::strong_count(&using) <= 2 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            let _ = session.close().await;
        }
    });
}

fn logical_size(size: Option<(i32, i32)>) -> anyhow::Result<(i32, i32)> {
    let (w, h) = size.context("size")?;
    ensure!((2..=32768).contains(&w) && (2..=32768).contains(&h));
    Ok((w, h))
}
#[test]
fn portal_requires_a_logical_display() {
    for size in [None, Some((0, 100)), Some((-1, 1080)), Some((4096, 65536))] {
        assert!(logical_size(size).is_err());
    }
    assert_eq!(logical_size(Some((1280, 720))).unwrap(), (1280, 720));
}

/// Only run with a deliberately absent session bus. Never request real permissions.
#[tokio::test]
async fn missing_portal_never_enables_input() {
    if std::env::var("DBUS_SESSION_BUS_ADDRESS").as_deref() != Ok("unix:path=/dev/null") {
        // Spawn just this test with a private environment instead of changing
        // process-wide Wayland or D-Bus settings in other parallel tests.
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "capture::portal::missing_portal_never_enables_input",
            ])
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null")
            .env("XDG_SESSION_TYPE", "wayland")
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        return;
    }
    assert!(system_asks());
    let capture = Capture::start(
        Target {
            kind: Kind::Portal,
            id: 0,
            title: String::new(),
        },
        Default::default(),
    );
    tokio::time::timeout(Duration::from_secs(5), async {
        while !capture.lost.load(Ordering::Acquire) {
            assert!(!capture.can_control());
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert!(capture.picture.lock().unwrap().is_none());
    assert!(!capture.can_control());
}
