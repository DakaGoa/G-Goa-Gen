use super::*;
use crate::{
    ai::{Job, Provider},
    music::*,
};
use nih_plug_egui::egui::*;
use std::f32::consts::TAU;

pub const WIDTH: u32 = 1120;
pub const HEIGHT: u32 = 704;
const BASE: Color32 = rgb(10, 14, 18);
const PANEL: Color32 = rgb(19, 25, 31);
const FIELD: Color32 = rgb(29, 37, 45);
const LINE: Color32 = rgb(43, 54, 64);
const INK: Color32 = rgb(234, 241, 244);
const SUB: Color32 = rgb(160, 176, 190);
const MINT: Color32 = rgb(66, 234, 182);
const ORANGE: Color32 = rgb(255, 166, 95);
const COLORS: [Color32; N] = [
    MINT,
    rgb(203, 143, 255),
    rgb(149, 151, 255),
    rgb(185, 151, 255),
    rgb(99, 180, 255),
    ORANGE,
    rgb(255, 142, 191),
    rgb(85, 224, 244),
    rgb(245, 209, 106),
    rgb(238, 130, 255),
    rgb(255, 111, 137),
];
const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn label(ui: &Ui, x: f32, y: f32, size: f32, color: Color32, text: impl ToString) {
    ui.painter().text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(size),
        color,
    );
}
fn line(ui: &Ui, x: f32, y: f32, w: f32) {
    ui.painter().hline(x..=x + w, y, Stroke::new(1.0f32, LINE));
}
fn panel(ui: &Ui, bounds: Rect) {
    ui.painter().rect(
        bounds,
        10,
        PANEL,
        Stroke::new(1.0f32, LINE),
        StrokeKind::Inside,
    );
}
fn button(ui: &mut Ui, bounds: Rect, name: &str, active: bool, color: Color32) -> Response {
    let hover = ui.rect_contains_pointer(bounds);
    let fill = if active {
        PANEL.lerp_to_gamma(color, if hover { 0.26 } else { 0.13 })
    } else if hover {
        LINE
    } else {
        FIELD
    };
    let border = if active {
        PANEL.lerp_to_gamma(color, 0.48)
    } else {
        LINE
    };
    ui.put(
        bounds,
        Button::new(RichText::new(name).size(13.).color(if active {
            color
        } else if hover {
            INK
        } else {
            SUB
        }))
        .fill(fill)
        .stroke((1., border))
        .corner_radius(5),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}
fn primary(ui: &mut Ui, bounds: Rect, name: &str) -> Response {
    let fill = if ui.rect_contains_pointer(bounds) {
        rgb(112, 251, 203)
    } else {
        MINT
    };
    ui.put(
        bounds,
        Button::new(RichText::new(name).strong().color(BASE).size(15.))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(6),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

pub fn configure(ctx: &Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BASE;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0f32, LINE);
    v.override_text_color = Some(INK);
    v.extreme_bg_color = BASE;
    v.faint_bg_color = FIELD;
    v.widgets.inactive.bg_fill = FIELD;
    v.widgets.inactive.weak_bg_fill = FIELD;
    v.widgets.hovered.weak_bg_fill = LINE;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0f32, MINT);
    v.widgets.active.bg_stroke = Stroke::new(1.0f32, MINT);
    v.selection.bg_fill = rgb(18, 100, 83);
    v.selection.stroke = Stroke::new(1.0f32, MINT);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.button_padding = vec2(6., 3.);
        s.spacing.interact_size.y = 22.;
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(13.));
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(13.));
    });
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}

fn logo(ui: &Ui) {
    let p = ui.painter();
    let center = pos2(43., 32.);
    for i in 0..12 {
        let a = i as f32 * TAU / 12.;
        let point = |da: f32, r: f32| center + Vec2::angled(a + da) * r;
        p.add(Shape::closed_line(
            vec![
                point(0., 6.),
                point(-0.34, 13.),
                point(0., 22.),
                point(0.34, 13.),
            ],
            Stroke::new(1.25f32, if i % 2 == 0 { MINT } else { rgb(39, 166, 153) }),
        ));
    }
    p.circle_filled(center, 3.3, MINT);
    label(ui, 78., 31., 26., INK, "Goa-Gen");
    label(ui, 194., 33., 14., MINT, "AI MIDI");
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

fn header(ui: &mut Ui, p: &Parameters, setter: &ParamSetter, kick: &mut bool) -> bool {
    ui.painter()
        .rect_filled(rect(0., 0., 1120., 64.), 0, rgb(14, 20, 25));
    line(ui, 0., 63., 1120.);
    logo(ui);
    let host = p.host_bpm.load(Relaxed);
    let playing = p.preview.load(Relaxed) || host > 0.;
    let play = rect(343., 15., 104., 34.);
    if button(
        ui,
        play,
        if playing { "     Stop" } else { "     Preview" },
        true,
        MINT,
    )
    .on_hover_text(if host > 0. {
        "Stop following the DAW and turn off Host sync."
    } else if playing {
        "Stop local playback."
    } else {
        "Loop the arrangement at the pattern tempo."
    })
    .clicked()
    {
        if host > 0. {
            set(setter, &p.sync, false);
        }
        p.preview.store(!playing, Relaxed);
    }
    let pt = pos2(361., 32.);
    if playing {
        ui.painter()
            .rect_filled(Rect::from_center_size(pt, vec2(9., 9.)), 1, MINT);
    } else {
        ui.painter().add(Shape::convex_polygon(
            vec![pt + vec2(-4., -6.), pt + vec2(6., 0.), pt + vec2(-4., 6.)],
            MINT,
            Stroke::NONE,
        ));
    }
    if button(
        ui,
        rect(455., 15., 92., 34.),
        "Host sync",
        p.sync.value(),
        MINT,
    )
    .on_hover_text("Follow DAW play, stop, position and tempo. Preview uses the pattern tempo.")
    .clicked()
    {
        set(setter, &p.sync, !p.sync.value());
    }
    if button(ui, rect(555., 15., 56., 34.), "Kick", *kick, MINT)
        .on_hover_text("Four-on-the-floor reference kick. Audio only.")
        .clicked()
    {
        *kick = !*kick;
    }
    if button(
        ui,
        rect(619., 15., 78., 34.),
        "Monitor",
        p.monitor.value(),
        MINT,
    )
    .on_hover_text("Turn off internal sound to drive other instruments with MIDI.")
    .clicked()
    {
        set(setter, &p.monitor, !p.monitor.value());
    }
    let mut gain = p.level.value();
    if ui
        .put(
            rect(705., 15., 92., 34.),
            DragValue::new(&mut gain)
                .prefix("Out  ")
                .range(-48.0..=6.)
                .speed(0.2)
                .fixed_decimals(1)
                .suffix(" dB"),
        )
        .on_hover_text("Master volume of the built-in sounds. MIDI velocity stays the same.")
        .changed()
    {
        set(setter, &p.level, gain);
    }
    #[cfg(windows)]
    size_menu(ui, p);
    let export = primary(ui, rect(946., 14., 158., 36.), "     Export MIDI")
        .on_hover_text("Save all generated tracks as a four-bar multitrack MIDI file.")
        .clicked();
    let pen = Stroke::new(1.6f32, BASE);
    ui.painter().vline(968., 24.0..=34., pen);
    ui.painter().add(Shape::line(
        vec![pos2(963., 30.), pos2(968., 35.), pos2(973., 30.)],
        pen,
    ));
    ui.painter().hline(961.0..=975., 39., pen);
    export
}

#[cfg(windows)]
fn size_menu(ui: &mut Ui, p: &Parameters) {
    let view = &p.view;
    let mut choice = view.choice();
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect(805., 15., 64., 34.))
            .id_salt("size"),
    );
    child.spacing_mut().interact_size.y = 34.;
    ComboBox::from_id_salt("size")
        .width(64.)
        .selected_text(format!("{}%", view.percent()))
        .show_ui(&mut child, |ui| {
            ui.selectable_value(&mut choice, 0, "Auto")
                .on_hover_text("Pick a comfortable size for this screen.");
            let cap = view.cap.load(Relaxed);
            for size in windows_ui::SIZES.into_iter().filter(|s| *s <= cap) {
                ui.selectable_value(&mut choice, size, format!("{size}%"))
                    .on_hover_text("Redraw text and shapes sharply at this size.");
            }
        })
        .response
        .on_hover_text("Interface size. Larger sizes stay sharp and apply to every project.");
    if choice != view.choice() {
        if let Err(e) = view.choose(choice) {
            let mut w = p.store.0.lock();
            w.error = true;
            w.status = format!("Size applied, but it could not be saved: {e}");
        }
    }
}

fn combo(ui: &mut Ui, bounds: Rect, id: &str, value: &mut usize, labels: &[&str]) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(bounds).id_salt(id));
    child.spacing_mut().interact_size.y = bounds.height();
    ComboBox::from_id_salt(id)
        .width(bounds.width())
        .height(360.)
        .truncate()
        .selected_text(labels[*value])
        .show_ui(&mut child, |ui| {
            for (i, name) in labels.iter().enumerate() {
                if id == "key" {
                    ui.selectable_value(value, i, *name)
                        .on_hover_text(format!("Use {name} as the tonal center."));
                } else {
                    ui.selectable_value(value, i, *name)
                        .on_hover_text(format!("Semitones above the root: {:?}", SCALES[i].1));
                }
            }
        })
        .response
        .on_hover_text(if id == "key" {
            "Choose the root note for the next generation."
        } else {
            "Limit the next generation to notes in this scale."
        });
}

fn slider(ui: &mut Ui, y: f32, name: &str, value: &mut u8, tip: &str) {
    label(ui, 33., y, 13., SUB, name);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect(131., y - 11., 144., 22.))
            .id_salt(name),
    );
    child.spacing_mut().slider_width = 144.;
    child.visuals_mut().widgets.inactive.fg_stroke.color = MINT;
    child.visuals_mut().selection.bg_fill = rgb(39, 164, 129);
    child
        .add(
            Slider::new(value, 1..=10)
                .show_value(false)
                .trailing_fill(true),
        )
        .on_hover_text(tip);
    ui.put(
        rect(282., y - 11., 30., 22.),
        DragValue::new(value).range(1..=10),
    )
    .on_hover_text(tip);
}

fn settings(ui: &mut Ui, s: &mut Settings) {
    panel(ui, rect(16., 78., 313., 610.));
    label(ui, 33., 104., 18., INK, "Pattern setup");
    label(ui, 226., 104., 12., SUB, "4 bars  /  4/4");
    label(ui, 33., 136., 12., SUB, "Root key");
    label(ui, 122., 136., 12., SUB, "Scale");
    combo(ui, rect(33., 149., 78., 29.), "key", &mut s.key, &KEYS);
    combo(
        ui,
        rect(122., 149., 190., 29.),
        "scale",
        &mut s.scale,
        &SCALES.map(|(n, _)| n),
    );
    label(ui, 33., 202., 13., SUB, "Tempo");
    let mut bpm = ui.new_child(
        UiBuilder::new()
            .max_rect(rect(131., 191., 100., 22.))
            .id_salt("bpm"),
    );
    bpm.spacing_mut().slider_width = 94.;
    bpm.visuals_mut().widgets.inactive.fg_stroke.color = MINT;
    bpm.visuals_mut().selection.bg_fill = rgb(39, 164, 129);
    bpm.add(
        Slider::new(&mut s.bpm, 80..=200)
            .show_value(false)
            .trailing_fill(true),
    )
    .on_hover_text("Set the tempo for generation, preview and MIDI export.");
    ui.put(
        rect(234., 190., 78., 24.),
        DragValue::new(&mut s.bpm).range(80..=200).suffix(" BPM"),
    )
    .on_hover_text("Tempo for generation, free preview and export");
    slider(
        ui,
        236.,
        "Complexity",
        &mut s.complexity,
        "From simple repeating motifs to intricate counterpoint",
    );
    slider(
        ui,
        270.,
        "Density",
        &mut s.density,
        "Space between notes, from sparse phrases to nearly continuous sixteenths",
    );
    slider(
        ui,
        304.,
        "Variation",
        &mut s.variation,
        "Rhythmic variation, syncopation and offbeat accents",
    );
    label(ui, 33., 339., 13., SUB, "Octaves");
    ui.put(
        rect(131., 326., 72., 26.),
        DragValue::new(&mut s.low).range(1..=7).prefix("Low  "),
    )
    .on_hover_text("Lowest octave for the next generation.");
    s.high = s.high.max(s.low);
    ui.put(
        rect(217., 326., 95., 26.),
        DragValue::new(&mut s.high)
            .range(s.low..=8)
            .prefix("High  "),
    )
    .on_hover_text("Highest octave for the next generation.");
    line(ui, 33., 366., 279.);
    label(ui, 33., 389., 16., INK, "Artist blend");
    ui.interact(rect(33.,376.,145.,26.),Id::new("blend_help"),Sense::hover())
        .on_hover_text("Primary sets the key, scale and melody. A B2B partner contributes rhythm and acid phrasing. The two presets share a tempo and track selection.");
    let mut pair = s.artists;
    if button(ui, rect(198., 377., 55., 24.), "Swap", false, MINT)
        .on_hover_text("Swap melodic and rhythmic roles")
        .clicked()
        && pair[1].is_some()
    {
        pair.swap(0, 1);
    }
    if button(ui, rect(259., 377., 53., 24.), "Clear", false, MINT)
        .on_hover_text("Remove both artist presets and clear the direction prompt.")
        .clicked()
    {
        pair = [None; 2];
    }
    for j in 0..2 {
        let y = 411. + j as f32 * 35.;
        let name = if j == 0 { "Primary" } else { "B2B" };
        label(ui, 33., y + 13., 13., SUB, name);
        let title = pair[j]
            .map(|i| ARTISTS[i].name.as_str())
            .unwrap_or(if j == 0 {
                "Choose artist"
            } else {
                "Add partner"
            });
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect(101., y, 211., 28.))
                .id_salt(name),
        );
        child.spacing_mut().interact_size.y = 27.;
        let response = ComboBox::from_id_salt(name)
            .width(211.)
            .height(360.)
            .truncate()
            .selected_text(title)
            .show_ui(&mut child, |ui| {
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
            })
            .response;
        if let Some(i) = pair[j] {
            response.on_hover_text(&ARTISTS[i].style_description);
        } else {
            response.on_hover_text(if j == 0 {
                "Choose a preset for the key, scale and melodic style."
            } else {
                "Add a second preset to blend rhythm and acid phrasing."
            });
        }
    }
    if pair != s.artists {
        s.apply_artists(pair);
    }
    line(ui, 33., 486., 279.);
    label(ui, 33., 508., 16., INK, "Generate tracks");
    let all = s.selected.iter().all(|x| *x);
    if button(
        ui,
        rect(233., 496., 79., 24.),
        if all { "Lead only" } else { "Select all" },
        false,
        MINT,
    )
    .on_hover_text(if all {
        "Keep only the lead selected for generation."
    } else {
        "Select all 11 parts for the next generation."
    })
    .clicked()
    {
        s.selected = [!all; N];
        s.selected[0] = true;
    }
    for i in 0..N {
        let bounds = rect(
            33. + (i % 3) as f32 * 95.,
            532. + (i / 3) as f32 * 36.,
            89.,
            29.,
        );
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
        if button(ui, bounds, TRACKS[i], s.selected[i], COLORS[i])
            .on_hover_text(format!(
                "Toggle the {role} for the next generation. Keep at least one part."
            ))
            .clicked()
            && (!s.selected[i] || s.selected.iter().filter(|x| **x).count() > 1)
        {
            s.selected[i] = !s.selected[i];
        }
    }
    label(
        ui,
        239.,
        654.,
        12.,
        SUB,
        format!("{} of 11", s.selected.iter().filter(|x| **x).count()),
    );
}

fn arrangement(ui: &mut Ui, p: &Parameters, project: &mut Project) -> Option<usize> {
    let mut drag = None;
    panel(ui, rect(343., 78., 761., 460.));
    let song = &project.song;
    label(ui, 360., 104., 18., INK, "Arrangement");
    label(ui, 490., 105., 14., MINT, song.title());
    let count = song.tracks.iter().filter(|t| !t.is_empty()).count();
    label(
        ui,
        713.,
        105.,
        13.,
        SUB,
        format!("{count} tracks   /   {} notes", song.count()),
    );
    let host = p.host_bpm.load(Relaxed);
    if host > 0. {
        label(ui, 882., 105., 13., MINT, format!("{host:.1} BPM"));
    }
    if button(ui, rect(990., 92., 96., 26.), "Reset mix", false, MINT)
        .on_hover_text("Restore track levels and clear all mutes and solos.")
        .clicked()
    {
        project.mix = Default::default();
    }
    line(ui, 360., 128., 726.);
    let left = 609.;
    let right = 1088.;
    let step_w = (right - left) / 64.;
    label(ui, 361., 144., 11., SUB, "TRACK");
    label(ui, 489., 144., 11., SUB, "LEVEL  dB");
    label(ui, 558., 144., 11., SUB, "MIDI");
    for bar in 0..4 {
        let x = left + bar as f32 * step_w * 16.;
        label(ui, x + 5., 144., 12., SUB, format!("BAR  0{}", bar + 1));
    }
    let playhead = p.step.load(Relaxed);
    let top = 159.;
    let h = 33.;
    let bottom = top + h * N as f32;
    ui.painter()
        .rect_filled(rect(left, top, right - left, bottom - top), 4, BASE);
    for n in 0..64 {
        let x = left + n as f32 * step_w;
        if n % 8 == 0 {
            ui.painter()
                .rect_filled(rect(x, top, step_w * 4., bottom - top), 0, rgb(15, 21, 27));
        }
        let color = if n % 16 == 0 {
            rgb(62, 80, 89)
        } else if n % 4 == 0 {
            rgb(40, 51, 59)
        } else {
            rgb(23, 31, 39)
        };
        ui.painter().vline(x, top..=bottom, (1., color));
    }
    for i in 0..N {
        let notes = &song.tracks[i];
        let y = top + i as f32 * h;
        let cy = y + h / 2.;
        let active = !notes.is_empty();
        let heard = project.heard(i);
        let col = if !active {
            rgb(73, 87, 99)
        } else if heard {
            COLORS[i]
        } else {
            COLORS[i].gamma_multiply(0.42)
        };
        ui.painter().hline(360.0..=1088., y, (1., rgb(35, 44, 52)));
        ui.painter()
            .rect_filled(rect(360., cy - 7., 3., 14.), 1, col);
        label(ui, 370., cy, 13., if active { INK } else { SUB }, TRACKS[i]);
        if active
            && ui
                .interact(
                    rect(359., y, 75., h),
                    Id::new(("lane", i)),
                    Sense::click_and_drag(),
                )
                .on_hover_cursor(CursorIcon::Grab)
                .on_hover_text(format!(
                    "Drag {} MIDI into the DAW  •  Channel {}  •  {} notes",
                    TRACKS[i],
                    i + 1,
                    notes.len()
                ))
                .drag_started_by(PointerButton::Primary)
        {
            drag = Some(i);
        }
        if !active {
            label(ui, 459., cy, 12., SUB, "—");
            continue;
        }
        let handle = rect(546., cy - 11., 55., 22.);
        let response = ui
            .put(
                handle,
                Button::new(RichText::new("    Drag").size(12.).color(MINT))
                    .sense(Sense::click_and_drag())
                    .fill(FIELD)
                    .stroke((1., LINE))
                    .corner_radius(4),
            )
            .on_hover_cursor(CursorIcon::Grab)
            .on_hover_text(format!(
                "Drag only {} into your DAW as a MIDI file. Channel {}.",
                TRACKS[i],
                i + 1
            ));
        for dx in [7., 11.] {
            for dy in [-4., 0., 4.] {
                ui.painter()
                    .circle_filled(pos2(handle.left() + dx, cy + dy), 1., MINT);
            }
        }
        if response.drag_started_by(PointerButton::Primary) {
            drag = Some(i);
        }
        let m = &mut project.mix[i];
        if button(
            ui,
            rect(437., cy - 10.5, 22., 21.),
            "M",
            m.mute,
            rgb(255, 124, 123),
        )
        .on_hover_text("Silence this lane in playback and live MIDI. Export still includes it.")
        .clicked()
        {
            m.mute = !m.mute;
        }
        if button(ui, rect(462., cy - 10.5, 22., 21.), "S", m.solo, ORANGE)
            .on_hover_text("Play only soloed lanes. You can solo several together.")
            .clicked()
        {
            m.solo = !m.solo;
        }
        ui.put(
            rect(490., cy - 10.5, 49., 21.),
            DragValue::new(&mut m.db).range(-36..=6).speed(0.25),
        )
        .on_hover_text("Drag to set preview level in dB");
        let low = notes.iter().map(|n| n.pitch).min().unwrap();
        let high = notes.iter().map(|n| n.pitch).max().unwrap();
        let range = (high - low).max(7) as f32;
        for n in notes {
            let x = left + n.start as f32 * 0.5 * step_w;
            let mid = cy - (n.pitch as f32 - (low as f32 + high as f32) * 0.5) / range * (h - 11.);
            let bar = rect(
                x + 0.65,
                mid - 2.3,
                (n.len as f32 * 0.5 * step_w - 1.2).max(2.),
                4.6,
            );
            let response = ui
                .interact(
                    bar.expand2(vec2(0., 1.5)),
                    Id::new(("note", i, n.start, n.pitch)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            let color = if response.hovered() {
                INK
            } else {
                col.gamma_multiply(0.48 + 0.52 * n.vel as f32 / 127.)
            };
            ui.painter().rect_filled(bar, 1, color);
            if response.clicked() {
                p.audition(i, *n);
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
    if playhead >= 0. {
        let x = left + step_w * playhead;
        ui.painter().vline(x, top..=bottom, (1.6, INK));
        ui.painter().add(Shape::convex_polygon(
            vec![
                pos2(x - 4., top - 3.),
                pos2(x + 4., top - 3.),
                pos2(x, top + 3.),
            ],
            INK,
            Stroke::NONE,
        ));
    }
    drag
}

#[derive(Default)]
pub struct Panel {
    export: ExportWorker,
    keys: [String; 3],
    /// Off in tests, so they never touch the user's stored keys.
    vault: bool,
    vault_error: bool,
    setup: Option<Provider>,
    key_error: bool,
    about: bool,
    checks: [Option<Arc<Mutex<Option<ai::Models>>>>; 3],
    check_task: Option<ai::Task>,
    filter: String,
}

fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 1024 && key.bytes().all(|b| b.is_ascii_graphic())
}

impl Panel {
    pub fn load_keys(&mut self) {
        #[cfg(windows)]
        {
            self.vault = true;
            for p in Provider::ALL {
                if let Some(key) = windows_ui::load_key(p) {
                    self.keys[p as usize] = key;
                }
            }
        }
    }

    fn key(&self, p: Provider) -> String {
        let input = &self.keys[p as usize];
        if input.trim().is_empty() {
            std::env::var(p.env()).unwrap_or_default()
        } else {
            input.clone()
        }
    }

    fn setup(&mut self, ctx: &Context, s: &mut Settings, mut p: Provider) {
        let modal=Modal::new(Id::new("credentials"))
            .frame(Frame::window(&ctx.style()).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(466.);
                ui.visuals_mut().widgets.inactive.bg_stroke=Stroke::new(1.0f32,LINE);
                ui.heading("API settings");
                ui.add_space(6.);
                ui.horizontal(|ui|{
                    for provider in Provider::ALL {
                        let check=self.checks[provider as usize].as_ref().and_then(|slot|slot.lock().as_ref().map(Result::is_ok));
                        let state=match check{
                            Some(true)=>"  •  Works",
                            Some(false)=>"  •  Problem",
                            None if !self.key(provider).trim().is_empty()=>"  •  Key set",
                            None=>"",
                        };
                        let tab=Button::new(format!("{}{state}",provider.name())).selected(p==provider);
                        // A fixed width keeps the tabs still when a status appears.
                        if ui.add_sized([150.,26.],tab)
                            .on_hover_text("Edit this provider’s key and model without changing the active providers.").clicked(){
                            p=provider;
                            self.setup=Some(p);
                            self.key_error=false;
                            self.filter.clear();
                        }
                    }
                });
                let i=p as usize;
                ui.add_space(8.);
                ui.label(format!("{} API key",p.name()));
                let prompt=if std::env::var(p.env()).is_ok_and(|v|!v.trim().is_empty()){"Using environment key"}else{"Type your API key or use Paste"};
                let key=&mut self.keys[i];
                let mut edited=false;
                ui.horizontal(|ui|{
                    let input=TextEdit::singleline(key).id(Id::new(("secret",i))).password(true).char_limit(1024).vertical_align(Align::Center).hint_text(RichText::new(prompt).color(SUB));
                    edited=ui.add_sized([332.,30.],input).on_hover_text("Click here, then type or press Ctrl+V. Kept in Windows Credential Manager, never in your projects.").changed();
                    #[cfg(windows)]
                    if ui.button("Paste").on_hover_text("Put the key from the clipboard here.").clicked(){
                        use copypasta::{ClipboardContext,ClipboardProvider};
                        let value=ClipboardContext::new().and_then(|mut c|c.get_contents());
                        match value.as_deref().map(str::trim){
                            Ok(v) if valid_key(v)=>{*key=v.into();edited=true;}
                            _=>self.key_error=true,
                        }
                    }
                    if ui.button("Clear").on_hover_text("Remove the stored key. An environment key is used if one is set.").clicked(){
                        key.clear();edited=true;
                    }
                });
                if edited{
                    self.checks[i]=None;self.key_error=false;self.filter.clear();
                    #[cfg(windows)]
                    if self.vault{self.vault_error=windows_ui::save_key(p,key.trim()).is_err();}
                }
                if self.vault_error{ui.colored_label(ORANGE,"Windows could not store this key. It works until you close the plugin.");}
                if self.key_error{ui.colored_label(ORANGE,"Enter a single API key without spaces.");}
                let key=self.key(p);
                let key=key.trim();
                let valid=valid_key(key);
                let pending=self.checks[i].as_ref().is_some_and(|slot|slot.lock().is_none());
                ui.add_space(5.);
                ui.horizontal(|ui|{
                    let hint="Check access and fetch the model list without sending a music prompt.";
                    if ui.add_enabled(valid && !pending,Button::new("Check key & list models"))
                        .on_hover_text(hint).on_disabled_hover_text(if pending{"Waiting for the provider."}else{"Enter a key or set the environment variable first."}).clicked(){
                        let slot=Arc::new(Mutex::new(None));
                        self.check_task=Some(ai::Task::Check(p,key.into(),Arc::downgrade(&slot)));
                        self.checks[i]=Some(slot);
                        self.filter.clear();
                    }
                    if pending{ui.spinner();ui.label("Checking access…");}
                    if !valid{ui.weak(format!("Or set {}",p.env()));}
                });
                let reply=self.checks[i].as_ref().map(|slot|slot.lock());
                let result=reply.as_deref().and_then(Option::as_ref);
                if let Some(Err(err))=result{ui.colored_label(ORANGE,err);}
                ui.add_space(8.);
                ui.label("Selected model ID");
                let id=&mut s.models[i];
                ui.horizontal(|ui|{
                    ui.add_sized([365.,29.],TextEdit::singleline(id).id_salt(("model",i)).char_limit(256).vertical_align(Align::Center))
                        .on_hover_text("Choose from the list or enter a model ID manually. Saved with this project.");
                    if ui.button("Default").on_hover_text(format!("Restore {}",p.model())).clicked(){*id=p.model().into();}
                });
                if p==Provider::Codex{
                    ui.horizontal(|ui|{
                        for (model,name) in [("gpt-6.3-astra","GPT-6.3 Astra"),("gpt-6.2-sol","GPT-6.2 Sol"),("gpt-6.1-terra","GPT-6.1 Terra")]{
                            if ui.selectable_label(*id==model,name).on_hover_text(format!("Select {model} if your key has access.")).clicked(){*id=model.into();}
                        }
                    });
                }
                if let Some(Ok(ids))=result{
                    ui.add_space(6.);
                    ui.colored_label(MINT,format!("Key works   •   {} models available",ids.len()));
                    ui.add_sized([466.,26.],TextEdit::singleline(&mut self.filter).vertical_align(Align::Center).hint_text(RichText::new("Search models…").color(SUB)).id_salt(("search",i)))
                        .on_hover_text("Filter the list by model ID.");
                    let term=self.filter.trim().to_ascii_lowercase();
                    Frame::new().fill(BASE).inner_margin(5).show(ui,|ui|{
                        ui.set_width(456.);
                        let matches:Vec<_>=ids.iter().filter(|name|term.is_empty() || name.to_ascii_lowercase().contains(&term)).collect();
                        if matches.is_empty(){ui.weak("No matching models. You can still enter an ID above.");}
                        ScrollArea::vertical().id_salt((i,&term)).max_height(108.).auto_shrink([false,false]).show_rows(ui,22.,matches.len(),|ui,range|{
                            for name in &matches[range]{
                                if ui.add_sized([ui.available_width(),22.],Button::new(name.as_str()).selected(id==*name).truncate())
                                    .on_hover_text(format!("Use {name} for {}",p.name())).clicked(){id.clone_from(*name);}
                            }
                        });
                    });
                    ui.weak("Choose a text model. Listing access does not verify generation access or quota.");
                }
                ui.add_space(6.);
                ui.weak("Keys are stored for your Windows account and never saved in projects. Generate sends your prompt and settings to each active provider. Each may charge for its request.");
                ui.add_space(8.);
                if ui.add_sized([466.,31.],Button::new(RichText::new("Done").color(BASE)).fill(MINT))
                    .on_hover_text("Close settings and keep your selections.").clicked(){self.setup=None;}
            });
        if modal.should_close() {
            self.setup = None;
        }
    }

    fn show_about(&mut self, ctx: &Context) {
        let modal=Modal::new(Id::new("about")).frame(Frame::window(&ctx.style()).inner_margin(24)).show(ctx,|ui|{
            ui.set_width(425.);
            ui.heading("Goa-Gen AI MIDI");
            ui.colored_label(MINT,format!("Version {}   /   Goa trance sequencer",GoaGen::VERSION));
            ui.add_space(10.);
            for (heading,tip) in [
                ("Start a groove","Try G Phrygian Dominant at 145 BPM with SeqBass and 303/ACID. Enable Kick to hear the space between bass hits."),
                ("Audition a phrase","Use Preview while the DAW is stopped. Click a note to hear it, or solo a lane with S."),
                ("Add an API key","Open API settings, click the key field and type or paste. Check key & list models shows whether it works and which models you can pick."),
                ("Combine providers","Switch on several providers and they compose at the same time, sharing the tracks. If one fails, you keep what the others wrote."),
                ("Blend artists","Primary guides melody. B2B guides rhythm and acid. Artist loops start from style notes only, and the plugin then varies the melody to keep it original."),
                ("Bring MIDI into your DAW","Use Drag beside a track for just that sound, or Drag MIDI at the top for the full loop. Turn Monitor off when routing to an external synth."),
                ("Make it bigger","Pick an interface size next to Out. Everything is redrawn sharply, and the size is remembered.")
            ]{
                ui.add_space(6.);ui.strong(heading);ui.label(tip);
            }
            ui.add_space(14.);
            if ui.add_sized([425.,32.],Button::new(RichText::new("Close").color(BASE)).fill(MINT)).on_hover_text("Return to the arrangement.").clicked(){self.about=false;}
        });
        if modal.should_close() {
            self.about = false;
        }
    }

    fn generator(&mut self, ui: &mut Ui, w: &mut Workspace) -> Option<Job> {
        panel(ui, rect(343., 550., 761., 138.));
        let s = &mut w.project.settings;
        for (j, provider) in Provider::ALL.into_iter().enumerate() {
            if button(
                ui,
                rect(360. + j as f32 * 87., 562., 81., 26.),
                provider.name(),
                s.providers().any(|p| p == provider),
                MINT,
            )
            .on_hover_text("Toggle providers. Select multiple to compose together.")
            .clicked()
            {
                s.toggle(provider);
            }
        }
        let p = s.provider;
        let model = if s.partners.is_empty() {
            if p == Provider::Codex && s.models[1] == p.model() {
                "GPT-6.3 Astra".into()
            } else {
                s.models[p as usize].chars().take(34).collect::<String>()
            }
        } else {
            format!(
                "{} providers  •  Parallel generation",
                s.providers().count()
            )
        };
        label(ui, 637., 575., 13., SUB, model);
        ui.interact(
            rect(635., 562., 335., 26.),
            Id::new("model_help"),
            Sense::hover(),
        )
        .on_hover_ui(|ui| {
            for provider in s.providers() {
                ui.label(format!(
                    "{}  •  {}",
                    provider.name(),
                    s.models[provider as usize]
                ));
            }
            ui.weak("Change models in API settings.");
        });
        if button(ui, rect(976., 562., 111., 26.), "API settings", false, MINT)
            .on_hover_text("Check keys, browse available models and select one per provider.")
            .clicked()
        {
            self.setup = Some(p);
            self.filter.clear();
            self.key_error = false;
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect(360., 598., 553., 53.))
                .id_salt("prompt"),
        );
        Frame::new()
            .fill(BASE)
            .corner_radius(5)
            .inner_margin(7)
            .stroke((1.,LINE))
            .show(&mut child,|ui|{
                ui.set_width(537.);
                ScrollArea::vertical()
                    .min_scrolled_height(37.)
                    .max_height(37.)
                    .auto_shrink([false,false])
                    .show(ui,|ui|{
                        let hint=RichText::new("Describe your Goa loop, e.g. spiralling acid, octave answers, rolling bass…").color(SUB);
                        ui.add(TextEdit::multiline(&mut s.prompt)
                            .desired_width(f32::INFINITY)
                            .desired_rows(2)
                            .frame(false)
                            .char_limit(1200)
                            .hint_text(hint)).on_hover_text("Describe an original musical direction. Every selected provider receives this text.");
                    });
            });
        if let Some(provider) = self.setup {
            self.setup(ui.ctx(), s, provider);
        }
        if w.busy {
            ui.put(rect(934., 612., 25., 25.), Spinner::new().color(MINT));
            label(ui, 971., 625., 15., MINT, "Generating…");
        } else if primary(ui, rect(926., 598., 161., 53.), "Generate MIDI")
            .on_hover_text(
                "Request a new four-bar loop from the selected providers. API charges may apply.",
            )
            .clicked()
        {
            let mut requests = Vec::new();
            for provider in s.providers() {
                let key = self.key(provider).trim().to_owned();
                if !valid_key(&key) {
                    self.setup = Some(provider);
                    self.key_error = false;
                    w.error = true;
                    w.status =
                        format!("Enter a {} key or set {}.", provider.name(), provider.env());
                    return None;
                }
                requests.push((provider, key));
            }
            w.busy = true;
            w.error = false;
            w.status = format!(
                "Waiting for {}  •  Current pattern stays playable",
                s.providers()
                    .map(Provider::name)
                    .collect::<Vec<_>>()
                    .join(" + ")
            );
            return Some(Job {
                id: w.version,
                settings: s.clone(),
                requests,
            });
        }
        let color = if w.error { ORANGE } else { MINT };
        ui.painter().circle_filled(pos2(364., 669.), 3., color);
        let text = RichText::new(&w.status)
            .size(12.5)
            .color(if w.error { ORANGE } else { SUB });
        ui.new_child(
            UiBuilder::new()
                .max_rect(rect(375., 658., 712., 22.))
                .layout(Layout::left_to_right(Align::Center)),
        )
        .add(Label::new(text).truncate())
        .on_hover_text(&w.status);
        None
    }

    pub fn draw(
        &mut self,
        ctx: &Context,
        setter: &ParamSetter,
        params: &Arc<Parameters>,
        executor: &AsyncExecutor<GoaGen>,
    ) {
        CentralPanel::default()
            .frame(Frame::new().fill(BASE))
            .show(ctx, |ui| {
                let mut kick = params.store.0.lock().project.kick;
                let export = header(ui, params, setter, &mut kick);
                let mut w = params.store.0.lock();
                let busy=w.busy;
                let project = &mut w.project;
                let before = (project.mix, project.kick, project.settings.bpm);
                project.kick = kick;
                ui.add_enabled_ui(!busy, |ui| settings(ui, &mut project.settings));
                let lane=arrangement(ui, params, project);
                #[cfg(windows)]
                let drag_all=ui.put(rect(251.,15.,84.,34.),Button::new(RichText::new("Drag MIDI").color(MINT))
                    .fill(FIELD).stroke((1.,MINT)).corner_radius(5).sense(Sense::click_and_drag()))
                    .on_hover_cursor(CursorIcon::Grab)
                    .on_hover_text("Drag the complete arrangement into FL Studio. Use the Drag button beside a track for just that part.")
                    .drag_started_by(PointerButton::Primary);
                if before != (project.mix, project.kick, project.settings.bpm) {
                    w.publish();
                }
                #[cfg(windows)]
                if drag_all || lane.is_some(){
                    let project=&w.project;
                    let result=midi::drag_file(&project.song,project.settings.bpm,lane)
                        .map_err(|_|"Could not write the temporary MIDI file.")
                        .and_then(|file|{
                            windows_ui::queue(file,params.clone())
                        });
                    if let Err(e)=result{w.status=e.into();w.error=true;}
                }
                let task = ui.add_enabled_ui(!busy,|ui|self.generator(ui,&mut w)).inner;
                let save = (export && !w.exporting).then(|| {
                    w.exporting = true;
                    (w.project.song.clone(), w.project.settings.bpm)
                });
                drop(w);
                if let Some((song,bpm))=save {self.export.start(params,song,bpm);}
                if let Some(task) = task {
                    executor.execute_background(ai::Task::Generate(Box::new(task)));
                }
                if let Some(task)=self.check_task.take(){executor.execute_background(task);}
                if button(ui,rect(877.,15.,61.,34.),"About",false,MINT).on_hover_text("View the installed version and production tips.").clicked(){self.about=true;}
                if self.about{self.show_about(ctx);
                }
            });
        #[cfg(windows)]
        params.view.typing.store(ctx.wants_keyboard_input(), Relaxed);
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_controls_target_only_the_populated_lane() {
        let ctx = Context::default();
        configure(&ctx);
        let plugin = GoaGen::default();
        let mut project = Project::default();
        for (i, lane) in project.song.tracks.iter_mut().enumerate() {
            *lane = vec![Note {
                start: 0,
                len: 2,
                pitch: 48 + i as u8,
                vel: 100,
            }];
        }
        let frame = |project: &mut Project, events| {
            let mut drag = None;
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(rect(0., 0., 1120., 704.)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        drag = arrangement(ui, &plugin.params, project);
                    });
                },
            );
            drag
        };
        for i in 0..=N {
            let lane = i % N;
            if i == N {
                project.song.tracks[lane].clear();
            }
            frame(&mut project, vec![]);
            let pos = pos2(572., 175. + lane as f32 * 33.);
            let key = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            };
            frame(&mut project, vec![Event::PointerMoved(pos)]);
            frame(&mut project, vec![key(true)]);
            assert_eq!(
                frame(&mut project, vec![Event::PointerMoved(pos + vec2(24., 0.))]),
                (i < N).then_some(i)
            );
            frame(&mut project, vec![key(false)]);
        }
    }
    #[test]
    fn about_shows_build_version_and_tips_inside_editor() {
        let ctx = Context::default();
        configure(&ctx);
        let mut panel = Panel {
            about: true,
            ..Panel::default()
        };
        let mut frame = || {
            ctx.run(
                RawInput {
                    screen_rect: Some(rect(0., 0., 1120., 704.)),
                    ..Default::default()
                },
                |ctx| panel.show_about(ctx),
            )
        };
        for _ in 0..3 {
            let _ = frame();
        }
        let out = frame();
        let text = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                epaint::Shape::Text(t) => {
                    assert!(t.pos.y >= 0. && t.pos.y + t.galley.size().y <= 704.);
                    Some(t.galley.text())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            text.contains(env!("CARGO_PKG_VERSION"))
                && text.contains("Combine providers")
                && text.contains("Close")
        );
    }
    #[test]
    fn checking_and_selecting_a_model_is_provider_specific() {
        let ctx = Context::default();
        configure(&ctx);
        let mut settings = Settings::default();
        let mut panel = Panel {
            setup: Some(Provider::Codex),
            ..Default::default()
        };
        panel.keys[1] = "fake-key".into();
        let mut frame = |panel: &mut Panel, events: Vec<Event>| {
            ctx.run(
                RawInput {
                    screen_rect: Some(rect(0., 0., 1120., 704.)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    panel.setup(ctx, &mut settings, Provider::Codex);
                },
            )
        };
        let mut click = |panel: &mut Panel, label: &str| {
            for _ in 0..3 {
                let _ = frame(panel, vec![]);
            }
            let out = frame(panel, vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    epaint::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"));
            assert!((0.0..704.).contains(&pos.y));
            for pressed in [true, false] {
                let _ = frame(
                    panel,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::default(),
                        },
                    ],
                );
            }
        };
        click(&mut panel, "Check key & list models");
        let Some(ai::Task::Check(p, _, slot)) = panel.check_task.take() else {
            panic!()
        };
        assert_eq!(p, Provider::Codex);
        *slot.upgrade().unwrap().lock() = Some(Ok(vec!["test-model".into()]));
        click(&mut panel, "test-model");
        click(&mut panel, "Clear");
        assert!(slot.upgrade().is_none());
        assert_eq!(settings.models[1], "test-model");
        assert_eq!(settings.models[0], Provider::Gemini.model());
        assert_eq!(settings.models[2], Provider::Claude.model());
    }
    #[test]
    fn key_field_accepts_typing_and_paste() {
        let ctx = Context::default();
        configure(&ctx);
        let mut s = Settings::default();
        let p = Provider::Codex;
        let mut panel = Panel {
            setup: Some(p),
            ..Default::default()
        };
        let mut frame = |events| {
            let input = RawInput {
                screen_rect: Some(rect(0., 0., WIDTH as f32, HEIGHT as f32)),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| panel.setup(ctx, &mut s, p));
        };
        for _ in 0..3 {
            frame(Vec::new());
        }
        let id = Id::new(("secret", p as usize));
        let pos = ctx.read_response(id).unwrap().rect.center();
        for pressed in [true, false] {
            frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::default(),
                },
            ]);
        }
        assert!(ctx.memory(|m| m.has_focus(id)));
        frame(vec![
            Event::Text("test-".into()),
            Event::Paste("paste".into()),
        ]);
        assert_eq!(panel.keys[1], "test-paste");
        assert!(!valid_key("bad key"));
    }
    #[test]
    fn provider_buttons_dispatch_only_the_selected_session_key() {
        let ctx = Context::default();
        configure(&ctx);
        let plugin = GoaGen::default();
        let mut w = plugin.params.store.0.lock();
        let mut panel = Panel {
            keys: [
                "fake-gemini".into(),
                "fake-codex".into(),
                "fake-claude".into(),
            ],
            ..Panel::default()
        };
        let mut frame = |w: &mut Workspace, click: Option<Pos2>| {
            let mut input = RawInput {
                screen_rect: Some(rect(0., 0., WIDTH as f32, HEIGHT as f32)),
                ..Default::default()
            };
            if let Some(pos) = click {
                input.events.push(Event::PointerMoved(pos));
                for pressed in [true, false] {
                    input.events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::default(),
                    });
                }
            }
            let mut job = None;
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    job = ui
                        .add_enabled_ui(!w.busy, |ui| panel.generator(ui, w))
                        .inner;
                });
            });
            job
        };
        frame(&mut w, None);
        frame(&mut w, Some(pos2(483., 575.)));
        frame(&mut w, Some(pos2(563., 575.)));
        frame(&mut w, Some(pos2(385., 575.)));
        let job = frame(&mut w, Some(pos2(1000., 624.))).unwrap();
        assert_eq!(
            job.requests,
            [
                (Provider::Codex, "fake-codex".into()),
                (Provider::Claude, "fake-claude".into())
            ]
        );
        assert!(!serde_json::to_string(&w.project).unwrap().contains("fake-"));
        let frozen = w.project.settings.clone();
        frame(&mut w, Some(pos2(563., 575.)));
        assert!(w.project.settings == frozen);
        w.busy = false;
        frame(&mut w, None); // Register the re-enabled controls before the next pointer event.
        frame(&mut w, Some(pos2(563., 575.)));
        let job = frame(&mut w, Some(pos2(1000., 624.))).unwrap();
        assert_eq!(job.requests, [(Provider::Codex, "fake-codex".into())]);
    }
}
