//! The job the companion is running now: `<project>/.saycode/runs/live/<id>.json`, rewritten at every stage.
//!
//! It is read once a second while the working line is on the screen, on a thread of its own, and never at rest.

use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::PoisonError;
use std::time::Duration;
use std::time::Instant;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use serde_json::Value;

const EVERY: Duration = Duration::from_secs(1);
const LARGEST_FILE: u64 = 512 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StageState {
    Done,
    Now,
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stage {
    pub(crate) name: &'static str,
    pub(crate) state: StageState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LiveJob {
    pub(crate) started_ms: u64,
    /// In the companion's words, for example "building 4 parts at once".
    pub(crate) doing: String,
    /// The most credits the job may use, when the person or the plan set it.
    pub(crate) limit: Option<u64>,
    pub(crate) stages: Vec<Stage>,
    /// What the person asked for that has no proof yet.
    pub(crate) open: Vec<String>,
    /// How often SayCode sent the agent back to work by itself.
    pub(crate) followed: usize,
}

struct Shared {
    project: Option<PathBuf>,
    job: Option<LiveJob>,
    read_at: Option<Instant>,
    reading: bool,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    project: None,
    job: None,
    read_at: None,
    reading: false,
});

fn shared() -> MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The folder of the chat on the screen.
pub(crate) fn set_project(project: &Path) {
    let mut shared = shared();
    if shared.project.as_deref() != Some(project) {
        shared.project = Some(project.to_path_buf());
        shared.job = None;
        shared.read_at = None;
    }
}

/// The job that started in this turn, which has been going for `turn`. A file left by a job that was cut off earlier
/// is older than the turn.
pub(crate) fn job_in_turn(turn: Duration) -> Option<LiveJob> {
    let mut shared = shared();
    let project = shared.project.clone()?;
    if !shared.reading && shared.read_at.is_none_or(|at| at.elapsed() >= EVERY) {
        shared.reading = true;
        let started = std::thread::Builder::new()
            .name("saycode-live".to_string())
            .spawn(move || {
                let job = newest(&project);
                let mut shared = self::shared();
                shared.reading = false;
                if shared.project.as_deref() == Some(project.as_path()) {
                    shared.job = job;
                    shared.read_at = Some(Instant::now());
                }
            });
        if started.is_err() {
            shared.reading = false;
            shared.read_at = Some(Instant::now());
        }
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    let turn_started = now.saturating_sub(turn + EVERY).as_millis() as u64;
    shared
        .job
        .clone()
        .filter(|job| job.started_ms >= turn_started)
}

pub(crate) fn newest(project: &Path) -> Option<LiveJob> {
    std::fs::read_dir(project.join(".saycode").join("runs").join("live"))
        .ok()?
        .flatten()
        .filter(|entry| {
            entry.path().extension().is_some_and(|kind| kind == "json")
                && entry
                    .metadata()
                    .is_ok_and(|data| data.is_file() && data.len() <= LARGEST_FILE)
        })
        .filter_map(|entry| parse(&std::fs::read_to_string(entry.path()).ok()?))
        .max_by_key(|job| job.started_ms)
}

pub(crate) fn parse(text: &str) -> Option<LiveJob> {
    let file: Value = serde_json::from_str(text).ok()?;
    let started_ms = file.get("started")?.as_u64()?;
    let runs: Vec<(&str, bool)> = file
        .get("stages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|stage| {
            let ended = stage.get("end").and_then(Value::as_u64).unwrap_or(0) > 0;
            Some((stage.get("name")?.as_str()?, ended))
        })
        .collect();
    let stages = [
        ("look", "Look"),
        ("plan", "Plan"),
        ("build", "Build"),
        ("check", "Check"),
        ("review", "Review"),
        ("fix", "Fix"),
    ]
    .into_iter()
    .filter_map(|(id, name)| {
        let began = runs.iter().any(|(run, _)| *run == id);
        // Fixing is not part of every job, so it is not promised.
        if !began && id == "fix" {
            return None;
        }
        let state = if !began {
            StageState::Later
        } else if runs.iter().any(|(run, ended)| *run == id && !ended) {
            StageState::Now
        } else {
            StageState::Done
        };
        Some(Stage { name, state })
    })
    .collect();
    let list = |name: &str| {
        file.get(name)
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
    };
    let open = list("wishes")
        .iter()
        .filter(|wish| wish.get("state").and_then(Value::as_str) == Some("open"))
        .filter_map(|wish| Some(one_line(wish.get("text")?.as_str()?)))
        .collect();
    let followed = list("follow").len();
    Some(LiveJob {
        started_ms,
        doing: one_line(
            file.get("doing")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        ),
        limit: file
            .get("cost")
            .and_then(|cost| cost.get("limit"))
            .and_then(Value::as_f64)
            .map(|limit| limit.max(0.0).round() as u64),
        stages: if runs.is_empty() { Vec::new() } else { stages },
        open,
        followed,
    })
}

/// Text from a file, for one row: no line ends and no control signs a terminal would obey.
pub(crate) fn one_line(text: &str) -> String {
    text.chars()
        .map(|letter| if letter.is_control() { ' ' } else { letter })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
