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

#[cfg(unix)]
#[test]
fn a_companion_ended_by_a_signal_reports_it_like_a_shell_does() {
    use std::os::unix::process::ExitStatusExt;

    assert_eq!(exit_code(ExitStatus::from_raw(3 << 8)), 3);
    assert_eq!(exit_code(ExitStatus::from_raw(2)), 130);
}
