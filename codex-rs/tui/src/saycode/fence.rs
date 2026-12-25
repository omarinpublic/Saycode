//! The fence on Windows (PATCHES.md #30). The full one needs an administrator's yes, once per computer.
//! SayCode asks for it once. Where it is not set up, a line at the start says so.

use crate::windows_sandbox::WindowsSandboxConfig;
use codex_app_server_protocol::WindowsSandboxSetupMode;
use codex_utils_approval_presets::ApprovalPreset;
use codex_utils_approval_presets::builtin_approval_presets;
use std::path::Path;

/// The programs that set up and run the full fence. They come with SayCode, beside its own program.
const PROGRAMS: [&str; 2] = [
    "codex-windows-sandbox-setup.exe",
    "codex-command-runner.exe",
];
const ASKED: &str = "fence-asked";
const FULL_TOLD: &str = "fence-full-told";
/// The id of a preset that only sets up the fence and leaves the chat's permissions as they are.
pub(crate) const FENCE_ONLY: &str = "saycode-fence";

pub(crate) const LIGHT: &str = "This computer has only the light fence, which holds commands back less. Type /setup-default-sandbox for the full one: Windows asks an administrator once.";
pub(crate) const LIGHT_ONLY: &str = "This computer has only the light fence, which holds commands back less. The programs for the full one are missing: install SayCode again.";
pub(crate) const FULL_READY: &str =
    "The full fence is set up. Close SayCode and start it again: from then on it holds every command.";
pub(crate) const STAYS_LIGHT: &str = "SayCode keeps the light fence, which holds commands back less. /setup-default-sandbox sets up the full one later.";

pub(crate) const FULL_FIRST: &str = "The full fence is on. Windows prepares it with the first command, which can take half a minute. After that commands start quickly.";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// Full, turned off by the person, or decided by the organization.
    Nothing,
    Ask,
    Say(&'static str),
}

/// What to do at the start. `may_ask` is false while something else has the person's attention.
pub(crate) fn next(
    config: &WindowsSandboxConfig,
    full_access: bool,
    may_ask: bool,
    program: Option<&Path>,
    home: &Path,
) -> Next {
    if full_access || config.mxc_selected {
        return Next::Nothing;
    }
    if config.mode == Some(WindowsSandboxSetupMode::Elevated) {
        let told = home.join(FULL_TOLD);
        if !told.exists() && std::fs::write(told, "").is_ok() {
            return Next::Say(FULL_FIRST);
        }
        return Next::Nothing;
    }
    if config.mode != Some(WindowsSandboxSetupMode::Unelevated)
        || !config.allows(WindowsSandboxSetupMode::Elevated)
    {
        return Next::Nothing;
    }
    if !program.and_then(Path::parent).is_some_and(has_programs) {
        return Next::Say(LIGHT_ONLY);
    }
    // Asked only where the answer can be remembered, or the question would come at every start.
    if may_ask && !home.join(ASKED).exists() && std::fs::write(home.join(ASKED), "").is_ok() {
        return Next::Ask;
    }
    Next::Say(LIGHT)
}

fn has_programs(folder: &Path) -> bool {
    PROGRAMS.iter().all(|name| {
        folder.join(name).is_file() || folder.join("codex-resources").join(name).is_file()
    })
}

pub(crate) fn preset() -> Option<ApprovalPreset> {
    let mut preset = builtin_approval_presets()
        .into_iter()
        .find(|preset| preset.id == "auto")?;
    preset.id = FENCE_ONLY;
    Some(preset)
}

#[cfg(test)]
#[path = "fence_tests.rs"]
mod tests;
