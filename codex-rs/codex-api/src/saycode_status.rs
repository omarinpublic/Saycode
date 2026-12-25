//! SayCode patch (PATCHES.md #31): what SayCode is waiting for, as the server tells it while a step has no answer yet.
//!
//! `{"type":"response.in_progress","saycode":{"state":"waiting","seconds":10}}`. It travels on as turn metadata,
//! `{"saycode":{...}}`, because that already reaches the terminal and the clients of the app server. Only the fields
//! below go on. Anything else, or a field that is not as it should be, is as if nothing had been sent.

use crate::common::ResponseEvent;
use codex_protocol::protocol::TurnModerationMetadataEvent;
use serde_json::Value;
use serde_json::json;

const MOST_SECONDS: u64 = 24 * 60 * 60;
const MOST_LINES: u64 = 10_000_000;

/// The field of a number that may be left out: `None` when it is there and wrong.
fn number(status: &Value, name: &str, most: u64) -> Option<Option<u64>> {
    match status.get(name) {
        None => Some(None),
        Some(value) => value.as_u64().filter(|value| *value <= most).map(Some),
    }
}

pub(crate) fn event(status: Option<&Value>) -> Option<ResponseEvent> {
    let status = status?;
    let seconds = number(status, "seconds", MOST_SECONDS)?;
    let lines = number(status, "lines", MOST_LINES)?;
    let clean = match (status.get("state")?.as_str()?, seconds, lines) {
        ("waiting", Some(seconds), _) => json!({"state": "waiting", "seconds": seconds}),
        ("switching", Some(seconds), _) => json!({"state": "switching", "seconds": seconds}),
        ("switching", None, _) => json!({"state": "switching"}),
        ("writing", _, Some(lines)) => json!({"state": "writing", "lines": lines}),
        _ => return None,
    };
    Some(ResponseEvent::TurnModerationMetadata(
        TurnModerationMetadataEvent {
            metadata: json!({"saycode": clean}),
        },
    ))
}

#[cfg(test)]
#[path = "saycode_status_tests.rs"]
mod tests;
