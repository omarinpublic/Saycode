//! SayCode (PATCHES.md #32): the commands for the person's own ChatGPT plan, as a person or the companion runs them.

use std::path::Path;

use anyhow::Result;
use predicates::str::contains;
use pretty_assertions::assert_eq;
use serde_json::json;
use tempfile::TempDir;

fn saycode(home: &Path) -> Result<assert_cmd::Command> {
    let mut command = assert_cmd::Command::new(codex_utils_cargo_bin::cargo_bin("codex")?);
    command
        .env_remove("SAYCODE_AGENT_HOME")
        .env("CODEX_HOME", home);
    Ok(command)
}

#[test]
fn a_sign_in_without_a_person_at_the_terminal_does_nothing() -> Result<()> {
    let home = TempDir::new()?;
    saycode(home.path())?
        .args(["login", "chatgpt"])
        .write_stdin("yes\n")
        .assert()
        .failure()
        .stderr(contains("This needs your yes"));
    assert!(!home.path().join("drivers/chatgpt/agreed.json").exists());
    Ok(())
}

#[test]
fn signing_out_takes_the_yes_back_and_answers_the_companion() -> Result<()> {
    let home = TempDir::new()?;
    let plan = home.path().join("drivers/chatgpt");
    // From the person's terminal, and from the companion that starts it in that home already.
    for started_in in [home.path(), plan.as_path()] {
        std::fs::create_dir_all(&plan)?;
        std::fs::write(plan.join("agreed.json"), r#"{"v":1,"at":5}"#)?;
        let output = saycode(started_in)?
            .args([
                "logout",
                "chatgpt",
                "--json",
                "-c",
                "features.plugins=false",
            ])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&output)?,
            json!({ "connected": false, "revoked": true })
        );
        assert!(!plan.join("agreed.json").exists());
    }
    Ok(())
}

#[test]
fn another_plan_is_not_known() -> Result<()> {
    let home = TempDir::new()?;
    saycode(home.path())?
        .args(["logout", "openai"])
        .assert()
        .failure()
        .stderr(contains("does not know a plan"));
    Ok(())
}
