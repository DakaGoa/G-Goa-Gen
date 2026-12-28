mod ai;
mod app;
mod dsp;
mod midi;
mod music;
mod ui;
#[cfg(windows)]
mod windows_ui;

use dsp::{Block, Engine, Score};
use music::{Note, Project};
use nih_plug::{params::persist::PersistentField, prelude::*};
use nih_plug_egui::{create_egui_editor, EguiState};
use parking_lot::Mutex;
use std::sync::{
    atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed},
    Arc,
};

struct Workspace {
    project: Project,
    audio: triple_buffer::Input<Score>,
    version: u64,
    busy: bool,
    usage: [ai::Usage; 3],
    exporting: bool,
    #[cfg(windows)]
    drag_files: Vec<tempfile::TempPath>,
    status: String,
    error: bool,
}
impl Workspace {
    fn current(&self, id: u64) -> bool {
        self.busy && self.version == id
    }
    fn publish(&mut self) {
        self.audio
            .write(Score::compile(&self.project, self.version));
    }
    fn install(&mut self, project: Project, status: String) {
        self.project = project;
        self.version = self.version.wrapping_add(1);
        self.busy = false;
        self.status = status;
        self.error = false;
        self.publish();
    }
}

struct Store(Mutex<Workspace>);
impl<'a> PersistentField<'a, Project> for Store {
    fn set(&self, mut value: Project) {
        value.sanitize();
        self.0.lock().install(value, "Project restored".into());
    }
    fn map<F: Fn(&Project) -> R, R>(&self, f: F) -> R {
        f(&self.0.lock().project)
    }
}

#[derive(Params)]
struct Parameters {
    #[persist = "composition"]
    store: Store,
    #[id = "sync"]
    sync: BoolParam,
    #[id = "audio"]
    monitor: BoolParam,
    #[id = "level"]
    level: FloatParam,
    editor: Arc<EguiState>,
    preview: AtomicBool,
    step: AtomicF32,
    host_bpm: AtomicF32,
    audition: AtomicU32,
    #[cfg(windows)]
    view: Arc<windows_ui::View>,
}

impl Parameters {
    fn audition(&self, i: usize, n: Note) {
        self.audition.store(
            u32::from_le_bytes([i as u8, n.pitch, n.len, n.vel]),
            Relaxed,
        );
    }
}

struct GoaGen {
    params: Arc<Parameters>,
    score: triple_buffer::Output<Score>,
    engine: Engine,
}
/// Runs slow work on its own thread, so plugin windows never wait for each other. nih-plug's task
/// runner shares one thread, and holding on to it keeps a removed plugin alive.
fn background(params: &Arc<Parameters>, work: impl FnOnce(&Parameters) + Send + 'static) {
    let owner = params.clone();
    if let Err(e) = std::thread::Builder::new().spawn(move || work(&owner)) {
        let mut w = params.store.0.lock();
        w.busy = false;
        w.exporting = false;
        w.error = true;
        w.status = format!("Windows could not start this: {e}");
    }
}

// A modal Win32 dialog inside an egui frame would re-enter the editor, so this runs in `background`.
fn export_midi(params: &Parameters, song: music::Song, bpm: u16) {
    let result = rfd::FileDialog::new()
        .set_file_name(format!("Goa-Gen {} {} BPM.mid", song.title(), bpm))
        .add_filter("MIDI", &["mid"])
        .save_file()
        .map(|path| midi::save(&song, bpm, &path));
    let mut w = params.store.0.lock();
    w.exporting = false;
    if let Some(result) = result {
        w.error = result.is_err();
        w.status = match result {
            Ok(()) => "MIDI exported  •  All generated tracks".into(),
            Err(e) => format!("Export failed  •  {e}"),
        };
    }
}

fn run(params: &Parameters, task: ai::Task) {
    let job = match task {
        ai::Task::Generate(job) => job,
        ai::Task::Usage(p) => {
            let limits = app::limits(p);
            params.store.0.lock().usage[p as usize].limits = Some(limits);
            return;
        }
        ai::Task::Update(slot) => {
            if let Some(slot) = slot.upgrade() {
                let result = ai::check_update();
                *slot.lock() = Some(result);
            }
            return;
        }
        ai::Task::Check(provider, key, slot) => {
            if let Some(slot) = slot.upgrade() {
                let result = match key {
                    Some(key) => provider.models(&key),
                    None => app::check(provider).map(|()| vec![]),
                };
                *slot.lock() = Some(result);
            }
            return;
        }
    };
    if !params.store.0.lock().current(job.id) {
        return;
    }
    let apps = job.requests.iter().filter(|(_, key)| key.is_none());
    let apps: Vec<_> = apps.map(|(p, _)| *p).collect();
    let ((result, tokens), before) = std::thread::scope(|scope| {
        // Read beside the request, which takes far longer, so nobody waits for it.
        let before: Vec<_> = apps.iter().map(|&p| scope.spawn(move || app::limits(p))).collect();
        let done = job.run();
        let before = before.into_iter().map(|h| h.join().unwrap_or(Err(String::new())));
        (done, before.collect::<Vec<_>>())
    });
    {
        let mut w = params.store.0.lock();
        for (usage, used) in w.usage.iter_mut().zip(tokens) {
            usage.tokens = used.or(usage.tokens);
        }
        if w.current(job.id) {
            finish(&mut w, result);
        }
    }
    for (p, before) in apps.into_iter().zip(before) {
        let after = app::limits(p);
        params.store.0.lock().usage[p as usize].record(&before, after);
    }
}

fn finish(w: &mut Workspace, result: Result<ai::Take, String>) {
    match result {
        Ok(take) => {
            if take.song.same_phrasing(&w.project.song) {
                w.error = true;
                w.busy = false;
                w.status = "The result repeated the current loop. Try a new direction.".into();
                return;
            }
            let mut project = w.project.clone();
            project.song = take.song;
            w.install(project, format!("Generated with {}", take.models));
            if let Some(problem) = take.problem {
                w.error = true;
                w.status = format!("{problem}  •  Kept the parts from {}", take.models);
            }
        }
        Err(message) => {
            w.error = true;
            w.status = message;
            w.busy = false;
        }
    }
}

impl Default for GoaGen {
    fn default() -> Self {
        #[cfg(windows)]
        windows_ui::stay_loaded();
        let project = Project::default();
        let (audio, score) = triple_buffer::triple_buffer(&Score::compile(&project, 0));
        let store = Store(Mutex::new(Workspace {
            project,
            audio,
            version: 0,
            busy: false,
            usage: Default::default(),
            exporting: false,
            #[cfg(windows)]
            drag_files: vec![],
            error: false,
            status: "Starter loop  •  Click a note to audition".into(),
        }));
        let params = Arc::new(Parameters {
            store,
            sync: BoolParam::new("Host sync", true),
            monitor: BoolParam::new("Audio monitor", true),
            level: FloatParam::new("Output", -3., FloatRange::Linear { min: -48., max: 6. })
                .with_step_size(0.1)
                .with_unit(" dB"),
            editor: EguiState::from_size(ui::WIDTH, ui::HEIGHT),
            preview: AtomicBool::new(false),
            step: AtomicF32::new(-1.),
            host_bpm: AtomicF32::new(0.),
            audition: AtomicU32::new(0),
            #[cfg(windows)]
            view: Arc::new(windows_ui::View::load()),
        });
        Self {
            params,
            score,
            engine: Engine::new(),
        }
    }
}

impl Plugin for GoaGen {
    const NAME: &'static str = "Goa-Gen AI MIDI";
    const VENDOR: &'static str = "Goa-Gen";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];
    const MIDI_OUTPUT: MidiConfig = MidiConfig::Basic;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }
    fn editor(&mut self, _: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let params = self.params.clone();
        #[cfg(windows)]
        let shared = params.clone();
        let inner = create_egui_editor(
            params.editor.clone(),
            ui::Panel::default(),
            |ctx, panel| panel.open(ctx),
            move |ctx, setter, ui| ui.draw(ctx, setter, &params),
        )?;
        #[cfg(windows)]
        return Some(Box::new(windows_ui::Scaled::new(inner, shared)));
        #[cfg(not(windows))]
        Some(inner)
    }
    fn reset(&mut self) {
        self.engine.reset();
    }
    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        ctx: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let p = &self.params;
        let score = self.score.read();
        let t = ctx.transport();
        let sync = t.playing && p.sync.value();
        if sync || !p.editor.is_open() {
            p.preview.store(false, Relaxed);
        }
        let bpm = if sync {
            t.tempo
                .filter(|x| x.is_finite() && *x > 0.)
                .unwrap_or(score.bpm)
        } else {
            score.bpm
        };
        p.host_bpm
            .store(if sync { bpm as f32 } else { 0. }, Relaxed);
        let [i, pitch, len, vel] = p.audition.swap(0, Relaxed).to_le_bytes();
        let b = Block {
            rate: t.sample_rate,
            bpm,
            position: if sync {
                t.pos_beats().map(|x| x * 8.)
            } else {
                None
            },
            playing: sync || p.preview.load(Relaxed),
            gain: if p.monitor.value() {
                util::db_to_gain(p.level.value())
            } else {
                0.
            },
            audition: (vel != 0).then_some((
                i as usize,
                Note {
                    pitch,
                    len,
                    vel,
                    start: 0,
                },
            )),
        };
        if let [l, r] = buffer.as_slice() {
            self.engine
                .render(l, r, score, b, |timing, track, note, vel| {
                    let channel = music::channel(track);
                    ctx.send_event(if vel == 0 {
                        NoteEvent::NoteOff {
                            timing,
                            channel,
                            note,
                            velocity: 0.,
                            voice_id: None,
                        }
                    } else {
                        NoteEvent::NoteOn {
                            timing,
                            channel,
                            note,
                            velocity: vel as f32 / 127.,
                            voice_id: None,
                        }
                    });
                });
        }
        p.step.store(self.engine.step(), Relaxed);
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for GoaGen {
    const CLAP_ID: &'static str = "audio.goagen.ai-midi";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Four-bar Goa trance MIDI generator and preview synth");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}
impl Vst3Plugin for GoaGen {
    const VST3_CLASS_ID: [u8; 16] = *b"GoaGenAiMidi0001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Instrument,
        Vst3SubCategory::Synth,
        Vst3SubCategory::Generator,
    ];
}
nih_export_clap!(GoaGen);
nih_export_vst3!(GoaGen);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persisted_state_rebuilds_audio_and_invalidates_stale_jobs() {
        let mut g = GoaGen::default();
        let mut p = Project::default();
        p.settings.bpm = 153;
        p.settings.key = usize::MAX;
        p.song.tracks[0].clear();
        let stored = serde_json::to_string(&p).unwrap();
        assert!(!stored.contains("api_key"));
        g.params.store.set(serde_json::from_str(&stored).unwrap());
        assert_eq!(g.score.read().bpm, 153.);
        assert_eq!(g.params.store.map(|p| p.settings.key), 11);
        assert_eq!(g.score.read().version, 1);
        g.params.store.0.lock().busy = true;
        let job = ai::Job {
            id: 0,
            settings: Default::default(),
            requests: vec![],
        };
        run(&g.params, ai::Task::Generate(Box::new(job)));
        assert!(g.params.store.0.lock().current(1));
    }
}
