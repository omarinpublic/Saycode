//! SayCode patch (PATCHES.md #5 and #10): commands that the Node companion (`@saywork/saycode`) carries out.
//!
//! The companion signs in to Saywork, keeps the sign-in in the OS credential store and holds the approvals, the
//! releases and the project copies. This program hands it the terminal, waits, and ends with its exit code.

use std::ffi::OsStr;
use std::ffi::OsString;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::time::Duration;

/// Shown under the upstream command list by `saycode --help`.
pub(crate) const HELP: &str = "SayCode commands:
  approvals [watch]        Answer yes or no to what SayCode is waiting for (watch keeps listening)
  deploy --site <site>     Check this project, ask for your yes and put it live (--undo takes it back)
  cloud <job>              Run a job on Saywork's computers, and bring the result back
  run <job>                Do one job in this window: checked and sent on until it is done
  repeat add <job>         Save a job that comes back (--every 7d); repeat alone shows what is ready
  powered [name]           What does the AI work: SayCode 1 Beta, your own plan or your own key
  status, usage            Your Saywork account and what is left of your plan
  update                   Update SayCode now (it also updates itself)
  --worktree <name>        Open the chat in its own copy of this project, on its own branch";

/// Shown under them where Saywork has opened work on a ChatGPT plan (PATCHES.md #32).
const CHATGPT_HELP: &str = "
  login chatgpt            Use your ChatGPT plan in SayCode
  logout chatgpt           Stop using it";

/// The largest answer of the server that the companion reads.
const MOST_BRAIN: u64 = 2_000_000;

const COMMANDS: [&str; 9] = [
    "approvals",
    "deploy",
    "cloud",
    "run",
    "repeat",
    "powered",
    "status",
    "usage",
    "update",
];
const MISSING: &str =
    "The SayCode companion is not installed. Reinstall SayCode from getsaywork.com.";

const MEND_TIME: Duration = Duration::from_secs(30);

#[derive(Debug, PartialEq, Eq)]
enum Ours {
    /// Not ours: the upstream command line reads it.
    No,
    /// Run by the companion with exactly these words.
    Run(Vec<OsString>),
    /// Answered here, with an exit code.
    Say(&'static str, i32),
}

/// `args` are the words after the program name.
fn read(args: &[OsString]) -> Ours {
    let Some(first) = args.first() else {
        return Ours::No;
    };
    if COMMANDS.iter().any(|command| first == command) {
        let wants_help = |arg: &OsString| arg == "--help" || arg == "-h";
        return if args[1..].iter().any(wants_help) {
            Ours::Say(HELP, 0)
        } else {
            Ours::Run(args.to_vec())
        };
    }

    // Upstream's `app` downloads and opens upstream's own program.
    if first == "app" {
        return Ours::Say("The Saywork app is at https://getsaywork.com", 0);
    }

    // Upstream's own `--worktree` takes no name. `saycode --worktree exec ...` and `fork` stay upstream's.
    let (name, rest) = if first == "--worktree" {
        match args.get(1) {
            Some(next) if next == "exec" || next == "e" || next == "fork" => return Ours::No,
            Some(next) if !next.to_string_lossy().starts_with('-') => (next.clone(), &args[2..]),
            _ => (OsString::new(), &args[1..]),
        }
    } else if let Some(name) = first
        .to_str()
        .and_then(|text| text.strip_prefix("--worktree="))
    {
        (OsString::from(name), &args[1..])
    } else {
        return Ours::No;
    };
    if name.is_empty() {
        return Ours::Say(
            "Give the copy a name, for example: saycode --worktree new-header",
            2,
        );
    }
    if !rest.is_empty() {
        return Ours::Say(
            "Use --worktree with the name only, and type the job in the chat that opens.",
            2,
        );
    }
    Ours::Run(vec![OsString::from("--worktree"), name])
}

/// The command list as it is on this computer.
pub(crate) fn help() -> String {
    let env = |name: &str| std::env::var(name).unwrap_or_default();
    let off = matches!(
        env("SAYCODE_SERVER_SETTINGS").to_lowercase().as_str(),
        "off" | "0" | "false" | "no"
    );
    let open = !off
        && codex_core::config::find_codex_home()
            .is_ok_and(|home| chatgpt_is_open(home.as_path(), &env("SAYCODE_WORKSPACE")));
    if open {
        format!("{HELP}{CHATGPT_HELP}")
    } else {
        HELP.to_string()
    }
}

/// What the companion keeps of the server's last answer says so (`featureOn` in its `lib/brain.mjs`).
fn chatgpt_is_open(home: &Path, workspace: &str) -> bool {
    let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '_' || letter == '-';
    let mut file = home.join(format!("brain.{workspace}.json"));
    if workspace.is_empty()
        || workspace.len() > 80
        || !workspace.chars().all(plain)
        || !file.exists()
    {
        file = home.join("brain.json");
    }
    if !std::fs::metadata(&file).is_ok_and(|about| about.len() <= MOST_BRAIN) {
        return false;
    }
    std::fs::read(&file)
        .ok()
        .and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok())
        .and_then(|kept| {
            let on = kept.pointer("/brain/flags/features/on")?.as_array()?;
            Some(on.iter().any(|name| name == "driver.chatgpt"))
        })
        .unwrap_or(false)
}

/// Runs a SayCode command and ends the program, or returns when the words are not ours.
pub(crate) async fn run_if_ours(args: impl IntoIterator<Item = OsString>) {
    let args: Vec<OsString> = args.into_iter().skip(1).collect();
    match read(&args) {
        Ours::No => mend_home().await,
        Ours::Say(text, code) => {
            if text == HELP {
                println!("{}", help());
            } else if code == 0 {
                println!("{text}");
            } else {
                eprintln!("{text}");
            }
            std::process::exit(code);
        }
        Ours::Run(words) => run(words).await,
    }
}

/// Settings a power cut left empty, zeroed or cut in half would stop this program before the companion runs. The
/// companion puts its last good copy back. Settings that are only mistyped are the person's own and stay.
async fn mend_home() {
    let damaged =
        codex_core::config::find_codex_home().is_ok_and(|home| is_damaged(home.as_path()));
    let Some(script) = damaged.then(find).flatten() else {
        return;
    };
    let node = std::env::var_os("SAYCODE_NODE").unwrap_or_else(|| OsString::from("node"));
    let mended = tokio::process::Command::new(node)
        .arg(script)
        .arg("engine-setup")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    // Standard error, so the answer of `exec --json` stays clean.
    if let Ok(Ok(output)) = tokio::time::timeout(MEND_TIME, mended).await {
        eprint!("{}", String::from_utf8_lossy(&output.stdout));
    }
}

fn is_damaged(home: &Path) -> bool {
    let config = std::fs::read(home.join("config.toml")).is_ok_and(|text| {
        text.iter()
            .all(|byte| *byte == 0 || byte.is_ascii_whitespace())
    });
    let models = std::fs::read(home.join("models.json"))
        .is_ok_and(|text| serde_json::from_slice::<serde_json::Value>(&text).is_err());
    config || models
}

/// The companion's `bin/saycode.mjs`.
pub(crate) fn find() -> Option<PathBuf> {
    codex_tui::saycode_companion()
}

/// Hands this terminal to the companion and ends with its exit code.
pub(crate) async fn run<I, S>(words: I) -> !
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let Some(script) = find() else {
        eprintln!("{MISSING}");
        std::process::exit(1);
    };
    let node = std::env::var_os("SAYCODE_NODE").unwrap_or_else(|| OsString::from("node"));
    let mut command = tokio::process::Command::new(node);
    command
        .arg(script)
        .args(words)
        // A chat opened in a copy must reach this program again, not the old chat inside the companion.
        .env_remove("SAYCODE_HANDED_OFF");
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            eprintln!("Could not start Node.js, which SayCode needs for this: {error}");
            std::process::exit(1);
        }
    };
    // Ctrl+C reaches both programs. The companion answers it and tidies the terminal; this one only waits, so the
    // prompt does not come back while the companion still writes.
    let mut listening = true;
    let status = loop {
        tokio::select! {
            biased;
            pressed = tokio::signal::ctrl_c(), if listening => listening = pressed.is_ok(),
            status = child.wait() => break status,
        }
    };
    match status {
        Ok(status) => std::process::exit(exit_code(status)),
        Err(error) => {
            eprintln!("SayCode's companion stopped: {error}");
            std::process::exit(1);
        }
    }
}

fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return 128 + signal;
    }
    status.code().unwrap_or(1)
}

#[cfg(test)]
#[path = "saycode_companion_tests.rs"]
mod tests;
