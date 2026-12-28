// Keep geometry separate from the profile. Closing a window must never
// commit pending edits, particularly microphone settings.
use super::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Serialize, Deserialize, Default, Clone, Copy)]
pub(super) struct WindowState {
    size: [f32; 2],
    position: Option<[f32; 2]>,
    screen: Option<[f32; 2]>,
    pub maximized: bool,
    /// The first look at the monitor is done.
    #[serde(skip)]
    checked: bool,
}
impl WindowState {
    fn path() -> PathBuf {
        crate::profile_dir().join("window.json")
    }
    pub fn load() -> Self {
        std::fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn size(self) -> Vec2 {
        let [w, h] = self.size;
        if (FULL.0.x..=16384.).contains(&w) && (FULL.0.y..=16384.).contains(&h) {
            vec2(w, h)
        } else {
            FULL.1
        }
    }
    pub fn apply(self, viewport: ViewportBuilder) -> ViewportBuilder {
        let mut v = viewport
            .with_inner_size(self.size())
            .with_maximized(self.maximized);
        if let (Some([x, y]), Some([w, h])) = (self.position, self.screen) {
            if visible([x, y], [w, h]) {
                v = v.with_position(pos2(x, y));
            }
        }
        v
    }
    /// The monitor may be a smaller one than last time. A window beyond its
    /// edge could not even be moved back with the mouse.
    pub fn rescue(&mut self, ctx: &Context) {
        if self.checked {
            return;
        }
        let (outer, screen) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
        let (Some(outer), Some(screen)) = (outer, screen) else {
            return;
        };
        self.checked = true;
        if self.position.is_some() && !visible(outer.min.into(), screen.into()) {
            let to = ((screen - outer.size()) / 2.).max(Vec2::ZERO);
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(to.to_pos2()));
        }
    }
    pub fn observe(&mut self, ctx: &Context) {
        let fallback = ctx.content_rect().size();
        ctx.input(|i| {
            let v = i.viewport();
            if v.minimized == Some(true) || v.fullscreen == Some(true) {
                return;
            }
            self.maximized = v.maximized == Some(true);
            if self.maximized {
                return;
            }
            let size = v.inner_rect.map(|r| r.size()).unwrap_or(fallback);
            if size.x < FULL.0.x || size.y < FULL.0.y {
                return;
            }
            self.size = size.into();
            self.screen = v.monitor_size.map(Into::into);
            self.position = v.outer_rect.map(|r| r.min.into());
        })
    }
    pub fn store(self) {
        let path = Self::path();
        let _ = std::fs::create_dir_all(crate::profile_dir());
        if let Ok(data) = serde_json::to_vec(&self) {
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            if std::fs::write(&tmp, data).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }
}
/// Enough of the title bar is on the screen to grab it.
fn visible([x, y]: [f32; 2], [w, h]: [f32; 2]) -> bool {
    x >= 0. && y >= 0. && x + 120. <= w && y + 60. <= h
}
#[test]
fn window_beyond_the_screen_is_noticed() {
    assert!(visible([2400., 900.], [3840., 2160.]));
    assert!(!visible([2400., 900.], [1920., 1080.]));
    assert!(!visible([100., 1050.], [1920., 1080.]));
    assert!(!visible([-300., 10.], [1920., 1080.]));
}
#[test]
fn normal_window_rejects_compact_or_invalid_dimensions() {
    for size in [[360., 240.], [f32::NAN, 800.], [1e6, 900.]] {
        assert_eq!(
            WindowState {
                size,
                ..Default::default()
            }
            .size(),
            FULL.1
        );
    }
    assert_eq!(
        WindowState {
            size: [924., 636.],
            ..Default::default()
        }
        .size(),
        vec2(924., 636.)
    );
}
