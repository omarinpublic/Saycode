//! SayCode (PATCHES.md #29): the version people see.
//!
//! The engine keeps upstream's number, because servers, models and saved chats compare it. SayCode's own number is
//! in the `version.json` its installer writes. Without that file (a build from source, a test) people see the
//! engine's number, as before.

use std::path::Path;
use std::path::PathBuf;
use std::sync::OnceLock;

const FILE: &str = "version.json";
/// The installer's file has a handful of short fields. Anything bigger is not that file.
const MAX_BYTES: u64 = 64 * 1024;

/// SayCode's version, or the engine's where SayCode was not installed by its installer.
pub fn saycode_version() -> &'static str {
    installed_saycode_version().unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// SayCode's version from its installer. Read once: an update while this program runs does not change what it is.
pub fn installed_saycode_version() -> Option<&'static str> {
    static VERSION: OnceLock<Option<String>> = OnceLock::new();
    VERSION
        .get_or_init(|| {
            let program = std::env::current_exe().ok()?;
            // The command on the PATH can be a link to the installed program.
            version_beside(&program.canonicalize().unwrap_or(program))
        })
        .as_deref()
}

fn version_beside(program: &Path) -> Option<String> {
    let folder = program.parent()?;
    let mut files: Vec<PathBuf> = vec![folder.join(FILE)];
    // `<SayCode>/bin/saycode`, with the file in `<SayCode>`. No other parent is asked: it may belong to someone else.
    if folder.file_name().is_some_and(|name| name == "bin")
        && let Some(root) = folder.parent()
    {
        files.push(root.join(FILE));
    }
    files.iter().find_map(|file| read(file))
}

fn read(file: &Path) -> Option<String> {
    if std::fs::metadata(file).ok()?.len() > MAX_BYTES {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    // Windows PowerShell writes a byte order mark.
    let value: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let version = value.get("version")?.as_str()?;
    // It is printed as it is, so only what a version can be.
    let fine = version.starts_with(|first: char| first.is_ascii_digit())
        && version.len() <= 40
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    fine.then(|| version.to_string())
}

#[cfg(test)]
#[path = "saycode_version_tests.rs"]
mod tests;
