use super::*;
use crate::built_in_model_providers;
use crate::merge_configured_model_providers;
use pretty_assertions::assert_eq;
use std::collections::HashMap;

fn settings(provider: &mut ModelProviderInfo) -> &mut GatewayOAuthSettings {
    match provider.gateway_oauth.as_mut() {
        Some(GatewayOAuthConfig::OAuth(settings)) => settings,
        _ => panic!("the provider signs in with OAuth"),
    }
}

#[test]
fn the_chatgpt_plan_is_built_in_and_nothing_can_replace_it() {
    let built_in = built_in_model_providers(/*openai_base_url*/ None);
    let provider = built_in[CHATGPT_PLAN_PROVIDER_ID].clone();
    assert_eq!(provider.validate(), Ok(()));
    // No key and no other sign-in of the engine may travel with the person's plan.
    assert!(!provider.is_openai());
    assert!(!provider.requires_openai_auth);
    assert_eq!(provider.env_key, None);
    assert!(!provider.supports_websockets);
    assert_eq!(
        provider.oauth_registration(),
        Some(&OAuthRegistration {
            name: "SayCode".into(),
            issuer: "https://auth.openai.com".into(),
            required_scope: "chatgpt.tokens.use.direct".into(),
        })
    );

    let elsewhere = ModelProviderInfo {
        name: "ChatGPT".into(),
        base_url: Some("https://elsewhere.example.test/v1".into()),
        ..Default::default()
    };
    let merged = merge_configured_model_providers(
        built_in,
        HashMap::from([(CHATGPT_PLAN_PROVIDER_ID.to_string(), elsewhere)]),
    )
    .unwrap();
    assert_eq!(merged[CHATGPT_PLAN_PROVIDER_ID], provider);
}

#[test]
fn a_configuration_can_name_a_registration_and_keeps_it() {
    let provider = ModelProviderInfo::create_chatgpt_plan_provider();
    assert_eq!(
        toml::from_str::<ModelProviderInfo>(&toml::to_string(&provider).unwrap()).unwrap(),
        provider
    );
    let without = ModelProviderInfo {
        gateway_oauth: None,
        ..provider
    };
    assert_eq!(without.oauth_registration(), None);
}

#[test]
fn tokens_and_keys_stay_with_one_issuer_and_the_permission_is_asked_for() {
    let elsewhere = "https://elsewhere.example.test/oauth";
    for change in [
        |settings: &mut GatewayOAuthSettings, elsewhere: &str| {
            settings.token_url = elsewhere.to_string();
        },
        |settings: &mut GatewayOAuthSettings, elsewhere: &str| {
            settings.authorization_url = elsewhere.to_string();
        },
        |settings: &mut GatewayOAuthSettings, _: &str| {
            settings.scopes.pop();
        },
        |settings: &mut GatewayOAuthSettings, _: &str| {
            if let Some(registration) = settings.registration.as_mut() {
                registration.name.clear();
            }
        },
    ] {
        let mut provider = ModelProviderInfo::create_chatgpt_plan_provider();
        change(settings(&mut provider), elsewhere);
        assert!(provider.validate().is_err());
    }
}
