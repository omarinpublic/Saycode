//! SayCode patch (PATCHES.md #12): a person's yes to one exact call.
//!
//! The companion's guard asks before work outside the project. After the yes it lets the same command through once and
//! marks it. Without this file the command then ran inside the fence all the same, which refused the write the person
//! had just allowed. The yes is kept by chat and call, counts for the exact command that was shown, and is used up by
//! the first run.

use std::collections::HashSet;
use std::sync::LazyLock;
use std::sync::Mutex;
use std::sync::PoisonError;

use codex_hooks::SAID_YES;
use codex_protocol::ThreadId;
use serde_json::Value;

use crate::tools::sandboxing::ExecApprovalRequirement;

/// Calls that got a yes and have not started yet. [`OneCall`] takes an entry out again.
static WAITING: LazyLock<Mutex<HashSet<(ThreadId, String)>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

/// Lives as long as one call. A yes is noted and used inside that time or not at all: nothing left by an earlier call
/// with the same id counts, and a call that was blocked, stopped or cancelled before it started leaves nothing.
pub(crate) struct OneCall(ThreadId, String);

impl OneCall {
    pub(crate) fn new(chat: ThreadId, call_id: &str) -> Self {
        take(chat, call_id);
        Self(chat, call_id.to_string())
    }
}

impl Drop for OneCall {
    fn drop(&mut self) {
        take(self.0, &self.1);
    }
}

fn take(chat: ThreadId, call_id: &str) -> bool {
    WAITING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&(chat, call_id.to_string()))
}

/// Notes the yes when the guard answered for exactly the command that was asked about. True when it did: the call then
/// goes on unchanged. A command that stays open for more typing never counts: nobody has seen what is typed later.
pub(crate) fn note(chat: ThreadId, call_id: &str, asked: &Value, answered: &Value) -> bool {
    if answered.get(SAID_YES) != Some(&Value::Bool(true))
        || asked.get("tty") == Some(&Value::Bool(true))
        || asked.get("command").is_none()
        || asked.get("command") != answered.get("command")
    {
        return false;
    }
    WAITING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert((chat, call_id.to_string()));
    true
}

/// Uses up the yes for this call: no second question, and no fence for this one run. A call our rules forbid stays
/// forbidden.
pub(crate) fn apply(
    chat: ThreadId,
    call_id: &str,
    requirement: ExecApprovalRequirement,
) -> ExecApprovalRequirement {
    let said_yes = take(chat, call_id);
    match requirement {
        ExecApprovalRequirement::Forbidden { .. } => requirement,
        _ if said_yes => ExecApprovalRequirement::Skip {
            bypass_sandbox: true,
            proposed_execpolicy_amendment: None,
        },
        _ => requirement,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn asks() -> ExecApprovalRequirement {
        ExecApprovalRequirement::NeedsApproval {
            reason: None,
            proposed_execpolicy_amendment: None,
        }
    }

    fn free_of_the_fence(requirement: &ExecApprovalRequirement) -> bool {
        matches!(
            requirement,
            ExecApprovalRequirement::Skip {
                bypass_sandbox: true,
                ..
            }
        )
    }

    #[test]
    fn a_yes_opens_the_fence_for_one_run_of_one_call() {
        let chat = ThreadId::new();
        let asked = json!({ "command": "Set-Content D:/other.txt hi" });
        let yes = json!({ "command": "Set-Content D:/other.txt hi", "saycode_yes": true });
        assert!(note(chat, "call-1", &asked, &yes));

        assert!(!free_of_the_fence(&apply(chat, "call-2", asks())));
        assert!(!free_of_the_fence(&apply(
            ThreadId::new(),
            "call-1",
            asks()
        )));
        assert!(free_of_the_fence(&apply(chat, "call-1", asks())));
        assert!(!free_of_the_fence(&apply(chat, "call-1", asks())));
    }

    #[test]
    fn a_yes_does_not_outlive_its_call() {
        let chat = ThreadId::new();
        let asked = json!({ "command": "echo a", "shell": "bash", "tty": false });
        let yes = json!({ "command": "echo a", "saycode_yes": true });

        // The call got its yes and then never started.
        let call = OneCall::new(chat, "reused");
        assert!(note(chat, "reused", &asked, &yes));
        drop(call);
        assert!(!free_of_the_fence(&apply(chat, "reused", asks())));

        // Whatever is left under an id is gone when a call with that id begins.
        assert!(note(chat, "reused", &asked, &yes));
        let _call = OneCall::new(chat, "reused");
        assert!(!free_of_the_fence(&apply(chat, "reused", asks())));
    }

    #[test]
    fn a_command_that_takes_typing_stays_in_the_fence() {
        let chat = ThreadId::new();
        let asked = json!({ "command": "bash", "shell": "bash", "tty": true });
        let yes = json!({ "command": "bash", "saycode_yes": true });
        assert!(!note(chat, "call", &asked, &yes));
        assert!(!free_of_the_fence(&apply(chat, "call", asks())));
    }

    #[test]
    fn another_command_or_no_mark_is_not_a_yes() {
        let chat = ThreadId::new();
        let asked = json!({ "command": "echo a" });
        for answered in [
            json!({ "command": "echo a" }),
            json!({ "command": "echo b", "saycode_yes": true }),
            json!({ "command": "echo a", "saycode_yes": "true" }),
        ] {
            assert!(!note(chat, "call", &asked, &answered));
        }
        assert!(!free_of_the_fence(&apply(chat, "call", asks())));
    }

    #[test]
    fn a_forbidden_command_stays_forbidden() {
        let chat = ThreadId::new();
        let asked = json!({ "command": "echo a" });
        let yes = json!({ "command": "echo a", "saycode_yes": true });
        assert!(note(chat, "call", &asked, &yes));
        assert!(matches!(
            apply(
                chat,
                "call",
                ExecApprovalRequirement::Forbidden {
                    reason: "no".to_string()
                }
            ),
            ExecApprovalRequirement::Forbidden { .. }
        ));
    }
}
