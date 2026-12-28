use crate::{
    midi::{self, Event},
    music::*,
};
use std::f32::consts::{PI, TAU};
use wide::f32x8;

#[derive(Clone)]
pub struct Score {
    pub bpm: f64,
    pub version: u64,
    events: Vec<Event>,
    gain: [f32; N],
    kick: Option<u8>,
}

impl Score {
    pub fn compile(p: &Project, version: u64) -> Self {
        let mut events: Vec<_> = p
            .song
            .tracks
            .iter()
            .enumerate()
            .flat_map(|(i, t)| midi::events(i, t))
            .collect();
        events.sort_unstable();
        let gain = std::array::from_fn(|i| {
            if p.heard(i) {
                10f32.powf(p.mix[i].db as f32 / 20.)
            } else {
                0.
            }
        });
        Self {
            bpm: p.settings.bpm as f64,
            version,
            events,
            gain,
            kick: p.kick.then_some(24 + p.song.key as u8),
        }
    }
}

pub struct Block {
    pub rate: f32,
    pub bpm: f64,
    pub position: Option<f64>,
    pub playing: bool,
    pub gain: f32,
    pub audition: Option<(usize, Note)>,
}

#[derive(Default)]
pub struct Engine {
    voices: Voices,
    active: Vec<(u8, u8)>,
    kick: Kick,
    playing: bool,
    position: f64,
    next_tick: i64,
    version: u64,
    main_gain: f32,
    track_gain: [f32; N],
}

impl Engine {
    pub fn new() -> Self {
        Self {
            active: Vec::with_capacity(N * 128),
            ..Default::default()
        }
    }
    pub fn reset(&mut self) {
        self.playing = false;
        self.position = 0.;
        self.next_tick = 0;
        self.voices = Voices::default();
        self.kick = Kick::default();
    }
    pub fn step(&self) -> f32 {
        if self.playing {
            (self.position * 0.5).rem_euclid(64.) as f32
        } else {
            -1.
        }
    }

    fn release(&mut self, i: u8, pitch: u8) -> bool {
        if let Some(index) = self.active.iter().position(|&x| x == (i, pitch)) {
            self.active.swap_remove(index);
            self.voices
                .release(|s| s.track == i as usize && s.pitch == pitch && s.audition == 0);
            true
        } else {
            false
        }
    }
    pub fn render(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        score: &Score,
        b: Block,
        mut emit: impl FnMut(u32, u8, u8, u8),
    ) {
        if l.is_empty() {
            return;
        }
        let speed = b.bpm.clamp(1., 1000.) * 8. / (60. * b.rate as f64);
        let start = b
            .position
            .filter(|x| x.is_finite() && x.abs() < 1e12)
            .unwrap_or(if self.playing { self.position } else { 0. });
        let jump = (start - self.position).abs() > speed * 2.5;
        let restart =
            self.playing != b.playing || (b.playing && (jump || self.version != score.version));
        if restart || !b.playing || self.track_gain != score.gain {
            for index in (0..self.active.len()).rev() {
                let (ch, key) = self.active[index];
                if restart || !b.playing || score.gain[ch as usize] == 0. {
                    self.release(ch, key);
                    emit(0, ch, key, 0);
                }
            }
            if restart {
                self.voices.choke();
                self.kick = Kick::default();
                self.next_tick = (start - speed * 0.5).ceil() as i64;
                // Resume sustained notes when the DAW enters the middle of a bar.
                if b.playing {
                    let tick = start.rem_euclid(128.);
                    for e in score
                        .events
                        .iter()
                        .take_while(|e| (e.tick as f64) < tick - speed * 0.5)
                    {
                        let ch = e.track as usize;
                        if e.velocity > 0
                            && e.end as f64 > tick + speed * 0.5
                            && score.gain[ch] > 0.
                        {
                            self.active.push((e.track, e.pitch));
                            self.voices
                                .strike(ch, e.pitch, e.velocity, b.rate, 0, score.gain[ch]);
                            emit(0, e.track, e.pitch, e.velocity);
                        }
                    }
                }
            }
        }
        self.playing = b.playing;
        self.version = score.version;
        self.track_gain = score.gain;
        self.position = if b.playing { start } else { 0. };
        if score.kick.is_none() {
            self.kick = Kick::default();
        }
        if let Some((i, n)) = b.audition {
            let hold = (n.len as f64 / speed).round() as u32;
            self.voices
                .strike(i, n.pitch, n.vel, b.rate, hold.max(1), score.gain[i]);
        }
        l.fill(0.);
        r.fill(0.);
        if !b.playing && self.voices.is_empty() {
            return;
        }

        let mut next_sample = if b.playing {
            ((self.next_tick as f64 - start) / speed).round() as usize
        } else {
            usize::MAX
        };
        let ease = (600. / b.rate).min(1.);
        let mut sample = 0;
        while sample < l.len() {
            if sample == next_sample {
                let tick = self.next_tick.rem_euclid(128) as u8;
                if tick == 0 {
                    for (ch, key) in self.active.drain(..) {
                        emit(sample as u32, ch, key, 0);
                    }
                    self.voices.release(|s| s.audition == 0);
                }
                if tick.is_multiple_of(8) {
                    if let Some(key) = score.kick {
                        self.kick = Kick::new(key, b.rate);
                    }
                }
                let index = score.events.partition_point(|e| e.tick < tick);
                for e in score.events[index..].iter().take_while(|e| e.tick == tick) {
                    let ch = e.track as usize;
                    if e.velocity == 0 {
                        if !self.release(e.track, e.pitch) {
                            continue;
                        }
                    } else {
                        if score.gain[ch] == 0. {
                            continue;
                        }
                        self.active.push((e.track, e.pitch));
                        self.voices
                            .strike(ch, e.pitch, e.velocity, b.rate, 0, score.gain[ch]);
                    }
                    emit(sample as u32, e.track, e.pitch, e.velocity);
                }
                self.next_tick += 1;
                next_sample =
                    (((self.next_tick as f64 - start) / speed).round() as usize).max(sample + 1);
            }
            let end = l.len().min(next_sample).min(sample + 64);
            let (left, right) = (&mut l[sample..end], &mut r[sample..end]);
            self.voices.add(left, right, &score.gain, ease);
            for (x, y) in left.iter_mut().zip(right) {
                self.main_gain += (b.gain - self.main_gain) * ease;
                let k = self.kick.sample();
                *x = (*x + k) * self.main_gain;
                *y = (*y + k) * self.main_gain;
            }
            sample = end;
        }
        if b.playing {
            self.position = start + speed * l.len() as f64;
        }
        soft_clip(l);
        soft_clip(r);
    }
}

fn hz(key: u8) -> f32 {
    440. * 2f32.powf((key as f32 - 69.) / 12.)
}
fn decay(rate: f32, time: f32) -> f32 {
    (-1. / (rate * time)).exp()
}

#[derive(Default)]
struct Kick {
    phase: f32,
    base: f32,
    env: f32,
    sweep: f32,
    fall: f32,
    drop: f32,
}
impl Kick {
    fn new(key: u8, rate: f32) -> Self {
        Self {
            phase: 0.,
            base: hz(key) / rate,
            env: 1.,
            sweep: 5.,
            fall: decay(rate, 0.079),
            drop: decay(rate, 0.012),
        }
    }
    fn sample(&mut self) -> f32 {
        if self.env < 0.0001 {
            return 0.;
        }
        self.phase += self.base * (1. + self.sweep);
        self.sweep *= self.drop;
        self.env *= self.fall;
        (TAU * self.phase).sin() * self.env * 0.55
    }
}

// One preview sound per track: two detuned oscillators, one per side, into a four-pole filter.
struct Patch {
    pulse: f32, // Pulse width, or 0 for a saw.
    fm: f32,    // Above 0 replaces the oscillators with an FM sine.
    detune: f32, // Cents between the two sides.
    env: [f32; 4], // Attack, decay and release in seconds around the sustain level.
    cutoff: f32,
    sweep: f32, // Velocity-scaled filter envelope depth in Hz.
    fall: f32,  // Filter envelope time in seconds.
    damp: f32,  // Lower is more resonant.
    drive: f32,
    gain: f32,
    pan: f32,
}
#[rustfmt::skip]
const PATCHES: [Patch; N] = [
    Patch { pulse: 0.,   fm: 0., detune: 14., env: [0.003, 0.22, 0.45, 0.11],  cutoff: 700.,  sweep: 5200., fall: 0.16,  damp: 0.62, drive: 1.3, gain: 0.30, pan: -0.06 },
    Patch { pulse: 0.,   fm: 0., detune: 0.,  env: [0.002, 0.09, 0.42, 0.02],  cutoff: 150.,  sweep: 1700., fall: 0.055, damp: 0.7,  drive: 1.6, gain: 0.55, pan: 0. },
    Patch { pulse: 0.5,  fm: 0., detune: 0.,  env: [0.002, 0.08, 0.38, 0.02],  cutoff: 170.,  sweep: 2100., fall: 0.05,  damp: 0.6,  drive: 1.5, gain: 0.42, pan: 0. },
    Patch { pulse: 0.,   fm: 0., detune: 3.,  env: [0.002, 0.10, 0.35, 0.03],  cutoff: 220.,  sweep: 2600., fall: 0.07,  damp: 0.5,  drive: 1.5, gain: 0.42, pan: 0.04 },
    Patch { pulse: 0.32, fm: 0., detune: 9.,  env: [0.002, 0.13, 0.22, 0.09],  cutoff: 900.,  sweep: 4600., fall: 0.11,  damp: 0.55, drive: 1.2, gain: 0.26, pan: 0.26 },
    Patch { pulse: 0.,   fm: 0., detune: 0.,  env: [0.002, 0.16, 0.30, 0.03],  cutoff: 230.,  sweep: 4200., fall: 0.10,  damp: 0.13, drive: 3.2, gain: 0.36, pan: -0.14 },
    Patch { pulse: 0.,   fm: 0., detune: 22., env: [0.38, 0.6, 0.80, 0.45],    cutoff: 700.,  sweep: 900.,  fall: 0.9,   damp: 0.8,  drive: 1.,  gain: 0.15, pan: 0.05 },
    Patch { pulse: 0.5,  fm: 0., detune: 11., env: [0.012, 0.2, 0.40, 0.12],   cutoff: 600.,  sweep: 2800., fall: 0.18,  damp: 0.6,  drive: 1.2, gain: 0.20, pan: -0.28 },
    Patch { pulse: 0.24, fm: 0., detune: 5.,  env: [0.002, 0.08, 0.14, 0.05],  cutoff: 600.,  sweep: 3800., fall: 0.06,  damp: 0.45, drive: 1.3, gain: 0.28, pan: 0.2 },
    Patch { pulse: 0.,   fm: 5., detune: 6.,  env: [0.004, 0.16, 0., 0.09],    cutoff: 9000., sweep: 0.,    fall: 0.1,   damp: 1.,   drive: 1.,  gain: 0.18, pan: 0.3 },
    Patch { pulse: 0.,   fm: 0., detune: 12., env: [0.5, 0.7, 0.85, 0.5],      cutoff: 320.,  sweep: 500.,  fall: 1.2,   damp: 0.7,  drive: 1.2, gain: 0.15, pan: -0.08 },
];

#[derive(Clone, Copy, Default)]
struct Slot {
    on: bool,
    released: bool,
    track: usize,
    pitch: u8,
    audition: u32,
}

/// Eight voices processed together, one per SIMD lane.
#[derive(Clone, Copy, Default)]
struct Group {
    slots: [Slot; 8],
    phase: [f32x8; 2],
    dt: [f32x8; 2],
    width: f32x8,
    pulse: f32x8,
    fm: f32x8,
    level: f32x8,
    target: f32x8,
    speed: f32x8,
    sustain: f32x8,
    decay: f32x8,
    rising: f32x8, // 1 while the attack runs.
    cutoff: f32x8,
    sweep: f32x8,
    fall: f32x8,
    damp: f32x8,
    drive: f32x8,
    filter: [[f32x8; 4]; 2],
    gain: [f32x8; 2],
    amp: [f32; 8],
    off: [f32; 8], // Release speed, loaded when the note ends.
}

#[derive(Default)]
struct Voices([Group; 8]);

fn put(v: &mut f32x8, lane: usize, x: f32) {
    v.as_mut_array()[lane] = x;
}

impl Voices {
    fn is_empty(&self) -> bool {
        self.0.iter().flat_map(|g| &g.slots).all(|s| !s.on)
    }
    fn release(&mut self, which: impl Fn(&Slot) -> bool) {
        for g in &mut self.0 {
            for k in 0..8 {
                if g.slots[k].on && !g.slots[k].released && which(&g.slots[k]) {
                    g.let_go(k);
                }
            }
        }
    }
    /// Fade everything within about a millisecond, for seeks and stops.
    fn choke(&mut self) {
        self.release(|_| true);
        for g in &mut self.0 {
            g.speed = f32x8::splat(0.03);
        }
    }
    fn strike(&mut self, i: usize, pitch: u8, vel: u8, rate: f32, audition: u32, gain: f32) {
        // Take a free lane, or the quietest voice once all 64 are busy.
        let (g, k) = (0..64)
            .map(|v| (v / 8, v % 8))
            .min_by(|a, b| {
                let level = |&(g, k): &(usize, usize)| {
                    let g = &self.0[g];
                    if g.slots[k].on { g.level.as_array()[k] } else { -1. }
                };
                level(a).total_cmp(&level(b))
            })
            .unwrap();
        self.0[g].start(k, i, pitch, vel, rate, audition, gain);
    }
    fn add(&mut self, l: &mut [f32], r: &mut [f32], gain: &[f32; N], ease: f32) {
        for g in &mut self.0 {
            if g.slots.iter().any(|s| s.on) {
                g.add(l, r, gain, ease);
            }
        }
    }
}

// Band-limited saw: subtracting parabolas next to the wrap removes most of the aliasing.
#[inline(always)]
fn saw(p: f32x8, inv: f32x8) -> f32x8 {
    let one = f32x8::ONE;
    let after = (one - p * inv).fast_max(f32x8::ZERO);
    let before = ((p - one) * inv + one).fast_max(f32x8::ZERO);
    p + p - one + after * after - before * before
}
#[inline(always)]
fn wrap(p: f32x8) -> f32x8 {
    p - p.simd_ge(f32x8::ONE).select(f32x8::ONE, f32x8::ZERO)
}
#[inline(always)]
fn saturate(x: f32x8) -> f32x8 {
    let x = x.fast_max(f32x8::splat(-3.)).fast_min(f32x8::splat(3.));
    let sq = x * x;
    x * (sq + 27.) / (sq * 9. + 27.)
}

impl Group {
    #[allow(clippy::too_many_arguments)]
    fn start(&mut self, k: usize, i: usize, pitch: u8, vel: u8, rate: f32, audition: u32, gain: f32) {
        let p = &PATCHES[i];
        let vel = vel as f32 / 127.;
        self.slots[k] = Slot { on: true, released: false, track: i, pitch, audition };
        for side in 0..2 {
            let cents = p.detune * (side as f32 - 0.5);
            put(&mut self.phase[side], k, if p.detune > 0. { side as f32 * 0.37 } else { 0. });
            put(&mut self.dt[side], k, (hz(pitch) * 2f32.powf(cents / 1200.) / rate).min(0.42));
            for stage in &mut self.filter[side] {
                put(stage, k, 0.);
            }
            put(&mut self.gain[side], k, gain * pan(i, side));
        }
        put(&mut self.width, k, p.pulse);
        put(&mut self.pulse, k, if p.pulse > 0. { 1. } else { 0. });
        put(&mut self.fm, k, p.fm);
        let [attack, fall, sustain, _] = p.env;
        put(&mut self.level, k, 0.);
        // Aiming above 1 keeps the end of the attack from flattening out.
        put(&mut self.target, k, 1.3);
        put(&mut self.speed, k, 1. - decay(rate, attack * 0.7));
        put(&mut self.rising, k, 1.);
        put(&mut self.sustain, k, sustain);
        put(&mut self.decay, k, 1. - decay(rate, fall));
        put(&mut self.cutoff, k, PI * (p.cutoff + 2. * hz(pitch)) / rate);
        put(&mut self.sweep, k, PI * p.sweep * vel * vel / rate);
        put(&mut self.fall, k, decay(rate, p.fall));
        put(&mut self.damp, k, p.damp);
        put(&mut self.drive, k, p.drive);
        self.amp[k] = vel * p.gain;
        self.off[k] = 1. - decay(rate, p.env[3]);
    }
    fn let_go(&mut self, k: usize) {
        self.slots[k].released = true;
        put(&mut self.target, k, 0.);
        put(&mut self.speed, k, self.off[k]);
        put(&mut self.rising, k, 0.);
    }
    fn add(&mut self, l: &mut [f32], r: &mut [f32], gain: &[f32; N], ease: f32) {
        for k in 0..8 {
            let s = &mut self.slots[k];
            if s.on && s.audition > 0 && !s.released {
                s.audition = s.audition.saturating_sub(l.len() as u32).max(1);
                if s.audition == 1 {
                    self.let_go(k);
                }
            }
        }
        let mut goal = [[0.; 8]; 2];
        for (side, goal) in goal.iter_mut().enumerate() {
            for (k, x) in goal.iter_mut().enumerate() {
                let s = &self.slots[k];
                if s.on {
                    *x = gain[s.track] * pan(s.track, side);
                }
            }
        }
        let goal = goal.map(f32x8::from);
        let amp = f32x8::from(self.amp);
        let (zero, one, ease) = (f32x8::ZERO, f32x8::ONE, f32x8::splat(ease));
        let inv = self.dt.map(|dt| one / dt.fast_max(f32x8::splat(1e-9)));
        let fm = self.fm.simd_gt(zero);
        let any_fm = fm.any();
        for (l, r) in l.iter_mut().zip(r) {
            self.level += (self.target - self.level) * self.speed;
            let peaked = (self.level * self.rising).simd_ge(one);
            self.level = peaked.select(one, self.level);
            self.target = peaked.select(self.sustain, self.target);
            self.speed = peaked.select(self.decay, self.speed);
            self.rising = peaked.select(zero, self.rising);

            // tan() by a rational fit, within 2% up to the 0.4 sample-rate limit.
            let w = (self.cutoff + self.sweep).fast_min(f32x8::splat(1.27));
            self.sweep *= self.fall;
            let sq = w * w;
            let g = w * (-sq + 15.) / (-sq * 6. + 15.);
            // Two state-variable stages: a fixed soft one, then the resonant one.
            let stages = [f32x8::splat(1.6), self.damp].map(|damp| {
                let a1 = one / (one + g * (g + damp));
                let a2 = g * a1;
                (a1, a2, g * a2)
            });
            for (side, out) in [l, r].into_iter().enumerate() {
                let p = self.phase[side];
                self.phase[side] = wrap(p + self.dt[side]);
                let mut x = saw(p, inv[side])
                    - self.pulse * saw(wrap(p + self.width), inv[side]);
                if any_fm {
                    let ring = (p * 3. * TAU).sin() * self.fm * self.level;
                    x = fm.select((p * TAU + ring).sin(), x);
                }
                for (n, (a1, a2, a3)) in stages.into_iter().enumerate() {
                    let f = &mut self.filter[side];
                    let v3 = x - f[2 * n + 1];
                    let v1 = a1 * f[2 * n] + a2 * v3;
                    let v2 = f[2 * n + 1] + a2 * f[2 * n] + a3 * v3;
                    f[2 * n] = v1 + v1 - f[2 * n];
                    f[2 * n + 1] = v2 + v2 - f[2 * n + 1];
                    x = if n == 0 { saturate(v2 * self.drive) } else { v2 };
                }
                self.gain[side] += (goal[side] - self.gain[side]) * ease;
                *out += (x * self.level * amp * self.gain[side]).reduce_add();
            }
        }
        for (s, level) in self.slots.iter_mut().zip(self.level.as_array()) {
            s.on &= !s.released || *level > 0.00003;
        }
    }
}
fn pan(i: usize, side: usize) -> f32 {
    1. + PATCHES[i].pan * (side as f32 * 2. - 1.)
}

fn soft_clip(samples: &mut [f32]) {
    let (chunks, tail) = samples.as_chunks_mut::<8>();
    for chunk in chunks {
        let x = f32x8::from(*chunk);
        *chunk = (x / (x * x + 1.).sqrt()).to_array();
    }
    for x in tail {
        *x /= (1. + *x * *x).sqrt();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simd_matches_scalar() {
        let mut v = [-3.1, -1., 0., 0.1, 0.52, 0.94, 2., 0.3, -0.7];
        let expected = v.map(|x: f32| x / (1. + x * x).sqrt());
        soft_clip(&mut v);
        assert_eq!(v, expected);
    }
    #[test]
    fn every_sound_is_audible_and_then_frees_its_voice() {
        let score = Score::compile(&Project::default(), 0);
        for i in 0..N {
            let mut engine = Engine::new();
            let (mut l, mut r) = (vec![0.; 48000 * 8], vec![0.; 48000 * 8]);
            let note = Note {
                start: 0,
                pitch: 55,
                len: 8,
                vel: 110,
            };
            let block = Block {
                rate: 48000.,
                bpm: 145.,
                position: None,
                playing: false,
                gain: 1.,
                audition: Some((i, note)),
            };
            engine.render(&mut l, &mut r, &score, block, |_, _, _, _| {});
            let peak = l.iter().chain(&r).fold(0f32, |a, x| a.max(x.abs()));
            assert!((0.05..0.9).contains(&peak), "{} peaks at {peak}", TRACKS[i]);
            assert!(engine.voices.is_empty(), "{} never ends", TRACKS[i]);
        }
    }
    #[test]
    fn resume_pad_after_seek_and_flush_on_stop() {
        let mut p = Project::default();
        p.song.tracks = Default::default();
        p.song.tracks[6] = vec![Note {
            start: 0,
            pitch: 55,
            len: 32,
            vel: 96,
        }];
        let score = Score::compile(&p, 0);
        let mut engine = Engine::new();
        let mut events = Vec::new();
        for (position, playing) in [(17.25, true), (20.0, true), (0., false)] {
            engine.render(
                &mut [0.; 64],
                &mut [0.; 64],
                &score,
                Block {
                    rate: 48000.,
                    bpm: 145.,
                    position: Some(position),
                    playing,
                    gain: 1.,
                    audition: None,
                },
                |offset, ch, key, vel| events.push((offset, ch, key, vel)),
            );
        }
        assert_eq!(
            events,
            [(0, 6, 55, 96), (0, 6, 55, 0), (0, 6, 55, 96), (0, 6, 55, 0)]
        );
    }
    #[test]
    fn loop_timing_mutes_and_stop() {
        let mut p = Project::default();
        let mut e = Engine::new();
        let mut score = Score::compile(&p, 1);
        let mut held = [[false; 128]; N];
        let mut count = 0;
        let mut peak = 0f32;
        let mut pos = 0;
        for frame in 0..=865 {
            let playing = frame < 864;
            if frame == 825 {
                p.mix[2].mute = true;
                score = Score::compile(&p, 1);
            }
            let mut l = [0.; 487];
            let mut r = [0.; 487];
            e.render(
                &mut l,
                &mut r,
                &score,
                Block {
                    rate: 48000.,
                    bpm: 120.,
                    position: Some(pos as f64 / 3000.),
                    playing,
                    gain: 1.,
                    audition: None,
                },
                |sample, ch, key, v| {
                    let slot = &mut held[ch as usize][key as usize];
                    assert_ne!(*slot, v > 0);
                    *slot = v > 0;
                    if v > 0 {
                        assert_eq!((pos + sample as usize) % 6000, 0);
                        if pos + (sample as usize) < 384000 {
                            count += 1;
                        }
                    }
                },
            );
            if frame >= 825 {
                assert!(!held[2].contains(&true));
            }
            for x in l.into_iter().chain(r) {
                assert!(x.is_finite() && x.abs() <= 1.);
                peak = peak.max(x.abs());
            }
            pos += 487;
        }
        assert_eq!(count, p.song.count());
        assert!(!held.iter().flatten().any(|x| *x));
        assert!(peak > 0.1);
    }
}
