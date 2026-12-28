//! A machine on a desk: brushed metal, knobs, amber displays and step lights.
use super::*;

const INK: Color32 = rgb(27, 31, 33);
const RED: Color32 = rgb(232, 50, 28);
const AMBER: Color32 = rgb(255, 177, 61);
const KEY: Color32 = rgb(236, 238, 236);
const EDGE: Color32 = rgb(141, 147, 148);
const DARK: Color32 = rgb(36, 41, 44);
const SLOT: Color32 = rgb(58, 65, 68);
const QUIET: Color32 = rgb(154, 163, 165);
/// One colour per beat of the bar, like the step keys of a drum machine.
const BEATS: [Color32; 4] = [
    rgb(255, 59, 34),
    rgb(255, 138, 28),
    rgb(255, 211, 58),
    rgb(244, 241, 228),
];
pub static PALETTE: Palette = Palette {
    light: true,
    base: rgb(207, 212, 211),
    panel: KEY,
    field: rgb(218, 222, 221),
    line: rgb(168, 175, 174),
    ink: INK,
    sub: rgb(74, 83, 86),
    accent: RED,
    on_accent: Color32::WHITE,
    note: rgb(176, 36, 18),
    warn: rgb(160, 24, 10),
    select: rgb(246, 200, 191),
};

/// Windows has no bold cut of this font that egui can read, so the ink is laid down twice.
fn din(ui: &Ui, at: Pos2, side: Align2, size: f32, color: Color32, text: &str) {
    for dx in [0., 1. / ui.ctx().pixels_per_point()] {
        let font = FontId::proportional(size);
        write(ui, at + vec2(dx, 0.), side, font, color, text);
    }
}
fn cap(ui: &Ui, h: &Hit, fill: Color32) {
    let shade = h.r.translate(vec2(0., 2.));
    ui.painter().rect_filled(shade, 4, rgb(124, 130, 131));
    let fill = if h.hot {
        fill.lerp_to_gamma(Color32::WHITE, 0.6)
    } else {
        fill
    };
    ui.painter()
        .rect(h.r, 4, fill, (1., rgb(154, 160, 159)), StrokeKind::Inside);
}
fn led(ui: &Ui, at: Pos2, on: bool, off: Color32) {
    if on {
        ui.painter()
            .circle_filled(at, 5.2, RED.gamma_multiply(0.28));
        ui.painter().circle(at, 3.5, RED, (1., rgb(255, 176, 160)));
    } else {
        ui.painter().circle_filled(at, 3.5, off);
    }
}
fn key(ui: &Ui, h: &Hit) {
    cap(ui, h, KEY);
    din(ui, h.r.center(), Align2::CENTER_CENTER, 13., INK, h.text);
}
fn small_key(ui: &Ui, h: &Hit) {
    cap(ui, h, KEY);
    din(ui, h.r.center(), Align2::CENTER_CENTER, 12., INK, h.text);
}
fn light_key(ui: &Ui, h: &Hit) {
    cap(ui, h, KEY);
    led(
        ui,
        pos2(h.r.left() + 12., h.r.center().y),
        h.on,
        rgb(107, 42, 34),
    );
    let at = h.r.center() + vec2(7., 0.);
    din(ui, at, Align2::CENTER_CENTER, 13., INK, h.text);
}
fn dark_key(ui: &Ui, h: &Hit) {
    let shade = h.r.translate(vec2(0., 2.));
    ui.painter().rect_filled(shade, 4, rgb(124, 130, 131));
    let fill = if h.hot { SLOT } else { INK };
    ui.painter().rect_filled(h.r, 4, fill);
    let white = Color32::WHITE;
    din(ui, h.r.center(), Align2::CENTER_CENTER, 13., white, h.text);
}
/// A key on the dark sequencer panel.
fn slot_key(lit: Color32) -> impl Fn(&Ui, &Hit) {
    move |ui, h| {
        let (fill, ink) = if h.on {
            (lit, INK)
        } else if h.hot {
            (rgb(82, 90, 93), Color32::WHITE)
        } else {
            (SLOT, KEY)
        };
        ui.painter()
            .rect(h.r, 3, fill, (1., rgb(82, 90, 93)), StrokeKind::Inside);
        din(ui, h.r.center(), Align2::CENTER_CENTER, 12., ink, h.text);
    }
}
fn screen(ui: &Ui, r: Rect) {
    ui.painter().rect_filled(r.expand(2.), 4, EDGE);
    ui.painter().rect_filled(r, 3, rgb(26, 33, 29));
}
/// A menu on an amber display. Dim while nothing is chosen.
fn menu(prefix: &'static str, dim: bool) -> impl Fn(&Ui, &Hit) {
    move |ui, h| {
        screen(ui, h.r);
        let color = if h.hot {
            rgb(255, 214, 150)
        } else if dim && !h.on {
            AMBER.gamma_multiply(0.6)
        } else {
            AMBER
        };
        let text = h.r.shrink2(vec2(9., 0.)).with_max_x(h.r.right() - 22.);
        let shown = if h.on { prefix } else { "" };
        lines(
            ui,
            text,
            display(13.),
            color,
            format!("{shown}{}", h.text),
            1,
        );
        chevron(ui, h.r.right() - 13., h.r.center().y, color);
    }
}
fn knob(ui: &Ui, center: Pos2, part: f32, hot: bool) {
    let p = ui.painter();
    let r = 24.;
    for i in 0..=10 {
        let a = SWEEP * (1. - i as f32 / 5.);
        let far = if i % 5 == 0 { 9. } else { 7. };
        let ends = [around(center, r + 4., a), around(center, r + far, a)];
        p.line_segment(ends, Stroke::new(1.2f32, INK));
    }
    p.circle_filled(center + vec2(0., 3.), r, rgb(122, 128, 129));
    p.circle_filled(center, r, rgb(42, 47, 50));
    // The top catches the light.
    let (top, bottom) = if hot {
        (rgb(112, 120, 125), rgb(46, 52, 56))
    } else {
        (rgb(86, 93, 97), rgb(32, 36, 39))
    };
    let mut cap = Mesh::default();
    cap.colored_vertex(center, top.lerp_to_gamma(bottom, 0.5));
    for i in 0..=48 {
        let at = around(center, r - 5., i as f32 * TAU / 48.);
        let down = (at.y - center.y) / (r - 5.) * 0.5 + 0.5;
        cap.colored_vertex(at, top.lerp_to_gamma(bottom, down));
        if i > 0 {
            cap.add_triangle(0, i, i + 1);
        }
    }
    p.add(cap);
    let a = SWEEP * (1. - 2. * part);
    let ends = [around(center, r * 0.35, a), around(center, r - 3., a)];
    p.line_segment(ends, Stroke::new(3.0f32, Color32::WHITE));
}

const ROW: f32 = 30.4;
const TOP: f32 = 216.;
const LEFT: f32 = 374.;
const STEP: f32 = 11.25;

pub fn live(ui: &mut Ui, d: &mut Desk) {
    let p = ui.painter();
    let mut metal = Mesh::default();
    metal.colored_vertex(pos2(0., 0.), rgb(217, 220, 219));
    metal.colored_vertex(pos2(1120., 0.), rgb(217, 220, 219));
    metal.colored_vertex(pos2(0., 704.), rgb(180, 186, 187));
    metal.colored_vertex(pos2(1120., 704.), rgb(180, 186, 187));
    metal.add_triangle(0, 1, 2);
    metal.add_triangle(1, 2, 3);
    p.add(metal);
    let brush = Stroke::new(0.5f32, Color32::WHITE.gamma_multiply(0.16));
    for y in 0..235 {
        p.hline(0.0..=1120., y as f32 * 3. + 0.5, brush);
    }

    p.rect_filled(rect(16., 14., 176., 36.), 3, INK);
    let white = Color32::WHITE;
    let left = Align2::LEFT_CENTER;
    din(ui, pos2(28., 32.), left, 23., white, "Goa-Gen");
    let salmon = rgb(255, 106, 85);
    din(ui, pos2(124., 33.), left, 14., salmon, "AI MIDI");
    screen(ui, rect(208., 15., 216., 34.));
    let title = d.w.project.song.title();
    write(ui, pos2(218., 25.), left, display(13.), AMBER, title);
    let font = display(11.);
    write(ui, pos2(218., 39.5), left, font, AMBER, d.summary());

    d.play(ui, rect(440., 16., 84., 30.), light_key);
    d.sync(ui, rect(532., 16., 92., 30.), light_key);
    d.kick(ui, rect(632., 16., 64., 30.), light_key);
    d.monitor(ui, rect(704., 16., 84., 30.), light_key);
    d.size(ui, rect(796., 16., 62., 30.), |ui, h| {
        cap(ui, h, KEY);
        let at = pos2(h.r.left() + 9., h.r.center().y);
        din(ui, at, Align2::LEFT_CENTER, 13., INK, h.text);
        chevron(ui, h.r.right() - 11., h.r.center().y, INK);
    });
    d.settings(ui, rect(866., 16., 66., 30.), key);
    d.drag_all(ui, rect(940., 16., 82., 30.), dark_key);
    d.export(ui, rect(1030., 16., 74., 30.), dark_key);
    ui.painter()
        .hline(16.0..=1104., 62.5, (1., rgb(139, 145, 146)));
    ui.painter()
        .hline(16.0..=1104., 63.5, (1., Color32::WHITE.gamma_multiply(0.6)));

    let center = pos2(1072., 116.);
    let area = Rect::from_center_size(center, Vec2::splat(62.));
    d.level(ui, area, None, |ui, part, hot| knob(ui, center, part, hot));
    let look = (strong(13.), PALETTE.note, Align::Center);
    d.level_number(ui, rect(1036., 67., 72., 17.), "", Some(look));
    let at = pos2(1072., 158.);
    din(ui, at, Align2::CENTER_CENTER, 12.5, INK, "Output");

    sequencer(ui, d);
    d.status(ui, rect(18., 673., 1086., 20.), 13., 1);
}

fn sequencer(ui: &mut Ui, d: &mut Desk) {
    ui.painter()
        .rect_filled(rect(16., 188., 1088., 370.), 6, EDGE);
    ui.painter()
        .rect_filled(rect(18., 190., 1084., 366.), 5, DARK);
    d.reset_mix(ui, rect(140., 194., 62., 18.), slot_key(KEY));
    label(ui, 212., 203., 12., QUIET, "Level");
    label(ui, 308., 203., 12., QUIET, "MIDI");
    for bar in 0..4 {
        let x = LEFT + bar as f32 * STEP * 16. + 2.;
        label(ui, x, 203., 12., QUIET, format!("Bar {}", bar + 1));
    }
    for i in 0..N {
        let y = TOP + i as f32 * ROW;
        let cy = y + ROW / 2.;
        for beat in 0..16 {
            let x = LEFT + beat as f32 * STEP * 4.;
            let fill = if beat % 2 == 0 {
                rgb(57, 64, 68)
            } else {
                rgb(48, 54, 58)
            };
            let area = rect(x + 0.8, y + 3., STEP * 4. - 1.8, ROW - 6.);
            ui.painter().rect_filled(area, 1.5, fill);
        }
        for step in (0..64).filter(|s| s % 4 != 0) {
            let x = LEFT + step as f32 * STEP - 0.1;
            ui.painter().vline(x, y + 3. ..=y + ROW - 3., (1.8, DARK));
        }
        if !d.active(i) {
            continue;
        }
        let red = slot_key(rgb(255, 106, 85));
        d.mute(ui, rect(140., y + 4., 25., ROW - 9.), i, red);
        let yellow = slot_key(BEATS[2]);
        d.solo(ui, rect(170., y + 4., 25., ROW - 9.), i, yellow);
        let area = rect(206., y + 3., 88., ROW - 6.);
        d.fader(ui, area, i, Rangef::new(216., 284.), |ui, part| {
            rail(ui, 212.0..=288., cy, 4., rgb(15, 18, 20));
            let grip = Rect::from_center_size(pos2(216. + 68. * part, cy), vec2(9., 19.));
            ui.painter().rect_filled(grip, 2, KEY);
        });
        d.drag(ui, rect(302., y + 4., 54., ROW - 9.), i, |ui, h| {
            let fill = if h.hot { rgb(255, 170, 88) } else { BEATS[1] };
            ui.painter().rect_filled(h.r, 3, fill);
            din(ui, h.r.center(), Align2::CENTER_CENTER, 12.5, INK, h.text);
        });
        let rise = d.rise(i);
        let place = |n: &Note| {
            rect(
                LEFT + n.start as f32 * 0.5 * STEP + 0.8,
                cy - rise(n) * (ROW - 15.) - 3.5,
                (n.len as f32 * 0.5 * STEP - 1.8).max(3.8),
                7.,
            )
        };
        let heard = d.w.project.heard(i);
        let color = |n: &Note| {
            let bright = 0.4 + 0.6 * n.vel as f32 / 127.;
            BEATS[n.start as usize / 8 % 4].gamma_multiply(if heard { bright } else { 0.25 })
        };
        d.notes(ui, i, place, color, (Color32::WHITE, 1));
    }
    if let Some(step) = d.playhead() {
        let x = LEFT + step * STEP;
        let white = Color32::WHITE;
        ui.painter().vline(x, 210.0..=552., (2., white));
        let flag = vec![pos2(x - 6., 207.), pos2(x + 6., 207.), pos2(x, 215.)];
        ui.painter()
            .add(Shape::convex_polygon(flag, white, Stroke::NONE));
    }
}

pub fn setup(ui: &mut Ui, d: &mut Desk) {
    let middle = Align2::CENTER_CENTER;
    for (x, dial) in [
        (58., Dial::Key),
        (338., Dial::Tempo),
        (430., Dial::Complexity),
        (512., Dial::Density),
        (594., Dial::Variation),
        (676., Dial::Low),
        (758., Dial::High),
    ] {
        let center = pos2(x, 116.);
        let area = Rect::from_center_size(center, Vec2::splat(62.));
        d.dial(ui, area, dial, None, |ui, part, hot| {
            knob(ui, center, part, hot)
        });
        din(ui, pos2(x, 158.), middle, 12.5, INK, dial.name());
        if dial == Dial::Key {
            let key = KEYS[d.set().key];
            din(ui, pos2(x, 75.5), middle, 13., PALETTE.note, key);
        } else {
            let look = (strong(13.), PALETTE.note, Align::Center);
            let area = rect(x - 22., 67., 44., 17.);
            d.dial_number(ui, area, dial, ("", ""), Some(look));
        }
    }
    din(ui, pos2(196., 158.), middle, 12.5, INK, "Scale");
    d.scale(ui, rect(110., 99., 172., 34.), menu("", false));

    let at = pos2(812., 82.);
    din(ui, at, Align2::LEFT_CENTER, 12.5, INK, "Artist blend");
    d.blend_help(ui, rect(812., 72., 110., 20.));
    d.swap(ui, rect(932., 71., 46., 20.), small_key);
    d.clear(ui, rect(984., 71., 44., 20.), small_key);
    d.artist(ui, rect(812., 100., 216., 25.), 0, menu("", true));
    d.artist(ui, rect(812., 133., 216., 25.), 1, menu("b2b ", true));

    d.select_all(ui, rect(26., 194., 104., 18.), slot_key(KEY));
    for i in 0..N {
        let y = TOP + i as f32 * ROW;
        d.select(ui, rect(26., y + 2., 104., ROW - 5.), i, |ui, h| {
            let (fill, ink) = match (h.on, h.hot) {
                (true, false) => (KEY, INK),
                (true, true) => (Color32::WHITE, INK),
                (false, false) => (rgb(74, 81, 84), rgb(200, 207, 208)),
                (false, true) => (rgb(98, 106, 110), Color32::WHITE),
            };
            ui.painter().rect_filled(h.r, 3, fill);
            let cy = h.r.center().y;
            led(ui, pos2(37., cy), h.on, rgb(28, 32, 34));
            din(ui, pos2(48., cy), Align2::LEFT_CENTER, 13.5, ink, h.text);
        });
    }

    for j in 0..3 {
        let x = 16. + j as f32 * 92.;
        d.provider(ui, rect(x, 572., 84., 30.), j, light_key);
    }
    d.api(ui, rect(16., 612., 108., 28.), key);
    d.model(ui, rect(136., 612., 158., 28.), FontId::proportional(12.5));
    let paper = rect(308., 574., 602., 84.);
    ui.painter().rect_filled(paper.expand(2.), 4, EDGE);
    ui.painter().rect_filled(paper, 3, rgb(243, 234, 208));
    let family = FontFamily::Proportional;
    d.prompt(ui, paper.shrink2(vec2(16., 10.)), family, &[18., 15., 13.]);
    d.generate(ui, rect(928., 572., 176., 88.), |ui, h| {
        let base = h.r.translate(vec2(0., 5.));
        ui.painter().rect_filled(base, 8, rgb(142, 29, 15));
        ui.painter().rect_filled(h.r, 8, RED);
        let fill = if h.hot {
            rgb(250, 96, 74)
        } else {
            rgb(242, 68, 44)
        };
        ui.painter().rect_filled(h.r.shrink(6.), 5, fill);
        let size = if h.on { 22. } else { 29. };
        let white = Color32::WHITE;
        din(ui, h.r.center(), Align2::CENTER_CENTER, size, white, h.text);
    });
}

pub fn miniature(m: &Mini) {
    m.fill([0., 0., 1120., 704.], 0., rgb(200, 205, 205));
    m.fill([16., 14., 176., 36.], 4., INK);
    m.fill([208., 15., 216., 34.], 4., rgb(26, 33, 29));
    m.fill([222., 26., 150., 10.], 0., AMBER);
    for x in [440., 532., 624., 716., 808.] {
        m.fill([x, 16., 80., 30.], 4., KEY);
    }
    for x in [58., 338., 430., 512., 594., 676., 758., 1072.] {
        m.p.circle_filled(m.spot(x, 116.), 28. * m.scale(), rgb(42, 47, 50));
        let ends = [m.spot(x, 112.), m.spot(x + 12., 96.)];
        m.p.line_segment(ends, Stroke::new(1.0f32, Color32::WHITE));
    }
    for area in [
        [110., 98., 172., 36.],
        [812., 84., 216., 28.],
        [812., 122., 216., 28.],
    ] {
        m.fill(area, 4., rgb(26, 33, 29));
        m.fill([area[0] + 14., area[1] + 9., 110., 10.], 0., AMBER);
    }
    m.fill([16., 188., 1088., 370.], 6., DARK);
    for i in 0..N {
        let y = TOP + i as f32 * ROW;
        let on = !m.song.tracks[i].is_empty();
        m.fill([26., y + 3., 104., 23.], 3., if on { KEY } else { SLOT });
        m.fill(
            [302., y + 4., 54., 21.],
            3.,
            if on { BEATS[1] } else { SLOT },
        );
        m.fill([LEFT, y + 3., 720., 24.], 2., rgb(52, 59, 63));
        let beat = |n: &Note| BEATS[n.start as usize / 8 % 4];
        m.notes(i, [LEFT, y + 5., 720., 20.], 8., beat);
    }
    for x in [16., 108., 200.] {
        m.fill([x, 574., 84., 30.], 4., KEY);
    }
    m.fill([308., 574., 602., 84.], 4., rgb(243, 234, 208));
    m.fill([928., 572., 176., 92.], 8., RED);
}
