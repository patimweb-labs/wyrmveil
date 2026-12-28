// The looks to choose from: colours, font, buttons, frames, pictures and
// pointers. Everything is drawn here, nothing is taken from a game.
use eframe::egui::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// The dragon and the sunset it started with.
    Wyrm,
    /// Red buttons in golden frames.
    Realm,
    /// A green screen in a shelter.
    Vault,
    /// Dark wood, burgundy and thin gilding.
    Pact,
}
pub struct Theme {
    /// Kept in the settings. Empty for the first one.
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub bg: Color32,
    pub side: Color32,
    pub tile: Color32,
    pub edge: Color32,
    /// Main accent.
    pub gold: Color32,
    /// Second accent: active, live, selected.
    pub mint: Color32,
    pub dim: Color32,
    pub text: Color32,
    pub red: Color32,
    /// Behind something that is switched on, or off.
    pub on: Color32,
    pub off: Color32,
}
const fn c(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
pub static ALL: [Theme; 4] = [
    Theme {
        id: "",
        name: "Wyrmchime",
        kind: Kind::Wyrm,
        bg: c(0x0b141a),
        side: c(0x111e25),
        tile: c(0x1c2d35),
        edge: c(0x2d424a),
        gold: c(0xf7cd82),
        mint: c(0x75dec1),
        dim: c(0xa0b6bb),
        text: c(0xf0f1ea),
        red: c(0xff9686),
        on: c(0x193e3c),
        off: c(0x482628),
    },
    Theme {
        id: "realm",
        name: "Königreich",
        kind: Kind::Realm,
        bg: c(0x0d0f16),
        side: c(0x171922),
        tile: c(0x282b38),
        edge: c(0x5c4c2e),
        gold: c(0xffd100),
        mint: c(0x5cc8ff),
        dim: c(0xb9ac8e),
        text: c(0xf8f0dc),
        red: c(0xff8a70),
        on: c(0x173a5c),
        off: c(0x4a1a16),
    },
    Theme {
        id: "vault",
        name: "Ödland",
        kind: Kind::Vault,
        bg: c(0x050c07),
        side: c(0x08130b),
        tile: c(0x10261a),
        edge: c(0x23563a),
        gold: c(0x9dffb8),
        mint: c(0x3dff88),
        dim: c(0x5fc488),
        text: c(0xa6f7bf),
        red: c(0xffb84d),
        on: c(0x0f4226),
        off: c(0x3a2a0c),
    },
    Theme {
        id: "pact",
        name: "Blutpakt",
        kind: Kind::Pact,
        bg: c(0x120d0d),
        side: c(0x1b1413),
        tile: c(0x30221f),
        edge: c(0x5e4836),
        gold: c(0xdcb87c),
        mint: c(0xe8926f),
        dim: c(0xb5a08a),
        text: c(0xf2e6d3),
        red: c(0xff8580),
        on: c(0x572620),
        off: c(0x421820),
    },
];
static NOW: AtomicUsize = AtomicUsize::new(0);

/// The theme in use.
pub fn look() -> &'static Theme {
    &ALL[NOW.load(Ordering::Relaxed)]
}
/// Unknown names mean the first theme.
pub fn set(id: &str) {
    let i = ALL.iter().position(|t| t.id == id).unwrap_or(0);
    NOW.store(i, Ordering::Relaxed);
}
/// Corner radius, as far as the theme has round corners.
pub fn round(r: u8) -> CornerRadius {
    CornerRadius::same(look().round(r))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Primary,
    Plain,
    Ghost,
    On,
    Off,
}
/// Colours of a button: top and bottom of the surface, border, content.
struct Plate {
    top: Color32,
    bottom: Color32,
    line: Color32,
    ink: Color32,
}
fn plate(top: Color32, bottom: Color32, line: Color32, ink: Color32) -> Plate {
    Plate {
        top,
        bottom,
        line,
        ink,
    }
}
impl Theme {
    pub fn round(&self, r: u8) -> u8 {
        match self.kind {
            Kind::Wyrm => r,
            Kind::Realm => r.min(4),
            Kind::Vault => 0,
            Kind::Pact => r.min(2),
        }
    }
    /// Name of the fonts, regular and bold.
    pub fn fonts(&self) -> (&'static str, &'static str) {
        match self.kind {
            Kind::Wyrm => ("Inter", "InterBold"),
            Kind::Realm => ("Alegreya", "AlegreyaBold"),
            Kind::Vault => ("Plex", "PlexBold"),
            Kind::Pact => ("Spectral", "SpectralBold"),
        }
    }
    fn plate(&self, tone: Tone, hot: bool) -> Plate {
        let clear = Color32::TRANSPARENT;
        let flat = |fill, over, ink| {
            let f = if hot { over } else { fill };
            plate(f, f, clear, ink)
        };
        let (g, m) = (self.gold, self.mint);
        match (self.kind, tone) {
            (_, Tone::Ghost) => match self.kind {
                Kind::Vault if hot => plate(clear, clear, m, m),
                _ => flat(clear, self.tile, if hot { self.text } else { self.dim }),
            },
            (Kind::Wyrm, Tone::Primary) => flat(g, c(0xffdd9e), self.bg),
            (Kind::Wyrm, Tone::Plain) => flat(self.tile, self.edge, self.text),
            (Kind::Wyrm, Tone::On) => flat(self.on, c(0x214e4b), m),
            (Kind::Wyrm, Tone::Off) => flat(self.off, c(0x5c2f31), self.red),

            (Kind::Realm, Tone::Primary) if hot => {
                plate(c(0xb02318), c(0x6e0e0a), c(0xffdf6b), c(0xffe680))
            }
            (Kind::Realm, Tone::Primary) => plate(c(0x9c1c14), c(0x4e0a08), c(0xc99a3a), g),
            (Kind::Realm, Tone::Plain) if hot => {
                plate(c(0x4c5168), c(0x282b3a), c(0xd9ab4a), c(0xffe89a))
            }
            (Kind::Realm, Tone::Plain) => plate(c(0x383c4e), c(0x1d1f2a), c(0x8a7040), self.text),
            (Kind::Realm, Tone::On) if hot => {
                plate(c(0x286596), c(0x16395c), c(0x9fdcff), c(0xe2f4ff))
            }
            (Kind::Realm, Tone::On) => plate(c(0x20547f), c(0x102a44), c(0x4f9ccc), c(0xa6e1ff)),
            (Kind::Realm, Tone::Off) if hot => {
                plate(c(0x643428), c(0x3c201a), c(0xd98a5a), c(0xffb39e))
            }
            (Kind::Realm, Tone::Off) => plate(c(0x54302a), c(0x2a1613), c(0x96603c), self.red),

            // Hovering swaps ink and surface.
            (Kind::Vault, Tone::Primary) if hot => plate(g, g, g, self.bg),
            (Kind::Vault, Tone::Primary) => plate(m, m, m, self.bg),
            (Kind::Vault, Tone::Plain) if hot => plate(m, m, m, self.bg),
            (Kind::Vault, Tone::Plain) => plate(self.side, self.side, self.dim, self.text),
            (Kind::Vault, Tone::On) if hot => plate(m, m, m, self.bg),
            (Kind::Vault, Tone::On) => plate(self.on, self.on, m, m),
            (Kind::Vault, Tone::Off) if hot => plate(self.red, self.red, self.red, self.bg),
            (Kind::Vault, Tone::Off) => plate(self.off, self.off, self.red, self.red),

            (Kind::Pact, Tone::Primary) if hot => {
                plate(c(0x9c3530), c(0x5a1a1c), c(0xffe0a8), c(0xffefd0))
            }
            (Kind::Pact, Tone::Primary) => plate(c(0x7c2624), c(0x431216), g, c(0xf8dfb0)),
            (Kind::Pact, Tone::Plain) if hot => plate(c(0x4c362e), c(0x30211d), g, c(0xffefd0)),
            (Kind::Pact, Tone::Plain) => plate(c(0x35261f), c(0x231917), c(0x7d6245), self.text),
            (Kind::Pact, Tone::On) if hot => {
                plate(c(0x84402f), c(0x54251e), c(0xffc79a), c(0xffd0b0))
            }
            (Kind::Pact, Tone::On) => plate(c(0x663023), c(0x3e1b17), c(0xb8694a), c(0xf5ab88)),
            (Kind::Pact, Tone::Off) if hot => {
                plate(c(0x5c2230), c(0x3c141e), c(0xd06468), self.red)
            }
            (Kind::Pact, Tone::Off) => plate(c(0x47192a), c(0x2a0f18), c(0x8c3f48), self.red),
        }
    }
    /// Paints a button and returns the colour for what is on it.
    pub fn button(&self, p: &Painter, r: Rect, tone: Tone, hot: f32, down: bool) -> Color32 {
        let (a, b) = (self.plate(tone, false), self.plate(tone, true));
        let mix = |x: Color32, y: Color32| x.lerp_to_gamma(y, hot);
        let (mut top, mut bottom) = (mix(a.top, b.top), mix(a.bottom, b.bottom));
        let (line, ink) = (mix(a.line, b.line), mix(a.ink, b.ink));
        if down {
            std::mem::swap(&mut top, &mut bottom);
        }
        match self.kind {
            Kind::Wyrm => {
                p.rect_filled(r, 9, top);
            }
            Kind::Vault => {
                p.rect(r, 0, top, Stroke::new(1., line), StrokeKind::Inside);
            }
            _ if tone == Tone::Ghost => {
                p.rect_filled(r, self.round(9), top);
            }
            Kind::Realm => {
                p.rect_filled(r, 4, c(0x07070a));
                let r = r.shrink(1.);
                p.rect_filled(r, 3, line);
                let r = r.shrink(1.5);
                p.add(gradient(&corners(r), top, bottom));
                // Light falls on the upper edge.
                let glint = Color32::WHITE.gamma_multiply(if down { 0.04 } else { 0.2 });
                p.hline(r.x_range(), r.top() + 0.5, Stroke::new(1., glint));
            }
            Kind::Pact => {
                let outer = notched(r.shrink(0.5), 7.);
                p.add(gradient(&outer, top, bottom));
                p.add(Shape::closed_line(outer, Stroke::new(1., line)));
                let faint = Stroke::new(1., line.gamma_multiply(0.28));
                p.add(Shape::closed_line(notched(r.shrink(3.5), 5.), faint));
            }
        }
        ink
    }
    /// What is behind the controls of a panel or dialog.
    pub fn backdrop(&self, p: &Painter, r: Rect) {
        let p = p.with_clip_rect(r.intersect(p.clip_rect()));
        self.ground(r, &mut |s| {
            p.add(s);
        });
    }
    fn ground(&self, r: Rect, add: &mut dyn FnMut(Shape)) {
        let mut band = |h: f32, top: Color32| {
            let r = r.with_max_y(r.top() + h.min(r.height()));
            add(gradient(&corners(r), top, Color32::TRANSPARENT));
        };
        match self.kind {
            Kind::Wyrm => (),
            Kind::Realm => band(260., c(0x3a4668).gamma_multiply(0.35)),
            Kind::Pact => band(320., c(0x6a2320).gamma_multiply(0.3)),
            Kind::Vault => {
                band(300., self.mint.gamma_multiply(0.06));
                self.lines(r, add);
            }
        }
    }
    /// Only the texture, for large areas with text.
    pub fn grain(&self, p: &Painter, r: Rect) {
        if self.kind == Kind::Vault {
            self.lines(r, &mut |s| {
                p.add(s);
            });
        }
    }
    fn lines(&self, r: Rect, add: &mut dyn FnMut(Shape)) {
        let line = Stroke::new(1., Color32::from_black_alpha(95));
        let mut y = (r.top() / 3.).ceil() * 3.;
        while y < r.bottom() {
            add(Shape::hline(r.x_range(), y, line));
            y += 3.;
        }
    }
    /// Decoration around a dialog or a card.
    pub fn border(&self, p: &Painter, r: Rect) {
        let corners = [
            (r.left_top(), vec2(1., 1.)),
            (r.right_top(), vec2(-1., 1.)),
            (r.right_bottom(), vec2(-1., -1.)),
            (r.left_bottom(), vec2(1., -1.)),
        ];
        match self.kind {
            Kind::Wyrm => (),
            Kind::Realm => {
                let bronze = Stroke::new(3., c(0x8c6a2c));
                p.rect_stroke(r, 4, bronze, StrokeKind::Outside);
                let shine = Stroke::new(1., c(0xf0cc70));
                p.rect_stroke(r.expand(1.), 4, shine, StrokeKind::Outside);
                let dark = Stroke::new(1., c(0x07070a));
                p.rect_stroke(r.expand(3.), 5, dark, StrokeKind::Outside);
                for (at, _) in corners {
                    diamond(p, at, 9., c(0x07070a));
                    diamond(p, at, 7.5, c(0xd9a83c));
                    diamond(p, at, 4., c(0x9c1c14));
                }
            }
            Kind::Vault => {
                p.rect_stroke(r, 0, Stroke::new(1., self.edge), StrokeKind::Inside);
                for (at, d) in corners {
                    let s = Stroke::new(3., self.mint);
                    let at = at + d * 1.5;
                    p.line_segment([at - vec2(d.x * 1.5, 0.), at + vec2(d.x * 20., 0.)], s);
                    p.line_segment([at - vec2(0., d.y * 1.5), at + vec2(0., d.y * 20.)], s);
                }
            }
            Kind::Pact => {
                let thin = Stroke::new(1., self.gold.gamma_multiply(0.75));
                p.rect_stroke(r, 2, thin, StrokeKind::Inside);
                let faint = Stroke::new(1., self.gold.gamma_multiply(0.3));
                p.add(Shape::closed_line(notched(r.shrink(6.), 14.), faint));
                for (at, d) in corners {
                    diamond(p, at + d * 11., 3., self.gold);
                }
                for x in [-26., 26.] {
                    diamond(p, r.center_top() + vec2(x, 0.), 3., self.gold);
                }
                diamond(p, r.center_top(), 9., c(0x120d0d));
                diamond(p, r.center_top(), 8., self.gold);
                diamond(p, r.center_top(), 5., c(0x9c2a2c));
            }
        }
    }
    /// Line between two panels.
    pub fn seam(&self, p: &Painter, from: Pos2, to: Pos2) {
        let across = if from.x == to.x {
            vec2(1., 0.)
        } else {
            vec2(0., 1.)
        };
        let line = |d: f32, w: f32, color| {
            p.line_segment([from + across * d, to + across * d], Stroke::new(w, color));
        };
        match self.kind {
            Kind::Wyrm => (),
            Kind::Realm => {
                line(0., 4., c(0x07070a));
                line(0., 2., c(0x8c6a2c));
                line(-0.5, 1., c(0xd9ab4a));
            }
            Kind::Vault => line(0., 1., self.dim),
            Kind::Pact => {
                line(0., 1., self.gold.gamma_multiply(0.7));
                let mid = from + (to - from) * 0.5;
                diamond(p, mid, 5., self.gold);
                diamond(p, mid, 2.5, c(0x9c2a2c));
            }
        }
    }
    /// Gives a picture the colours of the theme.
    pub fn tint(&self, img: &mut ColorImage) {
        let width = img.size[0].max(1);
        let ramp = |stops: [[f32; 3]; 4], l: f32| {
            let at = l.clamp(0., 0.999) * 3.;
            let (i, f) = (at as usize, at.fract());
            [0, 1, 2].map(|k| stops[i][k] + (stops[i + 1][k] - stops[i][k]) * f)
        };
        for (i, px) in img.pixels.iter_mut().enumerate() {
            let [r, g, b, a] = px.to_srgba_unmultiplied();
            let rgb = [r as f32, g as f32, b as f32];
            let l = (rgb[0] * 0.3 + rgb[1] * 0.59 + rgb[2] * 0.11) / 255.;
            let new = match self.kind {
                Kind::Wyrm => return,
                // Blue shadows, golden light.
                Kind::Realm => {
                    let grade = ramp(
                        [
                            [8., 14., 44.],
                            [40., 62., 128.],
                            [222., 150., 52.],
                            [255., 240., 176.],
                        ],
                        l * 1.15,
                    );
                    [0, 1, 2].map(|k| rgb[k] * 0.35 + grade[k] * 0.65)
                }
                Kind::Vault => {
                    // A tube shows lines.
                    let dark = if (i / width) % 4 < 2 { 1. } else { 0.62 };
                    let l = (l * 1.25).powf(1.15) * dark;
                    ramp(
                        [
                            [2., 10., 5.],
                            [10., 84., 42.],
                            [40., 205., 108.],
                            [190., 255., 208.],
                        ],
                        l,
                    )
                }
                Kind::Pact => ramp(
                    [
                        [12., 6., 10.],
                        [84., 18., 26.],
                        [204., 96., 54.],
                        [255., 226., 172.],
                    ],
                    l * 1.05,
                ),
            };
            let [r, g, b] = new.map(|v| v.clamp(0., 255.) as u8);
            *px = Color32::from_rgba_unmultiplied(r, g, b, a);
        }
    }
}
/// The backdrop of the current theme as one shape, to fill in later.
pub fn backdrop_shape(r: Rect) -> Shape {
    let l = look();
    let mut shapes = vec![];
    l.ground(r, &mut |s| shapes.push(s));
    Shape::Vec(shapes)
}
/// Rectangle with cut corners.
fn notched(r: Rect, cut: f32) -> Vec<Pos2> {
    let (l, t, right, b) = (r.left(), r.top(), r.right(), r.bottom());
    vec![
        pos2(l + cut, t),
        pos2(right - cut, t),
        pos2(right, t + cut),
        pos2(right, b - cut),
        pos2(right - cut, b),
        pos2(l + cut, b),
        pos2(l, b - cut),
        pos2(l, t + cut),
    ]
}
fn corners(r: Rect) -> [Pos2; 4] {
    [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
}
/// Fills a convex shape from top to bottom.
fn gradient(points: &[Pos2], top: Color32, bottom: Color32) -> Shape {
    let area = Rect::from_points(points);
    let mut mesh = Mesh::default();
    for at in points {
        let t = (at.y - area.top()) / area.height().max(1.);
        mesh.colored_vertex(*at, top.lerp_to_gamma(bottom, t));
    }
    for i in 2..points.len() as u32 {
        mesh.add_triangle(0, i - 1, i);
    }
    Shape::mesh(mesh)
}
fn diamond(p: &Painter, at: Pos2, r: f32, color: Color32) {
    let points = vec![
        at - vec2(0., r),
        at + vec2(r, 0.),
        at + vec2(0., r),
        at - vec2(r, 0.),
    ];
    p.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

/// The two pointers of a theme: normal, and over something to click.
#[derive(Default)]
pub struct Pointers {
    of: Option<(Kind, u32)>,
    images: Vec<CustomCursorImage>,
}
impl Pointers {
    /// Call after everything else, when the wanted pointer is known.
    pub fn apply(&mut self, ctx: &Context) {
        let kind = look().kind;
        let size = (36. * ctx.pixels_per_point()).round().clamp(24., 128.) as u32;
        if self.of != Some((kind, size)) {
            self.of = Some((kind, size));
            let folder = own_pointers();
            let normal = own_pointer(&folder, "zeiger", size);
            let hand = own_pointer(&folder, "hand", size);
            self.images = if normal.is_some() || hand.is_some() {
                // One file is enough for both.
                [&normal, &hand]
                    .into_iter()
                    .filter_map(|i| i.as_ref().or(normal.as_ref()).or(hand.as_ref()).cloned())
                    .collect()
            } else if kind == Kind::Wyrm {
                vec![]
            } else {
                vec![pointer(kind, false, size), pointer(kind, true, size)]
            };
        }
        if self.images.is_empty() {
            return;
        }
        let i = match ctx.output(|o| o.cursor_icon) {
            CursorIcon::Default => 0,
            CursorIcon::PointingHand => 1,
            // Text, sizes and dragging say more with the usual pointer.
            _ => return,
        };
        ctx.set_cursor_image(Some(self.images[i].clone()));
    }
}
/// Folder for the user's own pointers of the current theme.
pub fn own_pointers() -> std::path::PathBuf {
    let id = match look().id {
        "" => "wyrmveil",
        id => id,
    };
    crate::profile_dir().join("mauszeiger").join(id)
}
const FILES: [&str; 4] = ["zeiger.cur", "zeiger.png", "hand.cur", "hand.png"];
pub fn has_own_pointers() -> bool {
    let dir = own_pointers();
    FILES.iter().any(|f| dir.join(f).exists())
}
pub fn drop_pointers() {
    let dir = own_pointers();
    for f in FILES {
        let _ = std::fs::remove_file(dir.join(f));
    }
}
/// Copies a pointer into the folder. False when it cannot be used.
pub fn keep_pointer(dir: &std::path::Path, name: &str, from: &std::path::Path) -> bool {
    let small = std::fs::metadata(from).is_ok_and(|m| m.len() < 4 << 20);
    let Some(bytes) = small.then(|| std::fs::read(from).ok()).flatten() else {
        return false;
    };
    if read_pointer(&bytes, 32).is_none() {
        return false;
    }
    let (end, other) = if bytes.starts_with(&[0, 0, 2, 0]) {
        ("cur", "png")
    } else {
        ("png", "cur")
    };
    let to = dir.join(name);
    let done = std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(to.with_extension(end), bytes))
        .is_ok();
    if done {
        let _ = std::fs::remove_file(to.with_extension(other));
    }
    done
}
fn own_pointer(dir: &std::path::Path, name: &str, size: u32) -> Option<CustomCursorImage> {
    ["cur", "png"].iter().find_map(|end| {
        let path = dir.join(name).with_extension(end);
        // Pointers are small. Anything else is a mistake.
        let small = std::fs::metadata(&path).ok()?.len() < 4 << 20;
        small.then(|| read_pointer(&std::fs::read(&path).ok()?, size))?
    })
}
/// Reads a picture or a Windows cursor and scales it to the wanted size.
fn read_pointer(bytes: &[u8], size: u32) -> Option<CustomCursorImage> {
    let cursor = bytes.starts_with(&[0, 0, 2, 0]);
    let mut img = if cursor {
        // The same format as an icon, except for this number.
        let mut icon = bytes.to_vec();
        icon[2] = 1;
        // Where an icon has its colour depth a cursor has its tip.
        for entry in icon
            .get_mut(6..)?
            .as_chunks_mut::<16>()
            .0
            .iter_mut()
            .take(bytes[4] as usize)
        {
            entry[4..8].fill(0);
        }
        image::load_from_memory_with_format(&icon, image::ImageFormat::Ico).ok()?
    } else {
        image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?
    }
    .to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 || w > 1024 || h > 1024 {
        return None;
    }
    let mut tip = None;
    if cursor {
        let entries = bytes
            .get(6..)?
            .as_chunks::<16>()
            .0
            .iter()
            .take(bytes[4] as usize);
        for e in entries {
            let side = |v: u8| if v == 0 { 256 } else { v as u32 };
            if (side(e[0]), side(e[1])) == (w, h) {
                let at = |i: usize| u16::from_le_bytes([e[i], e[i + 1]]) as u32;
                tip = Some((at(4).min(w - 1), at(6).min(h - 1)));
            }
        }
    }
    // Pictures do not say where the tip is: take what is nearest to the corner.
    let (x, y) = tip.or_else(|| {
        let seen = img.enumerate_pixels().filter(|(_, _, p)| p.0[3] > 127);
        seen.min_by_key(|(x, y, _)| x * x + y * y)
            .map(|(x, y, _)| (x, y))
    })?;
    // Small pictures blur when they change a little. Then they stay as they are.
    let scale = match size as f32 / w.max(h) as f32 {
        s if (0.85..1.3).contains(&s) => 1.,
        s => s,
    };
    let to = |v: u32| ((v as f32 * scale).round() as u32).max(1);
    let (nw, nh) = (to(w), to(h));
    if (nw, nh) != (w, h) {
        img = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
    }
    let spot = |v: u32, end: u32| ((v as f32 * scale) as u32).min(end - 1) as u16;
    Some(CustomCursorImage {
        rgba: Arc::from(img.into_raw()),
        size: [nw as u16, nh as u16],
        hotspot: [spot(x, nw), spot(y, nh)],
    })
}
type Part = (Vec<(f32, f32)>, Color32);
/// Shapes in a square of 32 units. Later ones cover earlier ones.
fn parts(kind: Kind, hot: bool) -> Vec<Part> {
    let arrow = vec![
        (3., 2.),
        (3., 25.),
        (9., 19.5),
        (13., 28.5),
        (17.5, 26.5),
        (13.5, 18.),
        (21.5, 17.5),
    ];
    match kind {
        Kind::Wyrm => vec![(arrow, Color32::WHITE)],
        // A plain wedge in the colour of the tube.
        Kind::Vault => {
            let color = if hot { c(0xc8ffd8) } else { c(0x3dff88) };
            vec![(vec![(2., 2.), (28., 14.5), (14.5, 28.)], color)]
        }
        // A blade, light on one side, with a stone in the hilt.
        Kind::Pact => {
            let (light, dark) = if hot {
                (c(0xfff0c8), c(0xf0b868))
            } else {
                (c(0xe9dcc6), c(0x9a8468))
            };
            let gilt = if hot { c(0xffd58a) } else { c(0xc99a55) };
            let gem = if hot { c(0xff5a4a) } else { c(0xa82428) };
            vec![
                (vec![(2., 2.), (18., 13.), (20.5, 20.5)], light),
                (vec![(2., 2.), (20.5, 20.5), (13., 18.)], dark),
                (
                    vec![(24., 11.5), (26., 13.5), (13.5, 26.), (11.5, 24.)],
                    gilt,
                ),
                (
                    vec![(20.5, 18.5), (27., 25.), (25., 27.), (18.5, 20.5)],
                    c(0x4a2a20),
                ),
                (
                    vec![(27.5, 23.5), (31., 27.5), (27.5, 31.), (23.5, 27.5)],
                    gilt,
                ),
                (
                    vec![(18.7, 15.5), (22., 18.7), (18.7, 22.), (15.5, 18.7)],
                    gem,
                ),
            ]
        }
        // An armoured hand. The finger shows the way.
        Kind::Realm => {
            let (steel, shade) = if hot {
                (c(0xfff0b8), c(0xe0a840))
            } else {
                (c(0xd3dcea), c(0x7d8ba6))
            };
            let (gilt, deep) = if hot {
                (c(0xffe060), c(0xb03018))
            } else {
                (c(0xe0a838), c(0x7a1812))
            };
            // Drawn upright, then turned towards the corner.
            let turn = |points: &[(f32, f32)]| {
                let (s, co) = (-0.62f32).sin_cos();
                points
                    .iter()
                    .map(|&(x, y)| (2.5 + x * co - y * s, 2. + x * s + y * co))
                    .collect::<Vec<_>>()
            };
            [
                (
                    vec![
                        (-1.5, 0.),
                        (1.5, 0.),
                        (3., 3.),
                        (3., 17.),
                        (-3., 17.),
                        (-3., 3.),
                    ],
                    steel,
                ),
                (
                    vec![(0.8, 0.), (1.5, 0.), (3., 3.), (3., 17.), (0.8, 17.)],
                    shade,
                ),
                (vec![(-3., 6.6), (3., 6.6), (3., 7.8), (-3., 7.8)], gilt),
                (vec![(-3., 12.), (3., 12.), (3., 13.2), (-3., 13.2)], gilt),
                (vec![(3.6, 12.), (7., 11.6), (7.6, 18.), (3.6, 18.)], steel),
                (
                    vec![(8., 12.8), (11.2, 13.4), (11.4, 19.), (8., 19.)],
                    shade,
                ),
                (
                    vec![(-3., 16.), (11.6, 16.), (11., 25.), (-2.4, 25.)],
                    steel,
                ),
                (
                    vec![(5.5, 17.6), (11.5, 17.6), (11., 25.), (5., 25.)],
                    shade,
                ),
                (
                    vec![(-8., 15.), (-5.8, 13.4), (-1.6, 19.), (-2.2, 23.5)],
                    shade,
                ),
                (vec![(-4., 25.), (12.4, 25.), (13.4, 31.), (-5., 31.)], deep),
                (
                    vec![(-4.2, 24.6), (12.6, 24.6), (12.8, 26.4), (-4.4, 26.4)],
                    gilt,
                ),
            ]
            .into_iter()
            .map(|(points, color)| (turn(&points), color))
            .collect()
        }
    }
}
fn inside(points: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut odd = false;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            odd = !odd;
        }
    }
    odd
}
fn pointer(kind: Kind, hot: bool, size: u32) -> CustomCursorImage {
    const FINE: i32 = 4;
    let parts = parts(kind, hot);
    let n = size as i32 * FINE;
    let unit = 32. / n as f32;
    let mut fine: Vec<Option<Color32>> = Vec::with_capacity((n * n) as usize);
    for y in 0..n {
        for x in 0..n {
            let (x, y) = ((x as f32 + 0.5) * unit, (y as f32 + 0.5) * unit);
            let hit = parts.iter().rev().find(|(p, _)| inside(p, x, y));
            fine.push(hit.map(|(_, color)| *color));
        }
    }
    // A dark rim keeps the pointer visible on any ground.
    let reach = (1.1 / unit).round() as i32;
    let rim: Vec<(i32, i32)> = (-reach..=reach)
        .flat_map(|y| (-reach..=reach).map(move |x| (x, y)))
        .filter(|(x, y)| x * x + y * y <= reach * reach)
        .collect();
    let at = |x: i32, y: i32| {
        ((0..n).contains(&x) && (0..n).contains(&y))
            .then(|| fine[(y * n + x) as usize])
            .flatten()
    };
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let mut sum = [0u32; 4];
            for k in 0..FINE * FINE {
                let (x, y) = (x * FINE + k % FINE, y * FINE + k / FINE);
                let color = at(x, y).or_else(|| {
                    rim.iter()
                        .any(|(dx, dy)| at(x + dx, y + dy).is_some())
                        .then_some(c(0x0a0806))
                });
                if let Some(color) = color {
                    for (s, v) in sum.iter_mut().zip([color.r(), color.g(), color.b(), 255]) {
                        *s += v as u32;
                    }
                }
            }
            let covered = (sum[3] / 255).max(1);
            rgba.extend([0, 1, 2].map(|i| (sum[i] / covered) as u8));
            rgba.push((sum[3] / (FINE * FINE) as u32) as u8);
        }
    }
    let tip = (2.5 / 32. * size as f32) as u16;
    CustomCursorImage {
        rgba: Arc::from(rgba),
        size: [size as u16; 2],
        hotspot: [tip; 2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn light(c: Color32) -> f32 {
        let part = |v: u8| {
            let v = v as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        part(c.r()) * 0.2126 + part(c.g()) * 0.7152 + part(c.b()) * 0.0722
    }
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (light(a) + 0.05, light(b) + 0.05);
        a.max(b) / a.min(b)
    }
    #[test]
    fn every_theme_is_readable() {
        let mut bad = vec![];
        for t in &ALL {
            for ink in [t.text, t.dim, t.gold, t.mint, t.red] {
                for ground in [t.bg, t.side, t.tile] {
                    let v = contrast(ink, ground);
                    if v < 4.5 {
                        bad.push(format!("{}: {ink:?} auf {ground:?}: {v}", t.name))
                    }
                }
            }
            for tone in [Tone::Primary, Tone::Plain, Tone::On, Tone::Off] {
                for hot in [false, true] {
                    let p = t.plate(tone, hot);
                    for ground in [p.top, p.bottom] {
                        let v = contrast(p.ink, ground);
                        if v < 4.5 {
                            bad.push(format!("{}: {:?} auf {ground:?}: {v}", t.name, p.ink))
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
    #[test]
    fn pointers_are_valid() {
        for t in &ALL {
            for size in [24, 36, 72] {
                let i = pointer(t.kind, false, size);
                assert_eq!(i.rgba.len(), (size * size * 4) as usize);
                let at = (i.hotspot[1] as u32 * size + i.hotspot[0] as u32) * 4 + 3;
                assert!(i.rgba[at as usize] > 60, "{}: Spitze {size}", t.name);
            }
        }
    }
    #[test]
    fn own_pointers_are_read() {
        let mut img = image::RgbaImage::new(16, 16);
        img.put_pixel(5, 3, image::Rgba([255, 0, 0, 255]));
        img.put_pixel(12, 12, image::Rgba([255, 0, 0, 255]));
        let mut png = vec![];
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let p = read_pointer(&png, 32).unwrap();
        assert_eq!((p.size, p.hotspot), ([32, 32], [10, 6]));
        // A cursor brings its tip along.
        let mut cur = vec![0, 0, 2, 0, 1, 0, 16, 16, 0, 0, 7, 0, 9, 0];
        cur.extend((png.len() as u32).to_le_bytes());
        cur.extend(22u32.to_le_bytes());
        cur.extend(&png);
        let p = read_pointer(&cur, 32).unwrap();
        assert_eq!((p.size, p.hotspot), ([32, 32], [14, 18]));
        // Almost the right size: not touched.
        assert_eq!(read_pointer(&png, 18).unwrap().size, [16, 16]);
        // Chosen in the settings: the new file replaces the old one.
        let dir = std::env::temp_dir().join(format!("wyrmveil-zeiger-{}", std::process::id()));
        let (own, file) = (dir.join("own"), dir.join("file"));
        std::fs::create_dir_all(&dir).unwrap();
        for (bytes, end, gone) in [(&png, "png", "cur"), (&cur, "cur", "png")] {
            std::fs::write(&file, bytes).unwrap();
            assert!(keep_pointer(&own, "hand", &file));
            assert!(own.join("hand").with_extension(end).exists());
            assert!(!own.join("hand").with_extension(gone).exists());
        }
        std::fs::write(&file, b"no picture").unwrap();
        assert!(!keep_pointer(&own, "hand", &file));
        assert!(own_pointer(&own, "hand", 32).is_some());
        std::fs::remove_dir_all(&dir).unwrap();
        for broken in [&cur[..5], &cur[..30], &png[..20], b"", b"\0\0\x02\0"] {
            assert!(read_pointer(broken, 32).is_none());
        }
    }
    #[test]
    fn unknown_themes_fall_back() {
        set("gibt es nicht");
        assert_eq!(look().kind, Kind::Wyrm);
    }
}
