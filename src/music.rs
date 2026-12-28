use crate::ai::Provider;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

pub const N: usize = 11;
pub const TRACKS: [&str; N] = [
    "Lead", "Bass", "SeqBass", "ArpBass", "Arp", "303/ACID", "Pad", "Synth", "Sequence", "FX",
    "Drone",
];
pub const KEYS: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
pub const SCALES: [(&str, &[u8]); 10] = [
    ("Phrygian Dominant", &[0, 1, 4, 5, 7, 8, 10]),
    ("Byzantine", &[0, 1, 4, 5, 7, 8, 11]),
    ("Harmonic Minor", &[0, 2, 3, 5, 7, 8, 11]),
    ("Hungarian Minor", &[0, 2, 3, 6, 7, 8, 11]),
    ("Phrygian", &[0, 1, 3, 5, 7, 8, 10]),
    ("Locrian", &[0, 1, 3, 5, 6, 8, 10]),
    ("Dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("Minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("Hirajoshi", &[0, 2, 3, 7, 8]),
    ("Major", &[0, 2, 4, 5, 7, 9, 11]),
];
pub const DENSITY: [(usize, usize, usize, usize); 10] = [
    (6, 10, 8, 16),
    (10, 15, 12, 20),
    (16, 22, 16, 28),
    (22, 30, 24, 36),
    (30, 38, 32, 48),
    (38, 46, 40, 54),
    (46, 52, 48, 58),
    (52, 58, 54, 62),
    (58, 62, 58, 64),
    (60, 64, 60, 64),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub name: String,
    pub moniker: String,
    pub era: String,
    pub iconic_tracks: Vec<String>,
    pub style_description: String,
    signature_key: String,
    signature_scale: String,
    typical_bpm: u16,
    complexity: u8,
    density_bias: u8,
    rhythmic_variation: u8,
    min_octave: u8,
    max_octave: u8,
    recommended_types: Vec<String>,
    signature_prompt: String,
    pub rhythmic_archetype: String,
    pub lead_characteristics: String,
    pub acid_or_arp_style: String,
    pub bass_groove: String,
}
pub static ARTISTS: LazyLock<Vec<Artist>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("artists.json")).expect("embedded preset bank")
});

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub key: usize,
    pub scale: usize,
    pub bpm: u16,
    pub complexity: u8,
    pub density: u8,
    pub variation: u8,
    pub low: u8,
    pub high: u8,
    pub selected: [bool; N],
    pub artists: [Option<usize>; 2],
    pub prompt: String,
    pub provider: Provider,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partners: Vec<Provider>,
    pub models: [String; 3],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            key: 7,
            scale: 0,
            bpm: 145,
            complexity: 8,
            density: 8,
            variation: 7,
            low: 2,
            high: 6,
            selected: [
                true, false, true, true, true, true, false, false, true, false, false,
            ],
            artists: [None; 2],
            prompt: String::new(),
            provider: Provider::Gemini,
            partners: Vec::new(),
            models: Provider::ALL.map(|p| p.model().into()),
        }
    }
}

/// The direction text that comes with an artist choice.
fn preset(pair: [Option<usize>; 2]) -> String {
    match pair.map(|i| i.map(|i| &ARTISTS[i])) {
        [Some(a), Some(b)] => format!("{} {}", a.lead_characteristics, b.acid_or_arp_style),
        [Some(a), None] => a.signature_prompt.clone(),
        _ => String::new(),
    }
}

impl Settings {
    pub fn providers(&self) -> impl Iterator<Item = Provider> + '_ {
        std::iter::once(self.provider).chain(self.partners.iter().copied())
    }
    pub fn toggle(&mut self, p: Provider) {
        if self.provider == p {
            if !self.partners.is_empty() {
                self.provider = self.partners.remove(0);
            }
        } else if self.partners.contains(&p) {
            self.partners.retain(|other| *other != p);
        } else {
            self.partners.push(p);
        }
    }

    pub fn apply_artists(&mut self, mut pair: [Option<usize>; 2]) {
        if pair[0].is_none() {
            pair.swap(0, 1);
        }
        if pair[0] == pair[1] {
            pair[1] = None;
        }
        // Text the user typed or edited stays.
        if self.prompt.trim().is_empty() || self.prompt == preset(self.artists) {
            self.prompt = preset(pair);
        }
        self.artists = pair;
        let Some(a) = pair[0].map(|i| &ARTISTS[i]) else {
            return;
        };
        let b = pair[1].map(|i| &ARTISTS[i]).unwrap_or(a);
        self.key = KEYS.iter().position(|&k| k == a.signature_key).unwrap_or(7);
        self.scale = SCALES
            .iter()
            .position(|(k, _)| *k == a.signature_scale)
            .unwrap_or(0);
        self.bpm = (a.typical_bpm + b.typical_bpm).div_ceil(2);
        self.complexity = (a.complexity + b.complexity).div_ceil(2);
        self.density = (a.density_bias + b.density_bias).div_ceil(2);
        self.variation = (a.rhythmic_variation + b.rhythmic_variation).div_ceil(2);
        self.low = a.min_octave.min(b.min_octave);
        self.high = a.max_octave.max(b.max_octave);
        self.selected = TRACKS.map(|t| {
            a.recommended_types
                .iter()
                .chain(&b.recommended_types)
                .any(|s| s == t)
        });
    }
    pub fn pitches(&self) -> Vec<u8> {
        let intervals = SCALES[self.scale].1;
        (12 * (self.low + 1)..12 * (self.high + 2))
            .filter(|p| intervals.contains(&((p + 12 - self.key as u8) % 12)))
            .collect()
    }
    pub fn profile(&self) -> (usize, usize, usize, usize) {
        DENSITY[self.density as usize - 1]
    }
    fn sanitize(&mut self) {
        let mut seen = [false; 3];
        seen[self.provider as usize] = true;
        self.partners
            .retain(|p| !std::mem::replace(&mut seen[*p as usize], true));
        self.key = self.key.min(11);
        self.scale = self.scale.min(9);
        self.bpm = self.bpm.clamp(80, 200);
        self.low = self.low.clamp(1, 7);
        self.high = self.high.clamp(self.low, 8);
        for v in [&mut self.density, &mut self.variation, &mut self.complexity] {
            *v = (*v).clamp(1, 10);
        }
        self.artists = self.artists.map(|x| x.filter(|&i| i < ARTISTS.len()));
        if !self.selected.contains(&true) {
            self.selected[0] = true;
        }
        self.prompt = self.prompt.chars().take(1200).collect();
        for model in &mut self.models {
            *model = model.chars().take(256).collect();
        }
    }
}

// Starts, lengths and playback ticks are all thirty-seconds.
#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(from = "StoredNote")]
pub struct Note {
    pub start: u8,
    pub pitch: u8,
    pub len: u8,
    pub vel: u8,
}
// Projects saved by 1.x hold `step` in sixteenths.
#[derive(Deserialize)]
struct StoredNote {
    start: Option<u8>,
    #[serde(default)]
    step: u8,
    pitch: u8,
    len: u8,
    vel: u8,
}
impl From<StoredNote> for Note {
    fn from(n: StoredNote) -> Self {
        Self {
            start: n.start.unwrap_or(n.step.saturating_mul(2)),
            pitch: n.pitch,
            len: n.len,
            vel: n.vel,
        }
    }
}
pub fn pitch_name(p: u8) -> String {
    format!("{}{}", KEYS[p as usize % 12], p as i16 / 12 - 1)
}
pub fn mono(i: usize) -> bool {
    matches!(i, 1..=3 | 5 | 8 | 9)
}

pub fn normalize(i: usize, notes: &mut Vec<Note>) {
    notes.retain(|n| n.start < 128 && n.pitch < 128 && n.len > 0 && (1..128).contains(&n.vel));
    notes.sort_by_key(|n| (n.start, if mono(i) { 0 } else { n.pitch }, 127 - n.vel));
    notes.dedup_by_key(|n| (n.start, if mono(i) { 0 } else { n.pitch }));
    let mut next = [128; 128];
    for n in notes.iter_mut().rev() {
        let index = if mono(i) { 0 } else { n.pitch as usize };
        n.len = n.len.min(next[index] - n.start).min(32);
        next[index] = n.start;
    }
}

/// FX skips MIDI channel 10, which General MIDI players use for drums.
pub fn channel(i: u8) -> u8 {
    if i == 9 {
        11
    } else {
        i
    }
}

/// Move the weakest note in every group of four to a neighbouring scale tone. Any seven notes in a
/// row then differ from what the model wrote, transposed or not, so a riff it recalled from an
/// artist cannot come through intact.
pub fn depart(song: &mut Song, pitches: &[u8]) {
    for (i, t) in song.tracks.iter_mut().enumerate() {
        let mut distinct: Vec<_> = t.iter().map(|n| n.pitch).collect();
        distinct.sort_unstable();
        distinct.dedup();
        // Held chords and one- or two-note grooves carry no melody to copy.
        if matches!(i, 6 | 10) || distinct.len() < 3 {
            continue;
        }
        for first in (0..t.len()).step_by(4) {
            let mut group: Vec<_> = (first..t.len().min(first + 4)).collect();
            // Fewer trailing zeros means further from the beat.
            group.sort_by_key(|&k| t[k].start.trailing_zeros());
            let moved = group.into_iter().find_map(|k| {
                let at = pitches.iter().position(|&p| p == t[k].pitch)?;
                let near = [at.checked_sub(1), Some(at + 1)];
                (0..2).find_map(|d| {
                    let pitch = *pitches.get(near[(d + first / 4) % 2]?)?;
                    let free = |n: &Note| n.start != t[k].start || n.pitch != pitch;
                    t.iter().all(free).then_some((k, pitch))
                })
            });
            if let Some((k, pitch)) = moved {
                t[k].pitch = pitch;
            }
        }
        normalize(i, t);
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Song {
    pub tracks: [Vec<Note>; N],
    pub key: usize,
    pub scale: usize,
}
impl Song {
    pub fn new(s: &Settings) -> Self {
        Self {
            tracks: Default::default(),
            key: s.key,
            scale: s.scale,
        }
    }
    pub fn title(&self) -> String {
        format!("{} {}", KEYS[self.key], SCALES[self.scale].0)
    }
    pub fn same_phrasing(&self, other: &Self) -> bool {
        self.tracks.iter().zip(&other.tracks).all(|(a, b)| {
            let phrase = |n: &Note| (n.start, n.pitch);
            a.iter().map(phrase).eq(b.iter().map(phrase))
        })
    }
    pub fn count(&self) -> usize {
        self.tracks.iter().map(Vec::len).sum()
    }
    fn starter(s: &Settings) -> Self {
        let mut song = Self::new(s);
        let pitches = s.pitches();
        for (i, track) in song.tracks.iter_mut().enumerate() {
            if !s.selected[i] {
                continue;
            }
            for step in 0..64 {
                let k = step % 16;
                let bar = step / 16;
                let mask = [
                    0x4de9, 0, 0xeeee, 0x4488, 0xb6da, 0x9b36, 0, 0, 0x2949, 0, 0,
                ][i];
                if mask & (1 << k) == 0 {
                    continue;
                }
                let root = pitches.iter().position(|p| p % 12 == s.key as u8).unwrap();
                let degree = match i {
                    0 => {
                        14 + [0, 1, 0, 4, 3, 2, 1, 0, 4, 5, 4, 3, 1, 2, 0, 1][k]
                            + if bar == 2 {
                                3
                            } else if bar == 3 && k > 7 {
                                0
                            } else {
                                bar % 2
                            }
                    }
                    2 => {
                        if k == 15 && bar % 2 == 1 {
                            1
                        } else {
                            0
                        }
                    }
                    3 => [4, 7, 4, 1][(k / 4 + bar) % 4],
                    4 => 7 + [0, 2, 4, 5, 7, 4, 5, 2][(k + bar * 2) % 8],
                    5 => [0, 7, 1, 4, 0, 1, 7, 4][(k + bar) % 8],
                    _ => 7 + [0, 1, 4, 2, 3][(step / 3) % 5],
                };
                track.push(Note {
                    start: step as u8 * 2,
                    pitch: pitches[root + degree],
                    len: if i == 0 && k % 4 == 0 {
                        4
                    } else if i == 5 && k % 2 == 0 {
                        1
                    } else {
                        2
                    },
                    vel: if k % 3 == 0 {
                        116
                    } else {
                        78 + ((k * 7 + i * 3) % 26) as u8
                    },
                });
            }
            normalize(i, track);
        }
        song
    }
}

#[derive(Copy, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mix {
    pub db: i8,
    pub mute: bool,
    pub solo: bool,
}
impl Default for Mix {
    fn default() -> Self {
        Self {
            db: -6,
            mute: false,
            solo: false,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub settings: Settings,
    pub song: Song,
    pub mix: [Mix; N],
    pub kick: bool,
}
impl Default for Project {
    fn default() -> Self {
        let settings = Settings::default();
        Self {
            song: Song::starter(&settings),
            settings,
            mix: Default::default(),
            kick: true,
        }
    }
}
impl Project {
    pub fn sanitize(&mut self) {
        self.settings.sanitize();
        self.song.key = self.song.key.min(11);
        self.song.scale = self.song.scale.min(9);
        for (i, t) in self.song.tracks.iter_mut().enumerate() {
            t.truncate(384);
            normalize(i, t);
            self.mix[i].db = self.mix[i].db.clamp(-36, 6);
        }
    }
    pub fn heard(&self, i: usize) -> bool {
        !self.mix[i].mute
            && (self.mix[i].solo
                || !self
                    .mix
                    .iter()
                    .enumerate()
                    .any(|(j, m)| m.solo && !self.song.tracks[j].is_empty()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bank_and_blend() {
        assert_eq!(ARTISTS.len(), 11);
        let mut s = Settings::default();
        for a in 0..ARTISTS.len() {
            s.apply_artists([Some(a), None]);
            assert_eq!(KEYS[s.key], ARTISTS[a].signature_key);
            assert_eq!(SCALES[s.scale].0, ARTISTS[a].signature_scale);
            assert_eq!(
                s.selected.iter().filter(|&&x| x).count(),
                ARTISTS[a].recommended_types.len()
            );
        }
        s.apply_artists([Some(0), Some(1)]);
        assert_eq!((s.bpm, s.key, s.scale, s.complexity), (143, 6, 0, 9));
        assert!(s.selected[5] && s.selected[6]);
        s.apply_artists([Some(1), Some(0)]);
        assert_eq!(s.key, 4);
    }
    #[test]
    fn typed_direction_survives_artist_changes() {
        let mut s = Settings::default();
        s.apply_artists([Some(0), None]);
        let single = s.prompt.clone();
        s.apply_artists([Some(0), Some(1)]);
        assert!(!single.is_empty() && !s.prompt.is_empty() && s.prompt != single);
        s.prompt += " with octave answers";
        let typed = s.prompt.clone();
        for pair in [[Some(1), Some(0)], [Some(4), None], [None; 2]] {
            s.apply_artists(pair);
            assert_eq!(s.prompt, typed);
        }
        s.prompt.clear();
        s.apply_artists([Some(0), None]);
        assert_eq!(s.prompt, single);
        s.apply_artists([None; 2]);
        assert!(s.prompt.is_empty());
    }
    #[test]
    fn mono_and_chord_clipping() {
        let n = Note {
            start: 124,
            pitch: 48,
            len: 8,
            vel: 75,
        };
        let mut notes = vec![
            n,
            Note {
                pitch: 51,
                vel: 120,
                ..n
            },
            Note { start: 126, ..n },
        ];
        let mut poly = notes.clone();
        normalize(1, &mut notes);
        normalize(6, &mut poly);
        assert_eq!(
            (notes.len(), notes[0].pitch, notes[0].len, notes[1].len),
            (2, 51, 2, 2)
        );
        assert_eq!((poly.len(), poly[0].len, poly[1].len), (3, 2, 4));
    }
    #[test]
    fn notes_saved_by_v1_keep_their_position() {
        let old: Note = serde_json::from_str(r#"{"step":17,"pitch":60,"len":2,"vel":90}"#).unwrap();
        assert_eq!(old.start, 34);
        let new: Note = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
        assert_eq!(new, old);
    }
    #[test]
    fn departed_melody_never_keeps_seven_notes_in_a_row() {
        let s = Settings::default();
        let scale = s.pitches();
        let mut song = Song::new(&s);
        for (i, t) in song.tracks.iter_mut().enumerate() {
            *t = (0..64u8)
                .map(|k| Note {
                    start: k * 2,
                    pitch: scale[8 + [0, 2, 4, 7, 5, 4, 2, 1, 0, 3, 6][(k as usize * (i + 1)) % 11]],
                    len: 2,
                    vel: 90,
                })
                .collect();
        }
        let before = song.clone();
        depart(&mut song, &scale);
        for i in 0..N {
            let steps = |song: &Song| -> Vec<i16> {
                let p: Vec<_> = song.tracks[i].iter().map(|n| n.pitch as i16).collect();
                p.windows(2).map(|w| w[1] - w[0]).collect()
            };
            assert!(song.tracks[i].iter().all(|n| scale.contains(&n.pitch)));
            assert_eq!(song.tracks[i].len(), 64);
            if matches!(i, 6 | 10) {
                assert!(song.tracks[i] == before.tracks[i]);
                continue;
            }
            let (old, new) = (steps(&before), steps(&song));
            // Six matching intervals in the same place would be seven copied notes.
            assert!(old.windows(6).zip(new.windows(6)).all(|(a, b)| a != b));
        }
    }
}
