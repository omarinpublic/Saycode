//! SayCode patch (PATCHES.md #17): when SayCode's own guard gives no answer, the command does not run.
//!
//! Upstream goes on when a hook crashes, cannot start or runs out of time. That stays so for everyone else's hooks.

use codex_protocol::protocol::HookRunStatus;

use crate::engine::ConfiguredHandler;
use crate::engine::HandlerRunResult;
use crate::engine::output_parser;
use crate::saycode_yes::is_guard;

/// What the agent and the person read.
pub(crate) const COULD_NOT_RUN: &str = "SayCode's safety check could not run. Nothing was done. Try again in a moment. If it keeps happening, restart SayCode or run `saycode update`.";

/// Silence with exit code 0 is the guard's "go on". Everything else it did not say in its own words is no answer.
pub(crate) fn gave_no_answer(
    handler: &ConfiguredHandler,
    status: HookRunStatus,
    result: &HandlerRunResult,
) -> bool {
    is_guard(handler)
        && (status == HookRunStatus::Failed
            || (status == HookRunStatus::Completed
                && !result.stdout.trim().is_empty()
                && output_parser::parse_pre_tool_use(&result.stdout).is_none()))
}
