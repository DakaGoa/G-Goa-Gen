//! Deep green and ivory. The prompt is the headline and each track has a tile.
use super::*;

const GREEN: Color32 = rgb(11, 59, 52);
const TILE: Color32 = rgb(20, 87, 75);
const WELL: Color32 = rgb(15, 70, 60);
const EDGE: Color32 = rgb(52, 124, 108);
const RAIL: Color32 = rgb(47, 117, 102);
const IVORY: Color32 = rgb(245, 240, 225);
const SAGE: Color32 = rgb(160, 202, 186);
const APRICOT: Color32 = rgb(255, 176, 84);
const BROWN: Color32 = rgb(59, 34, 3);
pub static PALETTE: Palette = Palette {
    light: false,
    base: GREEN,
    panel: rgb(16, 74, 64),
    field: rgb(24, 97, 84),
    line: EDGE,
    ink: IVORY,
    sub: SAGE,
    accent: APRICOT,
    on_accent: BROWN,
    note: APRICOT,
    warn: rgb(255, 165, 145),
    select: rgb(41, 124, 107),
};

const MIDDLE: f32 = 35.;

fn dotted(ui: &Ui, h: &Hit) {
    let dot = pos2(h.r.left() + 8., MIDDLE);
    if h.on {
        ui.painter().circle_filled(dot, 4., APRICOT);
    } else {
        ui.painter().circle_stroke(dot, 3.5, (1.3, SAGE));
    }
    let color = if h.on || h.hot { IVORY } else { SAGE };
    label(ui, h.r.left() + 19., MIDDLE, 14.5, color, h.text);
}
fn link(ui: &Ui, h: &Hit) {
    let color = if h.hot { IVORY } else { SAGE };
    centred(ui, h, FontId::proportional(13.5), color);
}
/// An outlined pill, or a filled one while `on`.
fn pill(ui: &Ui, h: &Hit) -> Color32 {
    let round = h.r.height() / 2.;
    if h.on {
        ui.painter().rect_filled(h.r, round, IVORY);
        return GREEN;
    }
    let fill = if h.hot { TILE } else { Color32::TRANSPARENT };
    let edge = if h.hot { IVORY } else { SAGE };
    ui.painter()
        .rect(h.r, round, fill, (1., edge), StrokeKind::Inside);
    IVORY
}
fn letter(ui: &Ui, h: &Hit) {
    if h.on {
        ui.painter().rect_filled(h.r, 5, APRICOT);
    }
    let color = match (h.on, h.hot) {
        (true, _) => BROWN,
        (_, true) => IVORY,
        _ => SAGE,
    };
    centred(ui, h, strong(12.5), color);
}
fn slide(x: f32, width: f32, y: f32) -> impl Fn(&Ui, f32, bool) {
    move |ui, part, hot| {
        rail(ui, x..=x + width, y, 3., RAIL);
        rail(ui, x..=x + width * part, y, 3., APRICOT);
        let r = if hot { 6.5 } else { 5.5 };
        ui.painter()
            .circle_filled(pos2(x + width * part, y), r, IVORY);
    }
}
/// A round tick for a chosen part, a plus for one that can be added.
fn tick(ui: &Ui, at: Pos2, on: bool, hot: bool) {
    let p = ui.painter();
    if on {
        p.circle_filled(at, 8.5, if hot { IVORY } else { SAGE });
        let points = [vec2(-3.6, 0.2), vec2(-1., 2.9), vec2(3.8, -2.8)];
        let points = points.map(|d| at + d).to_vec();
        p.add(Shape::line(points, Stroke::new(1.8f32, GREEN)));
    } else {
        let pen = Stroke::new(1.4f32, if hot { IVORY } else { SAGE });
        p.circle_stroke(at, 8.5, pen);
        p.hline(at.x - 4. ..=at.x + 4., at.y, pen);
        p.vline(at.x, at.y - 4. ..=at.y + 4., pen);
    }
}

const TILE_SIZE: Vec2 = vec2(259., 122.);
fn tile(i: usize) -> Rect {
    let corner = vec2(24. + (i % 4) as f32 * 271., 160. + (i / 4) as f32 * 132.);
    Rect::from_min_size(corner.to_pos2(), TILE_SIZE)
}

pub fn live(ui: &mut Ui, d: &mut Desk) {
    let mut glow = Mesh::default();
    let center = pos2(560., 60.);
    glow.colored_vertex(center, rgb(23, 105, 90));
    for i in 0..=48 {
        glow.colored_vertex(around(center, 760., i as f32 * TAU / 48.), GREEN);
        if i > 0 {
            glow.add_triangle(0, i, i + 1);
        }
    }
    ui.painter().add(glow);
    let left = Align2::LEFT_CENTER;
    lotus(ui.painter(), pos2(36., MIDDLE), 15., APRICOT);
    write(ui, pos2(60., MIDDLE), left, display(25.), IVORY, "Goa-Gen");
    d.sync(ui, rect(204., 20., 92., 30.), dotted);
    d.kick(ui, rect(302., 20., 60., 30.), dotted);
    d.monitor(ui, rect(368., 20., 84., 30.), dotted);
    label(ui, 466., MIDDLE, 14., SAGE, "Output");
    let track = Rangef::new(524., 594.);
    d.level(ui, rect(516., 23., 86., 24.), Some(track), |ui, part, _| {
        let x = 524. + 70. * part;
        rail(ui, 522.0..=596., MIDDLE, 3., RAIL);
        rail(ui, 522.0..=x, MIDDLE, 3., IVORY);
        ui.painter().circle_filled(pos2(x, MIDDLE), 6., IVORY);
    });
    let look = (FontId::proportional(14.), IVORY, Align::Min);
    d.level_number(ui, rect(608., 24., 58., 22.), "", Some(look));
    d.size(ui, rect(668., 22., 56., 26.), |ui, h| {
        let color = if h.hot { IVORY } else { SAGE };
        label(ui, h.r.left() + 2., MIDDLE, 14., color, h.text);
        chevron(ui, h.r.right() - 9., MIDDLE, color);
    });
    d.settings(ui, rect(726., 22., 60., 26.), link);
    d.play(ui, rect(792., 17., 96., 36.), |ui, h| {
        let ink = pill(ui, h);
        play_icon(ui, pos2(811., MIDDLE), h.on, ink);
        label(ui, 825., MIDDLE, 14.5, ink, h.text);
    });
    d.export(ui, rect(896., 17., 74., 36.), |ui, h| {
        let ink = pill(ui, h);
        centred(ui, h, FontId::proportional(14.5), ink);
    });
    d.drag_all(ui, rect(978., 17., 118., 36.), |ui, h| {
        let fill = if h.hot { Color32::WHITE } else { IVORY };
        ui.painter().rect_filled(h.r, 18, fill);
        grip(ui, 996., MIDDLE, GREEN);
        write(
            ui,
            pos2(1012., MIDDLE),
            left,
            strong(14.5),
            GREEN,
            "Drag loop",
        );
    });

    ui.painter()
        .hline(24.0..=816., 122.5, (1., SAGE.gamma_multiply(0.5)));
    d.status(ui, rect(24., 131., 330., 20.), 13.5, 1);
    let info = format!("{}, {}", d.w.project.song.title(), d.summary());
    label(ui, 366., 141., 13.5, SAGE, info);
    d.reset_mix(ui, rect(750., 130., 68., 22.), link);
    for i in 0..N {
        if d.active(i) {
            track_tile(ui, d, i);
        }
    }
}

fn track_tile(ui: &mut Ui, d: &mut Desk, i: usize) {
    let r = tile(i);
    let (x, y) = (r.left(), r.top());
    ui.painter().rect_filled(r, 14, TILE);
    let cy = y + 22.;
    let left = Align2::LEFT_CENTER;
    let name = rect(x + 8., y + 6., 92., 32.);
    d.name(ui, name, i, "");
    let color = if ui.rect_contains_pointer(name) {
        Color32::WHITE
    } else {
        IVORY
    };
    write(ui, pos2(x + 16., cy), left, display(18.5), color, TRACKS[i]);
    d.mute(ui, rect(x + 143., cy - 10., 21., 20.), i, letter);
    d.solo(ui, rect(x + 167., cy - 10., 21., 20.), i, letter);
    let look = (FontId::proportional(13.), IVORY, Align::Max);
    d.db(ui, rect(x + 191., cy - 10., 27., 20.), i, Some(look));
    d.drag(ui, rect(x + 224., y + 6., 28., 32.), i, |ui, h| {
        grip(ui, x + 235., cy, if h.hot { APRICOT } else { IVORY });
    });
    let step = (r.width() - 32.) / 64.;
    let (left, top, height) = (x + 16., y + 44., 62.);
    for bar in 0..4 {
        let gap = if bar < 3 { 1. } else { 0. };
        let area = rect(
            left + bar as f32 * 16. * step,
            top,
            16. * step - gap,
            height,
        );
        ui.painter().rect_filled(area, 4, WELL);
    }
    let rise = d.rise(i);
    let place = |n: &Note| {
        rect(
            left + n.start as f32 * 0.5 * step + 0.4,
            top + height / 2. - rise(n) * (height - 14.) - 2.6,
            (n.len as f32 * 0.5 * step - 0.8).max(2.4),
            5.2,
        )
    };
    let now = d.playhead();
    let heard = d.w.project.heard(i);
    let shade = |n: &Note| {
        let (from, to) = (n.start as f32 / 2., (n.start + n.len) as f32 / 2.);
        if now.is_some_and(|s| (from..to).contains(&s)) {
            return APRICOT;
        }
        let bright = 0.4 + 0.6 * n.vel as f32 / 127.;
        IVORY.gamma_multiply(if heard { bright } else { 0.28 })
    };
    d.notes(ui, i, place, shade, (APRICOT, 2));
    if let Some(now) = now {
        let x = left + now * step;
        let range = top - 3. ..=top + height + 3.;
        ui.painter().vline(x, range, (1.4, APRICOT));
    }
}

pub fn setup(ui: &mut Ui, d: &mut Desk) {
    let left = Align2::LEFT_CENTER;
    let family = display(0.).family;
    let area = rect(24., 65., 792., 54.);
    d.prompt(ui, area, family, &[30., 20., 15.]);
    for j in 0..3 {
        let area = rect(850. + j as f32 * 83., 76., 79., 32.);
        d.provider(ui, area, j, |ui, h| {
            let ink = pill(ui, h);
            centred(ui, h, strong(14.), ink);
        });
    }
    d.model(ui, rect(850., 131., 150., 20.), FontId::proportional(13.5));
    d.api(ui, rect(1010., 130., 90., 22.), link);
    d.select_all(ui, rect(676., 130., 72., 22.), link);

    for i in 0..N {
        let r = tile(i);
        if d.active(i) {
            let at = pos2(r.left() + 122., r.top() + 22.);
            let area = Rect::from_center_size(at, Vec2::splat(24.));
            d.select(ui, area, i, |ui, h| tick(ui, at, h.on, h.hot));
            continue;
        }
        d.select(ui, r, i, |ui, h| {
            let fill = match (h.on, h.hot) {
                (true, _) => TILE.gamma_multiply(0.6),
                (_, true) => TILE.gamma_multiply(0.35),
                _ => Color32::TRANSPARENT,
            };
            ui.painter()
                .rect(r, 14, fill, (1., EDGE), StrokeKind::Inside);
            let color = if h.on || h.hot { IVORY } else { SAGE };
            let at = r.min + vec2(16., 22.);
            write(ui, at, left, display(18.5), color, h.text);
            tick(ui, pos2(r.right() - 24., at.y), h.on, h.hot);
            let text = if h.on {
                "Comes with the next loop"
            } else {
                "Add to the next loop"
            };
            label(ui, at.x, r.bottom() - 20., 13.5, SAGE, text);
        });
    }
    let s = &d.w.project.settings;
    let parts = s.selected.iter().filter(|x| **x).count();
    let who = match s.partners.len() {
        0 => s.provider.name().to_owned(),
        more => format!("{} providers", more + 1),
    };
    let plural = if parts == 1 { "" } else { "s" };
    let note = format!("{parts} track{plural} with {who}");
    d.generate(ui, tile(N), |ui, h| {
        let fill = match (h.on, h.hot) {
            (true, _) => SAGE,
            (_, true) => rgb(255, 194, 122),
            _ => APRICOT,
        };
        ui.painter().rect_filled(h.r, 14, fill);
        let petals = rgb(255, 205, 142);
        let center = pos2(h.r.right() - 50., h.r.center().y);
        lotus(ui.painter(), center, 44., petals);
        let at = pos2(h.r.left() + 20., h.r.center().y - 10.);
        let size = if h.on { 25. } else { 30. };
        write(ui, at, left, display(size), BROWN, h.text);
        label(ui, at.x, at.y + 32., 13.5, rgb(96, 58, 12), note);
    });

    ui.painter()
        .hline(24.0..=1096., 572.5, (1., SAGE.gamma_multiply(0.35)));
    let head = 596.;
    label(ui, 24., head, 13.5, SAGE, "Key");
    d.key(ui, rect(20., 608., 62., 44.), |ui, h| {
        let color = if h.hot { APRICOT } else { IVORY };
        write(ui, pos2(24., 630.), left, display(36.), color, h.text);
        chevron(ui, 76., 632., SAGE);
    });
    label(ui, 94., head, 13.5, SAGE, "Scale");
    d.scale(ui, rect(90., 608., 130., 52.), |ui, h| {
        let color = if h.hot { APRICOT } else { IVORY };
        let words: Vec<_> = h.text.split(' ').collect();
        for (k, word) in words.iter().enumerate() {
            let at = pos2(94., 622. + k as f32 * 25.);
            write(ui, at, left, display(21.), color, word);
        }
        chevron(ui, 212., 624., SAGE);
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
        let x = 240. + i as f32 * 106.;
        label(ui, x, head, 13.5, SAGE, dial.name());
        let look = (display(33.), IVORY, Align::Min);
        d.dial_number(ui, rect(x, 608., 84., 42.), dial, ("", ""), Some(look));
        let track = Some(Rangef::new(x + 1., x + 85.));
        let area = rect(x - 6., 651., 98., 22.);
        d.dial(ui, area, dial, track, slide(x + 1., 84., 662.));
    }
    label(ui, 668., head, 13.5, SAGE, "Octaves");
    let (low, high) = (d.set().low, d.set().high);
    let text = format!("{low} to {high}");
    write(ui, pos2(668., 630.), left, display(27.), IVORY, text);
    let track = Rangef::new(669., 761.);
    d.octaves(ui, rect(661., 651., 108., 22.), track, |ui, low, high| {
        rail(ui, 669.0..=761., 662., 3., RAIL);
        rail(ui, low..=high, 662., 3., APRICOT);
        for x in [low, high] {
            ui.painter().circle_filled(pos2(x, 662.), 5.5, IVORY);
        }
    });

    label(ui, 800., head, 13.5, SAGE, "Artist blend");
    d.blend_help(ui, rect(800., 586., 90., 20.));
    d.swap(ui, rect(1000., 585., 46., 22.), link);
    d.clear(ui, rect(1052., 585., 46., 22.), link);
    for j in 0..2 {
        let area = rect(796., 610. + j as f32 * 32., 304., 31.);
        d.artist(ui, area, j, |ui, h| {
            let color = match (h.on, h.hot) {
                (_, true) => Color32::WHITE,
                (true, _) => [IVORY, APRICOT][j],
                _ => SAGE,
            };
            let with = if h.on && j == 1 { "with " } else { "" };
            let name = rect(800., h.r.top(), 276., 31.);
            let text = format!("{with}{}", h.text);
            lines(ui, name, display(23.), color, text, 1);
            chevron(ui, 1088., h.r.center().y, SAGE);
        });
    }
}

pub fn miniature(m: &Mini) {
    m.fill([0., 0., 1120., 704.], 0., GREEN);
    lotus(m.p, m.spot(38., 36.), 19. * m.scale(), APRICOT);
    m.fill([978., 17., 118., 36.], 18., IVORY);
    m.fill([24., 80., 560., 20.], 6., IVORY);
    for x in [850., 933., 1016.] {
        m.fill([x, 76., 74., 32.], 16., if x < 900. { IVORY } else { TILE });
    }
    for i in 0..N {
        let r = tile(i);
        let on = !m.song.tracks[i].is_empty();
        let fill = if on { TILE } else { rgb(14, 69, 60) };
        m.fill([r.left(), r.top(), 259., 122.], 14., fill);
        let name = if on { IVORY } else { EDGE };
        m.fill([r.left() + 16., r.top() + 16., 70., 12.], 4., name);
        let area = [r.left() + 16., r.top() + 46., 227., 60.];
        m.notes(i, area, 9., |_| IVORY);
    }
    let r = tile(N);
    m.fill([r.left(), r.top(), 259., 122.], 14., APRICOT);
    m.fill([r.left() + 20., r.top() + 48., 130., 22.], 6., BROWN);
    for i in 0..5 {
        let x = 240. + i as f32 * 106.;
        m.fill([x, 612., 50., 26.], 6., IVORY);
        m.fill([x, 656., 84., 7.], 3., APRICOT);
    }
    m.fill([24., 610., 150., 26.], 6., IVORY);
    m.fill([800., 612., 200., 20.], 6., IVORY);
    m.fill([800., 646., 230., 20.], 6., APRICOT);
}
