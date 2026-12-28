//! The look the plugin started with: dark, with mint accents.
use super::*;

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
pub static PALETTE: Palette = Palette {
    light: false,
    base: BASE,
    panel: PANEL,
    field: FIELD,
    line: LINE,
    ink: INK,
    sub: SUB,
    accent: MINT,
    on_accent: BASE,
    note: MINT,
    warn: ORANGE,
    select: rgb(18, 100, 83),
};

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
fn frame(ui: &Ui, h: &Hit, active: bool, color: Color32) -> Color32 {
    let fill = if active {
        PANEL.lerp_to_gamma(color, if h.hot { 0.26 } else { 0.13 })
    } else if h.hot {
        LINE
    } else {
        FIELD
    };
    let border = if active {
        PANEL.lerp_to_gamma(color, 0.48)
    } else {
        LINE
    };
    ui.painter()
        .rect(h.r, 5, fill, (1., border), StrokeKind::Inside);
    if active {
        color
    } else if h.hot {
        INK
    } else {
        SUB
    }
}
fn button(color: Color32) -> impl Fn(&Ui, &Hit) {
    move |ui, h| {
        let ink = frame(ui, h, h.on, color);
        centred(ui, h, FontId::proportional(13.), ink);
    }
}
fn primary(ui: &Ui, h: &Hit) {
    let fill = if h.hot { rgb(112, 251, 203) } else { MINT };
    ui.painter().rect_filled(h.r, 6, fill);
}

pub fn live(ui: &mut Ui, d: &mut Desk) {
    header(ui, d);
    arrangement(ui, d);
}

fn header(ui: &mut Ui, d: &mut Desk) {
    ui.painter()
        .rect_filled(rect(0., 0., 1120., 64.), 0, rgb(14, 20, 25));
    line(ui, 0., 63., 1120.);
    let center = pos2(43., 32.);
    for i in 0..12 {
        let a = i as f32 * TAU / 12.;
        let point = |da: f32, r: f32| center + Vec2::angled(a + da) * r;
        ui.painter().add(Shape::closed_line(
            vec![
                point(0., 6.),
                point(-0.34, 13.),
                point(0., 22.),
                point(0.34, 13.),
            ],
            Stroke::new(1.25f32, if i % 2 == 0 { MINT } else { rgb(39, 166, 153) }),
        ));
    }
    ui.painter().circle_filled(center, 3.3, MINT);
    label(ui, 78., 31., 26., INK, "Goa-Gen");
    label(ui, 194., 33., 14., MINT, "AI MIDI");

    d.drag_all(ui, rect(251., 15., 84., 34.), |ui, h| {
        let fill = if h.hot { LINE } else { FIELD };
        ui.painter()
            .rect(h.r, 5, fill, (1., MINT), StrokeKind::Inside);
        centred(ui, h, FontId::proportional(13.), MINT);
    });
    d.play(ui, rect(343., 15., 104., 34.), |ui, h| {
        let ink = frame(ui, h, true, MINT);
        play_icon(ui, pos2(361., 32.), h.on, ink);
        label(ui, 380., 32., 13., ink, h.text);
    });
    d.sync(ui, rect(455., 15., 92., 34.), button(MINT));
    d.kick(ui, rect(555., 15., 56., 34.), button(MINT));
    d.monitor(ui, rect(619., 15., 78., 34.), button(MINT));
    d.level_number(ui, rect(705., 15., 92., 34.), "Out  ", None);
    d.size(ui, rect(805., 15., 64., 34.), |_, _| ());
    d.settings(ui, rect(875., 15., 64., 34.), button(MINT));
    d.export(ui, rect(946., 14., 158., 36.), |ui, h| {
        primary(ui, h);
        label(ui, 993., 32., 15., BASE, "Export MIDI");
        let pen = Stroke::new(1.6f32, BASE);
        ui.painter().vline(968., 24.0..=34., pen);
        ui.painter().add(Shape::line(
            vec![pos2(963., 30.), pos2(968., 35.), pos2(973., 30.)],
            pen,
        ));
        ui.painter().hline(961.0..=975., 39., pen);
    });
}

fn arrangement(ui: &mut Ui, d: &mut Desk) {
    panel(ui, rect(343., 78., 761., 460.));
    label(ui, 360., 104., 18., INK, "Arrangement");
    label(ui, 490., 105., 14., MINT, d.w.project.song.title());
    label(ui, 713., 105., 13., SUB, d.summary());
    d.reset_mix(ui, rect(990., 92., 96., 26.), button(MINT));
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
        let y = top + i as f32 * h;
        let cy = y + h / 2.;
        let active = d.active(i);
        let col = if !active {
            rgb(73, 87, 99)
        } else if d.w.project.heard(i) {
            COLORS[i]
        } else {
            COLORS[i].gamma_multiply(0.42)
        };
        ui.painter().hline(360.0..=1088., y, (1., rgb(35, 44, 52)));
        ui.painter()
            .rect_filled(rect(360., cy - 7., 3., 14.), 1, col);
        label(ui, 370., cy, 13., if active { INK } else { SUB }, TRACKS[i]);
        if !active {
            label(ui, 459., cy, 12., SUB, "—");
            continue;
        }
        d.name(ui, rect(359., y, 75., h), i, "");
        d.mute(
            ui,
            rect(437., cy - 10.5, 22., 21.),
            i,
            button(rgb(255, 124, 123)),
        );
        d.solo(ui, rect(462., cy - 10.5, 22., 21.), i, button(ORANGE));
        d.db(ui, rect(490., cy - 10.5, 49., 21.), i, None);
        d.drag(ui, rect(546., cy - 11., 55., 22.), i, |ui, h| {
            let fill = if h.hot { LINE } else { FIELD };
            ui.painter()
                .rect(h.r, 4, fill, (1., LINE), StrokeKind::Inside);
            label(ui, h.r.left() + 19., cy, 12., MINT, h.text);
            for dx in [7., 11.] {
                for dy in [-4., 0., 4.] {
                    let dot = pos2(h.r.left() + dx, cy + dy);
                    ui.painter().circle_filled(dot, 1., MINT);
                }
            }
        });
        let rise = d.rise(i);
        let place = |n: &Note| {
            rect(
                left + n.start as f32 * 0.5 * step_w + 0.65,
                cy - rise(n) * (h - 11.) - 2.3,
                (n.len as f32 * 0.5 * step_w - 1.2).max(2.),
                4.6,
            )
        };
        let color = |n: &Note| col.gamma_multiply(0.48 + 0.52 * n.vel as f32 / 127.);
        d.notes(ui, i, place, color, (INK, 1));
    }
    if let Some(step) = d.playhead() {
        let x = left + step_w * step;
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
}

fn slider(ui: &mut Ui, bounds: Rect, dial: Dial, s: &mut Settings) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(bounds).id_salt(dial.name()));
    child.spacing_mut().slider_width = bounds.width();
    child.visuals_mut().widgets.inactive.fg_stroke.color = MINT;
    child.visuals_mut().selection.bg_fill = rgb(39, 164, 129);
    let slider = Slider::from_get_set(dial.range(s), dial.link(s))
        .step_by(1.)
        .show_value(false)
        .trailing_fill(true);
    child.add(slider).on_hover_text(dial.tip());
}

pub fn setup(ui: &mut Ui, d: &mut Desk) {
    panel(ui, rect(16., 78., 313., 610.));
    label(ui, 33., 104., 18., INK, "Pattern setup");
    label(ui, 226., 104., 12., SUB, "4 bars  /  4/4");
    label(ui, 33., 136., 12., SUB, "Root key");
    label(ui, 122., 136., 12., SUB, "Scale");
    d.key(ui, rect(33., 149., 78., 29.), |_, _| ());
    d.scale(ui, rect(122., 149., 190., 29.), |_, _| ());
    label(ui, 33., 202., 13., SUB, "Tempo");
    slider(ui, rect(131., 191., 94., 22.), Dial::Tempo, d.set());
    let area = rect(234., 190., 78., 24.);
    d.dial_number(ui, area, Dial::Tempo, ("", " BPM"), None);
    for (i, dial) in [Dial::Complexity, Dial::Density, Dial::Variation]
        .into_iter()
        .enumerate()
    {
        let y = 236. + i as f32 * 34.;
        label(ui, 33., y, 13., SUB, dial.name());
        slider(ui, rect(131., y - 11., 144., 22.), dial, d.set());
        d.dial_number(ui, rect(282., y - 11., 30., 22.), dial, ("", ""), None);
    }
    label(ui, 33., 339., 13., SUB, "Octaves");
    let area = rect(131., 326., 72., 26.);
    d.dial_number(ui, area, Dial::Low, ("Low  ", ""), None);
    let area = rect(217., 326., 95., 26.);
    d.dial_number(ui, area, Dial::High, ("High  ", ""), None);
    line(ui, 33., 366., 279.);
    label(ui, 33., 389., 16., INK, "Artist blend");
    d.blend_help(ui, rect(33., 376., 145., 26.));
    d.swap(ui, rect(198., 377., 55., 24.), button(MINT));
    d.clear(ui, rect(259., 377., 53., 24.), button(MINT));
    for (j, name) in ["Primary", "B2B"].into_iter().enumerate() {
        let y = 411. + j as f32 * 35.;
        label(ui, 33., y + 13., 13., SUB, name);
        d.artist(ui, rect(101., y, 211., 28.), j, |_, _| ());
    }
    line(ui, 33., 486., 279.);
    label(ui, 33., 508., 16., INK, "Generate tracks");
    d.select_all(ui, rect(233., 496., 79., 24.), button(MINT));
    for (i, color) in COLORS.into_iter().enumerate() {
        let x = 33. + (i % 3) as f32 * 95.;
        let y = 532. + (i / 3) as f32 * 36.;
        d.select(ui, rect(x, y, 89., 29.), i, button(color));
    }
    let count = d.set().selected.iter().filter(|x| **x).count();
    label(ui, 239., 654., 12., SUB, format!("{count} of 11"));
    generator(ui, d);
}

fn generator(ui: &mut Ui, d: &mut Desk) {
    panel(ui, rect(343., 550., 761., 138.));
    for j in 0..3 {
        let x = 360. + j as f32 * 87.;
        d.provider(ui, rect(x, 562., 81., 26.), j, button(MINT));
    }
    let font = FontId::proportional(13.);
    d.model(ui, rect(637., 562., 333., 26.), font);
    d.api(ui, rect(976., 562., 111., 26.), button(MINT));
    let field = rect(360., 598., 553., 53.);
    ui.painter()
        .rect(field, 5, BASE, (1., LINE), StrokeKind::Inside);
    d.prompt(
        ui,
        field.shrink2(vec2(12., 10.)),
        FontFamily::Proportional,
        &[13.],
    );
    d.generate(ui, rect(926., 598., 161., 53.), |ui, h| {
        if h.on {
            let spinner = Spinner::new().color(MINT);
            spinner.paint_at(ui, rect(934., 612., 25., 25.));
            label(ui, 971., 625., 15., MINT, h.text);
        } else {
            primary(ui, h);
            let font = FontId::proportional(15.);
            let center = h.r.center();
            write(
                ui,
                center,
                Align2::CENTER_CENTER,
                font,
                BASE,
                "Generate MIDI",
            );
        }
    });
    d.status(ui, rect(360., 658., 727., 22.), 12.5, 1);
}

pub fn miniature(m: &Mini) {
    m.fill([0., 0., 1120., 704.], 0., BASE);
    m.fill([0., 0., 1120., 64.], 0., rgb(14, 20, 25));
    m.fill([24., 14., 200., 36.], 6., FIELD);
    m.fill([946., 14., 158., 36.], 6., MINT);
    m.fill([16., 78., 313., 610.], 10., PANEL);
    m.fill([343., 78., 761., 460.], 10., PANEL);
    m.fill([343., 550., 761., 138.], 10., PANEL);
    for i in 0..4 {
        m.fill([33., 150. + i as f32 * 44., 279., 20.], 4., FIELD);
    }
    for (i, color) in COLORS.into_iter().enumerate() {
        let y = 159. + i as f32 * 33.;
        m.fill([360., y + 6., 70., 18.], 3., FIELD);
        m.notes(i, [450., y + 4., 638., 25.], 8., |_| color);
        let x = 33. + (i % 3) as f32 * 95.;
        m.fill([x, 532. + (i / 3) as f32 * 36., 89., 29.], 5., FIELD);
    }
    m.fill([360., 598., 553., 53.], 5., BASE);
    m.fill([926., 598., 161., 53.], 6., MINT);
}
