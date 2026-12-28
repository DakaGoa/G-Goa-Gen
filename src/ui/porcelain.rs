//! White cards on a pale ground, one colour per track and one warm accent.
use super::*;

const GROUND: Color32 = rgb(233, 236, 240);
const CARD: Color32 = Color32::WHITE;
const SOFT: Color32 = rgb(241, 243, 246);
const TRACK: Color32 = rgb(222, 227, 234);
const INK: Color32 = rgb(28, 35, 51);
const SUB: Color32 = rgb(96, 106, 126);
const FAINT: Color32 = rgb(123, 133, 150);
const MARIGOLD: Color32 = rgb(255, 157, 10);
const COLORS: [Color32; N] = [
    rgb(232, 87, 79),
    rgb(168, 111, 208),
    rgb(240, 145, 43),
    rgb(217, 165, 20),
    rgb(47, 159, 208),
    rgb(229, 80, 140),
    rgb(106, 123, 224),
    rgb(62, 143, 232),
    rgb(47, 165, 111),
    rgb(196, 95, 176),
    rgb(91, 139, 154),
];
pub static PALETTE: Palette = Palette {
    light: true,
    base: GROUND,
    panel: CARD,
    field: SOFT,
    line: rgb(217, 222, 230),
    ink: INK,
    sub: SUB,
    accent: MARIGOLD,
    on_accent: rgb(42, 25, 0),
    note: rgb(31, 131, 84),
    warn: rgb(194, 57, 20),
    select: rgb(255, 224, 173),
};

fn card(ui: &Ui, r: Rect) {
    let shadow = Shadow {
        offset: [0, 6],
        blur: 22,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(40, 50, 74, 26),
    };
    ui.painter().add(shadow.as_shape(r, 16));
    ui.painter().rect_filled(r, 16, CARD);
}
fn pill(ui: &Ui, r: Rect, fill: Color32) {
    ui.painter().rect_filled(r, r.height() / 2., fill);
}
fn soften(fill: Color32, hot: bool) -> Color32 {
    fill.lerp_to_gamma(if hot { INK } else { fill }, 0.08)
}
/// Plain text that darkens under the pointer.
fn link(ui: &Ui, h: &Hit) {
    let color = if h.hot { INK } else { SUB };
    centred(ui, h, FontId::proportional(14.), color);
}
fn dotted(ui: &Ui, h: &Hit) {
    let cy = h.r.center().y;
    let dot = pos2(h.r.left() + 9., cy);
    if h.on {
        ui.painter().circle_filled(dot, 4., MARIGOLD);
    } else {
        ui.painter().circle_stroke(dot, 3.5, (1.3, FAINT));
    }
    let color = if h.on || h.hot { INK } else { FAINT };
    label(ui, h.r.left() + 20., cy, 14.5, color, h.text);
}
fn field(ui: &Ui, h: &Hit) {
    ui.painter().rect_filled(h.r, 9, soften(SOFT, h.hot));
    let cy = h.r.center().y;
    let at = pos2(h.r.left() + 14., cy);
    write(ui, at, Align2::LEFT_CENTER, strong(15.5), INK, h.text);
    chevron(ui, h.r.right() - 16., cy, SUB);
}
fn round_key(lit: Color32) -> impl Fn(&Ui, &Hit) {
    move |ui, h| {
        let fill = if h.on { lit } else { soften(SOFT, h.hot) };
        ui.painter().circle_filled(h.r.center(), 11., fill);
        centred(ui, h, strong(12.5), if h.on { CARD } else { SUB });
    }
}

const ROW: f32 = 31.6;
const TOP: f32 = 122.;
const LEFT: f32 = 384.;
const STEP: f32 = (1084. - LEFT) / 64.;

pub fn live(ui: &mut Ui, d: &mut Desk) {
    lotus(ui.painter(), pos2(34., 33.), 16., MARIGOLD);
    let left = Align2::LEFT_CENTER;
    write(ui, pos2(58., 33.), left, strong(21.), INK, "Goa-Gen");

    pill(ui, rect(206., 14., 404., 38.), CARD);
    d.play(ui, rect(209., 17., 104., 32.), |ui, h| {
        pill(ui, h.r, if h.hot { rgb(52, 62, 86) } else { INK });
        play_icon(ui, pos2(232., 33.), h.on, CARD);
        write(ui, pos2(247., 33.), left, strong(14.5), CARD, h.text);
    });
    d.sync(ui, rect(322., 17., 98., 32.), dotted);
    d.kick(ui, rect(430., 17., 66., 32.), dotted);
    d.monitor(ui, rect(508., 17., 92., 32.), dotted);
    label(ui, 628., 33., 14., SUB, "Output");
    let track = Rangef::new(684., 750.);
    d.level(ui, rect(676., 21., 82., 24.), Some(track), |ui, part, _| {
        let x = 684. + 66. * part;
        rail(ui, 682.0..=752., 33., 4., TRACK);
        rail(ui, 682.0..=x, 33., 4., INK);
        ui.painter().circle(pos2(x, 33.), 6.5, CARD, (2., INK));
    });
    let look = (FontId::proportional(14.), INK, Align::Min);
    d.level_number(ui, rect(764., 22., 58., 22.), "", Some(look));
    d.size(ui, rect(824., 20., 56., 26.), |ui, h| {
        let color = if h.hot { INK } else { SUB };
        label(ui, h.r.left() + 2., 33., 14., color, h.text);
        chevron(ui, h.r.right() - 9., 33., color);
    });
    d.settings(ui, rect(880., 20., 60., 26.), link);
    d.export(ui, rect(944., 14., 70., 38.), |ui, h| {
        pill(ui, h.r, soften(CARD, h.hot));
        centred(ui, h, FontId::proportional(14.5), INK);
    });
    d.drag_all(ui, rect(1020., 14., 84., 38.), |ui, h| {
        pill(ui, h.r, if h.hot { rgb(52, 62, 86) } else { INK });
        grip(ui, 1035., 33., CARD);
        write(ui, pos2(1050., 33.), left, strong(14.5), CARD, "Drag");
    });

    card(ui, rect(16., 66., 1088., 414.));
    let title = d.w.project.song.title();
    write(ui, pos2(36., 87.), left, strong(19.), INK, title);
    label(ui, 36., 108., 13., SUB, d.summary());
    d.reset_mix(ui, rect(306., 97., 64., 22.), link);
    lanes(ui, d);

    card(ui, rect(16., 494., 470., 194.));
    card(ui, rect(498., 494., 212., 194.));
    card(ui, rect(722., 494., 382., 194.));
    d.status(ui, rect(742., 638., 200., 38.), 12.5, 2);
}

fn lanes(ui: &mut Ui, d: &mut Desk) {
    let bottom = TOP + ROW * N as f32 - 3.;
    for bar in 0..4 {
        let x = LEFT + bar as f32 * STEP * 16.;
        label(ui, x + 2., 97., 13., SUB, format!("Bar {}", bar + 1));
        let fill = if bar % 2 == 0 {
            rgb(245, 247, 249)
        } else {
            rgb(250, 251, 252)
        };
        let area = rect(x, TOP, STEP * 16. - 1.5, bottom - TOP);
        ui.painter().rect_filled(area, 8, fill);
        for beat in 1..4 {
            let x = x + beat as f32 * STEP * 4.;
            ui.painter()
                .vline(x, TOP + 4. ..=bottom - 4., (1., rgb(230, 234, 239)));
        }
    }
    for i in (0..N)
        .filter(|i| !d.w.project.song.tracks[*i].is_empty())
        .collect::<Vec<_>>()
    {
        let cy = TOP + i as f32 * ROW + ROW / 2. - 1.5;
        let color = COLORS[i];
        let around = |x: f32| Rect::from_center_size(pos2(x, cy), vec2(24., 24.));
        d.mute(ui, around(177.), i, round_key(rgb(201, 58, 50)));
        d.solo(ui, around(205.), i, round_key(rgb(190, 112, 0)));
        let track = Rangef::new(233., 287.);
        d.fader(ui, rect(224., cy - 11., 72., 22.), i, track, |ui, part| {
            let x = 233. + 54. * part;
            rail(ui, 230.0..=290., cy, 4., TRACK);
            rail(ui, 230.0..=x, cy, 4., color);
            ui.painter().circle(pos2(x, cy), 5., CARD, (2., color));
        });
        let look = (FontId::proportional(13.), SUB, Align::Max);
        d.db(ui, rect(296., cy - 10., 26., 20.), i, Some(look));
        d.drag(ui, rect(334., cy - 11., 36., 22.), i, |ui, h| {
            ui.painter().rect_filled(h.r, 7, soften(SOFT, h.hot));
            grip(ui, h.r.center().x - 2.5, cy, if h.hot { INK } else { SUB });
        });
        let rise = d.rise(i);
        let place = |n: &Note| {
            rect(
                LEFT + n.start as f32 * 0.5 * STEP + 1.,
                cy - rise(n) * (ROW - 13.) - 3.2,
                (n.len as f32 * 0.5 * STEP - 1.8).max(4.6),
                6.4,
            )
        };
        let heard = d.w.project.heard(i);
        let shade = |n: &Note| {
            let bright = 0.4 + 0.6 * n.vel as f32 / 127.;
            CARD.lerp_to_gamma(color, if heard { bright } else { 0.22 })
        };
        d.notes(ui, i, place, shade, (INK, 3));
    }
    if let Some(step) = d.playhead() {
        let x = LEFT + step * STEP;
        ui.painter().vline(x, TOP - 6. ..=bottom, (1.6, INK));
        ui.painter().circle_filled(pos2(x, TOP - 8.), 4.5, INK);
    }
}

pub fn setup(ui: &mut Ui, d: &mut Desk) {
    d.select_all(ui, rect(234., 97., 70., 22.), link);
    for i in 0..N {
        let cy = TOP + i as f32 * ROW + ROW / 2. - 1.5;
        let known = d.active(i);
        d.select(ui, rect(34., cy - 13., 124., 26.), i, |ui, h| {
            let switch = rect(36., cy - 8., 28., 16.);
            let fill = if h.on { COLORS[i] } else { rgb(205, 211, 221) };
            pill(ui, switch, soften(fill, h.hot));
            let knob = pos2(if h.on { 56. } else { 44. }, cy);
            ui.painter().circle_filled(knob, 6., CARD);
            let (font, color) = if h.on || known {
                (strong(15.), INK)
            } else {
                (FontId::proportional(15.), if h.hot { INK } else { FAINT })
            };
            write(ui, pos2(76., cy), Align2::LEFT_CENTER, font, color, h.text);
        });
    }

    label(ui, 36., 518., 13.5, SUB, "Key");
    label(ui, 112., 518., 13.5, SUB, "Scale");
    label(ui, 320., 518., 13.5, SUB, "Octaves");
    d.key(ui, rect(36., 532., 64., 34.), field);
    d.scale(ui, rect(112., 532., 194., 34.), field);
    let track = Rangef::new(328.2, 328.2 + 7. * 18.4);
    d.octaves(ui, rect(318., 530., 150., 38.), track, |ui, low, high| {
        for k in 0..8 {
            let x = 328.2 + k as f32 * 18.4;
            let on = (low - 1. ..=high + 1.).contains(&x);
            let cell = rect(x - 8.2, 532., 16.4, 34.);
            ui.painter()
                .rect_filled(cell, 5, if on { INK } else { SOFT });
            let color = if on { CARD } else { FAINT };
            let (at, font) = (cell.center(), strong(13.));
            write(ui, at, Align2::CENTER_CENTER, font, color, k + 1);
        }
    });
    for (i, dial) in [
        Dial::Tempo,
        Dial::Complexity,
        Dial::Density,
        Dial::Variation,
    ]
    .into_iter()
    .enumerate()
    {
        let center = pos2(76. + i as f32 * 116., 620.);
        let color = if i == 0 { MARIGOLD } else { INK };
        let area = Rect::from_center_size(center, Vec2::splat(66.));
        d.dial(ui, area, dial, None, |ui, part, hot| {
            let width = if hot { 7.5 } else { 6. };
            arc(ui, center, 27., 1., width, rgb(228, 232, 238));
            arc(ui, center, 27., part, width, color);
        });
        let area = Rect::from_center_size(center, vec2(34., 22.));
        let look = (strong(17.), INK, Align::Center);
        d.dial_number(ui, area, dial, ("", ""), Some(look));
        let at = center + vec2(0., 45.);
        let font = FontId::proportional(13.5);
        write(ui, at, Align2::CENTER_CENTER, font, SUB, dial.name());
    }

    label(ui, 518., 518., 13.5, SUB, "Artist blend");
    d.blend_help(ui, rect(518., 508., 100., 20.));
    for (j, role) in ["Melody, key and scale", "Rhythm and acid"]
        .into_iter()
        .enumerate()
    {
        let area = rect(518., 532. + j as f32 * 54., 172., 47.);
        d.artist(ui, area, j, |ui, h| {
            let (fill, sub) = if j == 0 {
                (rgb(255, 245, 228), rgb(125, 94, 42))
            } else {
                (SOFT, SUB)
            };
            ui.painter().rect_filled(h.r, 10, soften(fill, h.hot));
            let name = rect(h.r.left() + 12., h.r.top() + 5., 134., 20.);
            let color = if h.on { INK } else { SUB };
            lines(ui, name, strong(15.), color, h.text.into(), 1);
            label(ui, h.r.left() + 12., h.r.top() + 34., 12.5, sub, role);
            chevron(ui, h.r.right() - 15., h.r.top() + 16., sub);
        });
    }
    d.swap(ui, rect(512., 650., 48., 26.), link);
    d.clear(ui, rect(648., 650., 48., 26.), link);

    let prompt = rect(742., 508., 342., 60.);
    d.prompt(ui, prompt, FontFamily::Proportional, &[15.5, 14., 13.]);
    ui.painter()
        .hline(742.0..=1084., 576., (1., rgb(228, 232, 238)));
    for j in 0..3 {
        let area = rect(742. + j as f32 * 76., 586., 70., 28.);
        d.provider(ui, area, j, |ui, h| {
            let fill = if h.on { INK } else { SOFT };
            pill(ui, h.r, soften(fill, h.hot && !h.on));
            centred(ui, h, strong(13.5), if h.on { CARD } else { SUB });
        });
    }
    d.api(ui, rect(1000., 588., 88., 24.), link);
    d.model(ui, rect(744., 618., 196., 18.), FontId::proportional(12.5));
    d.generate(ui, rect(950., 630., 134., 44.), |ui, h| {
        let fill = if h.hot { rgb(255, 176, 56) } else { MARIGOLD };
        pill(ui, h.r, if h.on { TRACK } else { fill });
        let size = if h.on { 15. } else { 17. };
        centred(ui, h, strong(size), PALETTE.on_accent);
    });
}

pub fn miniature(m: &Mini) {
    m.fill([0., 0., 1120., 704.], 0., GROUND);
    lotus(m.p, m.spot(36., 34.), 20. * m.scale(), MARIGOLD);
    m.fill([206., 14., 404., 38.], 19., CARD);
    m.fill([209., 17., 104., 32.], 16., INK);
    m.fill([1020., 14., 84., 38.], 19., INK);
    m.fill([16., 66., 1088., 414.], 16., CARD);
    m.fill([16., 494., 470., 194.], 16., CARD);
    m.fill([498., 494., 212., 194.], 16., CARD);
    m.fill([722., 494., 382., 194.], 16., CARD);
    m.fill([LEFT, TOP, 700., 345.], 8., SOFT);
    for (i, color) in COLORS.into_iter().enumerate() {
        let y = TOP + i as f32 * ROW;
        let on = !m.song.tracks[i].is_empty();
        m.fill([36., y + 6., 34., 19.], 10., if on { color } else { TRACK });
        m.fill([84., y + 11., 70., 9.], 4., if on { SUB } else { TRACK });
        m.notes(i, [LEFT, y + 3., 700., 25.], 9., |_| color);
    }
    for i in 0..4 {
        let center = m.spot(76. + i as f32 * 116., 616.);
        let color = if i == 0 { MARIGOLD } else { INK };
        m.p.circle_stroke(center, 28. * m.scale(), (1.4, color));
    }
    m.fill([518., 534., 172., 46.], 10., rgb(255, 238, 208));
    m.fill([518., 588., 172., 46.], 10., SOFT);
    m.fill([950., 626., 134., 48.], 24., MARIGOLD);
}
