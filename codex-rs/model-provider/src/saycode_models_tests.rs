use super::*;
use pretty_assertions::assert_eq;
use serde_json::json;

fn decode(models: Value) -> Vec<ModelInfo> {
    decode_short_catalog(json!({ "models": models }).to_string().as_bytes()).unwrap()
}

#[test]
fn a_short_list_keeps_its_order_and_gets_the_rest_from_the_engine() {
    let known = bundled_models_response().unwrap().models;
    let first = &known[0];
    let models = decode(json!([
        { "slug": "gpt-new", "display_name": "New", "visibility": "list" },
        { "slug": first.slug, "display_name": "Theirs", "visibility": "hide", "extra": 1 },
        { "display_name": "without a name" },
    ]));
    assert_eq!(
        models
            .iter()
            .map(|model| (
                model.slug.as_str(),
                model.display_name.as_str(),
                model.visibility,
                model.priority
            ))
            .collect::<Vec<_>>(),
        vec![
            ("gpt-new", "New", ModelVisibility::List, 1),
            (first.slug.as_str(), "Theirs", ModelVisibility::Hide, 2),
        ]
    );
    assert_eq!(models[1].context_window, first.context_window);
    assert_eq!(
        models[1].supported_reasoning_levels,
        first.supported_reasoning_levels
    );
    for model in &models {
        assert!(!model.supports_search_tool);
        assert!(!model.use_responses_lite);
        assert_eq!(model.tool_mode, None);
        assert_eq!(model.multi_agent_version, None);
    }
}

#[test]
fn what_the_server_says_wins_and_an_unknown_shape_costs_only_itself() {
    let models = decode(json!([
        { "slug": "gpt-new", "display_name": "New", "visibility": "list", "context_window": 1000 },
        { "slug": "gpt-odd", "display_name": "Odd", "visibility": "list", "context_window": "big" },
        { "slug": "gpt-secret", "display_name": "Secret", "visibility": "of-a-new-kind" },
    ]));
    assert_eq!(models[0].context_window, Some(1000));
    assert_eq!(models[1].display_name, "Odd");
    assert_eq!(models[1].visibility, ModelVisibility::List);
    assert_eq!(models[2].visibility, ModelVisibility::None);
}

#[test]
fn an_answer_that_is_no_list_is_an_error_without_its_words() {
    let error = decode_short_catalog(br#"{"detail":"access-FAKE"}"#).unwrap_err();
    assert!(!error.to_string().contains("access-FAKE"));
}
