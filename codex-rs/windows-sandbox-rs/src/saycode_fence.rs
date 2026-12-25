//! SayCode patch (PATCHES.md #11): what a command needs to do real work inside the unelevated Windows fence.
//!
//! - **A temp folder of its own.** The fence opens the folders a command may write by adding a permission to every
//!   file under them. The person's whole `%TEMP%` was one of those folders: that took minutes the first time and left
//!   permission entries on files of other programs. Commands now get `%TEMP%\saycode-fence`.
//! - **Pipes node can use.** See `saycode/fence_pipes.rs`. The library is part of this program, is written into the
//!   engine's home (closed to fenced commands) and is loaded by node through `NODE_OPTIONS`.
//!
//! Neither lets a command write anywhere it could not write before.

use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;

use crate::logging::log_note;
use crate::resolved_permissions::ResolvedWindowsSandboxPermissions;

/// `saycode/fence_pipes.rs`, compiled by build.rs.
const PIPES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/saycode_fence_pipes.dll"));
const TEMP_FOLDER: &str = "saycode-fence";
const NODE_OPTIONS: &str = "NODE_OPTIONS";

pub(crate) fn prepare_env(
    permissions: &ResolvedWindowsSandboxPermissions,
    codex_home: &Path,
    env_map: &mut HashMap<String, String>,
) {
    use_own_temp(permissions, env_map);
    if let Err(error) = let_node_use_pipes(codex_home, env_map) {
        log_note(
            &format!("node cannot start programs in the fence: {error:#}"),
            Some(&codex_home.join(".sandbox")),
        );
    }
}

/// Sends TEMP and TMP to a folder that only fenced commands use, when the policy lets them write temp files at all.
/// If the folder cannot be made it does not exist, so nothing is opened: `%TEMP%` itself never is.
pub(crate) fn use_own_temp(
    permissions: &ResolvedWindowsSandboxPermissions,
    env_map: &mut HashMap<String, String>,
) {
    if !permissions.writes_workload_temp() {
        return;
    }
    for (name, value) in env_map.iter_mut() {
        let temp = PathBuf::from(value.as_str());
        if !(name.eq_ignore_ascii_case("TEMP") || name.eq_ignore_ascii_case("TMP"))
            || !temp.is_absolute()
            || temp.ends_with(TEMP_FOLDER)
        {
            continue;
        }
        let own = temp.join(TEMP_FOLDER);
        let _ = std::fs::create_dir_all(&own);
        *value = own.to_string_lossy().into_owned();
    }
}

fn let_node_use_pipes(codex_home: &Path, env_map: &mut HashMap<String, String>) -> Result<()> {
    let folder = codex_home.join(".sandbox").join("fence");
    std::fs::create_dir_all(&folder)?;
    let name = format!("pipes-{:016x}", fingerprint(PIPES));
    let loader = folder.join(format!("{name}.cjs"));
    write_once(&folder.join(format!("{name}.node")), PIPES)?;
    // A node built for another processor cannot load it and works as before.
    write_once(
        &loader,
        b"'use strict';\ntry { process.dlopen({ exports: {} }, __filename.replace(/cjs$/, 'node')); } catch {}\n",
    )?;

    // node reads a backslash inside quotes as an escape, so the path gets forward slashes.
    let option = format!(
        "--require \"{}\"",
        loader.to_string_lossy().replace('\\', "/")
    );
    let key = env_map
        .keys()
        .find(|key| key.eq_ignore_ascii_case(NODE_OPTIONS))
        .cloned()
        .unwrap_or_else(|| NODE_OPTIONS.to_string());
    let value = env_map.entry(key).or_default();
    if !value.contains(&option) {
        if !value.is_empty() {
            value.push(' ');
        }
        value.push_str(&option);
    }
    Ok(())
}

/// The name carries the content's fingerprint, so a file that is there is the right one. A library in use cannot be
/// replaced, and never has to be.
fn write_once(path: &Path, contents: &[u8]) -> Result<()> {
    if std::fs::metadata(path).is_ok_and(|found| found.len() == contents.len() as u64) {
        return Ok(());
    }
    crate::file_write::write_file_atomically(path, contents)
        .with_context(|| format!("write {}", path.display()))
}

/// FNV-1a. It tells versions apart; it is not a safety check.
pub(crate) fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
#[path = "saycode_fence_tests.rs"]
mod tests;
