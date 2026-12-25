/// The current Codex CLI version as embedded at compile time.
pub const CODEX_CLI_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The version people see (PATCHES.md #29). Comparisons with servers keep the engine's.
pub(crate) use codex_login::saycode_version;
