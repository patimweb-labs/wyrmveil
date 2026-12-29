//! What belongs to controlling: the question to the host, the bar that stays
//! in sight, and what the helper does on the picture.
use super::*;
use wyrmveil_session::{Button as Side, Input, Key as Name, Mods, TEXT};

/// What the helper holds and what was not sent yet.
#[derive(Default)]
pub struct Far {
    held: Vec<(PointerButton, Side)>,
    at: (u16, u16),
    wheel: Vec2,
}
pub fn words(r: Rights, host: bool) -> (&'static str, &'static str) {
    match (r.mouse, r.keyboard, host) {
        (true, true, true) => (icons::MOUSE_POINTER_CLICK, "Dein Helfer steuert mit"),
        (true, false, true) => (icons::MOUSE_POINTER_CLICK, "Dein Helfer bewegt die Maus"),
        (_, _, true) => (icons::KEYBOARD, "Dein Helfer schreibt mit"),
        (true, true, false) => (icons::MOUSE_POINTER_CLICK, "Du steuerst mit"),
        (true, false, false) => (icons::MOUSE_POINTER_CLICK, "Du steuerst die Maus"),
        (_, _, false) => (icons::KEYBOARD, "Du steuerst die Tastatur"),
    }
}
fn mods(m: Modifiers) -> Mods {
    Mods {
        // The usual shortcuts of a Mac are those with Ctrl elsewhere.
        ctrl: m.ctrl || m.mac_cmd,
        shift: m.shift,
        alt: m.alt,
        meta: false,
    }
}
fn name(k: Key) -> Option<Name> {
    Some(match k {
        Key::Enter => Name::Enter,
        Key::Tab => Name::Tab,
        Key::Escape => Name::Escape,
        Key::Backspace => Name::Backspace,
        Key::Delete => Name::Delete,
        Key::Insert => Name::Insert,
        Key::ArrowLeft => Name::Left,
        Key::ArrowRight => Name::Right,
        Key::ArrowUp => Name::Up,
        Key::ArrowDown => Name::Down,
        Key::Home => Name::Home,
        Key::End => Name::End,
        Key::PageUp => Name::PageUp,
        Key::PageDown => Name::PageDown,
        Key::Space => Name::Char(' '),
        k => {
            let s = k.symbol_or_name();
            let mut c = s.chars();
            match (c.next()?, c.as_str()) {
                (c, "") => Name::Char(c.to_ascii_lowercase()),
                ('F', n) => Name::F(n.parse().ok().filter(|n| (1..=12).contains(n))?),
                _ => return None,
            }
        }
    })
}
/// The keys of one frame. Characters come as text, so the layout of the helper
/// counts; everything else as a key with what is held along with it.
fn keys(events: &[Event]) -> Vec<Input> {
    let text = |e: &Event| matches!(e, Event::Text(_));
    let wrote = events.iter().any(text);
    let with_ctrl = |c| Input::Press {
        key: Name::Char(c),
        mods: Mods {
            ctrl: true,
            ..Mods::default()
        },
    };
    let mut all = vec![];
    for e in events {
        match e {
            Event::Text(s) | Event::Ime(ImeEvent::Commit(s)) => {
                let s: Vec<char> = s.chars().filter(|c| !c.is_control()).collect();
                all.extend(s.chunks(TEXT).map(|c| Input::Text {
                    text: c.iter().collect(),
                }))
            }
            // The clipboard itself stays here.
            Event::Copy => all.push(with_ctrl('c')),
            Event::Cut => all.push(with_ctrl('x')),
            Event::Paste(_) | Event::PasteImage(_) => all.push(with_ctrl('v')),
            Event::Key {
                key,
                pressed: true,
                modifiers: m,
                ..
            } => {
                let Some(key) = name(*key) else { continue };
                let with = m.ctrl || m.command || m.mac_cmd || m.alt && !wrote;
                if !matches!(key, Name::Char(_)) || with {
                    all.push(Input::Press {
                        key,
                        mods: mods(*m),
                    })
                }
            }
            _ => (),
        }
    }
    all
}
fn spot(p: Pos2, area: Rect) -> (u16, u16) {
    let on = |v: f32, from: f32, n: f32| (((v - from) / n).clamp(0., 1.) * 65535.).round() as u16;
    (
        on(p.x, area.left(), area.width()),
        on(p.y, area.top(), area.height()),
    )
}
impl App {
    /// What the helper may do on this computer.
    pub(super) fn controlled(&self) -> Rights {
        match self.view() {
            Some((Role::Host, v)) => v.rights,
            _ => Rights::default(),
        }
    }
    /// Says it once when the helper asks.
    pub(super) fn asked_for_control(&mut self, ctx: &Context, now: Option<&(Role, View)>) {
        let asked = now.is_some_and(|(r, v)| *r == Role::Host && v.asked);
        if asked && !self.asked {
            let text = t("Dein Helfer möchte mitsteuern");
            self.say(text.into());
            if !ctx.input(|i| i.focused) {
                notify("Wyrmveil".into(), text.into());
            }
        }
        self.asked = asked;
        // Whatever ends the picture takes the question with it.
        if !now.is_some_and(|(r, v)| *r == Role::Host && v.possible && !v.rights.any()) {
            self.allow = None;
        }
    }
    pub(super) fn control_dialog(&mut self, ctx: &Context) {
        let Some(mut r) = self.allow else { return };
        let mut go = false;
        let heading = t("Steuerung erlauben");
        let (closed, _) = modal(ctx, icons::MOUSE_POINTER_CLICK, heading, 440., |ui| {
            ui.label(t("Dein Helfer kann dann auf diesem Rechner alles tun, was du auch kannst. Bleib dabei und schau zu."));
            ui.add_space(4.);
            switch(ui, &mut r.mouse, "Maus");
            switch(ui, &mut r.keyboard, "Tastatur");
            ui.add_space(6.);
            ui.label(t("Steuerung automatisch beenden"));
            let labels = [2, 10, 30].map(|n| tf("{} Min.", &[&n.to_string()]));
            ui.horizontal_wrapped(|ui| {
                for (i, label) in labels.iter().enumerate() {
                    ui.selectable_value(&mut self.duration_index, i, label);
                }
            });
            hint(ui, "Danach bleibt nur das Bild sichtbar.");
            ui.add_space(4.);
            callout(
                ui,
                icons::LOCK,
                look().gold,
                t("Mach Pause, bevor du ein Passwort eingibst."),
            );
            ui.add_space(4.);
            let width = ui.available_width();
            let b = btn(icons::CHECK, "Erlauben", Tone::Primary).width(width);
            go = ui.add_enabled(r.any(), b).clicked();
        });
        if closed && !go && self.asked {
            self.act(Do::Forbid);
        }
        self.allow = (!closed && !go).then_some(r);
        let Some(c) = self.capture.as_ref().filter(|_| go) else {
            return;
        };
        match hands::Hands::new(c) {
            Ok(h) => self.act(Do::Allow(
                r,
                Box::new(h),
                Duration::from_secs([120, 600, 1800][self.duration_index]),
            )),
            Err(_) => self.say(t("Steuern geht auf diesem Rechner nicht").into()),
        }
    }
    /// Small, above all windows, as long as somebody else controls.
    pub(super) fn always_on_top(&mut self, ctx: &Context) {
        let r = self.controlled();
        if !r.any() {
            return;
        }
        let until = self.view().and_then(|(_, v)| v.control_until);
        let size = vec2(480., 58.);
        let screen = ctx.input(|i| i.viewport().monitor_size);
        let x = screen.map_or(200., |s| (s.x - size.x) / 2.).max(0.);
        let b = ViewportBuilder::default()
            .with_title(format!("{} · {}", life::PROGRAM.name, t("Steuerung")))
            .with_app_id(life::PROGRAM.id)
            .with_position(pos2(x, 0.))
            .with_inner_size(size)
            .with_resizable(false)
            .with_decorations(false)
            .with_taskbar(false)
            .with_active(false)
            .with_always_on_top();
        let mut stop = false;
        ctx.show_viewport_immediate(ViewportId::from_hash_of("control"), b, |ui, _| {
            let area = ui.max_rect();
            ui.painter().rect_filled(area, 0., look().side);
            let edge = Stroke::new(2., look().gold);
            let p = ui.painter();
            p.rect_stroke(area, 0., edge, StrokeKind::Inside);
            ui.scope_builder(
                UiBuilder::new().max_rect(area.shrink2(vec2(12., 10.))),
                |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        stop = ui.add(btn(icons::X, "Stopp", Tone::Off)).clicked();
                        if let Some(end) = until {
                            let s = end
                                .saturating_duration_since(Instant::now())
                                .as_millis()
                                .div_ceil(1000) as u64;
                            ui.label(
                                RichText::new(session_ui::clock(s))
                                    .monospace()
                                    .color(look().gold),
                            );
                            ui.ctx().request_repaint_after(Duration::from_millis(500));
                        }
                        let (icon, text) = words(r, true);
                        Self::state(ui, icon, look().gold, t(text));
                    })
                },
            );
            stop |= ui.input(|i| i.viewport().close_requested());
        });
        if stop {
            self.act(Do::Forbid)
        }
    }
    /// Passes on what the helper does on the picture.
    pub(super) fn reach(&mut self, ui: &mut Ui, area: Rect, r: Rights) {
        if !r.any() {
            self.far = Far::default();
            return;
        }
        let pic = ui.interact(area, Id::unique("far"), Sense::click_and_drag());
        if pic.clicked() || pic.drag_started() || ui.memory(|m| m.focused().is_none()) {
            pic.request_focus()
        }
        // Tab and Escape are for the other computer, not for our buttons.
        let all = EventFilter {
            tab: true,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(pic.id, all));
        let (events, focused) = ui.input(|i| (i.events.clone(), i.focused));
        let mut out = vec![];
        if r.mouse {
            self.mouse(&events, area, pic.contains_pointer(), focused, r, &mut out);
        }
        if r.keyboard && pic.has_focus() && focused {
            out.extend(keys(&events))
        }
        for i in out {
            self.act(Do::Input(i))
        }
    }
    fn mouse(
        &mut self,
        events: &[Event],
        area: Rect,
        over: bool,
        focused: bool,
        r: Rights,
        out: &mut Vec<Input>,
    ) {
        let far = &mut self.far;
        let mut moved = None;
        for e in events {
            match e {
                Event::PointerMoved(p) if over || !far.held.is_empty() => {
                    moved = Some(spot(*p, area))
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                } => {
                    let side = match button {
                        PointerButton::Primary => Side::Left,
                        PointerButton::Secondary => Side::Right,
                        PointerButton::Middle => Side::Middle,
                        _ => continue,
                    };
                    let was = far.held.iter().position(|h| h.0 == *button);
                    if *pressed && !over || !*pressed && was.is_none() {
                        continue;
                    }
                    match was {
                        Some(i) if !*pressed => {
                            far.held.remove(i);
                        }
                        None => far.held.push((*button, side)),
                        _ => (),
                    }
                    moved = None;
                    far.at = spot(*pos, area);
                    out.push(Input::Button {
                        x: far.at.0,
                        y: far.at.1,
                        button: side,
                        down: *pressed,
                        mods: if r.keyboard {
                            mods(*modifiers)
                        } else {
                            Mods::default()
                        },
                    })
                }
                Event::MouseWheel { unit, delta, .. } if over => {
                    far.wheel += match unit {
                        MouseWheelUnit::Point => *delta / 50.,
                        MouseWheelUnit::Line => *delta,
                        MouseWheelUnit::Page => *delta * 5.,
                    };
                }
                _ => (),
            }
        }
        if let Some(at) = moved.filter(|at| *at != far.at) {
            far.at = at;
            out.push(Input::Move { x: at.0, y: at.1 })
        }
        let whole = |v: f32| v.trunc().clamp(-20., 20.);
        let (x, y) = (whole(far.wheel.x), whole(far.wheel.y));
        if x != 0. || y != 0. {
            far.wheel -= vec2(x, y);
            // The content goes to the right when the wheel goes left.
            out.push(Input::Scroll {
                x: -x as i8,
                y: y as i8,
            })
        }
        if !focused {
            for (_, button) in far.held.drain(..) {
                out.push(Input::Button {
                    x: far.at.0,
                    y: far.at.1,
                    button,
                    down: false,
                    mods: Mods::default(),
                })
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }
    fn press(key: Name, ctrl: bool, alt: bool) -> Input {
        let mods = Mods {
            ctrl,
            alt,
            ..Mods::default()
        };
        Input::Press { key, mods }
    }
    #[test]
    fn letters_come_once_and_shortcuts_stay_shortcuts() {
        let text = |s: &str| Input::Text { text: s.into() };
        let typed = |k, s: &str, m| keys(&[key(k, m), Event::Text(s.into())]);
        assert_eq!(typed(Key::Z, "z", Modifiers::NONE), [text("z")]);
        // Right Alt on a German keyboard, reported as Alt or not at all.
        assert_eq!(typed(Key::Q, "@", Modifiers::ALT), [text("@")]);
        assert_eq!(typed(Key::Space, " ", Modifiers::NONE), [text(" ")]);
        let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
        assert_eq!(
            keys(&[key(Key::A, ctrl)]),
            [press(Name::Char('a'), true, false)]
        );
        assert_eq!(
            keys(&[key(Key::F4, Modifiers::ALT)]),
            [press(Name::F(4), false, true)]
        );
        assert_eq!(keys(&[key(Key::F13, Modifiers::NONE)]), []);
        assert_eq!(
            keys(&[key(Key::Enter, Modifiers::NONE)]),
            [press(Name::Enter, false, false)]
        );
        // What was copied here is not sent along.
        let paste = keys(&[Event::Paste("geheim".into())]);
        assert_eq!(paste, [press(Name::Char('v'), true, false)]);
    }
    #[test]
    fn places_stay_on_the_picture() {
        let area = Rect::from_min_size(pos2(100., 50.), vec2(200., 100.));
        assert_eq!(spot(pos2(100., 50.), area), (0, 0));
        assert_eq!(spot(pos2(900., 150.), area), (65535, 65535));
        assert_eq!(spot(pos2(200., 0.), area), (32768, 0));
    }
}
