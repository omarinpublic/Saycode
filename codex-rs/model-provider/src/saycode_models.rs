//! SayCode (PATCHES.md #32): the model list of "Sign in with ChatGPT" documents only a name, a label and
//! whether to show a model. What it does not say comes from the engine's own catalogue.
//! <https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference>

use codex_models_manager::bundled_models_response;
use codex_models_manager::model_info::model_info_from_slug;
use codex_protocol::error::CodexErr;
use codex_protocol::error::Result as CoreResult;
use codex_protocol::openai_models::ModelInfo;
use codex_protocol::openai_models::ModelVisibility;
use serde::Deserialize;
use serde_json::Map;
use serde_json::Value;

#[derive(Deserialize)]
struct ShortCatalog {
    models: Vec<Map<String, Value>>,
}

/// Keeps the order and the visibility of the server.
pub(crate) fn decode_short_catalog(body: &[u8]) -> CoreResult<Vec<ModelInfo>> {
    // The decoder's own error can repeat the answer of the server.
    let catalog: ShortCatalog = serde_json::from_slice(body)
        .map_err(|_| CodexErr::Stream("the model list could not be read".to_string()))?;
    let known = bundled_models_response()?.models;
    Ok(catalog
        .models
        .into_iter()
        .filter_map(|given| {
            let slug = given.get("slug")?.as_str()?;
            let base = known
                .iter()
                .find(|model| model.slug == slug)
                .cloned()
                .map_or_else(|| model_info_from_slug(slug), plain_requests);
            Some(fill(base, given))
        })
        .zip(1..)
        .map(|(model, priority)| ModelInfo {
            priority,
            // This address refuses the search tool.
            supports_search_tool: false,
            ..model
        })
        .collect())
}

/// These belong to ChatGPT's own address. Here they count only when the server names them.
fn plain_requests(model: ModelInfo) -> ModelInfo {
    ModelInfo {
        visibility: ModelVisibility::None,
        use_responses_lite: false,
        supports_reasoning_effort_updates: false,
        supports_experimental_context: false,
        tool_mode: None,
        multi_agent_version: None,
        multi_agent_reasoning_effort: None,
        multi_agent_tools_in_code_mode: None,
        ..model
    }
}

fn fill(base: ModelInfo, given: Map<String, Value>) -> ModelInfo {
    let documented = given
        .iter()
        .filter(|(name, _)| matches!(name.as_str(), "display_name" | "visibility"))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect::<Map<_, _>>();
    // One field of a shape that this engine does not know must not cost the whole list.
    [given, documented]
        .into_iter()
        .find_map(|given| {
            let mut model = serde_json::to_value(&base).ok()?;
            let fields = model.as_object_mut()?;
            fields.extend(given.into_iter().filter(|(_, value)| !value.is_null()));
            serde_json::from_value(model).ok()
        })
        .unwrap_or(base)
}

#[cfg(test)]
#[path = "saycode_models_tests.rs"]
mod tests;
