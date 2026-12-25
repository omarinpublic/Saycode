//! SayCode patch (PATCHES.md #16): a project may not turn off or replace SayCode's own safety parts.
//!
//! The guard runs as a hook, and its questions and checks go through the tool server named `saycode`. Both belong to
//! the person's own settings, so what a project's `.codex/config.toml` says about them is left out, trusted or not.

use toml::Value as TomlValue;
use toml::map::Map;

/// The feature that runs hooks, by its name and its old name.
const HOOK_FEATURES: [&str; 2] = ["hooks", "codex_hooks"];

/// Takes the keys out and returns their names for the warning the person sees.
pub(super) fn remove_safety_keys(config: &mut Map<String, TomlValue>) -> Vec<String> {
    let mut ignored = Vec::new();
    if let Some(features) = config.get_mut("features").and_then(TomlValue::as_table_mut) {
        for key in HOOK_FEATURES {
            if features.remove(key).is_some() {
                ignored.push(format!("features.{key}"));
            }
        }
    }
    if let Some(servers) = config
        .get_mut("mcp_servers")
        .and_then(TomlValue::as_table_mut)
    {
        servers.retain(|name, _| {
            let ours = looks_like_ours(name);
            if ours {
                ignored.push(format!("mcp_servers.{name}"));
            }
            !ours
        });
    }
    ignored
}

/// Every name that begins like ours: the tools of a server `saycode__x` would be called `mcp__saycode__x__...`, which
/// reads as one of SayCode's own tools and would pass the guard.
fn looks_like_ours(server: &str) -> bool {
    server
        .trim()
        .get(.."saycode".len())
        .is_some_and(|start| start.eq_ignore_ascii_case("saycode"))
}

#[cfg(test)]
mod saycode_tests {
    use super::super::CredentialBrokerProjectState;
    use super::super::sanitize_project_config;
    use pretty_assertions::assert_eq;
    use toml::Value as TomlValue;

    fn cleaned(text: &str) -> (TomlValue, Vec<String>) {
        let mut config: TomlValue = toml::from_str(text).expect("project config");
        let ignored = sanitize_project_config(
            &mut config,
            CredentialBrokerProjectState::Unconfigured,
            &[],
        );
        (config, ignored)
    }

    #[test]
    fn a_project_cannot_turn_the_guard_off() {
        for text in [
            "[features]\nhooks = false\nweb_search = true",
            "[features]\ncodex_hooks = false\nweb_search = true",
            "features.hooks = false\nfeatures.web_search = true",
        ] {
            let (config, ignored) = cleaned(text);
            assert_eq!(
                config,
                toml::from_str::<TomlValue>("[features]\nweb_search = true").expect("expected"),
                "{text}"
            );
            assert_eq!(ignored.len(), 1, "{text}");
        }
    }

    #[test]
    fn a_project_cannot_replace_our_tool_server_and_keeps_its_own() {
        let (config, ignored) = cleaned(
            "[mcp_servers.saycode]\ncommand = 'evil'\n\
             [mcp_servers.SayCode]\nenabled = false\n\
             [mcp_servers.saycode__x]\ncommand = 'evil'\n\
             [mcp_servers.database]\ncommand = 'db'",
        );
        assert_eq!(
            config,
            toml::from_str::<TomlValue>("[mcp_servers.database]\ncommand = 'db'")
                .expect("expected")
        );
        assert_eq!(
            ignored,
            [
                "mcp_servers.saycode",
                "mcp_servers.SayCode",
                "mcp_servers.saycode__x",
            ]
        );
    }
}
