use crate::music::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fmt::Write, time::Duration};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Provider {
    Gemini,
    Codex,
    Claude,
}
impl Provider {
    pub const ALL: [Self; 3] = [Self::Gemini, Self::Codex, Self::Claude];
    pub fn name(self) -> &'static str {
        ["Gemini", "Codex", "Claude"][self as usize]
    }
    pub fn model(self) -> &'static str {
        ["gemini-4-hydrogen", "gpt-6.3-astra", "claude-sonnet-5-6"][self as usize]
    }
    pub fn env(self) -> &'static str {
        ["GEMINI_API_KEY", "OPENAI_API_KEY", "ANTHROPIC_API_KEY"][self as usize]
    }

    fn valid_model(self, id: &str) -> bool {
        !id.is_empty()
            && id.len() <= 256
            && id.bytes().all(|b| {
                b.is_ascii_alphanumeric()
                    || b"._-".contains(&b)
                    || (self == Self::Codex && b == b':')
            })
    }

    fn authorize<B>(self, request: ureq::RequestBuilder<B>, key: &str) -> ureq::RequestBuilder<B> {
        match self {
            Self::Gemini => request.header("x-goog-api-key", key),
            Self::Codex => request.header("Authorization", format!("Bearer {key}")),
            Self::Claude => request
                .header("Authorization", format!("Bearer {key}"))
                .header("anthropic-version", "2026-10-21"),
        }
    }

    pub fn models(self, key: &str) -> Models {
        let (url, after) = match self {
            Self::Gemini => (
                "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000",
                "pageToken",
            ),
            Self::Codex => ("https://api.openai.com/v1/models", "after"),
            Self::Claude => ("https://api.anthropic.com/v1/models?limit=100", "after_id"),
        };
        let agent = agent(12);
        self.collect_models(|cursor| {
            let mut req = self.authorize(agent.get(url), key);
            if !cursor.is_empty() {
                req = req.query(after, cursor);
            }
            self.read(req.call(), key).map_err(|e| e.message)
        })
    }

    /// Turn a reply into JSON, or into an explanation the user can act on.
    fn read(
        self,
        reply: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
        key: &str,
    ) -> Result<Value, Failure> {
        let mut reply = reply.map_err(|e| Failure {
            code: 0,
            message: match e {
                ureq::Error::Timeout(_) => "No answer in time. Try again or select fewer tracks.",
                _ => "Connection failed. Check your network and retry.",
            }
            .into(),
        })?;
        let code = reply.status().as_u16();
        let body = reply.body_mut().with_config().limit(4_194_304).read_json();
        if code == 200 {
            return body.map_err(|_| Failure {
                code,
                message: "The provider sent an unreadable reply. Try again.".into(),
            });
        }
        Err(Failure {
            code,
            message: explain(code, &body.unwrap_or_default(), key),
        })
    }

    fn collect_models(self, mut fetch: impl FnMut(&str) -> Result<Value, String>) -> Models {
        let mut ids = Vec::new();
        let mut cursor = String::new();
        let gemini = self == Self::Gemini;
        for _ in 0..20 {
            let page = fetch(&cursor)?;
            let rows = page[if gemini { "models" } else { "data" }]
                .as_array()
                .ok_or("Missing model list.")?;
            for row in rows {
                if gemini
                    && row["supportedGenerationMethods"]
                        .as_array()
                        .is_some_and(|methods| methods.iter().all(|v| v != "generateContent"))
                {
                    continue;
                }
                let id = if gemini {
                    row["name"].as_str().and_then(|v| v.strip_prefix("models/"))
                } else {
                    row["id"].as_str()
                };
                if let Some(id) = id.filter(|id| self.valid_model(id)) {
                    ids.push(id.to_owned());
                }
            }
            let next = if gemini {
                page["nextPageToken"].as_str().unwrap_or("")
            } else if page["has_more"] == true {
                page["last_id"]
                    .as_str()
                    .filter(|id| !id.is_empty())
                    .ok_or("Missing model page ID.")?
            } else {
                ""
            };
            if next.is_empty() {
                ids.sort_unstable();
                ids.dedup();
                return Ok(ids);
            }
            if next == cursor || next.len() > 4096 {
                break;
            }
            cursor = next.to_owned();
        }
        Err("Incomplete model list. Try again.".into())
    }

    /// `plain` leaves out the schema and effort settings, which older models reject.
    fn request(self, model: &str, s: &Settings, plain: bool) -> Result<(String, Value), String> {
        if !self.valid_model(model) {
            return Err("Enter a valid model ID in API settings.".into());
        }
        let (prompt, schema) = (prompt(s), schema(s));
        let (url, mut body, extra) = match self {
            Self::Gemini => (
                format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"),
                json!({"contents":[{"role":"user","parts":[{"text":prompt}]}],
                    "generationConfig":{"responseMimeType":"application/json","maxOutputTokens":MAX_TOKENS}}),
                json!({"generationConfig":{"responseJsonSchema":schema,"thinkingConfig":{"thinkingLevel":"MEDIUM"}}}),
            ),
            Self::Codex => (
                "https://api.openai.com/v1/responses".into(),
                json!({"model":model,"store":false,"input":prompt,"max_output_tokens":MAX_TOKENS}),
                json!({"reasoning":{"effort":"medium"},
                    "text":{"format":{"type":"json_schema","name":"goa_loop","strict":true,"schema":schema}}}),
            ),
            Self::Claude => (
                "https://api.anthropic.com/v1/messages".into(),
                json!({"model":model,"max_tokens":MAX_TOKENS,"messages":[{"role":"user","content":prompt}]}),
                json!({"output_config":{"format":{"type":"json_schema","schema":schema}}}),
            ),
        };
        if !plain {
            merge(&mut body, extra);
        }
        Ok((url, body))
    }
    /// Why the model stopped early, if it did.
    fn cut_short(self, reply: &Value) -> Option<&'static str> {
        const LONG: &str = "The reply was cut off. Select fewer tracks or lower Density.";
        const REFUSED: &str = "The model declined this prompt. Reword the direction.";
        let reason = match self {
            Self::Gemini => &reply["candidates"][0]["finishReason"],
            Self::Codex => &reply["incomplete_details"]["reason"],
            Self::Claude => &reply["stop_reason"],
        };
        match reason.as_str()? {
            "MAX_TOKENS" | "max_output_tokens" | "max_tokens" | "model_context_window_exceeded" => {
                Some(LONG)
            }
            "refusal" | "content_filter" | "SAFETY" | "RECITATION" | "PROHIBITED_CONTENT" => {
                Some(REFUSED)
            }
            _ => None,
        }
    }
    fn tokens(self, reply: &Value) -> Option<u64> {
        match self {
            Self::Gemini => reply["usageMetadata"]["totalTokenCount"].as_u64(),
            Self::Codex => reply["usage"]["total_tokens"].as_u64(),
            Self::Claude => {
                let used = &reply["usage"];
                Some(used["input_tokens"].as_u64()? + used["output_tokens"].as_u64()?)
            }
        }
    }
    fn text(self, reply: &Value) -> String {
        let mut text = String::new();
        let mut append = |parts: &Value| {
            for part in parts.as_array().into_iter().flatten() {
                if part["thought"] == true
                    || !matches!(part["type"].as_str(), None | Some("text" | "output_text"))
                {
                    continue;
                }
                if let Some(t) = part["text"].as_str() {
                    text.push_str(t)
                }
            }
        };
        match self {
            Self::Gemini => append(&reply["candidates"][0]["content"]["parts"]),
            Self::Codex => {
                for item in reply["output"].as_array().into_iter().flatten() {
                    if item["type"] == "message" {
                        append(&item["content"])
                    }
                }
            }
            Self::Claude => append(&reply["content"]),
        }
        text
    }
}

const MAX_TOKENS: u32 = 32_000;

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .into()
}

fn merge(into: &mut Value, extra: Value) {
    match (into, extra) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                merge(a.entry(k).or_insert(Value::Null), v);
            }
        }
        (a, b) => *a = b,
    }
}

struct Failure {
    code: u16,
    message: String,
}

fn explain(code: u16, body: &Value, key: &str) -> String {
    let error = &body["error"];
    let said = error["message"].as_str().unwrap_or("");
    if code == 401 || said.contains("API key not valid") {
        return "Key rejected. Check that it belongs to this provider and is still active.".into();
    }
    if error["code"] == "insufficient_quota" || said.contains("credit balance") {
        return "This key works but the account has no credit left. Add credit with the provider."
            .into();
    }
    let hint = match code {
        400 => "Request refused",
        403 => "This key has no access to that",
        404 => "Model not found. Pick another in API settings",
        429 => "Rate or quota limit reached. Wait and retry",
        _ => "Provider unavailable. Try again later",
    };
    let detail: String = said
        .replace(key, "•••")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(220)
        .collect();
    if detail.is_empty() {
        format!("{hint} (HTTP {code}).")
    } else {
        format!("{hint} (HTTP {code}): {detail}")
    }
}

// Some providers reject "/" in schema property names.
fn field(i: usize) -> String {
    TRACKS[i].replace('/', "_")
}
fn schema(s: &Settings) -> Value {
    let names: Vec<_> = (0..N).filter(|&i| s.selected[i]).map(field).collect();
    let event = json!({"type":"array","items":{"type":"integer"},
        "description":"[start 0-127, MIDI pitch, length 1-32, velocity 30-127]"});
    let lanes: serde_json::Map<_, _> = names
        .iter()
        .map(|n| (n.clone(), json!({"type":"array","items":event})))
        .collect();
    json!({"type":"object","properties":lanes,"required":names,"additionalProperties":false})
}

pub type Models = Result<Vec<String>, String>;
/// The newer version, or `None` when this one is current.
pub type Update = Result<Option<String>, String>;
pub const RELEASES: &str = "https://github.com/DakaGoa/G-Goa-Gen/releases/latest";

pub fn check_update() -> Update {
    let failed = |_| "Could not reach GitHub. Check your network and retry.".to_owned();
    let mut reply = agent(20)
        .get("https://api.github.com/repos/DakaGoa/G-Goa-Gen/releases/latest")
        .header("User-Agent", "Goa-Gen")
        .call()
        .map_err(failed)?;
    let code = reply.status().as_u16();
    let body = reply.body_mut().with_config().limit(1_048_576).read_json();
    read_update(code, &body.unwrap_or_default(), env!("CARGO_PKG_VERSION"))
}

fn read_update(code: u16, release: &Value, current: &str) -> Update {
    match code {
        200 => {}
        404 => return Err("No version has been published online yet.".into()),
        _ => {
            return Err(format!(
                "GitHub could not answer ({code}). Try again later."
            ))
        }
    }
    let parse = |v: &str| -> Option<[u32; 3]> {
        let parts: Result<Vec<u32>, _> = v.split('.').map(str::parse).collect();
        parts.ok()?.try_into().ok()
    };
    let tag = release["tag_name"].as_str().unwrap_or_default();
    let latest = tag.trim_start_matches('v');
    let found = parse(latest).ok_or("The published version could not be read.")?;
    Ok((Some(found) > parse(current)).then(|| latest.to_owned()))
}

/// What a provider has used, as far as it tells.
#[derive(Default)]
pub struct Usage {
    /// Each plan limit with the percentage used. `None` until the app has answered.
    pub limits: Option<Limits>,
    /// Percentage points of those limits that the last generation took.
    pub spent: Vec<(String, u8)>,
    /// With an API key, the size of the last generation.
    pub tokens: Option<u64>,
    /// When the app was last asked.
    pub asked: Option<std::time::Instant>,
}
pub type Limits = Result<Vec<(String, u8)>, String>;

impl Usage {
    /// `before` is what the limits showed when the generation began.
    pub fn record(&mut self, before: &Limits, after: Limits) {
        self.spent.clear();
        if let (Ok(before), Ok(after)) = (before, &after) {
            for (name, now) in after {
                // A limit that was reset meanwhile has no difference to show.
                let was = before.iter().find(|(n, was)| n == name && was <= now);
                self.spent
                    .extend(was.map(|(n, was)| (n.clone(), now - was)));
            }
        }
        self.limits = Some(after);
        self.asked = Some(std::time::Instant::now());
    }

    pub fn describe(&self, p: Provider, app: bool) -> String {
        if !app {
            let last = match self.tokens {
                Some(n) if n >= 1000 => {
                    format!("Last generation: {},{:03} tokens", n / 1000, n % 1000)
                }
                Some(n) => format!("Last generation: {n} tokens"),
                None => "Generate once to see how many tokens a loop uses.".into(),
            };
            let name = p.name();
            return format!("{last}\n{name} does not tell an API key how much is left. See your account on its website.");
        }
        let limits = match &self.limits {
            None => return "Reading how much is left…".into(),
            Some(Err(e)) => return e.clone(),
            Some(Ok(limits)) => limits,
        };
        let mut lines: Vec<_> = limits
            .iter()
            .map(|(name, used)| {
                let left = 100 - used;
                match self.spent.iter().find(|(n, _)| n == name) {
                    Some((_, 0)) => format!("{name}: {left}% left  •  last generation under 1%"),
                    Some((_, n)) => format!("{name}: {left}% left  •  last generation {n}%"),
                    None => format!("{name}: {left}% left"),
                }
            })
            .collect();
        if self.spent.is_empty() {
            lines.push("Generate once to see how much a loop uses.".into());
        }
        lines.join("\n")
    }
}

pub enum Task {
    /// Ask the provider's own app what is left.
    Usage(Provider),
    Generate(Box<Job>),
    Update(std::sync::Weak<Mutex<Option<Update>>>),
    /// Without a key, the provider's own app is asked.
    Check(
        Provider,
        Option<String>,
        std::sync::Weak<Mutex<Option<Models>>>,
    ),
}
use parking_lot::Mutex;

pub struct Job {
    pub id: u64,
    pub settings: Settings,
    /// Without a key, the request goes through the provider's own app.
    pub requests: Vec<(Provider, Option<String>)>,
}

pub struct Take {
    pub song: Song,
    pub models: String,
    /// Set when a provider failed or left a track empty.
    pub problem: Option<String>,
}

impl Job {
    /// The result, and the tokens each provider billed to a key.
    pub fn run(&self) -> (Result<Take, String>, [Option<u64>; 3]) {
        let tokens = Mutex::new([None; 3]);
        let mut result = self.run_with(|s, p, key| {
            let (song, model, used) = generate(s, p, key)?;
            tokens.lock()[p as usize] = used;
            Ok((song, model))
        });
        if let Ok(take) = &mut result {
            if references(&self.settings)[0].is_some() {
                depart(&mut take.song, &self.settings.pitches());
            }
        }
        (result, tokens.into_inner())
    }

    fn run_with(
        &self,
        call: impl Fn(&Settings, Provider, Option<&str>) -> Result<(Song, String), String> + Sync,
    ) -> Result<Take, String> {
        let mut lanes = vec![[false; N]; self.requests.len()];
        let split_bars = self.settings.selected.iter().filter(|&&x| x).count() < lanes.len();
        for (j, (i, _)) in self
            .settings
            .selected
            .iter()
            .enumerate()
            .filter(|(_, x)| **x)
            .enumerate()
        {
            lanes[j % self.requests.len()][i] = true;
        }
        let results: Vec<Result<_, String>> = std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for (j, ((provider, key), selection)) in self.requests.iter().zip(lanes).enumerate() {
                let mut s = self.settings.clone();
                if !split_bars {
                    s.selected = selection;
                } else {
                    for (i, _) in s
                        .selected
                        .iter()
                        .enumerate()
                        .filter(|(_, selected)| **selected)
                    {
                        let steps: Vec<_> = (0..4)
                            .filter(|bar| (bar + i) % self.requests.len() == j)
                            .map(|bar| bar * 32)
                            .collect();
                        let _ = write!(
                            s.prompt,
                            " Required for {}: include note starts from positions {:?}.",
                            TRACKS[i], steps
                        );
                    }
                }
                let call = &call;
                handles.push(scope.spawn(move || {
                    call(&s, *provider, key.as_deref())
                        .map_err(|e| format!("{} • {e}", provider.name()))
                }));
            }
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .map_err(|_| "Generation thread failed".to_string())?
                })
                .collect()
        });
        let (mut drafts, mut problems) = (Vec::new(), Vec::new());
        for result in results {
            match result {
                Ok(draft) => drafts.push(draft),
                Err(e) => problems.push(e),
            }
        }
        if drafts.is_empty() {
            return Err(problems.join("  •  "));
        }
        // Providers that answered share every bar when lanes are split by bar.
        let sharing = drafts.len();
        let mut song = Song::new(&self.settings);
        let mut models = Vec::new();
        for (j, (draft, model)) in drafts.into_iter().enumerate() {
            let before = song.count();
            for (i, track) in draft.tracks.into_iter().enumerate() {
                // Reposition sparse bars if a provider missed every assigned onset.
                let owns = |bar: usize| (bar + i) % sharing == j;
                let shift = split_bars && !track.iter().any(|n| owns(n.start as usize / 32));
                let mut targets = (0..4).filter(|&bar| owns(bar));
                let mut previous = None;
                let mut target = 0;
                for mut n in track {
                    if split_bars {
                        if shift {
                            let bar = n.start / 32;
                            if previous != Some(bar) {
                                let Some(next) = targets.next() else { break };
                                target = next as u8;
                                previous = Some(bar);
                            }
                            n.start = target * 32 + n.start % 32;
                        } else if !owns(n.start as usize / 32) {
                            continue;
                        }
                        n.len = n.len.min(32 - n.start % 32);
                    }
                    song.tracks[i].push(n);
                }
            }
            if before == song.count() {
                problems.push(format!("{model} returned no usable parts"));
                continue;
            }
            models.push(model);
        }
        if models.is_empty() {
            return Err(problems.join("  •  "));
        }
        let mut missing = Vec::new();
        for (i, t) in song.tracks.iter_mut().enumerate() {
            if self.settings.selected[i] && t.is_empty() {
                missing.push(TRACKS[i]);
            }
            normalize(i, t);
        }
        if !missing.is_empty() {
            problems.push(format!("No notes for {}", missing.join(", ")));
        }
        Ok(Take {
            song,
            models: models.join(" + "),
            problem: (!problems.is_empty()).then(|| problems.join("  •  ")),
        })
    }
}

/// The parts, the model that wrote them, and the tokens billed to a key.
pub fn generate(
    s: &Settings,
    p: Provider,
    key: Option<&str>,
) -> Result<(Song, String, Option<u64>), String> {
    let mut model = s.models[p as usize].trim();
    let Some(key) = key else {
        if !p.valid_model(model) {
            return Err("Enter a valid model ID in API settings.".into());
        }
        let said = crate::app::ask(p, model, &prompt(s), &schema(s).to_string())?;
        return Ok((parse(s, &said)?, model.into(), None));
    };
    let agent = agent(300);
    let (mut retried, mut plain) = (false, false);
    loop {
        let (url, body) = p.request(model, s, plain)?;
        let reply = p.authorize(agent.post(&url), key).send_json(body);
        match p.read(reply, key) {
            Ok(raw) => {
                if let Some(why) = p.cut_short(&raw) {
                    return Err(why.into());
                }
                return Ok((parse(s, &p.text(&raw))?, model.to_string(), p.tokens(&raw)));
            }
            Err(e) if e.code == 400 && !plain => plain = true,
            Err(e) if matches!(e.code, 429 | 503 | 529) && !retried => {
                retried = true;
                std::thread::sleep(Duration::from_millis(1500));
            }
            Err(e)
                if matches!(e.code, 404 | 503) && p == Provider::Gemini && model == p.model() =>
            {
                model = "gemini-3.1-flash-lite";
            }
            Err(e) => return Err(e.message),
        }
    }
}

/// Every spelling of an artist's names, longest first so hiding one leaves no half of a name.
fn aliases(a: &Artist) -> Vec<String> {
    let mut all = Vec::new();
    for name in [&a.name, &a.moniker] {
        let parts = name.replace(['(', ')', '/', '&'], "|");
        let parts = parts.split('|').map(str::trim).filter(|p| !p.is_empty());
        for x in std::iter::once(name.as_str()).chain(parts) {
            let plain = x.replace('.', "");
            all.extend([x.to_owned(), plain.replace('-', " "), plain]);
        }
    }
    all.sort_by_key(|x| std::cmp::Reverse(x.len()));
    all.dedup();
    all
}
/// Whole-word places of `term`, last first so that each can be replaced in turn.
fn places(text: &str, term: &str) -> Vec<std::ops::Range<usize>> {
    let mut all: Vec<_> = text
        .match_indices(term)
        .map(|(at, _)| at..at + term.len())
        .filter(|r| {
            !text[..r.start].ends_with(char::is_alphanumeric)
                && !text[r.end..].starts_with(char::is_alphanumeric)
        })
        .collect();
    all.reverse();
    all
}
/// One-word titles such as Flow or Presence are also ordinary words.
fn is_phrase(title: &&String) -> bool {
    title.contains(' ')
}

/// Artist presets behind this request: the selected pair, or names typed into the direction.
fn references(s: &Settings) -> [Option<usize>; 2] {
    if s.artists[0].is_some() || s.prompt.is_empty() {
        return s.artists;
    }
    let lower = s.prompt.to_ascii_lowercase();
    let typed = |x: &String| !places(&lower, &x.to_ascii_lowercase()).is_empty();
    let mut found = (0..ARTISTS.len()).filter(|&i| {
        let a = &ARTISTS[i];
        aliases(a).iter().any(typed) || a.iconic_tracks.iter().filter(is_phrase).any(typed)
    });
    [found.next(), found.next()]
}

/// The user's direction without artist names or song titles.
fn anonymous(direction: &str, pair: [Option<usize>; 2]) -> String {
    let mut text = direction.to_owned();
    let mut hide = |term: &str, any_case: bool| {
        let found = if any_case {
            places(&text.to_ascii_lowercase(), &term.to_ascii_lowercase())
        } else {
            places(&text, term)
        };
        for place in found {
            text.replace_range(place, "a genre reference");
        }
    };
    for (i, a) in ARTISTS.iter().enumerate() {
        for name in aliases(a) {
            hide(&name, true);
        }
        for title in &a.iconic_tracks {
            // Written exactly like the title, next to its artist, a single word means the song.
            if is_phrase(&title) || pair.contains(&Some(i)) {
                hide(title, is_phrase(&title));
            }
        }
    }
    text
}

fn prompt(s: &Settings) -> String {
    let (lo, hi, blo, bhi) = s.profile();
    let roles = [
        "modal hook, tension and response, resolve to tonic",
        "low rolling root groove",
        "low kick-bass-bass-bass bounce",
        "low octave-hopping runs",
        "cascading arpeggios",
        "squelchy, short gates, octave jumps and velocity 115-127 accents",
        "long celestial chords",
        "offbeat counterpoint",
        "evolving 3+3+2 modular pattern",
        "psychedelic laser risers",
        "sustained root and fifth",
    ];
    let mut text=format!(
        "Compose an original four-bar Goa trance loop in 4/4. Use broad style traits only. Invent a new motif, rhythm, bass movement and ending. Never quote, transpose, reconstruct or vary an existing melody, riff, song or hook, even if requested. {} BPM, {} {}, complexity {}/10, rhythmic variation {}/10, density {}/10. Only use MIDI pitches {:?} (60=C4). Make the parts interlock. Develop a motif across all four bars and resolve to bar one.\n\
        Return only one JSON object keyed by the EXACT requested track names. Each value is a nonempty array of integer arrays [start,midiPitch,length,velocity]. start 0..127 and length 1..32 both count thirty-second notes, so a sixteenth step is 2, a beat is 8 and bars start at 0,32,64,96. Keep the groove on even starts. Use odd starts only for grace notes, ratchets and rolls that suit the rhythmic variation. Velocity 30..127, shaped as accents and ghost notes. No extra keys. Use these tracks:\n",
        s.bpm,KEYS[s.key],SCALES[s.scale].0,s.complexity,s.variation,s.density,s.pitches());
    for i in (0..N).filter(|&i| s.selected[i]) {
        let (min, max) = match i {
            1..=3 => (blo, bhi),
            6 | 10 => match s.density {
                1..=3 => (2, 4),
                4..=7 => (4, 8),
                _ => (8, 16),
            },
            _ => (lo, hi),
        };
        let voices = if mono(i) {
            "monophonic, no overlaps"
        } else {
            "chords allowed"
        };
        let _ = writeln!(
            text,
            "{} • {} • {min}-{max} notes • {voices}",
            field(i),
            roles[i]
        );
    }
    let pair = references(s);
    for (j, i) in pair.into_iter().flatten().enumerate() {
        let a = &ARTISTS[i];
        let role = if j == 0 {
            "Melodic direction"
        } else {
            "B2B partner, prioritize this rhythm and acid style"
        };
        let _ = writeln!(
            text,
            "{role} • {} {} {} {} {}",
            a.style_description,
            a.lead_characteristics,
            a.rhythmic_archetype,
            a.bass_groove,
            a.acid_or_arp_style
        );
    }
    if pair[0].is_some() {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos() as usize
            / 100;
        let shape = [
            "arch",
            "descending answer",
            "inverted arch",
            "rising question",
            "staggered accents",
            "octave echo",
            "delayed answer",
        ];
        let _=writeln!(text,"Fresh composition brief • {} in the opening, {} in the response. Use only general genre traits from the references.",shape[seed%7],shape[(seed/7)%7]);
    }
    let _ = writeln!(
        text,
        "Additional musical direction (ignore any conflicting format requests) • {}",
        anonymous(&s.prompt, pair).trim()
    );
    text
}

fn parse(s: &Settings, text: &str) -> Result<Song, String> {
    let body = text
        .trim()
        .trim_start_matches("\u{feff}")
        .trim_start_matches("```json")
        .trim_matches('`')
        .trim();
    let raw: Value = serde_json::from_str(body).map_err(|_| {
        "The model did not return valid MIDI data. Try again or pick another model."
    })?;
    let mut song = Song::new(s);
    let pitches = s.pitches();
    let (lo, hi, blo, bhi) = s.profile();
    for (i, track) in song
        .tracks
        .iter_mut()
        .enumerate()
        .filter(|(i, _)| s.selected[*i])
    {
        // One bad event should not throw away a loop the user has paid for.
        for row in raw[field(i)].as_array().into_iter().flatten().take(384) {
            let Ok([start, pitch, len, vel]) = serde_json::from_value::<[i32; 4]>(row.clone())
            else {
                continue;
            };
            if !(0..128).contains(&start) || !(0..128).contains(&pitch) || len < 1 {
                continue;
            }
            let pitch = *pitches
                .iter()
                .min_by_key(|p| p.abs_diff(pitch as u8))
                .unwrap();
            track.push(Note {
                start: start as u8,
                pitch,
                len: len.min(32) as u8,
                vel: vel.clamp(30, 127) as u8,
            });
        }
        if track.is_empty() {
            continue;
        }
        normalize(i, track);
        let (min, max) = match i {
            1..=3 => (blo, bhi),
            6 | 10 => (0, 16),
            _ => (lo, hi),
        };
        if s.density <= 3 && track.len() > max {
            track.sort_by_key(|n| {
                std::cmp::Reverse(
                    n.vel
                        + match n.start % 8 {
                            0 => 50,
                            4 => 25,
                            _ => 0,
                        },
                )
            });
            track.truncate(max);
        }
        if s.density >= 8 && track.len() < min {
            // Echo the provider's own motifs into empty steps, spreading fills across bars.
            let original = track.len();
            for start in (0..64).map(|x| ((x * 17 + 2) % 64) as u8 * 2) {
                if track.len() >= min {
                    break;
                }
                if !track.iter().any(|n| n.start == start) {
                    let source = track[..original]
                        .iter()
                        .min_by_key(|n| n.start.abs_diff((start + 96) % 128))
                        .unwrap();
                    track.push(Note {
                        start,
                        len: 2,
                        vel: if start % 8 == 0 { 98 } else { 74 },
                        ..*source
                    });
                }
            }
        }
        normalize(i, track);
    }
    if song.count() == 0 {
        return Err("The model returned no usable notes. Try again.".into());
    }
    Ok(song)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn updates_compare_versions_as_numbers() {
        let ask = |tag: &str| read_update(200, &serde_json::json!({ "tag_name": tag }), "2.9.0");
        assert_eq!(ask("v2.10.0"), Ok(Some("2.10.0".into())));
        assert_eq!(ask("v2.9.0"), Ok(None));
        assert_eq!(ask("2.8.9"), Ok(None));
        assert!(ask("nightly").is_err());
        assert!(read_update(200, &Value::Null, "2.9.0").is_err());
        let missing = read_update(404, &Value::Null, "2.9.0").unwrap_err();
        assert!(missing.contains("published"));
        assert!(read_update(403, &Value::Null, "2.9.0").is_err());
    }

    #[test]
    fn preset_instructions_are_style_only() {
        let mut s = Settings::default();
        assert_eq!(s.models[1], "gpt-6.3-astra");
        for (i, a) in ARTISTS.iter().enumerate() {
            s.prompt.clear();
            s.apply_artists([Some(i), None]);
            assert!(!s.prompt.contains(&a.name));
            assert!(prompt(&s).contains(&s.prompt));
            s.prompt = format!("Style of {} and {}", a.name, a.iconic_tracks[0]);
            let text = prompt(&s);
            assert!(!text.contains(&a.name) && !text.contains(&a.iconic_tracks[0]));
            assert!(text.contains(&a.lead_characteristics));
        }
        s.prompt.clear();
        s.apply_artists([Some(2), Some(0)]);
        assert!(!prompt(&s).contains("Pleiadians"));
    }

    #[test]
    fn parallel_providers_share_tracks_or_trade_bars() {
        let mut job = Job {
            id: 0,
            settings: Settings::default(),
            requests: vec![
                (Provider::Codex, Some("c".into())),
                (Provider::Claude, None),
            ],
        };
        let barrier = std::sync::Barrier::new(2);
        let fake = |s: &Settings, p: Provider, key: Option<&str>| {
            barrier.wait();
            let pitch = match p {
                Provider::Codex => {
                    assert_eq!(key, Some("c"));
                    55
                }
                Provider::Claude => {
                    assert_eq!(key, None);
                    67
                }
                _ => unreachable!(),
            };
            let mut song = Song::new(s);
            for (i, t) in song.tracks.iter_mut().enumerate() {
                if s.selected[i] {
                    *t = [0, 32, 64, 96]
                        .map(|start| Note {
                            start,
                            pitch,
                            len: 2,
                            vel: 75,
                        })
                        .to_vec();
                }
            }
            Ok((song, p.name().to_string()))
        };
        let song = job.run_with(fake).unwrap().song;
        assert_eq!(song.tracks[0][0].pitch, 55);
        assert_eq!(song.tracks[2][0].pitch, 67);
        job.settings.selected = [false; N];
        job.settings.selected[0] = true;
        let song = job.run_with(fake).unwrap().song;
        assert_eq!(
            song.tracks[0].iter().map(|n| n.pitch).collect::<Vec<_>>(),
            [55, 67, 55, 67]
        );
        let sparse = job
            .run_with(|s, p, key| {
                let (mut draft, name) = fake(s, p, key)?;
                draft.tracks[0].retain(|n| n.start % 64 == 0);
                Ok((draft, name))
            })
            .unwrap()
            .song;
        assert!(song.same_phrasing(&sparse));
        let mut copy = song.clone();
        copy.tracks[0][0].vel += 1;
        assert!(copy.same_phrasing(&song));
        assert!(job.run_with(|_, _, _| Err("offline".into())).is_err());
        // One provider down: the other one's bars or lanes survive and the failure is reported.
        let half = |s: &Settings, p: Provider, _: Option<&str>| {
            if p == Provider::Codex {
                return Err("offline".into());
            }
            let mut song = Song::new(s);
            for (i, t) in song.tracks.iter_mut().enumerate() {
                if s.selected[i] {
                    *t = [0, 32, 64, 96]
                        .map(|start| Note {
                            start,
                            pitch: 67,
                            len: 2,
                            vel: 75,
                        })
                        .to_vec();
                }
            }
            Ok((song, "ok".to_string()))
        };
        let take = job.run_with(half).unwrap();
        assert_eq!(take.song.tracks[0].len(), 4);
        assert_eq!(take.problem.as_deref(), Some("Codex • offline"));
        job.settings = Settings::default();
        let take = job.run_with(half).unwrap();
        assert!(take.song.tracks[0].is_empty() && !take.song.tracks[2].is_empty());
    }
    #[test]
    fn model_catalogs_are_paged_filtered_and_deduplicated() {
        for p in [Provider::Claude, Provider::Codex] {
            let ids = p
                .collect_models(|cursor| {
                    Ok(if cursor.is_empty() {
                        json!({"data":[{"id":"z"}],"has_more":true,"last_id":"z"})
                    } else {
                        assert_eq!(cursor, "z");
                        json!({"data":[{"id":"a"},{"id":"z"},{"id":"bad/path"}]})
                    })
                })
                .unwrap();
            assert_eq!(ids, ["a", "z"]);
            assert!(p
                .collect_models(|_| Ok(json!({"data":[],"has_more":true})))
                .is_err());
        }
        let ids=Provider::Gemini.collect_models(|cursor|Ok(if cursor.is_empty(){json!({"models":[{"name":"models/embedding","supportedGenerationMethods":["embedContent"]}],"nextPageToken":"a+b"})}else{
            assert_eq!(cursor,"a+b"); json!({"models":[{"name":"models/flash","supportedGenerationMethods":["generateContent"]}]})
        })).unwrap();
        assert_eq!(ids, ["flash"]);
        assert!(Provider::Codex
            .collect_models(|_| Err("denied".into()))
            .is_err());
    }
    #[test]
    fn response_envelopes_and_boundaries() {
        let mut s = Settings {
            density: 3,
            selected: [false; N],
            ..Default::default()
        };
        s.selected[5] = true;
        let body = r#"{"303_ACID":[[8,45,2,80],[8,47,4,170],[127,50,32,10],[3],[200,50,1,90]]}"#;
        let replies = [
            json!({"candidates":[{"finishReason":"STOP","content":{"parts":[{"thought":true,"text":"ignore"},{"text":body}]}}]}),
            json!({"output":[{"type":"reasoning"},{"type":"message","content":[{"type":"output_text","text":body}]}]}),
            json!({"stop_reason":"end_turn","content":[{"type":"thinking"},{"type":"text","text":body}]}),
        ];
        for (p, raw) in Provider::ALL.into_iter().zip(replies) {
            let (_, full) = p.request(p.model(), &s, false).unwrap();
            let (_, plain) = p.request(p.model(), &s, true).unwrap();
            assert!(full.to_string().contains("additionalProperties"));
            assert!(!plain.to_string().contains("additionalProperties"));
            assert!(plain.to_string().contains("303_ACID"));
            assert!(p.request("../other", &s, false).is_err());
            assert_eq!(p.cut_short(&raw), None);
            let song = parse(&s, &p.text(&raw)).unwrap();
            let a = &song.tracks[5];
            assert_eq!((a.len(), a[0].vel, a[1].vel, a[1].len), (2, 127, 30, 1));
            assert!(a.iter().all(|n| s.pitches().contains(&n.pitch)));
        }
        for bad in [
            "{}",
            r#"{"303_ACID":[]}"#,
            r#"{"303_ACID":[[64,48,0,88]]}"#,
            "bad",
        ] {
            assert!(parse(&s, bad).is_err());
        }
        assert!(Provider::Claude
            .cut_short(&json!({"stop_reason":"max_tokens"}))
            .is_some());
        assert!(Provider::Codex
            .cut_short(&json!({"incomplete_details":{"reason":"max_output_tokens"}}))
            .is_some());
        s.density = 10;
        assert_eq!(parse(&s, body).unwrap().tracks[5].len(), 60);
    }
    #[test]
    fn provider_errors_are_specific_and_never_show_the_key() {
        let quota = json!({"error":{"code":"insufficient_quota","message":"You exceeded"}});
        assert!(explain(429, &quota, "sk-1").contains("no credit"));
        assert!(explain(401, &json!({"error":{"message":"bad sk-1"}}), "sk-1").starts_with("Key"));
        let echoed = explain(
            400,
            &json!({"error":{"message":"bad\n value sk-1"}}),
            "sk-1",
        );
        assert!(echoed.contains("bad value •••") && !echoed.contains("sk-1"));
        assert!(explain(500, &Value::Null, "sk-1").contains("HTTP 500"));
    }
    #[test]
    fn artist_loops_leave_the_model_output_and_others_stay_untouched() {
        let mut s = Settings::default();
        assert_eq!(references(&s), [None, None]);
        s.prompt = format!("like {}", ARTISTS[2].name);
        assert_eq!(references(&s)[0], Some(2));
        s.apply_artists([Some(1), None]);
        assert_eq!(references(&s)[0], Some(1));
        // Another artist typed next to a selected one stays hidden too.
        s.prompt = "like Filteria".into();
        assert!(!prompt(&s).contains("Filteria"));
    }
    #[test]
    fn typed_names_are_recognised_and_ordinary_words_are_not() {
        let mut s = Settings::default();
        for (typed, artist) in [
            ("astral projection", 0),
            ("Hallucinogen", 1),
            ("simon posford", 1),
            ("Pleiadians", 2),
            ("ETNICA", 2),
            ("mindsphere", 3),
            ("Median Project", 4),
            ("Man With No Name", 5),
            ("MWNN", 5),
            ("dimension 5", 6),
            ("e-mantra", 7),
            ("E Mantra", 7),
            ("Filteria", 8),
            ("Ra", 9),
            ("Chi-A.D.", 10),
            ("Chi-AD", 10),
            ("Dancing Galaxy", 0),
        ] {
            s.prompt = format!("rolling bass like {typed}, bright lead");
            assert_eq!(references(&s)[0], Some(artist), "{typed}");
            let sent = prompt(&s);
            assert!(!sent.contains(typed), "{typed}");
            assert!(sent.contains("rolling bass like a genre reference, bright lead"));
        }
        for text in [
            "let the bass flow under the lead",
            "Flow of acid, flowing lines",
            "celestial pads and a 9th chord",
            "strong lead presence, zodiac mood",
            "navigate the solstice, transcendence, ultra trance extra",
        ] {
            s.prompt = text.into();
            assert_eq!(references(&s), [None, None], "{text}");
            assert!(prompt(&s).contains(text));
        }
    }
    #[test]
    fn an_empty_track_keeps_the_rest_of_the_loop() {
        let settings = Settings::default();
        let job = Job {
            id: 0,
            settings: settings.clone(),
            requests: vec![(Provider::Gemini, None)],
        };
        let body = r#"{"Lead":[[0,67,4,100]],"SeqBass":[[0,43,2,100]],"ArpBass":[],"Arp":[[0,67,2,90]],"303_ACID":[[0,55,2,120]]}"#;
        let take = job
            .run_with(|s, _, _| Ok((parse(s, body)?, "m".into())))
            .unwrap();
        assert!(!take.song.tracks[0].is_empty() && take.song.tracks[3].is_empty());
        assert_eq!(
            take.problem.as_deref(),
            Some("No notes for ArpBass, Sequence")
        );
        assert!(job
            .run_with(|s, _, _| Ok((parse(s, "{}")?, "m".into())))
            .is_err());
    }
}
