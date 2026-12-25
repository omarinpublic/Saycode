//! SayCode patch (PATCHES.md #12): only the companion's own guard may say that the person agreed to a call.
//!
//! The guard (`lib/guard.mjs`) uses up the person's yes for exactly one command and then answers with the unchanged
//! input plus [`SAID_YES`]. Any other hook that sends the mark has it taken off here.

use codex_protocol::protocol::HookSource;
use serde_json::Value;

use crate::engine::ConfiguredHandler;
use crate::engine::ConfiguredHandlerKind;

/// The key in `updatedInput` that carries the person's yes.
pub const SAID_YES: &str = "saycode_yes";

pub(crate) fn keep_only_from_guard(
    handler: &ConfiguredHandler,
    updated_input: Option<Value>,
) -> Option<Value> {
    let mut input = updated_input?;
    if !is_guard(handler)
        && let Some(fields) = input.as_object_mut()
    {
        fields.remove(SAID_YES);
    }
    Some(input)
}

/// `builtin` in the user's own layer is given to SayCode's companion hooks only, in their exact form (discovery.rs).
pub(crate) fn is_guard(handler: &ConfiguredHandler) -> bool {
    let ConfiguredHandlerKind::Command { command, .. } = &handler.kind else {
        return false;
    };
    handler.builtin
        && handler.source == HookSource::User
        && command
            .replace('\\', "/")
            .ends_with("/@saywork/saycode/lib/guard.mjs\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use codex_protocol::protocol::HookEventName;
    use codex_utils_absolute_path::test_support::PathBufExt;
    use codex_utils_absolute_path::test_support::test_path_buf;
    use pretty_assertions::assert_eq;
    use serde_json::json;

    fn hook(builtin: bool, script: &str) -> ConfiguredHandler {
        hook_started(builtin, "", script)
    }

    fn hook_started(builtin: bool, start: &str, script: &str) -> ConfiguredHandler {
        ConfiguredHandler {
            builtin,
            plugin_trust: None,
            event_name: HookEventName::PreToolUse,
            matcher: None,
            timeout_sec: 5,
            status_message: None,
            additional_context_limit: Default::default(),
            source_path: test_path_buf("/tmp/hooks.json").abs().into(),
            source: HookSource::User,
            display_order: 0,
            kind: ConfiguredHandlerKind::Command {
                command: format!(
                    r#"{start}"/usr/bin/node" "/a/node_modules/@saywork/saycode/lib/{script}""#
                ),
                r#async: false,
                env: std::collections::HashMap::new(),
            },
        }
    }

    #[test]
    fn the_yes_counts_from_the_guard_and_from_no_other_hook() {
        let said = json!({ "command": "echo hi", "saycode_yes": true });
        let plain = json!({ "command": "echo hi" });
        for (handler, expected) in [
            (hook(/*builtin*/ true, "guard.mjs"), &said),
            (hook(/*builtin*/ false, "guard.mjs"), &plain),
            (hook(/*builtin*/ true, "verify.mjs"), &plain),
            // As the companion writes it on Windows, for PowerShell.
            (hook_started(/*builtin*/ true, "& ", "guard.mjs"), &said),
            (hook_started(/*builtin*/ false, "& ", "guard.mjs"), &plain),
        ] {
            assert_eq!(
                keep_only_from_guard(&handler, Some(said.clone())).as_ref(),
                Some(expected)
            );
        }
        assert_eq!(
            keep_only_from_guard(&hook(/*builtin*/ true, "guard.mjs"), None),
            None
        );
    }
}
