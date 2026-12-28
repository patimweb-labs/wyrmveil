//! Local presentation only. The session core still authenticates both peers.
use super::*;

pub(super) fn endpoint(input: &str) -> Option<String> {
    let raw = input.trim();
    if raw.is_empty() || raw.contains(['@', '\\', '?', '#']) || raw.chars().any(char::is_whitespace)
    {
        return None;
    }
    let full = if raw.contains("://") {
        raw.to_owned()
    } else {
        format!("wss://{raw}")
    };
    let rest = full.split_once("://")?.1;
    if rest.starts_with('/') || rest.split('/').next()?.ends_with(':') {
        return None;
    }
    let mut url = url::Url::parse(&full).ok()?;
    match url.scheme() {
        "https" => url.set_scheme("wss").ok()?,
        "wss" => (),
        "ws" if url.host_str() == Some("127.0.0.1") && url.port().is_some() => (),
        _ => return None,
    }
    if url.port() == Some(0) {
        return None;
    }
    if url.path() == "/" {
        url.set_path("/v1/session");
    }
    Some(url.into())
}

pub(super) fn clock(seconds: u64) -> String {
    if seconds < 3600 {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    } else {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    }
}

pub(super) fn step(ui: &mut Ui, index: usize) {
    ui.horizontal(|ui| {
        icon_label(ui, icons::SHIELD, 16., look().mint);
        ui.label(
            RichText::new(format!("{index} / 3"))
                .font(bold(13.))
                .color(look().mint),
        );
        let w = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.;
        for i in 1..=3 {
            let (r, _) = ui.allocate_exact_size(vec2(w, 4.), Sense::hover());
            ui.painter()
                .rect_filled(r, 2., if i <= index { look().mint } else { look().edge });
        }
    });
    ui.add_space(12.);
}

pub(super) fn card(
    ui: &mut Ui,
    width: f32,
    icon: &str,
    label: &str,
    body: impl FnOnce(&mut Ui, f32),
) {
    Frame::new()
        .fill(look().tile)
        .stroke(Stroke::new(1., look().edge))
        .corner_radius(round(14))
        .inner_margin(16)
        .show(ui, |ui| {
            let w = width - 34.;
            ui.set_width(w);
            ui.horizontal(|ui| {
                icon_label(ui, icon, 18., look().mint);
                ui.label(title(t(label), 17.));
            });
            ui.add_space(4.);
            body(ui, w);
        });
}

#[derive(Default)]
pub(super) struct Dashboard {
    start: Option<Instant>,
    duration: u64,
    sample: Option<Instant>,
    frames: u32,
    fps: Option<u32>,
    full: bool,
}
impl Dashboard {
    pub(super) fn update(&mut self, ctx: &Context, phase: Option<Phase>) {
        if matches!(phase, Some(Phase::Viewing | Phase::Paused)) {
            let start = self.start.get_or_insert_with(Instant::now);
            self.duration = start.elapsed().as_secs();
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if self.full {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            self.full = false;
        }
        if phase != Some(Phase::Viewing) {
            self.frames = 0;
            self.sample = None;
            self.fps = None;
        }
    }
    pub(super) fn tick(&mut self, frame: bool) {
        let now = Instant::now();
        let elapsed = now.duration_since(*self.sample.get_or_insert(now));
        self.frames += u32::from(frame);
        if elapsed >= Duration::from_secs(1) {
            self.fps = Some((self.frames as f32 / elapsed.as_secs_f32()).round() as u32);
            self.frames = 0;
            self.sample = Some(now);
        }
    }
    pub(super) fn summary(&self, ui: &mut Ui) {
        if self.start.is_some() {
            hint(ui, &tf("Sitzungsdauer: {}", &[&clock(self.duration)]));
        }
    }
    pub(super) fn strip(
        &mut self,
        ui: &mut Ui,
        v: &View,
        viewer: bool,
        tex: Option<&TextureHandle>,
    ) -> Rect {
        let area = ui.max_rect();
        let top = Rect::from_min_size(area.min, vec2(area.width(), 48.));
        ui.painter().rect_filled(top, 0., look().side);
        look().seam(ui.painter(), top.left_bottom(), top.right_bottom());
        ui.scope_builder(
            UiBuilder::new().max_rect(top.shrink2(vec2(12., 4.))),
            |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if viewer {
                        let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
                        let (icon, label) = if full {
                            (icons::MINIMIZE_2, "Fenstermodus")
                        } else {
                            (icons::MAXIMIZE_2, "Vollbild")
                        };
                        if ui.add(icon_btn(icon, label, Tone::Ghost)).clicked() {
                            self.full = !full;
                            ui.ctx()
                                .send_viewport_cmd(ViewportCommand::Fullscreen(!full));
                        }
                    }
                    if self.start.is_some() {
                        ui.label(
                            RichText::new(clock(self.duration))
                                .monospace()
                                .color(look().text),
                        );
                    }
                    if viewer && area.width() > 640. {
                        if let Some(fps) = self.fps {
                            ui.label(RichText::new(format!("{fps} fps")).color(look().dim));
                        }
                        if let Some(tex) = tex {
                            let [w, h] = tex.size();
                            ui.label(RichText::new(format!("{w} × {h}")).color(look().dim));
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        icon_label(ui, icons::SHIELD_CHECK, 17., look().mint);
                        let route = t(if v.relayed {
                            "Über den Server"
                        } else {
                            "Direkt"
                        });
                        let label = if area.width() > 520. {
                            format!("{}  ·  {route}", life::PROGRAM.name)
                        } else {
                            route.to_owned()
                        };
                        ui.add(
                            Label::new(RichText::new(label).font(bold(14.)).color(look().text))
                                .truncate(),
                        );
                    });
                });
            },
        );
        Rect::from_min_max(top.left_bottom(), area.max)
    }
}

#[test]
fn timer_boundaries() {
    assert_eq!(clock(59), "00:59");
    assert_eq!(clock(60), "01:00");
    assert_eq!(clock(3601), "1:00:01");
}
#[test]
fn invalid_servers_never_start() {
    for s in [
        "",
        "http://host",
        "ws://example.org:8080",
        "ws://127.0.0.1:8080@example.org",
        "a b",
        "wss://",
        "a:0",
        "a:65536",
        "a?token=1",
        "a#test",
    ] {
        assert!(endpoint(s).is_none(), "{s}");
    }
    assert_eq!(
        endpoint("ws://127.0.0.1:8080").unwrap(),
        "ws://127.0.0.1:8080/v1/session"
    );
    assert_eq!(
        endpoint("https://example.org/custom").unwrap(),
        "wss://example.org/custom"
    );
}
