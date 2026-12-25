//! `/rewind`: the turns whose changes can be taken back, from the companion's checkpoints
//! (`<project>/.saycode/checkpoints/<turn>/manifest.json`). The files are put back by the companion's own tool, which
//! leaves alone and names every file that changed since.

use std::path::Path;

use serde_json::Value;

use super::live::one_line;

const MOST: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Turn {
    pub(crate) id: String,
    /// What the person asked for in that turn.
    pub(crate) label: String,
    pub(crate) at_ms: u64,
    pub(crate) files: Vec<String>,
}

/// Newest first. Turns of other chats and turns taken back already are left out.
pub(crate) fn turns(project: &Path, thread: &str) -> Vec<Turn> {
    let mut turns: Vec<Turn> =
        std::fs::read_dir(project.join(".saycode").join("checkpoints"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| std::fs::read_to_string(entry.path().join("manifest.json")).ok())
            .filter_map(|text| parse(&text, thread))
            .collect();
    turns.sort_by_key(|turn| std::cmp::Reverse(turn.at_ms));
    turns.truncate(MOST);
    turns
}

pub(crate) fn parse(text: &str, thread: &str) -> Option<Turn> {
    let file: Value = serde_json::from_str(text).ok()?;
    let word = |name: &str| file.get(name).and_then(Value::as_str).unwrap_or_default();
    let undone = file
        .get("undone")
        .is_some_and(|undone| !matches!(undone, Value::Null | Value::Bool(false)));
    let id = word("turn");
    if undone || word("thread") != thread || id.is_empty() {
        return None;
    }
    // The id goes into the message that asks for it, so it may hold nothing but an id.
    if !id
        .chars()
        .all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_')
    {
        return None;
    }
    let files: Vec<String> = file
        .get("files")?
        .as_object()?
        .values()
        .filter_map(|one| Some(one_line(one.get("file")?.as_str()?)))
        .collect();
    if files.is_empty() {
        return None;
    }
    Some(Turn {
        id: id.to_string(),
        label: one_line(word("label")),
        at_ms: file.get("at").and_then(Value::as_u64).unwrap_or(0),
        files,
    })
}

pub(crate) fn describe(turn: &Turn, now_ms: u64) -> String {
    let files = match turn.files.as_slice() {
        [one] => one.clone(),
        more => format!("{} files", more.len()),
    };
    let minutes = now_ms.saturating_sub(turn.at_ms) / 60_000;
    let when = match minutes {
        0 => "just now".to_string(),
        1..60 => format!("{minutes} min ago"),
        60..1_440 => format!("{} h ago", minutes / 60),
        _ => format!("{} days ago", minutes / 1_440),
    };
    format!("{files}, {when}")
}

/// What the person's choice says to the agent.
pub(crate) fn request(turn: &Turn) -> String {
    format!(
        "Go back: put the files as they were before the turn \"{}\" (turn {}). Tell me which files you left alone and why.",
        turn.label.replace('"', "'"),
        turn.id
    )
}
