//! SayCode patch (PATCHES.md #24): a project's own programs start only after a person's yes for exactly these files.
//!
//! `trust_level = "trusted"` in config.toml is not a yes: older versions wrote it for every folder that was opened. The
//! yes is kept in `projects-allowed.json` beside config.toml, a list of `<project>|<print>`, the same file and format
//! for VS Code, other editors and this program (`saycode-cli/test/fixtures/project-yes.json` says it exactly and has
//! the cases). A project that brings programs, settings or rules of its own without a yes counts as undecided: the
//! terminal asks, `saycode exec` leaves them off until `--trust`, and `AGENTS.md` is read either way.

use super::normalized_project_trust_keys;
use super::project_trust_key;
use sha2::Digest;
use sha2::Sha256;
use std::fs;
use std::io;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;
use toml::Value as TomlValue;
use toml::map::Map;

const LIST: &str = "projects-allowed.json";
const MOST: usize = 200;
const NOT_THERE: [ErrorKind; 2] = [ErrorKind::NotFound, ErrorKind::NotADirectory];
const FILES: [&str; 2] = ["config.toml", "hooks.json"];

/// What a project brings itself, seen from one open folder.
struct Brought {
    project: PathBuf,
    print: String,
    /// Something here could not be read, or is a link to a folder. A yes would not be bound to what stands behind it.
    unread: bool,
}

/// What the yes on file means for the folder being opened.
pub(super) enum Answer {
    /// The project brings nothing of its own.
    NothingToAsk,
    Yes {
        key: String,
        here: Vec<String>,
    },
    /// The saved decisions that do not count, because nobody was asked.
    NotAsked {
        here: Vec<String>,
    },
}

/// The top of a repository, by the same rule as the engine's `discover_project_root`.
fn is_top(dir: &Path) -> bool {
    let git = dir.join(".git");
    if git.is_dir() {
        git.join("HEAD").exists()
    } else {
        git.exists()
    }
}

/// The open folder up to the top of its repository, or only the open folder.
fn places(folder: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for dir in folder.ancestors() {
        all.push(dir.to_path_buf());
        if is_top(dir) {
            return all;
        }
    }
    all.truncate(1);
    all
}

/// The main checkout of a linked worktree. The main checkout has to know the worktree too: otherwise a downloaded
/// folder could name a project the person trusts.
fn main_checkout(top: &Path) -> Option<PathBuf> {
    let dot_git = top.join(".git");
    if !dot_git.is_file() {
        return None;
    }
    let text = fs::read_to_string(&dot_git).ok()?;
    let link = text
        .lines()
        .find_map(|line| line.strip_prefix("gitdir: "))?;
    let git_dir = dunce::canonicalize(top.join(link.trim())).ok()?;
    let back = fs::read_to_string(git_dir.join("gitdir")).ok()?;
    let back = dunce::canonicalize(git_dir.join(back.trim())).ok()?;
    if back != dunce::canonicalize(&dot_git).ok()? {
        return None;
    }
    let worktrees = git_dir.parent()?;
    let git = worktrees.parent()?;
    (worktrees.file_name()? == "worktrees" && git.file_name()? == ".git")
        .then(|| git.parent().map(Path::to_path_buf))?
}

/// How a project is written in the list.
fn flat(path: &Path) -> String {
    let text = dunce::simplified(path).to_string_lossy();
    if cfg!(windows) {
        text.replace('\\', "/").to_lowercase()
    } else if cfg!(target_os = "macos") {
        text.to_lowercase()
    } else {
        text.into_owned()
    }
}

/// One counted file as a line of the print, or nothing when it is not there or blank.
fn line(shown: &str, file: &Path) -> Option<String> {
    let mark = match fs::read(file) {
        Ok(bytes) => {
            if bytes
                .iter()
                .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
            {
                return None;
            }
            format!("{:x}", Sha256::digest(&bytes))
        }
        Err(_) if !file.exists() => return None,
        Err(_) => "?".to_string(),
    };
    Some(format!("{shown}:{mark}\n"))
}

/// Helper roles: every `.toml` under `agents`, at any depth. A linked folder is not followed and counts as unreadable.
fn roles(shown: &str, dir: &Path, lines: &mut Vec<(String, String)>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if NOT_THERE.contains(&error.kind()) => return,
        Err(_) => {
            lines.push((shown.to_string(), format!("{shown}:?\n")));
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let shown = format!("{shown}/{}", entry.file_name().to_string_lossy());
        let linked = entry.file_type().is_ok_and(|kind| kind.is_symlink());
        if path.is_dir() {
            if linked {
                let line = format!("{shown}:?\n");
                lines.push((shown, line));
            } else {
                roles(&shown, &path, lines);
            }
        } else if path.extension().is_some_and(|end| end == "toml") {
            lines.extend(line(&shown, &path).map(|line| (shown, line)));
        }
    }
}

fn brought(folder: &Path) -> Option<Brought> {
    let places = places(folder);
    let top = places.last()?;
    let mut lines = Vec::new();
    for dir in &places {
        let mut own: String = dir
            .strip_prefix(top)
            .ok()?
            .components()
            .map(|part| format!("{}/", part.as_os_str().to_string_lossy()))
            .collect();
        own.push_str(".codex");
        let codex = dir.join(".codex");
        for name in FILES {
            let shown = format!("{own}/{name}");
            lines.extend(line(&shown, &codex.join(name)).map(|line| (shown, line)));
        }
        roles(&format!("{own}/agents"), &codex.join("agents"), &mut lines);
        let rules = codex.join("rules");
        match fs::read_dir(&rules) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.ends_with(".rules") {
                        let shown = format!("{own}/rules/{name}");
                        lines.extend(line(&shown, &entry.path()).map(|line| (shown, line)));
                    }
                }
            }
            Err(error) if NOT_THERE.contains(&error.kind()) => {}
            Err(_) => {
                let shown = format!("{own}/rules");
                let line = format!("{shown}:?\n");
                lines.push((shown, line));
            }
        }
    }
    if lines.is_empty() {
        return None;
    }
    lines.sort();
    let unread = lines.iter().any(|(_, line)| line.ends_with(":?\n"));
    let text: String = lines.into_iter().map(|(_, line)| line).collect();
    Some(Brought {
        project: main_checkout(top).unwrap_or_else(|| top.clone()),
        print: format!("{:x}", Sha256::digest(text.as_bytes())),
        unread,
    })
}

/// Everything that would start here. In a worktree the hooks come from the main checkout, so both count.
fn all_brought(folder: &Path) -> Vec<Brought> {
    let folder = dunce::simplified(folder);
    let mut all: Vec<Brought> = brought(folder).into_iter().collect();
    if let Some(top) = places(folder).last()
        && let Some(main) = main_checkout(top)
        && let Ok(inside) = folder.strip_prefix(top)
    {
        // The folder may be new in the worktree: then its nearest parent in the main checkout counts.
        let same = main.join(inside);
        if let Some(same) = same.ancestors().find(|dir| dir.is_dir()) {
            all.extend(brought(same));
        }
    }
    all
}

/// The list, or `None` when there is no such file. A damaged one is an empty one: no yes.
fn read_list(file: &Path) -> Option<Vec<String>> {
    match fs::read(file) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(_) => Some(Vec::new()),
    }
}

fn is_in(list: &[String], one: &Brought) -> bool {
    if one.unread {
        return false;
    }
    let mut spellings = vec![flat(&one.project)];
    if let Ok(real) = dunce::canonicalize(&one.project) {
        spellings.push(flat(&real));
    }
    spellings
        .iter()
        .any(|project| list.contains(&format!("{project}|{}", one.print)))
}

/// Looks up the person's yes for the folder being opened.
pub(super) fn answer(home: &Path, cwd: &Path) -> Answer {
    // Upstream's own tests know nothing of the list, so without the file a test build follows config.toml. The program
    // people get is a release build: there a missing file is no yes.
    answer_with(home, cwd, /*missing_is_yes*/ cfg!(debug_assertions))
}

fn answer_with(home: &Path, cwd: &Path, missing_is_yes: bool) -> Answer {
    let brought = all_brought(cwd);
    if brought.is_empty() {
        return Answer::NothingToAsk;
    }
    let list = match read_list(&home.join(LIST)) {
        Some(list) => list,
        None if missing_is_yes => return Answer::NothingToAsk,
        None => Vec::new(),
    };
    let mut here: Vec<String> = cwd
        .ancestors()
        .flat_map(normalized_project_trust_keys)
        .collect();
    let mut key = None;
    for one in &brought {
        here.extend(normalized_project_trust_keys(&one.project));
        key.get_or_insert_with(|| project_trust_key(&one.project));
    }
    match key {
        Some(key) if brought.iter().all(|one| is_in(&list, one)) => Answer::Yes { key, here },
        _ => Answer::NotAsked { here },
    }
}

fn same_folder(one: &str, other: &str) -> bool {
    if cfg!(windows) {
        one.eq_ignore_ascii_case(other)
    } else {
        one == other
    }
}

impl Answer {
    /// Takes the unasked "trusted" out of the person's settings in memory. A "no" stays.
    pub(super) fn leave_out_unasked(&self, config: &mut TomlValue) {
        let Self::NotAsked { here } = self else {
            return;
        };
        if let Some(projects) = config.get_mut("projects").and_then(TomlValue::as_table_mut) {
            projects.retain(|key, project| {
                let trusted =
                    project.get("trust_level").and_then(TomlValue::as_str) == Some("trusted");
                !(trusted && here.iter().any(|dir| same_folder(dir, key)))
            });
        }
    }

    /// A yes given in VS Code holds here too, when config.toml says nothing about the project.
    pub(super) fn add_yes(&self, config: &mut TomlValue) {
        let Self::Yes { key, here } = self else {
            return;
        };
        let Some(config) = config.as_table_mut() else {
            return;
        };
        let projects = config
            .entry("projects".to_string())
            .or_insert_with(|| TomlValue::Table(Map::new()));
        if let Some(projects) = projects.as_table_mut()
            && !projects
                .keys()
                .any(|known| here.iter().any(|dir| same_folder(dir, known)))
        {
            let mut project = Map::new();
            project.insert("trust_level".into(), TomlValue::String("trusted".into()));
            projects.insert(key.clone(), TomlValue::Table(project));
        }
    }
}

/// The person said yes to what this folder's project brings now. Only a person's press or `--trust` may call this.
pub fn person_said_yes(home: &Path, cwd: &Path) -> io::Result<()> {
    let brought = all_brought(cwd);
    if brought.is_empty() || brought.iter().any(|one| one.unread) {
        return Ok(());
    }
    let file = home.join(LIST);
    let mut list = read_list(&file).unwrap_or_default();
    for one in brought {
        let entry = format!("{}|{}", flat(&one.project), one.print);
        list.retain(|old| *old != entry);
        list.push(entry);
    }
    let too_many = list.len().saturating_sub(MOST);
    list.drain(..too_many);
    // Whole, then swapped in: a crash leaves the old list, and at worst one more question.
    let temp = file.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, serde_json::to_string(&list)?)?;
    fs::rename(&temp, &file)
}

#[cfg(test)]
#[path = "saycode_trust_tests.rs"]
mod tests;
