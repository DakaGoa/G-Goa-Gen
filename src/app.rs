//! Claude Code and Codex on this computer, already signed in. The plugin never sees a key.
use crate::ai::{Limits, Provider};
use serde_json::{json, Value};
use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

impl Provider {
    pub fn app(self) -> Option<&'static str> {
        [None, Some("Codex"), Some("Claude Code")][self as usize]
    }
    fn tool(self) -> &'static str {
        ["", "codex", "claude"][self as usize]
    }
    fn sign_in(self) -> &'static str {
        ["", "codex login", "claude auth login"][self as usize]
    }
}

fn find(p: Provider) -> Result<PathBuf, String> {
    let var = |name| std::env::var_os(name).unwrap_or_default();
    // A DAW can be running with an older PATH than the installer wrote, so look there too.
    let (local, home) = (var("LOCALAPPDATA"), var("USERPROFILE"));
    let path = var("PATH");
    let folders: Vec<_> = std::env::split_paths(&path)
        .chain([
            Path::new(&home).join(".local/bin"),
            Path::new(&local).join("Microsoft/WinGet/Links"),
            Path::new(&local).join("Programs/OpenAI/Codex/bin"),
            Path::new(&var("APPDATA")).join("npm"),
        ])
        .filter(|f| f.is_absolute())
        .collect();
    ["exe", "cmd"]
        .iter()
        .flat_map(|ext| {
            folders
                .iter()
                .map(move |f| f.join(p.tool()).with_extension(ext))
        })
        .find(|file| file.is_file())
        .ok_or_else(|| {
            let app = p.app().unwrap_or(p.name());
            format!(
                "{app} was not found on this computer. Install it and sign in, or use an API key."
            )
        })
}

/// Whether the app is there and signed in. Sends no prompt.
pub fn check(p: Provider) -> Result<(), String> {
    let mut command = Command::new(find(p)?);
    command.args(if p == Provider::Claude {
        ["auth", "status"]
    } else {
        ["login", "status"]
    });
    let (ok, _) = run(p, command, "", None, Duration::from_secs(30))?;
    ok.then_some(()).ok_or_else(|| signed_out(p))
}

/// How much of each plan limit is used. Costs nothing.
pub fn limits(p: Provider) -> Limits {
    let mut command = Command::new(find(p)?);
    let wait = Duration::from_secs(60);
    let (ok, limits) = if p == Provider::Claude {
        command
            .args([
                "-p",
                "--safe-mode",
                "--strict-mcp-config",
                "--no-session-persistence",
            ])
            // The model only matters if a version without this command took it for a prompt.
            .args(["--model=haiku", "--output-format", "text", "/usage"]);
        let (ok, said) = run(p, command, "", None, wait)?;
        (ok, claude_limits(&said))
    } else {
        command.arg("app-server");
        let client =
            json!({"name":"goa-gen","title":"Goa-Gen","version":env!("CARGO_PKG_VERSION")});
        let ask = [
            json!({"id":1,"method":"initialize","params":{"clientInfo":client}}),
            json!({"method":"initialized"}),
            json!({"id":2,"method":"account/rateLimits/read"}),
        ];
        let ask = ask.map(|line| format!("{line}\n")).concat();
        let (ok, said) = run(
            p,
            command,
            &ask,
            Some(|said| codex_reply(said).is_some()),
            wait,
        )?;
        (ok, codex_limits(&said))
    };
    if !ok || limits.is_empty() {
        let app = p.app().unwrap_or(p.name());
        return Err(format!(
            "{app} did not say how much is left. Check it in API settings."
        ));
    }
    Ok(limits)
}

/// Reads lines such as "Current session: 48% used · resets 5:20am".
fn claude_limits(said: &str) -> Vec<(String, u8)> {
    said.lines()
        .filter_map(|line| {
            let (name, rest) = line.trim().split_once(": ")?;
            let used: f64 = rest.split_once("% used")?.0.parse().ok()?;
            let name = name.strip_prefix("Current ")?;
            Some((format!("This {name}"), used.clamp(0., 100.) as u8))
        })
        .collect()
}

fn codex_reply(said: &str) -> Option<Value> {
    let mut lines = said
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok());
    lines.find(|v| v["id"] == 2)
}

fn codex_limits(said: &str) -> Vec<(String, u8)> {
    let reply = codex_reply(said).unwrap_or_default();
    ["primary", "secondary"]
        .iter()
        .filter_map(|slot| {
            let limit = &reply["result"]["rateLimits"][slot];
            let used = limit["usedPercent"].as_f64()?;
            let name = match limit["windowDurationMins"].as_u64()? {
                10_080 => "This week".into(),
                m if m >= 1440 => format!("These {} days", m / 1440),
                m => format!("These {} hours", m / 60),
            };
            Some((name, used.clamp(0., 100.) as u8))
        })
        .collect()
}

fn signed_out(p: Provider) -> String {
    let app = p.app().unwrap_or(p.name());
    format!(
        "{app} is not signed in. Run \"{}\" in a terminal, then check again.",
        p.sign_in()
    )
}

pub fn ask(p: Provider, model: &str, prompt: &str, schema: &str) -> Result<String, String> {
    let mut command = Command::new(find(p)?);
    let file = tempfile::Builder::new()
        .suffix(".json")
        .tempfile()
        .map_err(disk)?;
    if p == Provider::Claude {
        // No tools, plugins, hooks or MCP servers: this is a text question.
        command
            .args([
                "-p",
                "--safe-mode",
                "--strict-mcp-config",
                "--no-session-persistence",
            ])
            .args(["--output-format", "text", "--effort", "medium"])
            .arg(format!("--model={model}"))
            .args([
                "--system-prompt",
                "You compose MIDI. You answer with JSON only.",
            ])
            .args(["--tools", ""]);
    } else {
        std::fs::write(file.path(), schema).map_err(disk)?;
        command
            .args([
                "exec",
                "--skip-git-repo-check",
                "--ephemeral",
                "--ignore-user-config",
            ])
            .args([
                "--ignore-rules",
                "--sandbox",
                "read-only",
                "--color",
                "never",
            ])
            .args(["-c", "model_reasoning_effort=medium"])
            .arg(format!("--model={model}"))
            .arg("--output-schema")
            .arg(file.path())
            .arg("-");
    }
    let (ok, said) = run(p, command, prompt, None, Duration::from_secs(300))?;
    if ok {
        return Ok(said);
    }
    if check(p).is_err() {
        return Err(signed_out(p));
    }
    // Usually a usage limit or a model the plan does not include.
    let last = said.lines().rev().find(|l| !l.trim().is_empty());
    let detail: String = last
        .unwrap_or("no reason given")
        .trim()
        .chars()
        .take(220)
        .collect();
    Err(format!("{} failed: {detail}", p.app().unwrap_or(p.name())))
}

fn disk(e: std::io::Error) -> String {
    format!("Cannot write to the temporary folder: {e}")
}

/// Success and what the app said. The prompt goes through its input, never the command line.
/// With `until`, that input stays open until what the app said passes the test.
fn run(
    p: Provider,
    mut c: Command,
    prompt: &str,
    until: Option<fn(&str) -> bool>,
    limit: Duration,
) -> Result<(bool, String), String> {
    // An empty folder of its own, so the app finds no project files or instructions.
    let folder = tempfile::tempdir().map_err(disk)?;
    let at = |name| folder.path().join(name);
    std::fs::write(at("in"), prompt).map_err(disk)?;
    c.current_dir(folder.path())
        .stdin(match until {
            Some(_) => Stdio::piped(),
            None => Stdio::from(File::open(at("in")).map_err(disk)?),
        })
        .stdout(Stdio::from(File::create(at("out")).map_err(disk)?))
        .stderr(Stdio::from(File::create(at("err")).map_err(disk)?));
    // With a key in the environment the apps would bill that key instead of using the sign-in.
    for name in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "OPENAI_API_KEY",
        "CODEX_API_KEY",
    ] {
        c.env_remove(name);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    let app = p.app().unwrap_or(p.name());
    let mut child = c
        .spawn()
        .map_err(|e| format!("Could not start {app}: {e}"))?;
    #[cfg(windows)]
    let _job = Job::holding(&child);
    let read = |name| {
        let bytes = std::fs::read(at(name)).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let mut input = child.stdin.take();
    if let Some(input) = &mut input {
        // An app that has already ended is noticed below.
        let _ = input.write_all(prompt.as_bytes());
    }
    let began = Instant::now();
    let status = loop {
        if input.is_some() && until.is_some_and(|done| done(&read("out"))) {
            input = None;
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if began.elapsed() > limit {
            #[cfg(windows)]
            drop(_job);
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "{app} gave no answer in time. Try again or select fewer tracks."
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut said = read("out");
    if said.trim().is_empty() {
        said = read("err");
    }
    Ok((status.success(), said))
}

/// Ends the app and every helper it started, also when the DAW closes first.
#[cfg(windows)]
struct Job(windows::Win32::Foundation::HANDLE);
#[cfg(windows)]
impl Job {
    fn holding(child: &std::process::Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{Foundation::HANDLE, System::JobObjects::*};
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: both handles are open, and `limits` has the size that is passed.
        unsafe {
            let job = Self(CreateJobObjectW(None, None).ok()?);
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as _,
                size_of_val(&limits) as u32,
            )
            .ok()?;
            AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())).ok()?;
            Some(job)
        }
    }
}
#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: this is the only owner of the handle.
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn cmd(line: &str) -> Command {
        let mut c = Command::new("cmd.exe");
        c.args(["/d", "/c", line]);
        c
    }

    #[test]
    fn an_app_gets_the_prompt_reports_failure_and_is_stopped_with_its_helpers() {
        let second = Duration::from_secs(1);
        let (ok, said) = run(
            Provider::Codex,
            cmd("more"),
            "a \"quoted\" & prompt",
            None,
            9 * second,
        )
        .unwrap();
        assert!(ok && said.contains("a \"quoted\" & prompt"));
        let failing = cmd("echo limit reached 1>&2 & exit 3");
        let (ok, said) = run(Provider::Codex, failing, "", None, 9 * second).unwrap();
        assert!(!ok && said.contains("limit reached"));
        let began = Instant::now();
        let slow = cmd("cmd /d /c ping -n 20 127.0.0.1");
        assert!(run(Provider::Claude, slow, "", None, second)
            .unwrap_err()
            .contains("in time"));
        assert!(began.elapsed() < 8 * second);
    }

    #[test]
    fn an_app_that_listens_is_kept_open_until_it_answered() {
        // Reads one line, answers, then waits for the end of its input.
        let listens = cmd("set /p x= & echo 2 & more");
        let limit = Duration::from_secs(9);
        let answered: fn(&str) -> bool = |said| said.contains('2');
        let (ok, said) = run(Provider::Codex, listens, "ask\n", Some(answered), limit).unwrap();
        assert!(ok && answered(&said));
    }

    #[test]
    fn plan_limits_are_read_from_both_apps() {
        let said = "You are using your subscription\n\nCurrent session: 48% used · 3h of 5h\n\
            Current week (all models): 60% used · day 4 of 7\n\nLast 24h: 100% of nothing";
        let found = claude_limits(said);
        assert_eq!(
            found,
            [
                ("This session".into(), 48),
                ("This week (all models)".into(), 60)
            ]
        );
        let said = r#"{"id":1,"result":{}}
{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":5,"windowDurationMins":300},"secondary":{"usedPercent":1,"windowDurationMins":10080}}}}"#;
        assert_eq!(
            codex_limits(said),
            [("These 5 hours".into(), 5), ("This week".into(), 1)]
        );
        assert!(codex_limits(r#"{"id":2,"error":{"message":"no"}}"#).is_empty());
    }

    /// Uses the signed-in accounts: `cargo test real_apps -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_apps_answer() {
        for p in [Provider::Codex, Provider::Claude] {
            check(p).unwrap();
            let params = crate::GoaGen::default().params;
            let job = {
                let mut w = params.store.0.lock();
                w.busy = true;
                crate::ai::Job {
                    id: w.version,
                    settings: w.project.settings.clone(),
                    requests: vec![(p, None)],
                }
            };
            crate::run(&params, crate::ai::Task::Generate(Box::new(job)));
            let w = params.store.0.lock();
            println!("{} | {} notes", w.status, w.project.song.count());
            println!("{}", w.usage[p as usize].describe(p, true));
            assert!(!w.error && !w.busy && !w.usage[p as usize].spent.is_empty());
        }
    }
}
