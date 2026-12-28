use super::*;
use pretty_assertions::assert_eq;

fn words(text: &[&str]) -> Vec<OsString> {
    text.iter().map(OsString::from).collect()
}

#[test]
fn saycode_commands_go_to_the_companion_word_for_word() {
    for line in [
        &["approvals"][..],
        &["approvals", "watch"],
        &["deploy", "--site", "bakery", "index.html"],
        &["deploy", "--undo", "--site", "bakery"],
        &["run", "fix the header"],
        &["repeat", "add", "look for old packages", "--every", "7d"],
        &["powered", "key", "openrouter"],
        &["--worktree", "new-header"],
    ] {
        assert_eq!(read(&words(line)), Ours::Run(words(line)));
    }
    assert_eq!(
        read(&words(&["--worktree=new-header"])),
        Ours::Run(words(&["--worktree", "new-header"]))
    );
}

#[test]
fn everything_else_stays_with_the_upstream_command_line() {
    assert_eq!(read(&[]), Ours::No);
    for line in [
        &["fix the header"][..],
        &["resume", "--last"],
        &["exec", "--worktree", "hello"],
        &["--worktree", "exec", "hello"],
        &["please", "deploy"],
    ] {
        assert_eq!(read(&words(line)), Ours::No);
    }
}

#[test]
fn a_copy_needs_a_name_and_nothing_else() {
    for line in [
        &["--worktree"][..],
        &["--worktree="],
        &["--worktree", "--search"],
        &["--worktree", "new-header", "fix it"],
    ] {
        assert!(matches!(read(&words(line)), Ours::Say(_, 2)), "{line:?}");
    }
    assert!(matches!(read(&words(&["app"])), Ours::Say(_, 0)));
    assert_eq!(
        read(&words(&["deploy", "--help"])),
        Ours::Say(HELP, /*exit code*/ 0)
    );
}

#[test]
fn the_chatgpt_lines_show_only_where_the_server_opened_it() {
    let home = tempfile::tempdir().expect("home");
    let put = |name: &str, text: &str| std::fs::write(home.path().join(name), text).expect(name);
    let open = r#"{"brain":{"flags":{"features":{"on":["day","driver.chatgpt"]}}},"etag":"a"}"#;
    let closed = r#"{"brain":{"flags":{"features":{"on":["day"]}}},"etag":"b"}"#;
    assert!(!chatgpt_is_open(home.path(), ""), "nothing kept yet");
    put("brain.json", closed);
    assert!(!chatgpt_is_open(home.path(), ""));
    put("brain.json", "{\"brain\":");
    assert!(!chatgpt_is_open(home.path(), ""), "a write cut short");
    put("brain.json", open);
    assert!(chatgpt_is_open(home.path(), ""));
    // A company has an answer of its own; until it is asked, the general one counts.
    assert!(chatgpt_is_open(home.path(), "bakery"));
    put("brain.bakery.json", closed);
    assert!(!chatgpt_is_open(home.path(), "bakery"));
    assert!(chatgpt_is_open(home.path(), "../bakery"), "no name");
}

#[cfg(unix)]
#[test]
fn a_companion_ended_by_a_signal_reports_it_like_a_shell_does() {
    use std::os::unix::process::ExitStatusExt;

    assert_eq!(exit_code(ExitStatus::from_raw(3 << 8)), 3);
    assert_eq!(exit_code(ExitStatus::from_raw(2)), 130);
}

#[test]
fn saycode_damaged_settings_are_told_from_mistyped_ones() {
    let home = tempfile::tempdir().expect("home");
    let put = |name: &str, text: &str| std::fs::write(home.path().join(name), text).expect(name);
    assert!(!is_damaged(home.path()), "nothing there yet");
    put("config.toml", "model = \"saycode\"\n");
    put("models.json", "{\"models\": []}");
    assert!(!is_damaged(home.path()));
    put("config.toml", "[broken\nx = \n");
    assert!(!is_damaged(home.path()), "the person's own mistake stays");
    for wiped in ["", "\n", "\0\0\0\0"] {
        put("config.toml", wiped);
        assert!(is_damaged(home.path()), "{wiped:?}");
    }
    put("config.toml", "model = \"saycode\"\n");
    put("models.json", "{\"mod");
    assert!(is_damaged(home.path()));
}
