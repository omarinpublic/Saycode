//! `/powered`, `/usage`, `/day`, `/proof` and `/jobs`: a page of the companion as a list to choose from.
//!
//! The companion writes the words and says what each row does (`saycode screen <page> [words]`, one JSON object). This
//! program only shows them, so the pages can grow without a new build of it.

use std::ffi::OsString;
use std::path::Path;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::Value;

use super::live::one_line;

const MOST_ROWS: usize = 200;
const LONGEST_WAIT: Duration = Duration::from_secs(20);
const MISSING: &str =
    "The SayCode companion is not installed. Reinstall SayCode from getsaywork.com.";
const TOO_LONG: &str = "It took too long to answer.";
const NO_ANSWER: &str = "This version of the SayCode companion does not have this page yet.";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Page {
    pub(crate) title: String,
    pub(crate) note: String,
    pub(crate) rows: Vec<Row>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) name: String,
    pub(crate) text: String,
    /// The one that is chosen now.
    pub(crate) now: bool,
    /// Why it cannot be chosen.
    pub(crate) off: Option<String>,
    /// The words of the page that opens when it is chosen. Without them the row only says something.
    pub(crate) next: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The person wants this page.
    Ask(Vec<String>),
    /// The companion answered the question with this number.
    Show { ask: u64, page: Page },
}

static ASKS: AtomicU64 = AtomicU64::new(0);

/// A number for a new question. Answers to older ones are no longer shown.
pub(crate) fn new_ask() -> u64 {
    ASKS.fetch_add(1, Ordering::Relaxed) + 1
}

pub(crate) fn is_newest(ask: u64) -> bool {
    ASKS.load(Ordering::Relaxed) == ask
}

/// Shown until the companion answers.
pub(crate) fn waiting() -> Page {
    Page {
        title: "One moment".to_string(),
        note: String::new(),
        rows: vec![Row {
            name: "SayCode is getting this page".to_string(),
            ..Default::default()
        }],
    }
}

fn did_not_open(why: String, words: &[String]) -> Page {
    Page {
        title: "This page did not open".to_string(),
        note: why,
        rows: vec![Row {
            name: "Try again".to_string(),
            next: words.to_vec(),
            ..Default::default()
        }],
    }
}

pub(crate) async fn read(words: Vec<String>, project: PathBuf, chat: String) -> Page {
    match answer(&words, &project, &chat).await {
        Ok(page) => page,
        Err(why) => did_not_open(why, &words),
    }
}

async fn answer(words: &[String], project: &Path, chat: &str) -> Result<Page, String> {
    let script = companion().ok_or_else(|| MISSING.to_string())?;
    let node = std::env::var_os("SAYCODE_NODE").unwrap_or_else(|| OsString::from("node"));
    let answered = tokio::process::Command::new(node)
        .arg(script)
        .arg("screen")
        .args(words)
        .current_dir(project)
        .env("SAYCODE_CHAT", chat)
        .env_remove("SAYCODE_HANDED_OFF")
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(LONGEST_WAIT, answered)
        .await
        .map_err(|_| TOO_LONG.to_string())?
        .map_err(|error| {
            format!("Could not start Node.js, which SayCode needs for this: {error}")
        })?;
    parse(&String::from_utf8_lossy(&output.stdout)).ok_or_else(|| NO_ANSWER.to_string())
}

pub(crate) fn parse(text: &str) -> Option<Page> {
    let file: Value = serde_json::from_str(text).ok()?;
    let word = |value: &Value, name: &str| {
        value
            .get(name)
            .and_then(Value::as_str)
            .map(one_line)
            .unwrap_or_default()
    };
    let title = word(&file, "title");
    if title.is_empty() {
        return None;
    }
    let rows = file
        .get("rows")?
        .as_array()?
        .iter()
        .take(MOST_ROWS)
        .map(|row| Row {
            name: word(row, "name"),
            text: word(row, "text"),
            now: row.get("now").and_then(Value::as_bool).unwrap_or(false),
            off: Some(word(row, "off")).filter(|why| !why.is_empty()),
            next: row
                .get("next")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|word| word.as_str().map(str::to_string))
                .collect(),
        })
        .map(|mut row| {
            // A step of a job has no name, only what was done.
            if row.name.is_empty() {
                row.name = std::mem::take(&mut row.text);
            }
            row
        })
        .filter(|row| !row.name.is_empty())
        .collect();
    Some(Page {
        title,
        note: word(&file, "note"),
        rows,
    })
}

/// The companion's `bin/saycode.mjs`. `SAYCODE_COMPANION` names it; otherwise the installer's place under
/// `%LOCALAPPDATA%\SayCode` (or `~/.local/share/SayCode`).
pub fn companion() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("SAYCODE_COMPANION").filter(|value| !value.is_empty()) {
        let path = PathBuf::from(path);
        return path.is_file().then_some(path);
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    let path = base
        .join("SayCode")
        .join("companion")
        .join("node_modules")
        .join("@saywork")
        .join("saycode")
        .join("bin")
        .join("saycode.mjs");
    path.is_file().then_some(path)
}
