//! What every control does and says. The skins only decide where it sits and how it is painted.
use super::*;
use std::ops::RangeInclusive;

/// A control as its painter sees it.
pub struct Hit<'a> {
    pub r: Rect,
    pub text: &'a str,
    pub on: bool,
    /// Under the pointer, or focused with Tab.
    pub hot: bool,
}

/// What a frame asks for that has to wait until the workspace is unlocked.
#[derive(Default)]
pub struct Ask {
    pub sync: Option<bool>,
    pub monitor: Option<bool>,
    pub level: Option<f32>,
    /// One lane, or `Some(None)` for the whole loop.
    pub drag: Option<Option<usize>>,
    pub export: bool,
    pub job: Option<Job>,
}

pub struct Desk<'a> {
    pub p: &'a Parameters,
    pub w: &'a mut Workspace,
    pub panel: &'a mut Panel,
    pub c: &'static Palette,
    pub ask: Ask,
}

/// The numbers of the pattern setup.
#[derive(Clone, Copy, PartialEq)]
pub enum Dial {
    Key,
    Tempo,
    Complexity,
    Density,
    Variation,
    Low,
    High,
}
impl Dial {
    pub fn name(self) -> &'static str {
        match self {
            Dial::Key => "Root key",
            Dial::Tempo => "Tempo",
            Dial::Complexity => "Complexity",
            Dial::Density => "Density",
            Dial::Variation => "Variation",
            Dial::Low => "Low octave",
            Dial::High => "High octave",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            Dial::Key => "Choose the root note for the next generation.",
            Dial::Tempo => "Set the tempo for generation, preview and MIDI export.",
            Dial::Complexity => "From simple repeating motifs to intricate counterpoint",
            Dial::Density => {
                "Space between notes, from sparse phrases to nearly continuous sixteenths"
            }
            Dial::Variation => "Rhythmic variation, syncopation and offbeat accents",
            Dial::Low => "Lowest octave for the next generation.",
            Dial::High => "Highest octave for the next generation.",
        }
    }
    pub fn range(self, s: &Settings) -> RangeInclusive<f64> {
        match self {
            Dial::Key => 0.0..=11.,
            Dial::Tempo => 80.0..=200.,
            Dial::Low => 1.0..=7.,
            Dial::High => s.low as f64..=8.,
            _ => 1.0..=10.,
        }
    }
    pub fn get(self, s: &Settings) -> f64 {
        match self {
            Dial::Key => s.key as f64,
            Dial::Tempo => s.bpm as f64,
            Dial::Complexity => s.complexity as f64,
            Dial::Density => s.density as f64,
            Dial::Variation => s.variation as f64,
            Dial::Low => s.low as f64,
            Dial::High => s.high as f64,
        }
    }
    pub fn set(self, s: &mut Settings, v: f64) {
        match self {
            Dial::Key => s.key = v as usize,
            Dial::Tempo => s.bpm = v as u16,
            Dial::Complexity => s.complexity = v as u8,
            Dial::Density => s.density = v as u8,
            Dial::Variation => s.variation = v as u8,
            Dial::Low => s.low = v as u8,
            Dial::High => s.high = v as u8,
        }
        s.high = s.high.max(s.low);
    }
    /// Reads and writes the value for egui's own sliders and number fields.
    pub fn link(self, s: &mut Settings) -> impl FnMut(Option<f64>) -> f64 + '_ {
        move |v| {
            if let Some(v) = v {
                self.set(s, v.round());
            }
            self.get(s)
        }
    }
}

const LEVEL: RangeInclusive<f64> = -48.0..=6.;
const LANE_LEVEL: RangeInclusive<f64> = -36.0..=6.;

/// Tells the tests which controls a skin shows, and where.
#[cfg_attr(not(test), allow(unused_variables))]
fn mark(ui: &Ui, name: &str, r: Rect) {
    #[cfg(test)]
    ui.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(String, Rect)>>(Id::NULL)
            .push((name.into(), r));
    });
}

/// A control to click. `name` identifies it and `text` is what the painter writes.
fn press(
    ui: &Ui,
    r: Rect,
    (name, text): (&str, &str),
    on: bool,
    tip: impl Into<WidgetText>,
    paint: impl FnOnce(&Ui, &Hit),
) -> bool {
    mark(ui, name, r);
    let response = ui.interact(r, Id::new(name), Sense::click());
    let hot = response.hovered() || response.has_focus();
    paint(ui, &Hit { r, text, on, hot });
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tip)
        .clicked()
}

/// A control to drag out of the window.
fn grab(
    ui: &Ui,
    r: Rect,
    (name, text): (&str, &str),
    tip: impl Into<WidgetText>,
    paint: impl FnOnce(&Ui, &Hit),
) -> Response {
    mark(ui, name, r);
    let response = ui.interact(r, Id::new(name), Sense::click_and_drag());
    let hot = response.hovered();
    let on = false;
    paint(ui, &Hit { r, text, on, hot });
    response
        .on_hover_cursor(CursorIcon::Grab)
        .on_hover_text(tip)
}

/// A value moved along `track`, or without one turned like a knob. Arrow keys move it when it has
/// focus. Returns the value and whether to highlight the control.
#[allow(clippy::too_many_arguments)]
fn turn(
    ui: &Ui,
    r: Rect,
    name: &str,
    track: Option<Rangef>,
    range: RangeInclusive<f64>,
    step: f64,
    value: f64,
    tip: &str,
) -> (f64, bool) {
    mark(ui, name, r);
    let id = Id::new((name, "turn"));
    let response = ui.interact(r, id, Sense::click_and_drag());
    let mut v = value;
    if let Some(track) = track {
        let held = response.is_pointer_button_down_on() || response.clicked();
        if let Some(at) = response.interact_pointer_pos().filter(|_| held) {
            let track = track.min as f64..=track.max as f64;
            v = remap(at.x as f64, track, range.clone());
        }
    } else if response.dragged() {
        // Slow movements add up between frames, so keep the value before rounding.
        let exact = ui.data(|d| d.get_temp(id));
        v = exact.filter(|_| !response.drag_started()).unwrap_or(value);
        let moved = response.drag_delta();
        v += (moved.x - moved.y) as f64 * (range.end() - range.start()) / 160.;
        v = v.clamp(*range.start(), *range.end());
        ui.data_mut(|d| d.insert_temp(id, v));
    }
    if response.has_focus() {
        let arrows = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(id, arrows));
        let count = |key| ui.input(|i| i.num_presses(key)) as f64;
        v += step * (count(Key::ArrowUp) + count(Key::ArrowRight));
        v -= step * (count(Key::ArrowDown) + count(Key::ArrowLeft));
    }
    let hot = response.hovered() || response.dragged() || response.has_focus();
    response
        .on_hover_cursor(if track.is_some() {
            CursorIcon::ResizeHorizontal
        } else {
            CursorIcon::ResizeVertical
        })
        .on_hover_text(tip);
    let v = ((v / step).round() * step).clamp(*range.start(), *range.end());
    (v, hot)
}

/// Where a value sits between the ends of its range.
fn part(v: f64, range: RangeInclusive<f64>) -> f32 {
    remap_clamp(v, range, 0.0..=1.) as f32
}

/// Font, colour and alignment of a number without a frame.
pub type Bare = (FontId, Color32, Align);

/// A number to drag, or to click and type. `None` keeps egui's framed look.
fn number(
    ui: &mut Ui,
    r: Rect,
    name: &str,
    value: DragValue,
    tip: &str,
    look: Option<Bare>,
) -> Response {
    mark(ui, name, r);
    let align = look.as_ref().map_or(Align::Center, |l| l.2);
    let layout = match align {
        Align::Min => Layout::left_to_right(Align::Center),
        Align::Center => Layout::centered_and_justified(Direction::TopDown),
        Align::Max => Layout::right_to_left(Align::Center),
    };
    let layout = layout.with_main_align(align);
    let builder = UiBuilder::new().max_rect(r).layout(layout);
    let mut child = ui.new_child(builder.id_salt((name, "number")));
    if let Some((font, color, _)) = look {
        let style = child.style_mut();
        style.text_styles.insert(TextStyle::Button, font);
        style.spacing.button_padding = Vec2::ZERO;
        style.spacing.interact_size = r.size();
        let v = &mut style.visuals;
        v.override_text_color = Some(color);
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.weak_bg_fill = Color32::TRANSPARENT;
            w.bg_stroke = Stroke::NONE;
            w.expansion = 0.;
        }
        v.widgets.hovered.weak_bg_fill = color.gamma_multiply(0.14);
    }
    child.add(value).on_hover_text(tip)
}

impl Desk<'_> {
    pub fn set(&mut self) -> &mut Settings {
        &mut self.w.project.settings
    }

    // Transport.

    pub fn play(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let host = self.p.host_bpm.load(Relaxed);
        let playing = self.p.preview.load(Relaxed) || host > 0.;
        let text = if playing { "Stop" } else { "Preview" };
        let tip = if host > 0. {
            "Stop following the DAW and turn off Host sync."
        } else if playing {
            "Stop local playback."
        } else {
            "Loop the arrangement at the pattern tempo."
        };
        if press(ui, r, ("Preview", text), playing, tip, paint) {
            if host > 0. {
                self.ask.sync = Some(false);
            }
            self.p.preview.store(!playing, Relaxed);
        }
    }
    pub fn sync(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let on = self.p.sync.value();
        let tip = "Follow DAW play, stop, position and tempo. Preview uses the pattern tempo.";
        if press(ui, r, ("Host sync", "Host sync"), on, tip, paint) {
            self.ask.sync = Some(!on);
        }
    }
    pub fn kick(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let kick = &mut self.w.project.kick;
        let tip = "Four-on-the-floor reference kick. Audio only.";
        if press(ui, r, ("Kick", "Kick"), *kick, tip, paint) {
            *kick = !*kick;
        }
    }
    pub fn monitor(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let on = self.p.monitor.value();
        let tip = "Turn off internal sound to drive other instruments with MIDI.";
        if press(ui, r, ("Monitor", "Monitor"), on, tip, paint) {
            self.ask.monitor = Some(!on);
        }
    }
    const LEVEL_TIP: &'static str =
        "Master volume of the built-in sounds. MIDI velocity stays the same.";
    pub fn level(
        &mut self,
        ui: &Ui,
        r: Rect,
        track: Option<Rangef>,
        paint: impl FnOnce(&Ui, f32, bool),
    ) {
        let old = self.p.level.value() as f64;
        let (v, hot) = turn(ui, r, "Output", track, LEVEL, 0.1, old, Self::LEVEL_TIP);
        paint(ui, part(v, LEVEL), hot);
        if (v - old).abs() > 0.05 {
            self.ask.level = Some(v as f32);
        }
    }
    pub fn level_number(&mut self, ui: &mut Ui, r: Rect, prefix: &str, look: Option<Bare>) {
        let mut gain = self.p.level.value();
        let value = DragValue::new(&mut gain)
            .prefix(prefix)
            .range(LEVEL)
            .speed(0.2)
            .fixed_decimals(1)
            .suffix(" dB");
        if number(ui, r, "Output", value, Self::LEVEL_TIP, look).changed() {
            self.ask.level = Some(gain);
        }
    }
    #[cfg(not(windows))]
    pub fn size(&mut self, _: &mut Ui, _: Rect, _: impl FnOnce(&Ui, &Hit)) {}
    #[cfg(windows)]
    pub fn size(&mut self, ui: &mut Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let p = self.p;
        let mut choice = p.view.choice();
        self.choose(
            ui,
            r,
            ("Interface size", &format!("{}%", p.view.percent())),
            "Interface size. Larger sizes stay sharp and apply to every project.",
            paint,
            |ui| {
                ui.selectable_value(&mut choice, 0, "Auto")
                    .on_hover_text("Pick a comfortable size for this screen.");
                let cap = p.view.cap.load(Relaxed);
                for size in windows_ui::SIZES.into_iter().filter(|s| *s <= cap) {
                    ui.selectable_value(&mut choice, size, format!("{size}%"))
                        .on_hover_text("Redraw text and shapes sharply at this size.");
                }
            },
        );
        if choice != p.view.choice() {
            if let Err(e) = p.view.choose(choice) {
                self.w.error = true;
                self.w.status = format!("Size applied, but it could not be saved: {e}");
            }
        }
    }
    pub fn settings(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let tip = "Choose a skin, read tips and see the installed version.";
        if press(ui, r, ("Settings", "Settings"), false, tip, paint) {
            self.panel.settings = true;
        }
    }
    pub fn export(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let tip = "Save all generated tracks as a four-bar multitrack MIDI file.";
        if press(ui, r, ("Export MIDI", "Export"), false, tip, paint) {
            self.ask.export = true;
        }
    }
    #[cfg(not(windows))]
    pub fn drag_all(&mut self, _: &Ui, _: Rect, _: impl FnOnce(&Ui, &Hit)) {}
    #[cfg(windows)]
    pub fn drag_all(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let tip = "Drag the complete arrangement into FL Studio. Use the drag handle of a track for just that part.";
        let held = grab(ui, r, ("Drag MIDI", "Drag MIDI"), tip, paint);
        if held.drag_started_by(PointerButton::Primary) {
            self.ask.drag = Some(None);
        }
    }

    // Pattern setup.

    /// A menu. egui's own box handles it, unseen unless the skin is the original.
    fn choose(
        &self,
        ui: &mut Ui,
        r: Rect,
        (name, text): (&str, &str),
        tip: &str,
        paint: impl FnOnce(&Ui, &Hit),
        menu: impl FnOnce(&mut Ui),
    ) {
        mark(ui, name, r);
        let native = self.panel.skin == Skin::Original;
        let mut child = ui.new_child(UiBuilder::new().max_rect(r).id_salt(name));
        if !native {
            child.set_opacity(0.);
        }
        child.spacing_mut().interact_size.y = r.height();
        let response = ComboBox::from_id_salt(name)
            .width(r.width())
            .height(360.)
            .truncate()
            .selected_text(text)
            .show_ui(&mut child, menu)
            .response;
        if !native {
            let hot = response.hovered() || response.has_focus();
            let on = false;
            paint(ui, &Hit { r, text, on, hot });
        }
        response.on_hover_text(tip);
    }
    pub fn key(&mut self, ui: &mut Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let mut key = self.set().key;
        let names = (Dial::Key.name(), KEYS[key]);
        self.choose(ui, r, names, Dial::Key.tip(), paint, |ui| {
            for (i, name) in KEYS.iter().enumerate() {
                ui.selectable_value(&mut key, i, *name)
                    .on_hover_text(format!("Use {name} as the tonal center."));
            }
        });
        self.set().key = key;
    }
    pub fn scale(&mut self, ui: &mut Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let mut scale = self.set().scale;
        let names = ("Scale", SCALES[scale].0);
        let tip = "Limit the next generation to notes in this scale.";
        self.choose(ui, r, names, tip, paint, |ui| {
            for (i, (name, steps)) in SCALES.iter().enumerate() {
                ui.selectable_value(&mut scale, i, *name)
                    .on_hover_text(format!("Semitones above the root: {steps:?}"));
            }
        });
        self.set().scale = scale;
    }
    pub fn dial(
        &mut self,
        ui: &Ui,
        r: Rect,
        dial: Dial,
        track: Option<Rangef>,
        paint: impl FnOnce(&Ui, f32, bool),
    ) {
        let s = self.set();
        let (range, old) = (dial.range(s), dial.get(s));
        let (v, hot) = turn(
            ui,
            r,
            dial.name(),
            track,
            range.clone(),
            1.,
            old,
            dial.tip(),
        );
        if v != old {
            dial.set(s, v);
        }
        paint(ui, part(v, range), hot);
    }
    pub fn dial_number(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        dial: Dial,
        (prefix, suffix): (&str, &str),
        look: Option<Bare>,
    ) {
        let s = self.set();
        let range = dial.range(s);
        let value = DragValue::from_get_set(dial.link(s))
            .range(range)
            .fixed_decimals(0)
            .prefix(prefix)
            .suffix(suffix);
        number(ui, r, dial.name(), value, dial.tip(), look);
    }
    /// Both octaves on one track. Each half around a handle moves that handle.
    pub fn octaves(&mut self, ui: &Ui, r: Rect, track: Rangef, paint: impl FnOnce(&Ui, f32, f32)) {
        let s = self.set();
        let at = |octave: u8| remap(octave as f32, 1.0..=8., track.min..=track.max);
        let split = (at(s.low) + at(s.high)) / 2.;
        for (dial, side) in [
            (Dial::Low, Rect::everything_left_of(split)),
            (Dial::High, Rect::everything_right_of(split)),
        ] {
            let old = dial.get(s);
            let (v, _) = turn(
                ui,
                r.intersect(side),
                dial.name(),
                Some(track),
                1.0..=8.,
                1.,
                old,
                dial.tip(),
            );
            let limit = dial.range(s);
            let v = v.clamp(*limit.start(), *limit.end());
            if v != old {
                dial.set(s, v);
            }
        }
        paint(ui, at(s.low), at(s.high));
    }
    pub fn blend_help(&self, ui: &Ui, r: Rect) {
        ui.interact(r, Id::new("blend_help"), Sense::hover())
            .on_hover_text("Primary sets the key, scale and melody. A B2B partner contributes rhythm and acid phrasing. The two presets share a tempo and track selection.");
    }
    pub fn swap(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let tip = "Swap melodic and rhythmic roles";
        if press(ui, r, ("Swap", "Swap"), false, tip, paint) {
            let s = self.set();
            if let [a, Some(b)] = s.artists {
                s.apply_artists([Some(b), a]);
            }
        }
    }
    pub fn clear(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let tip = "Remove both artist presets. A direction you typed stays.";
        if press(ui, r, ("Clear", "Clear"), false, tip, paint) {
            self.set().apply_artists([None; 2]);
        }
    }
    /// `paint` gets the artist's name with `on` set, or an invitation to pick one.
    pub fn artist(&mut self, ui: &mut Ui, r: Rect, j: usize, paint: impl FnOnce(&Ui, &Hit)) {
        let mut pair = self.set().artists;
        let on = pair[j].is_some();
        let (name, empty, help) = [
            (
                "Primary artist",
                "Choose artist",
                "Choose a preset for the key, scale and melodic style.",
            ),
            (
                "B2B artist",
                "Add partner",
                "Add a second preset to blend rhythm and acid phrasing.",
            ),
        ][j];
        let text = pair[j].map_or(empty, |i| ARTISTS[i].name.as_str());
        let tip = pair[j].map_or(help, |i| ARTISTS[i].style_description.as_str());
        let paint = |ui: &Ui, h: &Hit| paint(ui, &Hit { on, ..*h });
        self.choose(ui, r, (name, text), tip, paint, |ui| {
            if ui
                .selectable_label(pair[j].is_none(), "None")
                .on_hover_text("Remove this artist from the blend.")
                .clicked()
            {
                pair[j] = None;
            }
            for (i, a) in ARTISTS.iter().enumerate() {
                if pair[1 - j] == Some(i) {
                    continue;
                }
                if ui
                    .selectable_label(pair[j] == Some(i), &a.name)
                    .on_hover_text(format!("{}\n{}", a.era, a.style_description))
                    .clicked()
                {
                    pair[j] = Some(i);
                }
            }
        });
        if pair != self.set().artists {
            self.set().apply_artists(pair);
        }
    }
    pub fn select(&mut self, ui: &Ui, r: Rect, i: usize, paint: impl FnOnce(&Ui, &Hit)) {
        let role = [
            "melodic hook",
            "rolling low bass",
            "kick and bass sequence",
            "arpeggiated bass",
            "cascading arpeggio",
            "resonant acid line",
            "sustained chords",
            "synth counterpoint",
            "repeating modular pattern",
            "laser effects and risers",
            "sustained root and fifth",
        ][i];
        let tip = format!("Toggle the {role} for the next generation. Keep at least one part.");
        let on = &mut self.set().selected;
        let name = format!("Generate {}", TRACKS[i]);
        if press(ui, r, (&name, TRACKS[i]), on[i], tip, paint)
            && (!on[i] || on.iter().filter(|x| **x).count() > 1)
        {
            on[i] = !on[i];
        }
    }
    pub fn select_all(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let on = &mut self.set().selected;
        let all = on.iter().all(|x| *x);
        let (text, tip) = if all {
            ("Lead only", "Keep only the lead selected for generation.")
        } else {
            ("Select all", "Select all 11 parts for the next generation.")
        };
        if press(ui, r, ("Select all", text), false, tip, paint) {
            *on = [!all; N];
            on[0] = true;
        }
    }

    // The loop.

    /// Tracks, notes, and the tempo of the DAW while it leads.
    pub fn summary(&self) -> String {
        let song = &self.w.project.song;
        let count = song.tracks.iter().filter(|t| !t.is_empty()).count();
        let host = self.p.host_bpm.load(Relaxed);
        let mut text = format!("{count} tracks, {} notes", song.count());
        if host > 0. {
            text += &format!(", {host:.1} BPM");
        }
        text
    }
    pub fn active(&self, i: usize) -> bool {
        !self.w.project.song.tracks[i].is_empty()
    }
    /// The step under the playhead, counted in sixteenths.
    pub fn playhead(&self) -> Option<f32> {
        Some(self.p.step.load(Relaxed)).filter(|s| *s >= 0.)
    }
    pub fn reset_mix(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let tip = "Restore track levels and clear all mutes and solos.";
        if press(ui, r, ("Reset mix", "Reset mix"), false, tip, paint) {
            self.w.project.mix = Default::default();
        }
    }
    pub fn mute(&mut self, ui: &Ui, r: Rect, i: usize, paint: impl FnOnce(&Ui, &Hit)) {
        let m = &mut self.w.project.mix[i];
        let tip = "Silence this lane in playback and live MIDI. Export still includes it.";
        let name = format!("Mute {}", TRACKS[i]);
        if press(ui, r, (&name, "M"), m.mute, tip, paint) {
            m.mute = !m.mute;
        }
    }
    pub fn solo(&mut self, ui: &Ui, r: Rect, i: usize, paint: impl FnOnce(&Ui, &Hit)) {
        let m = &mut self.w.project.mix[i];
        let tip = "Play only soloed lanes. You can solo several together.";
        let name = format!("Solo {}", TRACKS[i]);
        if press(ui, r, (&name, "S"), m.solo, tip, paint) {
            m.solo = !m.solo;
        }
    }
    const DB_TIP: &'static str = "Drag to set preview level in dB";
    pub fn fader(
        &mut self,
        ui: &Ui,
        r: Rect,
        i: usize,
        track: Rangef,
        paint: impl FnOnce(&Ui, f32),
    ) {
        let db = &mut self.w.project.mix[i].db;
        let name = format!("Level {}", TRACKS[i]);
        let (v, _) = turn(
            ui,
            r,
            &name,
            Some(track),
            LANE_LEVEL,
            1.,
            *db as f64,
            Self::DB_TIP,
        );
        *db = v as i8;
        paint(ui, part(v, LANE_LEVEL));
    }
    pub fn db(&mut self, ui: &mut Ui, r: Rect, i: usize, look: Option<Bare>) {
        let db = &mut self.w.project.mix[i].db;
        let value = DragValue::new(db).range(LANE_LEVEL).speed(0.25);
        let name = format!("Level {}", TRACKS[i]);
        number(ui, r, &name, value, Self::DB_TIP, look);
    }
    pub fn drag(&mut self, ui: &Ui, r: Rect, i: usize, paint: impl FnOnce(&Ui, &Hit)) {
        let track = TRACKS[i];
        let tip = format!(
            "Drag only {track} into your DAW as a MIDI file. Channel {}.",
            channel(i as u8) + 1
        );
        let name = format!("Drag {track}");
        if grab(ui, r, (&name, "Drag"), tip, paint).drag_started_by(PointerButton::Primary) {
            self.ask.drag = Some(Some(i));
        }
    }
    /// The name of a track, which can be dragged too. Returns whether it was clicked.
    pub fn name(&mut self, ui: &Ui, r: Rect, i: usize, hint: &str) -> bool {
        let track = TRACKS[i];
        let active = self.active(i);
        let tip = if active {
            format!(
                "{hint}Drag {track} MIDI into the DAW  •  Channel {}  •  {} notes",
                channel(i as u8) + 1,
                self.w.project.song.tracks[i].len()
            )
        } else {
            format!("{hint}{track} is not in this loop.")
        };
        let name = format!("Track {track}");
        let held = grab(ui, r, (&name, track), tip, |_, _| ());
        if active && held.drag_started_by(PointerButton::Primary) {
            self.ask.drag = Some(Some(i));
        }
        held.clicked()
    }
    /// How far a note sits above the middle of its lane, from -0.5 to 0.5.
    pub fn rise(&self, i: usize) -> impl Fn(&Note) -> f32 {
        let pitches = || self.w.project.song.tracks[i].iter().map(|n| n.pitch);
        let low = pitches().min().unwrap_or(0) as f32;
        let high = pitches().max().unwrap_or(0) as f32;
        move |n: &Note| (n.pitch as f32 - (low + high) * 0.5) / (high - low).max(7.)
    }
    /// The notes of a lane, each one clickable.
    pub fn notes(
        &self,
        ui: &Ui,
        i: usize,
        place: impl Fn(&Note) -> Rect,
        color: impl Fn(&Note) -> Color32,
        (hot, round): (Color32, u8),
    ) {
        for n in &self.w.project.song.tracks[i] {
            let bar = place(n);
            let id = Id::new(("note", i, n.start, n.pitch));
            let response = ui
                .interact(bar.expand2(vec2(0., 1.5)), id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let color = if response.hovered() { hot } else { color(n) };
            ui.painter().rect_filled(bar, round, color);
            if response.clicked() {
                self.p.audition(i, *n);
            }
            if response.hovered() {
                response.on_hover_text(format!(
                    "{}   •   Step {}{}   •   {} × 1/32   •   Velocity {}\nClick to audition",
                    pitch_name(n.pitch),
                    n.start / 2 + 1,
                    if n.start % 2 == 1 { "½" } else { "" },
                    n.len,
                    n.vel
                ));
            }
        }
    }

    // Generator.

    pub fn provider(&mut self, ui: &Ui, r: Rect, j: usize, paint: impl FnOnce(&Ui, &Hit)) {
        let p = Provider::ALL[j];
        let on = self.set().providers().any(|x| x == p);
        let i = p as usize;
        let app = self.panel.auto[i];
        let idle = !self.w.busy && self.panel.check_task.is_none();
        let usage = &mut self.w.usage[i];
        let old = usage.asked.is_none_or(|t| t.elapsed().as_secs() >= 60);
        if app && old && idle && ui.rect_contains_pointer(r) {
            usage.asked = Some(std::time::Instant::now());
            self.panel.check_task = Some(ai::Task::Usage(p));
        }
        let tip = format!(
            "Toggle providers. Select multiple to compose together.\n\n{}",
            usage.describe(p, app)
        );
        if press(ui, r, (p.name(), p.name()), on, tip, paint) {
            self.set().toggle(p);
        }
    }
    pub fn model(&self, ui: &Ui, r: Rect, font: FontId) {
        let s = &self.w.project.settings;
        let p = s.provider;
        let text = if !s.partners.is_empty() {
            format!("{} providers in parallel", s.providers().count())
        } else if p == Provider::Codex && s.models[1] == p.model() {
            "GPT-6.3 Astra".into()
        } else {
            s.models[p as usize].clone()
        };
        mark(ui, "Model", r);
        lines(ui, r, font, self.c.sub, text, 1);
        ui.interact(r, Id::new("model_help"), Sense::hover())
            .on_hover_ui(|ui| {
                for provider in s.providers() {
                    let model = &s.models[provider as usize];
                    ui.label(format!("{}  •  {model}", provider.name()));
                }
                ui.colored_label(self.c.sub, "Change models in API settings.");
            });
    }
    pub fn api(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let tip = "Connect each provider, browse available models and select one per provider.";
        if press(ui, r, ("API settings", "API settings"), false, tip, paint) {
            self.panel.setup = Some(self.w.project.settings.provider);
            self.panel.filter.clear();
            self.panel.key_error = false;
        }
    }
    /// The direction text, in the first of `sizes` at which it fits. The last one scrolls.
    pub fn prompt(&mut self, ui: &mut Ui, r: Rect, family: FontFamily, sizes: &[f32]) {
        mark(ui, "Prompt", r);
        let (ink, sub) = (self.c.ink, self.c.sub);
        let hint = "Describe your Goa loop, e.g. spiralling acid, octave answers, rolling bass…";
        let prompt = &mut self.set().prompt;
        let shown = if prompt.is_empty() {
            hint
        } else {
            prompt.as_str()
        };
        let mut font = FontId::default();
        for size in sizes {
            font = FontId::new(*size, family.clone());
            let width = r.width() - 12.;
            let text = ui.fonts(|f| f.layout(shown.into(), font.clone(), ink, width));
            if text.size().y <= r.height() {
                break;
            }
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(r).id_salt("prompt"));
        ScrollArea::vertical()
            .min_scrolled_height(r.height())
            .max_height(r.height())
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.add(
                    TextEdit::multiline(prompt)
                        .desired_width(f32::INFINITY)
                        .desired_rows(1)
                        .min_size(vec2(0., r.height()))
                        .margin(Margin::ZERO)
                        .frame(false)
                        .font(font)
                        .text_color(ink)
                        .char_limit(1200)
                        .hint_text(RichText::new(hint).color(sub)),
                )
                .on_hover_text("Describe an original musical direction. Every selected provider receives this text.");
            });
    }
    /// `on` while a request runs.
    pub fn generate(&mut self, ui: &Ui, r: Rect, paint: impl FnOnce(&Ui, &Hit)) {
        let w = &mut *self.w;
        let text = if w.busy { "Generating…" } else { "Generate" };
        let tip = "Request a new four-bar loop from the selected providers. It may cost API credit or count towards your plan.";
        if !press(ui, r, ("Generate", text), w.busy, tip, paint) || w.busy {
            return;
        }
        let s = &w.project.settings;
        let mut requests = Vec::new();
        for provider in s.providers() {
            if self.panel.auto[provider as usize] {
                requests.push((provider, None));
                continue;
            }
            let key = self.panel.key(provider).trim().to_owned();
            if !valid_key(&key) {
                self.panel.setup = Some(provider);
                self.panel.key_error = false;
                w.error = true;
                w.status = format!("Enter a {} key or set {}.", provider.name(), provider.env());
                return;
            }
            requests.push((provider, Some(key)));
        }
        let names: Vec<_> = s.providers().map(Provider::name).collect();
        self.ask.job = Some(Job {
            id: w.version,
            settings: s.clone(),
            requests,
        });
        w.busy = true;
        w.error = false;
        w.status = format!(
            "Waiting for {}  •  Current pattern stays playable",
            names.join(" + ")
        );
    }
    /// What the plugin is doing. The full text shows on hover.
    pub fn status(&self, ui: &Ui, r: Rect, size: f32, rows: usize) {
        mark(ui, "Status", r);
        let (c, w) = (self.c, &self.w);
        let font = FontId::proportional(size);
        let first = if rows > 1 {
            r.top() + ui.fonts(|f| f.row_height(&font)) / 2.
        } else {
            r.center().y
        };
        let dot = pos2(r.left() + 4., first);
        if w.busy {
            let area = Rect::from_center_size(dot + vec2(1., 0.), Vec2::splat(11.));
            Spinner::new().color(c.note).paint_at(ui, area);
        } else {
            let color = if w.error { c.warn } else { c.note };
            ui.painter().circle_filled(dot, 3.2, color);
        }
        let color = if w.error { c.warn } else { c.sub };
        let text = r.with_min_x(r.left() + 15.);
        lines(ui, text, font, color, w.status.clone(), rows);
        ui.interact(r, Id::new("status"), Sense::hover())
            .on_hover_text(&w.status);
    }
}

/// Text on at most `rows` lines. A single line is centred vertically.
pub fn lines(ui: &Ui, r: Rect, font: FontId, color: Color32, text: String, rows: usize) {
    let mut job = text::LayoutJob::simple(text, font, color, r.width());
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    let galley = ui.fonts(|f| f.layout_job(job));
    let y = if rows == 1 {
        (r.height() - galley.size().y) / 2.
    } else {
        0.
    };
    ui.painter().galley(r.min + vec2(0., y), galley, color);
}
