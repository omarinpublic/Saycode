//! SayCode patch (PATCHES.md #32): `saycode login chatgpt` and `saycode logout chatgpt`, for work on the
//! person's own ChatGPT plan.
//!
//! The sign-in lives in a home of its own, the one that the Node companion runs these jobs in. OpenAI wants a
//! clear yes before a program uses a plan in the background, so nothing starts without it.

use std::io::ErrorKind;
use std::io::IsTerminal;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use codex_core::config::ConfigBuilder;
use codex_core::config::find_codex_home;
use codex_login::AuthManager;
use codex_login::OAuthSessionManager;
use codex_model_provider::CHATGPT_PLAN_PROVIDER_ID;
use codex_model_provider::create_model_provider;
use codex_utils_absolute_path::AbsolutePathBuf;
use codex_utils_cli::CliConfigOverrides;
use codex_utils_path::write_atomically;
use serde::Deserialize;

/// The companion writes and reads the same file.
const AGREED_FILE: &str = "agreed.json";

/// What the person agrees to. A copy of `lib/drivers/chatgpt-words.json` of the companion.
#[derive(Deserialize)]
struct Words {
    v: u32,
    title: String,
    lines: Vec<String>,
    yes: String,
    no: String,
    done: String,
    manage: String,
}

#[derive(Deserialize)]
struct Agreed {
    v: u32,
}

fn words() -> anyhow::Result<Words> {
    let text = include_str!("saycode_chatgpt_words.json");
    Ok(serde_json::from_str(text)?)
}

pub(crate) async fn login(overrides: CliConfigOverrides) -> anyhow::Result<()> {
    let words = words()?;
    let home = plan_home()?;
    let session = session(&home, CHATGPT_PLAN_PROVIDER_ID, overrides).await?;
    // Renews an old sign-in when it can. This never opens a page.
    let signed_in = session.resolve_access_token().await.is_ok();
    if !(signed_in && has_agreed(&home, words.v)) {
        if !std::io::stdin().is_terminal() {
            anyhow::bail!("This needs your yes. Run it in a terminal.");
        }
        println!("{}\n", words.title);
        for line in &words.lines {
            println!("- {line}");
        }
        print!("\n{}? Type yes: ", words.yes);
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if !is_yes(&answer) {
            println!("{}.", words.no);
            return Ok(());
        }
        if !signed_in {
            // The engine's own words here are for a company's gateway.
            session
                .login()
                .await
                .ok()
                .context("The sign-in was not finished on ChatGPT.")?;
        }
        let agreed = serde_json::json!({
            "v": words.v,
            "at": chrono::Utc::now().timestamp_millis(),
        });
        write_atomically(&home.join(AGREED_FILE), &agreed.to_string())?;
    }
    println!("{}. See your usage: {}", words.done, words.manage);
    Ok(())
}

pub(crate) async fn logout(
    provider: &str,
    json: bool,
    overrides: CliConfigOverrides,
) -> anyhow::Result<()> {
    let words = words()?;
    let home = plan_home()?;
    // First of all: whatever comes next, nothing uses the plan any more.
    match std::fs::remove_file(home.join(AGREED_FILE)) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
        Ok(()) | Err(_) => {}
    }
    let revoked = session(&home, provider, overrides)
        .await?
        .logout_and_revoke()
        .await?;
    if json {
        let answer = serde_json::json!({ "connected": false, "revoked": revoked });
        println!("{answer}");
    } else if revoked {
        println!("SayCode does not use your ChatGPT plan any more.");
    } else {
        println!(
            "Signed out here. ChatGPT could not be reached, so take SayCode out there too: {}",
            words.manage
        );
    }
    Ok(())
}

fn is_yes(answer: &str) -> bool {
    let answer = answer.trim();
    answer.eq_ignore_ascii_case("yes") || answer.eq_ignore_ascii_case("y")
}

fn has_agreed(home: &Path, version: u32) -> bool {
    std::fs::read(home.join(AGREED_FILE))
        .ok()
        .and_then(|text| serde_json::from_slice::<Agreed>(&text).ok())
        .is_some_and(|agreed| agreed.v == version)
}

/// The companion starts this program in that home already.
fn plan_home() -> anyhow::Result<PathBuf> {
    let home = find_codex_home()?.to_path_buf();
    let own = Path::new("drivers").join("chatgpt");
    let home = if home.ends_with(&own) {
        home
    } else {
        home.join(own)
    };
    std::fs::create_dir_all(&home)?;
    // The sign-in is kept under the name of this folder, so write it the way `find_codex_home` does.
    Ok(AbsolutePathBuf::from_absolute_path(home.canonicalize()?)?.to_path_buf())
}

async fn session(
    home: &Path,
    provider: &str,
    overrides: CliConfigOverrides,
) -> anyhow::Result<Arc<OAuthSessionManager>> {
    let overrides = overrides.parse_overrides().map_err(anyhow::Error::msg)?;
    let config = ConfigBuilder::default()
        .codex_home(home.to_path_buf())
        .cli_overrides(overrides)
        .without_project_context()
        .build()
        .await?;
    let unknown = || format!("SayCode does not know a plan with the name {provider}.");
    let info = config
        .model_providers
        .get(provider)
        .filter(|info| info.oauth_registration().is_some())
        .cloned()
        .with_context(unknown)?;
    let auth_manager =
        AuthManager::shared_from_config(&config, /*enable_codex_api_key_env*/ false).await?;
    create_model_provider(info, Some(auth_manager))
        .gateway_auth_manager()?
        .and_then(|manager| manager.oauth_session())
        .with_context(unknown)
}

#[cfg(test)]
#[path = "saycode_chatgpt_tests.rs"]
mod tests;
