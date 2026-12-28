//! A studio editor: tracks on the left, one of them large in a piano roll, settings on the right.
use super::*;

const GROUND: Color32 = rgb(27, 27, 29);
const PANEL: Color32 = rgb(38, 38, 40);
const FIELD: Color32 = rgb(48, 48, 51);
const LINE: Color32 = rgb(62, 62, 67);
const RAIL: Color32 = rgb(71, 71, 76);
const INK: Color32 = rgb(236, 234, 230);
const SUB: Color32 = rgb(165, 163, 158);
const FAINT: Color32 = rgb(139, 137, 141);
const CORAL: Color32 = rgb(255, 143, 90);
const BLACK: Color32 = rgb(42, 16, 5);
const COLORS: [Color32; N] = [
    CORAL,
    rgb(199, 155, 240),
    rgb(242, 193, 78),
    rgb(224, 160, 60),
    rgb(92, 184, 228),
    rgb(240, 113, 156),
    rgb(140, 147, 234),
    rgb(106, 165, 238),
    rgb(124, 201, 138),
    rgb(217, 138, 208),
    rgb(143, 179, 189),
];
pub static PALETTE: Palette = Palette {
    light: false,
    base: GROUND,
    panel: PANEL,
    field: FIELD,
    line: LINE,
    ink: INK,
    sub: SUB,
    accent: CORAL,
    on_accent: BLACK,
    note: rgb(140, 214, 154),
    warn: rgb(255, 200, 96),
    select: rgb(107, 62, 40),
};

fn chip(ui: &Ui, h: &Hit) {
    let fill = if h.hot { LINE } else { FIELD };
    ui.painter().rect_filled(h.r, 6, fill);
    let color = if h.on || h.hot { INK } else { SUB };
    centred(ui, h, FontId::proportional(14.), color);
    if h.on {
        let y = h.r.bottom() - 4.;
        rail(ui, h.r.left() + 9. ..=h.r.right() - 9., y, 2., CORAL);
    }
}
fn link(ui: &Ui, h: &Hit) {
    let color = if h.hot { INK } else { SUB };
    centred(ui, h, FontId::proportional(13.5), color);
}
fn menu(ui: &Ui, h: &Hit) {
    let fill = if h.hot { LINE } else { FIELD };
    ui.painter().rect_filled(h.r, 6, fill);
    let cy = h.r.center().y;
    let at = pos2(h.r.left() + 12., cy);
    write(ui, at, Align2::LEFT_CENTER, strong(14.5), INK, h.text);
    chevron(ui, h.r.right() - 15., cy, SUB);
}
fn letter(lit: Color32) -> impl Fn(&Ui, &Hit) {
    move |ui, h| {
        if h.on {
            ui.painter().rect_filled(h.r, 4, lit);
        }
        let color = match (h.on, h.hot) {
            (true, _) => BLACK,
            (_, true) => INK,
            _ => SUB,
        };
        centred(ui, h, strong(12.), color);
    }
}
fn slide(x: f32, width: f32, y: f32) -> impl Fn(&Ui, f32, bool) {
    move |ui, part, hot| {
        rail(ui, x..=x + width, y, 4., RAIL);
        rail(ui, x..=x + width * part, y, 4., CORAL);
        let r = if hot { 7.5 } else { 6.5 };
        ui.painter()
            .circle_filled(pos2(x + width * part, y), r, INK);
    }
}

pub fn live(ui: &mut Ui, d: &mut Desk) {
    ui.painter().rect_filled(rect(0., 0., 1120., 52.), 0, PANEL);
    lotus(ui.painter(), pos2(28., 26.), 13., CORAL);
    let left = Align2::LEFT_CENTER;
    write(ui, pos2(48., 26.), left, strong(18.), INK, "Goa-Gen");
    d.play(ui, rect(236., 11., 92., 30.), |ui, h| {
        let fill = if h.hot { rgb(255, 170, 128) } else { CORAL };
        ui.painter().rect_filled(h.r, 6, fill);
        play_icon(ui, pos2(255., 26.), h.on, BLACK);
        write(ui, pos2(270., 26.), left, strong(14.), BLACK, h.text);
    });
    d.sync(ui, rect(338., 11., 84., 30.), chip);
    d.kick(ui, rect(428., 11., 50., 30.), chip);
    d.monitor(ui, rect(484., 11., 72., 30.), chip);
    label(ui, 574., 26., 13.5, SUB, "Output");
    let track = Rangef::new(626., 702.);
    d.level(ui, rect(618., 14., 92., 24.), Some(track), |ui, part, _| {
        let x = 626. + 76. * part;
        rail(ui, 624.0..=704., 26., 4., RAIL);
        rail(ui, 624.0..=x, 26., 4., INK);
        ui.painter().circle_filled(pos2(x, 26.), 6.5, INK);
    });
    let look = (FontId::proportional(13.5), INK, Align::Min);
    d.level_number(ui, rect(716., 15., 58., 22.), "", Some(look));
    d.size(ui, rect(778., 13., 56., 26.), |ui, h| {
        let color = if h.hot { INK } else { SUB };
        label(ui, h.r.left() + 2., 26., 13.5, color, h.text);
        chevron(ui, h.r.right() - 9., 26., color);
    });
    d.settings(ui, rect(838., 13., 58., 26.), link);
    d.export(ui, rect(902., 11., 84., 30.), |ui, h| {
        let fill = if h.hot { LINE } else { FIELD };
        ui.painter().rect_filled(h.r, 6, fill);
        centred(ui, h, FontId::proportional(14.), INK);
    });
    d.drag_all(ui, rect(994., 11., 110., 30.), |ui, h| {
        let fill = if h.hot { Color32::WHITE } else { INK };
        ui.painter().rect_filled(h.r, 6, fill);
        grip(ui, 1009., 26., GROUND);
        write(ui, pos2(1025., 26.), left, strong(14.), GROUND, h.text);
    });
    tracks(ui, d);
    roll(ui, d);
    ui.painter()
        .rect_filled(rect(853., 53., 267., 549.), 0, PANEL);
    ui.painter()
        .rect_filled(rect(224., 603., 896., 101.), 0, rgb(34, 34, 36));
    ui.painter().hline(224.0..=1120., 602.5, (1., LINE));
    d.status(ui, rect(14., 666., 202., 34.), 12., 2);
}

fn tracks(ui: &mut Ui, d: &mut Desk) {
    ui.painter()
        .rect_filled(rect(0., 53., 224., 651.), 0, PANEL);
    for i in 0..N {
        let y = 58. + i as f32 * 42.;
        let active = d.active(i);
        let row = rect(6., y, 212., 40.);
        let hot = ui.rect_contains_pointer(row);
        if d.panel.lane == i {
            ui.painter().rect_filled(row, 8, rgb(62, 53, 50));
        } else if hot {
            ui.painter().rect_filled(row, 8, rgb(46, 46, 49));
        }
        let hint = "Click to see its notes in the piano roll. ";
        if d.name(ui, row, i, hint) {
            d.panel.lane = i;
        }
        let mark = if active { COLORS[i] } else { RAIL };
        ui.painter()
            .rect_filled(rect(12., y + 7., 4., 26.), 2, mark);
        let (cy, left) = (y + 12., Align2::LEFT_CENTER);
        if !active {
            label(ui, 26., cy, 14., SUB, TRACKS[i]);
            label(ui, 26., y + 29., 12., FAINT, "Not in this loop");
            continue;
        }
        write(ui, pos2(26., cy), left, strong(14.), INK, TRACKS[i]);
        let red = letter(rgb(255, 124, 108));
        d.mute(ui, rect(136., cy - 9., 20., 18.), i, red);
        d.solo(ui, rect(158., cy - 9., 20., 18.), i, letter(COLORS[2]));
        let look = (FontId::proportional(12.5), SUB, Align::Max);
        d.db(ui, rect(178., cy - 9., 22., 18.), i, Some(look));
        d.drag(ui, rect(202., y + 1., 16., 24.), i, |ui, h| {
            let color = if h.hot { INK } else { SUB };
            grip(ui, 207., cy, color);
        });
        ui.painter()
            .rect_filled(rect(26., y + 22., 184., 13.), 3, GROUND);
        let rise = d.rise(i);
        let heard = d.w.project.heard(i);
        let color = COLORS[i].gamma_multiply(if heard { 1. } else { 0.4 });
        for n in &d.w.project.song.tracks[i] {
            let x = 28. + n.start as f32 * 180. / 128.;
            let bar = rect(
                x,
                y + 27.3 - rise(n) * 8.,
                (n.len as f32 * 180. / 128. - 0.6).max(1.8),
                2.4,
            );
            ui.painter().rect_filled(bar, 1, color);
        }
    }
}

const LEFT: f32 = 276.;
const RIGHT: f32 = 852.;
const STEP: f32 = (RIGHT - LEFT) / 64.;

fn roll(ui: &mut Ui, d: &mut Desk) {
    let lane = d.panel.lane;
    let color = COLORS[lane];
    let left = Align2::LEFT_CENTER;
    write(ui, pos2(238., 69.), left, strong(15.), color, TRACKS[lane]);
    label(ui, 318., 69., 13.5, SUB, d.w.project.song.title());
    label(ui, 520., 69., 13.5, SUB, d.summary());
    d.reset_mix(ui, rect(778., 58., 68., 22.), link);

    // At least 22 rows, so a single repeated note does not fill the whole roll.
    let notes = &d.w.project.song.tracks[lane];
    let pitches = || notes.iter().map(|n| n.pitch as i32);
    let low = pitches().min().unwrap_or(60);
    let high = pitches().max().unwrap_or(72);
    let rows = (high - low + 5).max(22);
    let bottom = (low + high - rows) / 2;
    let (top, h) = (92., 404. / rows as f32);
    let y = |pitch: i32| top + (bottom + rows - 1 - pitch) as f32 * h;
    let song = &d.w.project.song;
    let steps = SCALES[song.scale].1;
    let p = ui.painter();
    for pitch in bottom..bottom + rows {
        let tone = pitch.rem_euclid(12);
        let black = [1, 3, 6, 8, 10].contains(&tone);
        let in_scale = steps.contains(&(((tone + 12 - song.key as i32) % 12) as u8));
        let fill = if in_scale {
            rgb(38, 38, 41)
        } else {
            rgb(30, 30, 32)
        };
        let area = rect(LEFT, y(pitch), RIGHT - LEFT, h - 0.6);
        p.rect_filled(area, 0, fill);
        let (wide, fill) = if black {
            (24., rgb(18, 18, 19))
        } else {
            (34., rgb(216, 214, 209))
        };
        p.rect_filled(rect(238., y(pitch) + 0.3, wide, h - 1.), 1, fill);
        if tone == song.key as i32 && (0..128).contains(&pitch) {
            let ink = if black { INK } else { rgb(58, 58, 58) };
            let at = pos2(238. + wide - 3., y(pitch) + h / 2.);
            let font = FontId::proportional(h.min(10.5));
            let name = pitch_name(pitch as u8);
            write(ui, at, Align2::RIGHT_CENTER, font, ink, name);
        }
    }
    for beat in 0..=16 {
        let x = LEFT + beat as f32 * STEP * 4.;
        let color = if beat % 4 == 0 {
            rgb(78, 78, 84)
        } else {
            rgb(46, 46, 50)
        };
        p.vline(x, top..=602., (1., color));
    }
    for bar in 0..4 {
        let x = LEFT + bar as f32 * STEP * 16. + 6.;
        label(ui, x, 85., 11.5, SUB, format!("Bar {}", bar + 1));
    }
    let place = |n: &Note| {
        rect(
            LEFT + n.start as f32 * 0.5 * STEP + 0.8,
            y(n.pitch as i32) + 1.2,
            (n.len as f32 * 0.5 * STEP - 1.6).max(3.),
            h - 2.6,
        )
    };
    let area = rect(LEFT, top, RIGHT - LEFT, 404.);
    for i in (0..N).filter(|i| *i != lane) {
        let ghost = COLORS[i].gamma_multiply(0.24);
        for bar in song.tracks[i].iter().map(place) {
            if area.contains_rect(bar) {
                p.rect_filled(bar, 3, ghost);
            }
        }
    }
    let step = d.playhead();
    let heard = d.w.project.heard(lane);
    let shade = |n: &Note| {
        let (from, to) = (n.start as f32 / 2., (n.start + n.len) as f32 / 2.);
        if step.is_some_and(|s| (from..to).contains(&s)) {
            return Color32::WHITE;
        }
        let bright = 0.45 + 0.55 * n.vel as f32 / 127.;
        color.gamma_multiply(if heard { bright } else { 0.35 })
    };
    d.notes(ui, lane, place, shade, (Color32::WHITE, 3));

    label(ui, 232., 514., 10.5, SUB, "Velocity");
    for n in notes {
        let x = LEFT + n.start as f32 * 0.5 * STEP + 3.;
        let tip = 600. - n.vel as f32 / 127. * 84.;
        p.vline(x, tip..=600., (2.2, color.gamma_multiply(0.7)));
        p.circle_filled(pos2(x, tip), 3.1, color);
    }
    if notes.is_empty() {
        let at = pos2((LEFT + RIGHT) / 2., 280.);
        let text = format!(
            "{} is not in this loop. Switch it on under Generate tracks, then press Generate.",
            TRACKS[lane]
        );
        let font = FontId::proportional(14.);
        write(ui, at, Align2::CENTER_CENTER, font, SUB, text);
    }
    if let Some(step) = step {
        let x = LEFT + step * STEP;
        let white = Color32::WHITE;
        p.vline(x, 80.0..=602., (1.5, white));
        let flag = vec![pos2(x - 5., 78.), pos2(x + 5., 78.), pos2(x, 85.)];
        p.add(Shape::convex_polygon(flag, white, Stroke::NONE));
    }
}

pub fn setup(ui: &mut Ui, d: &mut Desk) {
    label(ui, 16., 535., 13., SUB, "Generate tracks");
    d.select_all(ui, rect(144., 525., 70., 20.), link);
    for (i, color) in COLORS.into_iter().enumerate() {
        let x = 12. + (i % 3) as f32 * 68.;
        let y = 550. + (i / 3) as f32 * 28.;
        d.select(ui, rect(x, y, 64., 24.), i, |ui, h| {
            let fill = PANEL.lerp_to_gamma(color, if h.on { 0.2 } else { 0. });
            let fill = if h.hot {
                fill.lerp_to_gamma(INK, 0.1)
            } else {
                fill
            };
            let edge = if h.on {
                color.gamma_multiply(0.7)
            } else {
                LINE
            };
            ui.painter()
                .rect(h.r, 5, fill, (1., edge), StrokeKind::Inside);
            let ink = if h.on { INK } else { FAINT };
            centred(ui, h, FontId::proportional(12.), ink);
        });
    }

    label(ui, 872., 78., 13.5, SUB, "Key");
    label(ui, 934., 78., 13.5, SUB, "Scale");
    d.key(ui, rect(872., 92., 56., 32.), menu);
    d.scale(ui, rect(934., 92., 168., 32.), menu);
    for (i, dial) in [
        Dial::Tempo,
        Dial::Complexity,
        Dial::Density,
        Dial::Variation,
    ]
    .into_iter()
    .enumerate()
    {
        let y = 152. + i as f32 * 48.;
        label(ui, 872., y, 13.5, SUB, dial.name());
        let track = Some(Rangef::new(873., 1101.));
        let area = rect(864., y + 8., 246., 20.);
        d.dial(ui, area, dial, track, slide(873., 228., y + 18.));
        let unit = if i == 0 { " BPM" } else { "" };
        let look = (strong(14.5), INK, Align::Max);
        let area = rect(1022., y - 11., 80., 20.);
        d.dial_number(ui, area, dial, ("", unit), Some(look));
    }
    label(ui, 872., 344., 13.5, SUB, "Octaves");
    let (low, high) = (d.set().low, d.set().high);
    let at = pos2(1102., 344.);
    let text = format!("{low} to {high}");
    write(ui, at, Align2::RIGHT_CENTER, strong(14.5), INK, text);
    let track = Rangef::new(873., 1101.);
    d.octaves(ui, rect(864., 352., 246., 20.), track, |ui, low, high| {
        rail(ui, 873.0..=1101., 362., 4., RAIL);
        rail(ui, low..=high, 362., 4., CORAL);
        for x in [low, high] {
            ui.painter().circle_filled(pos2(x, 362.), 6.5, INK);
        }
    });
    ui.painter().hline(872.0..=1102., 390., (1., LINE));

    label(ui, 872., 412., 13.5, SUB, "Artist blend");
    d.blend_help(ui, rect(872., 402., 90., 20.));
    d.swap(ui, rect(1012., 401., 46., 22.), link);
    d.clear(ui, rect(1062., 401., 44., 22.), link);
    for (j, role) in ["Melody, key and scale", "Rhythm and acid"]
        .into_iter()
        .enumerate()
    {
        let area = rect(872., 428. + j as f32 * 56., 230., 48.);
        d.artist(ui, area, j, |ui, h| {
            let fill = if h.hot { LINE } else { FIELD };
            ui.painter().rect_filled(h.r, 8, fill);
            let mark = if h.on { [CORAL, COLORS[4]][j] } else { RAIL };
            let (x, y) = (h.r.left(), h.r.top());
            ui.painter().rect_filled(rect(x, y + 10., 3., 28.), 1, mark);
            let name = rect(x + 14., y + 5., 190., 20.);
            let color = if h.on { INK } else { SUB };
            lines(ui, name, strong(14.5), color, h.text.into(), 1);
            label(ui, x + 14., y + 34., 12.5, SUB, role);
            chevron(ui, h.r.right() - 17., y + 24., SUB);
        });
    }

    for j in 0..3 {
        let area = rect(240. + j as f32 * 78., 613., 72., 26.);
        d.provider(ui, area, j, |ui, h| {
            let fill = if h.on || h.hot {
                FIELD
            } else {
                rgb(34, 34, 36)
            };
            let edge = if h.on { CORAL } else { LINE };
            ui.painter()
                .rect(h.r, 6, fill, (1., edge), StrokeKind::Inside);
            centred(ui, h, strong(13.5), if h.on { INK } else { SUB });
        });
    }
    d.model(ui, rect(488., 613., 350., 26.), FontId::proportional(13.));
    d.api(ui, rect(846., 613., 88., 26.), link);
    let field = rect(240., 646., 694., 46.);
    ui.painter()
        .rect(field, 8, GROUND, (1., LINE), StrokeKind::Inside);
    let area = field.shrink2(vec2(14., 5.));
    d.prompt(ui, area, FontFamily::Proportional, &[15.5, 13.]);
    d.generate(ui, rect(950., 613., 154., 79.), |ui, h| {
        let fill = match (h.on, h.hot) {
            (true, _) => RAIL,
            (_, true) => rgb(255, 170, 128),
            _ => CORAL,
        };
        ui.painter().rect_filled(h.r, 10, fill);
        let (size, ink) = if h.on { (17., INK) } else { (20., BLACK) };
        centred(ui, h, strong(size), ink);
    });
}

pub fn miniature(m: &Mini) {
    m.fill([0., 0., 1120., 704.], 0., GROUND);
    m.fill([0., 0., 1120., 52.], 0., PANEL);
    lotus(m.p, m.spot(30., 27.), 17. * m.scale(), CORAL);
    m.fill([236., 11., 92., 30.], 6., CORAL);
    m.fill([994., 11., 110., 30.], 6., INK);
    m.fill([0., 56., 224., 648.], 0., PANEL);
    m.fill([853., 56., 267., 546.], 0., PANEL);
    m.fill([224., 606., 896., 98.], 0., PANEL);
    for (i, color) in COLORS.into_iter().enumerate() {
        let y = 62. + i as f32 * 42.;
        let on = !m.song.tracks[i].is_empty();
        m.fill([12., y + 4., 6., 28.], 2., if on { color } else { RAIL });
        m.fill([28., y + 4., 70., 9.], 3., if on { SUB } else { RAIL });
        m.notes(i, [28., y + 18., 180., 14.], 5., |_| color);
    }
    for row in 0..11 {
        let y = 92. + row as f32 * 37.;
        m.fill([276., y, 576., 18.], 0., PANEL);
        m.fill([238., y, 34., 18.], 0., INK);
    }
    let lane = (0..N).find(|i| !m.song.tracks[*i].is_empty()).unwrap_or(0);
    m.notes(lane, [276., 120., 576., 340.], 17., |_| COLORS[lane]);
    for i in 0..5 {
        let y = 170. + i as f32 * 48.;
        m.fill([873., y, 228., 6.], 3., RAIL);
        m.fill([873., y, 170., 6.], 3., CORAL);
    }
    m.fill([872., 428., 230., 46.], 8., FIELD);
    m.fill([872., 484., 230., 46.], 8., FIELD);
    m.fill([240., 648., 694., 42.], 8., GROUND);
    m.fill([950., 614., 154., 76.], 10., CORAL);
}
