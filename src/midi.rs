use crate::music::*;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Event {
    pub tick: u8,
    pub velocity: u8,
    pub track: u8,
    pub pitch: u8,
    pub end: u8,
}

pub fn events(i: usize, notes: &[Note]) -> Vec<Event> {
    let mut events = Vec::with_capacity(notes.len() * 2);
    for n in notes {
        let on = Event {
            tick: n.start,
            velocity: n.vel,
            track: i as u8,
            pitch: n.pitch,
            end: n.start + n.len,
        };
        events.extend([
            on,
            Event {
                tick: on.end,
                velocity: 0,
                ..on
            },
        ]);
    }
    // Sorting velocity second puts note-offs before retriggers.
    events.sort_unstable();
    events
}

const PPQ: u16 = 960;

fn delta(bytes: &mut Vec<u8>, ticks: u16) {
    // A four-bar delta at 960 PPQ always fits in two VLQ bytes.
    if ticks >= 128 {
        bytes.push((ticks >> 7) as u8 | 128);
    }
    bytes.push((ticks & 127) as u8);
}

fn encode(song: &Song, bpm: u16, lane: Option<usize>) -> Vec<u8> {
    let mut file = b"MThd\0\0\0\x06\0\x01".to_vec();
    let tracks = song
        .tracks
        .iter()
        .enumerate()
        .filter(|(i, t)| !t.is_empty() && lane.is_none_or(|part| part == *i));
    file.extend((tracks.clone().count() as u16).to_be_bytes());
    file.extend(PPQ.to_be_bytes());
    for (i, notes) in tracks {
        let name = TRACKS[i].as_bytes();
        let mut data = vec![0, 0xff, 3, name.len() as u8];
        data.extend(name);
        data.extend([0, 0xff, 0x51, 3]);
        data.extend(&((60_000_000u32 + bpm as u32 / 2) / bpm as u32).to_be_bytes()[1..]);
        data.extend([0, 0xff, 0x58, 4, 4, 2, 24, 8]);
        let mut last = 0;
        for event in events(i, notes) {
            delta(&mut data, (event.tick - last) as u16 * (PPQ / 8));
            last = event.tick;
            let status = if event.velocity == 0 { 0x80 } else { 0x90 };
            data.extend([status | channel(event.track), event.pitch, event.velocity]);
        }
        delta(&mut data, (128 - last) as u16 * (PPQ / 8));
        data.extend([0xff, 0x2f, 0]);
        file.extend(b"MTrk");
        file.extend((data.len() as u32).to_be_bytes());
        file.extend(data);
    }
    file
}

#[cfg(windows)]
pub fn drag_file(song: &Song, bpm: u16, lane: Option<usize>) -> io::Result<tempfile::TempPath> {
    if lane.is_some_and(|i| song.tracks.get(i).is_none_or(Vec::is_empty)) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "No MIDI notes in this track",
        ));
    }
    let part = lane.map_or("All", |i| TRACKS[i]).replace('/', "-");
    let mut file = tempfile::Builder::new()
        .prefix(&format!("Goa-Gen {part} {bpm} BPM "))
        .suffix(".mid")
        .tempfile()?;
    file.write_all(&encode(song, bpm, lane))?;
    Ok(file.into_temp_path())
}

pub fn save(song: &Song, bpm: u16, path: &Path) -> io::Result<()> {
    let tmp = path.with_extension("mid.part");
    let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let result = file
        .write_all(&encode(song, bpm, None))
        .and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(windows)]
    fn each_drag_file_contains_only_its_own_track() {
        let mut p = Project::default();
        for (i, lane) in p.song.tracks.iter_mut().enumerate() {
            *lane = vec![Note {
                start: 0,
                len: 2,
                pitch: 48 + i as u8,
                vel: 100,
            }];
        }
        for (i, name) in TRACKS.iter().enumerate() {
            let path = drag_file(&p.song, 145, Some(i)).unwrap();
            let bytes = fs::read(path).unwrap();
            assert_eq!(&bytes[10..12], &[0, 1]);
            assert_eq!(&bytes[26..26 + name.len()], name.as_bytes());
            assert!(bytes
                .windows(3)
                .any(|v| v == [0x90 | channel(i as u8), 48 + i as u8, 100]));
        }
        // 0-based, so 9 is the drum channel.
        assert!((0..N as u8).all(|i| channel(i) != 9));
        p.song.tracks[0].clear();
        assert!(drag_file(&p.song, 145, Some(0)).is_err());
        assert_eq!(
            &fs::read(drag_file(&p.song, 145, None).unwrap()).unwrap()[10..12],
            &[0, (N - 1) as u8]
        );
    }
    #[test]
    fn file_matches_events() {
        let p = Project::default();
        let midi = encode(&p.song, p.settings.bpm, None);
        assert_eq!(&midi[..14], b"MThd\0\0\0\x06\0\x01\0\x06\x03\xc0");
        let mut rest = &midi[14..];
        for (i, _) in p
            .song
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.is_empty())
        {
            assert_eq!(&rest[..4], b"MTrk");
            let len = u32::from_be_bytes(rest[4..8].try_into().unwrap()) as usize;
            let chunk = &rest[8..8 + len];
            assert_eq!(&chunk[4..4 + TRACKS[i].len()], TRACKS[i].as_bytes());
            assert_eq!(&chunk[len - 3..], &[255, 47, 0]);
            rest = &rest[8 + len..];
        }
        assert!(rest.is_empty());
    }
}
