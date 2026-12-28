//! Takes pictures of a screen or a window. They stay on this computer until
//! the person hands the `source` over to the session.
use super::{wake, Waker};
use eframe::egui::ColorImage;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wyrmveil_rtc::libwebrtc::desktop_capturer::*;
use wyrmveil_rtc::libwebrtc::native::yuv_helper::argb_to_i420;
use wyrmveil_rtc::libwebrtc::prelude::*;
use wyrmveil_rtc::libwebrtc::video_source::native::NativeVideoSource;

/// Text stays readable, and a weak line can still carry it.
const LARGEST: (u32, u32) = (1920, 1080);
const PREVIEW: (u32, u32) = (960, 600);
const EVERY: Duration = Duration::from_millis(66);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Screen,
    Window,
    /// The system asks the person itself.
    System,
}
#[derive(Clone)]
pub struct Target {
    pub kind: Kind,
    pub id: u64,
    pub title: String,
}
/// Wayland and macOS do not tell apps what there is to see.
pub fn system_asks() -> bool {
    cfg!(target_os = "macos")
        || cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some()
}
fn capturer(kind: Kind) -> Option<DesktopCapturer> {
    let mut o = DesktopCapturerOptions::new(match kind {
        Kind::Screen => DesktopCaptureSourceType::Screen,
        Kind::Window => DesktopCaptureSourceType::Window,
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        Kind::System => DesktopCaptureSourceType::Generic,
        #[cfg(windows)]
        Kind::System => return None,
    });
    o.set_include_cursor(true);
    DesktopCapturer::new(o)
}
pub fn list(kind: Kind) -> Vec<Target> {
    let all = capturer(kind).map(|c| c.get_source_list());
    let all = all.unwrap_or_default().into_iter();
    all.map(|s| Target {
        kind,
        id: s.id(),
        title: s.title(),
    })
    .collect()
}
pub struct Capture {
    pub source: NativeVideoSource,
    /// Small, for the person who shows.
    pub picture: Arc<Mutex<Option<ColorImage>>>,
    /// The window is gone, or the system said no.
    pub lost: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl Capture {
    /// Needs a running tokio runtime.
    pub fn start(target: Target, waker: Waker) -> Self {
        let (width, height) = LARGEST;
        let me = Self {
            source: NativeVideoSource::new(VideoResolution { width, height }, true),
            picture: Default::default(),
            lost: Default::default(),
            stop: Default::default(),
        };
        let (source, picture) = (me.source.clone(), me.picture.clone());
        let (lost, stop) = (me.lost.clone(), me.stop.clone());
        std::thread::spawn(move || {
            let ended = {
                let (lost, waker) = (lost.clone(), waker.clone());
                move || {
                    lost.store(true, Ordering::Relaxed);
                    wake(&waker)
                }
            };
            let Some(mut c) = capturer(target.kind) else {
                return ended();
            };
            let mut from = None;
            if target.kind != Kind::System {
                from = c
                    .get_source_list()
                    .into_iter()
                    .find(|s| s.id() == target.id);
                if from.is_none() {
                    return ended();
                }
            }
            let (gone, still) = (ended.clone(), stop.clone());
            c.start_capture(from, move |r| match r {
                // A last picture may arrive after the person has stopped.
                Ok(_) if still.load(Ordering::Relaxed) => (),
                Ok(f) => {
                    let Some(mut b) = convert(&f) else { return };
                    let (w, h) = fit((b.width(), b.height()), PREVIEW);
                    let small = b.scale(w as i32, h as i32);
                    *picture.lock().unwrap() = Some(image(&small));
                    source.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, b));
                    wake(&waker);
                }
                Err(CaptureError::Temporary) => (),
                Err(CaptureError::Permanent) => gone(),
            });
            while !stop.load(Ordering::Relaxed) && !lost.load(Ordering::Relaxed) {
                let at = Instant::now();
                c.capture_frame();
                std::thread::sleep(EVERY.saturating_sub(at.elapsed()));
            }
        });
        me
    }
}
fn convert(f: &DesktopFrame) -> Option<I420Buffer> {
    let (w, h) = (f.width(), f.height());
    if w < 2 || h < 2 || f.data().len() < f.stride() as usize * h as usize {
        return None;
    }
    let mut b = I420Buffer::new(w as u32, h as u32);
    let (sy, su, sv) = b.strides();
    let (y, u, v) = b.data_mut();
    argb_to_i420(f.data(), f.stride(), y, sy, u, su, v, sv, w, h);
    let to = fit((w as u32, h as u32), LARGEST);
    if to != (w as u32, h as u32) {
        b = b.scale(to.0 as i32, to.1 as i32);
    }
    Some(b)
}
/// Same shape, not larger than `max`, even numbers.
fn fit((w, h): (u32, u32), max: (u32, u32)) -> (u32, u32) {
    let k = (max.0 as f64 / w as f64)
        .min(max.1 as f64 / h as f64)
        .min(1.);
    let even = |v: u32| ((v as f64 * k) as u32 & !1).max(2);
    (even(w), even(h))
}
pub fn image(b: &impl VideoBuffer) -> ColorImage {
    let (w, h) = (b.width(), b.height());
    let mut rgba = vec![255; (w * h * 4) as usize];
    b.to_argb(VideoFormatType::ABGR, &mut rgba, w * 4, w as i32, h as i32);
    ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba)
}
#[test]
fn pictures_keep_their_shape() {
    assert_eq!(fit((3840, 2160), LARGEST), (1920, 1080));
    assert_eq!(fit((1081, 1921), LARGEST), (606, 1080));
    assert_eq!(fit((800, 600), LARGEST), (800, 600));
    assert_eq!(fit((5000, 3), LARGEST), (1920, 2));
}
