// Shared look: colours, fonts and the few controls every screen is built from.
use super::{
    icons,
    lang::t,
    theme::{self, look, round, Kind, Tone},
};
use eframe::egui::*;
use std::sync::Arc;

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Bold".into()))
}
fn symbols(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Lucide".into()))
}
/// Loads the fonts of all themes. `style` picks the ones in use.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    // Same apparent size for all of them.
    for (name, scale, bytes) in [
        (
            "Inter",
            1.,
            include_bytes!("../assets/Inter-Regular.ttf") as &[u8],
        ),
        (
            "InterBold",
            1.,
            include_bytes!("../assets/Inter-SemiBold.ttf"),
        ),
        (
            "Alegreya",
            1.12,
            include_bytes!("../assets/AlegreyaSans-Medium.ttf"),
        ),
        (
            "AlegreyaBold",
            1.12,
            include_bytes!("../assets/AlegreyaSans-ExtraBold.ttf"),
        ),
        (
            "Plex",
            0.92,
            include_bytes!("../assets/PlexMono-Regular.ttf"),
        ),
        (
            "PlexBold",
            0.92,
            include_bytes!("../assets/PlexMono-SemiBold.ttf"),
        ),
        (
            "Spectral",
            1.04,
            include_bytes!("../assets/Spectral-Medium.ttf"),
        ),
        (
            "SpectralBold",
            1.04,
            include_bytes!("../assets/Spectral-Bold.ttf"),
        ),
        ("Lucide", 1., include_bytes!("../assets/lucide.ttf")),
        ("Emoji", 1., include_bytes!("../assets/NotoColorEmoji.ttf")),
    ] {
        let data = FontData::from_static(bytes).tweak(FontTweak {
            scale,
            // This one sits high in its line.
            y_offset_factor: if name.starts_with("Alegreya") {
                0.09
            } else {
                0.
            },
            ..Default::default()
        });
        fonts.font_data.insert(name.into(), Arc::new(data));
        let mut chain = vec![name.to_owned()];
        if name != "Lucide" && name != "Emoji" {
            // Before the single-colour ones that come with egui.
            chain.push("Emoji".into());
            chain.extend(fallback.iter().cloned());
        }
        fonts.families.insert(FontFamily::Name(name.into()), chain);
    }
    let (regular, strong) = look().fonts();
    for (family, name) in [
        (FontFamily::Proportional, regular),
        (FontFamily::Name("Bold".into()), strong),
    ] {
        let chain = fonts.families[&FontFamily::Name(name.into())].clone();
        fonts.families.insert(family, chain);
    }
    fonts
}
/// Applies the current theme.
pub fn style(ctx: &Context) {
    ctx.set_fonts(fonts());
    let mut v = Visuals::dark();
    v.panel_fill = look().bg;
    v.window_fill = look().side;
    v.window_stroke = Stroke::new(1., look().edge);
    v.extreme_bg_color = look().bg;
    v.faint_bg_color = look().tile;
    v.override_text_color = Some(look().text);
    v.selection.bg_fill = if look().kind == Kind::Wyrm {
        Color32::from_rgb(40, 94, 92)
    } else {
        look().on.lerp_to_gamma(look().mint, 0.2)
    };
    v.selection.stroke = Stroke::new(1., look().mint);
    v.hyperlink_color = look().mint;
    v.handle_shape = match look().kind {
        Kind::Wyrm => style::HandleShape::Circle,
        _ => style::HandleShape::Rect { aspect_ratio: 0.6 },
    };
    v.slider_trailing_fill = true;
    v.menu_corner_radius = round(10);
    v.window_corner_radius = round(10);
    let radius = round(8);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = radius;
        w.bg_stroke = Stroke::new(1., look().edge);
        w.bg_fill = look().tile;
        w.weak_bg_fill = look().tile;
        w.expansion = 0.;
    }
    v.widgets.hovered.bg_fill = look().edge;
    v.widgets.hovered.weak_bg_fill = look().edge;
    v.widgets.active.bg_stroke = Stroke::new(1., look().mint);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 8.);
        s.spacing.button_padding = vec2(12., 8.);
        s.spacing.interact_size.y = 30.;
        s.spacing.slider_rail_height = 5.;
        s.spacing.scroll = style::ScrollStyle::thin();
        s.interaction.tooltip_delay = 0.35;
        for t in [TextStyle::Button, TextStyle::Body] {
            s.text_styles.insert(t, FontId::proportional(14.5));
        }
    });
}

pub fn symbol(p: &Painter, at: Pos2, icon: &str, size: f32, color: Color32) {
    // The font's line box sits a little high around the glyph.
    let at = at + vec2(0., size * 0.07);
    p.text(at, Align2::CENTER_CENTER, icon, symbols(size), color);
}
pub fn icon_label(ui: &mut Ui, icon: &str, size: f32, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(size + 2., size + 4.), Sense::hover());
    symbol(ui.painter(), r.center(), icon, size, color);
}
/// One line, cut with an ellipsis instead of running into its neighbour.
pub fn line(p: &Painter, at: Pos2, width: f32, text: &str, font: FontId, color: Color32) -> f32 {
    let mut job = text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = text::TextWrapping::truncate_at_width(width.max(8.));
    let galley = p.layout_job(job);
    let used = galley.size().x;
    p.galley(at - vec2(0., galley.size().y / 2.), galley, color);
    used
}
pub fn title(s: &str, size: f32) -> RichText {
    RichText::new(t(s)).font(bold(size)).color(look().text)
}
pub fn hint(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(t(s)).color(look().dim).size(13.));
}
pub fn eyebrow(ui: &mut Ui, s: &str) {
    ui.label(
        RichText::new(t(s))
            .color(look().gold)
            .font(bold(11.))
            .extra_letter_spacing(1.3),
    );
}
/// Inline message with an icon, for errors and important notes.
pub fn callout(ui: &mut Ui, icon: &str, color: Color32, text: &str) {
    Frame::new()
        .fill(color.gamma_multiply(0.12))
        .stroke(Stroke::new(1., color.gamma_multiply(0.45)))
        .corner_radius(round(9))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icon_label(ui, icon, 16., color);
                ui.add(Label::new(RichText::new(t(text)).size(13.5)).wrap());
            });
        });
}

pub struct Btn<'a> {
    icon: &'a str,
    label: &'a str,
    tone: Tone,
    width: Option<f32>,
    named: bool,
}
pub fn btn<'a>(icon: &'a str, label: &'a str, tone: Tone) -> Btn<'a> {
    Btn {
        icon,
        label: t(label),
        tone,
        width: None,
        named: true,
    }
}
/// Square button. The label becomes tooltip and accessible name.
pub fn icon_btn<'a>(icon: &'a str, label: &'a str, tone: Tone) -> Btn<'a> {
    Btn {
        named: false,
        ..btn(icon, label, tone)
    }
}
impl Btn<'_> {
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
}
impl Widget for Btn<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const H: f32 = 40.;
        let font = bold(14.);
        let galley = self.named.then(|| {
            ui.painter()
                .layout_no_wrap(self.label.into(), font.clone(), Color32::PLACEHOLDER)
        });
        let text = galley.as_ref().map_or(0., |g| g.size().x);
        let gap = if self.icon.is_empty() || !self.named {
            0.
        } else {
            8.
        };
        let mark = if self.icon.is_empty() { 0. } else { 17. };
        let inner = mark + gap + text;
        let width = self
            .width
            .unwrap_or(if self.named { inner + 30. } else { H });
        let (rect, resp) = ui.allocate_exact_size(vec2(width, H), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.label));
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            let hot = ui.ctx().animate_bool(resp.id, resp.hovered());
            let body = if resp.is_pointer_button_down_on() {
                rect.shrink(1.)
            } else {
                rect
            };
            let down = resp.is_pointer_button_down_on();
            let fg = look().button(p, body, self.tone, hot, down);
            if resp.has_focus() {
                p.rect_stroke(
                    rect.expand(2.),
                    round(11),
                    Stroke::new(1.5, look().mint),
                    StrokeKind::Middle,
                );
            }
            let mut x = body.center().x - inner / 2.;
            if !self.icon.is_empty() {
                symbol(p, pos2(x + mark / 2., body.center().y), self.icon, 17.5, fg);
                x += mark + gap;
            }
            if let Some(g) = galley {
                p.galley(pos2(x, body.center().y - g.size().y / 2.), g, fg);
            }
        }
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        if self.named {
            resp
        } else {
            resp.on_hover_text(self.label)
        }
    }
}
/// Text field with leading icon and a visible focus border.
pub fn field(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    icon: &str,
    value: &mut String,
    placeholder: &str,
    width: f32,
    password: bool,
) -> Response {
    let id = Id::unique(("field", id));
    let focus = ui.memory(|m| m.has_focus(id));
    Frame::new()
        .fill(look().bg)
        .stroke(Stroke::new(
            1.,
            if focus { look().mint } else { look().edge },
        ))
        .corner_radius(round(9))
        .inner_margin(Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.set_width(width - 26.);
            ui.horizontal(|ui| {
                icon_label(ui, icon, 16., if focus { look().mint } else { look().dim });
                ui.add(
                    TextEdit::singleline(value)
                        .id(id)
                        .frame(Frame::NONE)
                        .password(password)
                        .hint_text(
                            RichText::new(t(placeholder)).color(look().dim.gamma_multiply(0.75)),
                        )
                        .margin(Margin::ZERO)
                        .align(Align2::LEFT_CENTER)
                        .min_size(vec2(0., 30.))
                        .desired_width(ui.available_width()),
                )
            })
            .inner
        })
        .inner
}
/// Switch with its label on the left, using the full row.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let label = t(label);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *on, label));
    let p = ui.painter();
    line(
        p,
        rect.left_center(),
        rect.width() - 50.,
        label,
        FontId::proportional(14.5),
        look().text,
    );
    let t = ui.ctx().animate_bool(resp.id, *on);
    let track = Rect::from_center_size(rect.right_center() - vec2(20., 0.), vec2(38., 22.));
    p.rect_filled(track, round(11), look().edge.lerp_to_gamma(look().mint, t));
    if resp.has_focus() || resp.hovered() {
        p.rect_stroke(
            track.expand(2.),
            round(13),
            Stroke::new(1., look().mint),
            StrokeKind::Middle,
        );
    }
    let x = lerp(track.left() + 11. ..=track.right() - 11., t);
    let knob = Rect::from_center_size(pos2(x, track.center().y), vec2(16., 16.));
    let color = look().text.lerp_to_gamma(look().bg, t);
    p.rect_filled(knob, round(8), color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
/// Equal segments. Returns the index that was clicked.
pub fn segments(ui: &mut Ui, labels: &[&str], selected: Option<usize>) -> Option<usize> {
    if labels.len() > 1
        && labels.iter().any(|label| {
            ui.painter()
                .layout_no_wrap(t(label).into(), bold(13.), look().text)
                .size()
                .x
                + 10.
                > ui.available_width() / labels.len() as f32
        })
    {
        let mut hit = None;
        choice(
            ui,
            labels[0],
            selected.and_then(|i| labels.get(i)).map_or("", |s| t(s)),
            |ui| {
                for (i, label) in labels.iter().enumerate() {
                    if ui.selectable_label(selected == Some(i), t(label)).clicked() {
                        hit = Some(i)
                    }
                }
            },
        );
        return hit;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
    ui.painter().rect_filled(rect, round(9), look().bg);
    let w = (rect.width() - 6.) / labels.len().max(1) as f32;
    let mut hit = None;
    for (i, label) in labels.iter().map(|l| t(l)).enumerate() {
        let r = Rect::from_min_size(
            rect.min + vec2(3. + w * i as f32, 3.),
            vec2(w, rect.height() - 6.),
        );
        let resp = ui
            .interact(
                r,
                ui.scope_id().with(("segment", labels[0], i)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let on = selected == Some(i);
        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, label));
        if on || resp.hovered() || resp.has_focus() {
            ui.painter()
                .rect_filled(r, round(7), if on { look().on } else { look().tile });
        }
        let (font, color) = (bold(13.), if on { look().mint } else { look().dim });
        let g = ui
            .painter()
            .layout_no_wrap(label.into(), font.clone(), color);
        if g.size().x > r.width() - 8. {
            resp.clone().on_hover_text(label);
        }
        let w = g.size().x.min(r.width() - 8.);
        let at = r.center() - vec2(w / 2., 0.);
        line(ui.painter(), at, r.width() - 8., label, font, color);
        if resp.clicked() {
            hit = Some(i);
        }
    }
    hit
}
/// Full-width slider under a caption with its current value.
pub fn slide(ui: &mut Ui, label: &str, value: String, slider: Slider<'_>) -> Response {
    ui.horizontal(|ui| {
        ui.label(t(label));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).font(bold(13.)).color(look().mint));
        });
    });
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = ui.available_width();
        ui.spacing_mut().interact_size.y = 20.;
        let v = ui.visuals_mut();
        v.widgets.inactive.bg_fill = look().edge;
        v.selection.bg_fill = look().mint;
        v.widgets.inactive.fg_stroke = Stroke::new(1., look().mint);
        ui.add(slider.show_value(false))
    })
    .inner
}
pub fn choice(ui: &mut Ui, id: &str, current: &str, body: impl FnOnce(&mut Ui)) {
    ComboBox::from_id_salt(id)
        .width(ui.available_width())
        .truncate()
        .selected_text(current)
        .icon(|ui, rect, _, _| {
            symbol(
                ui.painter(),
                rect.center(),
                icons::CHEVRON_DOWN,
                16.,
                look().dim,
            )
        })
        .show_ui(ui, body);
}
pub fn meter(ui: &mut Ui, value: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    let filled = ((value.max(0.0001).log10() * 20. + 60.) / 60.).clamp(0., 1.);
    let count = (rect.width() / 8.).max(1.) as usize;
    let dx = rect.width() / count as f32;
    for i in 0..count {
        let at = i as f32 / count as f32;
        let c = if at >= filled {
            look().edge.gamma_multiply(0.7)
        } else if at > 0.92 {
            look().red
        } else if at > 0.76 {
            look().gold
        } else {
            look().mint
        };
        p.rect_filled(
            Rect::from_min_size(rect.min + vec2(i as f32 * dx, 0.), vec2(dx - 2., height)),
            round(2),
            c,
        );
    }
}
/// Initial on a colour that belongs to the server-assigned ID, not the name.
pub fn avatar(p: &Painter, at: Pos2, r: f32, name: &str, uid: i64, speaking: bool) {
    const HUES: [(u8, u8, u8); 7] = [
        (43, 92, 98),
        (104, 72, 50),
        (74, 70, 112),
        (54, 95, 68),
        (112, 60, 72),
        (52, 82, 122),
        (106, 90, 48),
    ];
    let (red, green, blue) = HUES[uid.rem_euclid(HUES.len() as i64) as usize];
    let l = look();
    let square = Rect::from_center_size(at, Vec2::splat(r * 2.));
    if l.kind == Kind::Vault {
        let edge = Stroke::new(1., l.dim);
        p.rect(square, 0, l.on, edge, StrokeKind::Inside);
    } else {
        p.circle_filled(at, r, Color32::from_rgb(red, green, blue));
        if l.kind != Kind::Wyrm {
            p.circle_stroke(at, r, Stroke::new(1., l.gold.gamma_multiply(0.7)));
        }
    }
    if speaking {
        let ring = Stroke::new(2., l.mint);
        if l.kind == Kind::Vault {
            p.rect_stroke(square.expand(2.), 0, ring, StrokeKind::Middle);
        } else {
            p.circle_stroke(at, r + 2., ring);
        }
    }
    let initial = name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    p.text(
        at,
        Align2::CENTER_CENTER,
        initial,
        bold(r * 0.95),
        look().text,
    );
}
/// A key as it looks on the keyboard.
pub fn key_cap(ui: &mut Ui, name: &str, waiting: bool) {
    let color = if waiting { look().mint } else { look().text };
    let g = ui.painter().layout_no_wrap(name.into(), bold(14.), color);
    let (r, _) = ui.allocate_exact_size(vec2((g.size().x + 26.).max(44.), 40.), Sense::hover());
    let p = ui.painter();
    let edge = Stroke::new(1., if waiting { look().mint } else { look().edge });
    p.rect_filled(
        r.shrink2(vec2(0., 2.)).translate(vec2(0., 2.)),
        round(8),
        look().edge,
    );
    p.rect(
        r.shrink2(vec2(0., 3.)),
        round(8),
        look().bg,
        edge,
        StrokeKind::Inside,
    );
    p.galley(r.center() - g.size() / 2., g, color);
}
/// Row in a context menu.
pub fn entry(ui: &mut Ui, icon: &str, label: &str, color: Color32) -> bool {
    let label = t(label);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let p = ui.painter();
    if resp.hovered() || resp.has_focus() {
        p.rect_filled(rect, round(7), look().edge);
    }
    let left = rect.left_center();
    symbol(p, left + vec2(17., 0.), icon, 15.5, color);
    let font = FontId::proportional(14.);
    line(
        p,
        left + vec2(34., 0.),
        rect.width() - 42.,
        label,
        font,
        color,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
/// Small round button inside a row.
pub fn small_btn(ui: &mut Ui, rect: Rect, icon: &str, label: &str, color: Color32) -> bool {
    let label = t(label);
    let resp = ui.interact(
        rect,
        ui.scope_id().with((label, rect.top() as i32)),
        Sense::click(),
    );
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let p = ui.painter();
    if resp.hovered() || resp.has_focus() {
        p.rect_filled(rect, round(7), look().edge);
    }
    symbol(p, rect.center(), icon, 16., color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
}
/// Dialog over a dimmed window. Closes with X, Escape or a click outside.
pub fn modal<R>(
    ctx: &Context,
    icon: &str,
    heading: &str,
    width: f32,
    body: impl FnOnce(&mut Ui) -> R,
) -> (bool, R) {
    let mut x = false;
    let shown = Modal::new(Id::unique("modal"))
        .backdrop_color(Color32::from_black_alpha(165))
        .frame(
            Frame::new()
                .fill(look().side)
                .inner_margin(22)
                .corner_radius(round(16))
                .stroke(Stroke::new(1., look().edge))
                .shadow(Shadow {
                    offset: [0, 12],
                    blur: 40,
                    spread: 0,
                    color: Color32::from_black_alpha(140),
                }),
        )
        .show(ctx, |ui| {
            let ground = ui.painter().add(Shape::Noop);
            ui.set_width(width.min(ctx.content_rect().width() - 64.));
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(24., 40.), Sense::hover());
                symbol(ui.painter(), r.center(), icon, 21., look().gold);
                ui.add_sized([ui.available_width() - 50., 40.], |ui: &mut Ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(Label::new(title(heading, 20.)).truncate())
                    })
                    .inner
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    x = ui
                        .add(icon_btn(icons::X, "Schließen", Tone::Ghost))
                        .clicked();
                });
            });
            ui.add_space(6.);
            let out = body(ui);
            // Behind the controls, now that the size is known.
            let area = ui.min_rect().expand(22.);
            let p = ui.painter().with_clip_rect(area.expand(12.));
            ui.painter().set(ground, theme::backdrop_shape(area));
            look().border(&p, area);
            out
        });
    (shown.should_close() || x, shown.inner)
}
/// Small picture of a theme. True when it is chosen.
pub fn theme_card(ui: &mut Ui, of: &theme::Theme, width: f32) -> bool {
    let name = t(of.name);
    let (r, resp) = ui.allocate_exact_size(vec2(width, 84.), Sense::click());
    let on = of.kind == look().kind;
    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, name));
    let p = ui.painter();
    p.rect_filled(r, of.round(9), of.side);
    of.backdrop(p, r);
    let font = FontId::new(15., FontFamily::Name(of.fonts().1.into()));
    line(
        p,
        r.left_top() + vec2(14., 21.),
        width - 28.,
        name,
        font,
        of.gold,
    );
    let hot = ui.ctx().animate_bool(resp.id, resp.hovered());
    let top = r.top() + 40.;
    let wide = (width - 36.) * 0.6;
    let first = Rect::from_min_size(pos2(r.left() + 14., top), vec2(wide, 30.));
    let ink = of.button(p, first, Tone::Primary, hot, false);
    symbol(p, first.center(), icons::SWORDS, 15., ink);
    let rest = Rect::from_min_max(
        first.right_top() + vec2(8., 0.),
        pos2(r.right() - 14., top + 30.),
    );
    let ink = of.button(p, rest, Tone::On, 0., false);
    symbol(p, rest.center(), icons::MIC, 15., ink);
    let edge = if on || resp.has_focus() {
        Stroke::new(2., look().mint)
    } else {
        Stroke::new(1., of.edge)
    };
    p.rect_stroke(r, of.round(9), edge, StrokeKind::Inside);
    if on {
        symbol(
            p,
            r.right_top() + vec2(-18., 20.),
            icons::CHECK,
            16.,
            of.mint,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

#[cfg(test)]
mod tests {
    /// A font without its left margins draws every symbol off centre.
    #[test]
    fn symbols_keep_their_margins() {
        let f = include_bytes!("../assets/lucide.ttf");
        let word = |at: usize| u16::from_be_bytes([f[at], f[at + 1]]) as usize;
        let long = |at: usize| (word(at) << 16) | word(at + 2);
        let table = |tag: &[u8]| {
            let mut all = (0..word(4)).map(|i| 12 + 16 * i);
            long(all.find(|&at| &f[at..at + 4] == tag).unwrap() + 8)
        };
        let (head, hhea, hmtx) = (table(b"head"), table(b"hhea"), table(b"hmtx"));
        let (loca, glyf) = (table(b"loca"), table(b"glyf"));
        let (glyphs, wide) = (word(table(b"maxp") + 4), word(hhea + 34));
        let start = |g: usize| match word(head + 50) {
            0 => 2 * word(loca + 2 * g),
            _ => long(loca + 4 * g),
        };
        let mut seen = 0;
        for g in (0..glyphs).filter(|&g| start(g) != start(g + 1)) {
            let margin = match g < wide {
                true => word(hmtx + 4 * g + 2),
                false => word(hmtx + 4 * wide + 2 * (g - wide)),
            };
            assert_eq!(margin, word(glyf + start(g) + 2), "glyph {g}");
            seen += 1;
        }
        assert!(seen > 60);
    }
}
