//! SayCode (PATCHES.md #32): "Sign in with ChatGPT" for open-source programs. The program registers
//! itself under a name at the first sign-in instead of shipping a client number of its own.

use codex_http_client::validate_endpoint_url;
use serde::Deserialize;
use serde::Serialize;

use crate::GatewayOAuthConfig;
use crate::GatewayOAuthSettings;
use crate::ModelProviderInfo;
use crate::OAuthCredentialsStore;
use crate::WireApi;

pub const CHATGPT_PLAN_PROVIDER_ID: &str = "chatgpt";
const CHATGPT_PLAN_PROVIDER_NAME: &str = "ChatGPT";

/// The first-time entry point of the issuer. It is never a number to keep or to ask tokens with.
pub const FIRST_REGISTRATION_CLIENT_ID: &str = "dynamic_agent_client";

/// How a program without a client number registers itself, and what it checks after the sign-in.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OAuthRegistration {
    /// The name the person sees on the page of the issuer.
    pub name: String,
    /// The issuer whose published keys sign the identity.
    pub issuer: String,
    /// Without this permission the sign-in is no use, so it is refused.
    pub required_scope: String,
}

impl OAuthRegistration {
    /// The page, the tokens and the published keys must belong to the one issuer, or a token could
    /// go to somebody else.
    pub(crate) fn validate(&self, settings: &GatewayOAuthSettings) -> Result<(), String> {
        let issuer = validate_endpoint_url(&self.issuer, "gateway_oauth.registration.issuer")?;
        for (url, name) in [
            (
                &settings.authorization_url,
                "gateway_oauth.authorization_url",
            ),
            (&settings.token_url, "gateway_oauth.token_url"),
        ] {
            if validate_endpoint_url(url, name)?.origin() != issuer.origin() {
                return Err(format!(
                    "{name} must be an address of gateway_oauth.registration.issuer"
                ));
            }
        }
        if self.name.trim().is_empty() || settings.device_authorization_url.is_some() {
            return Err(
                "gateway_oauth.registration requires a name and signs in with a browser only"
                    .into(),
            );
        }
        if !settings.scopes.contains(&self.required_scope) {
            return Err(
                "gateway_oauth.scopes must contain gateway_oauth.registration.required_scope"
                    .into(),
            );
        }
        Ok(())
    }
}

impl ModelProviderInfo {
    /// The person's own ChatGPT plan, used from this computer only.
    /// <https://developers.openai.com/siwc/token-sharing-open-source>
    pub fn create_chatgpt_plan_provider() -> Self {
        Self {
            name: CHATGPT_PLAN_PROVIDER_NAME.into(),
            base_url: Some("https://api.openai.com/v1".into()),
            model_catalog_url: Some("https://api.openai.com/v1/models".into()),
            wire_api: WireApi::Responses,
            requires_openai_auth: false,
            supports_websockets: false,
            gateway_oauth: Some(GatewayOAuthConfig::OAuth(GatewayOAuthSettings {
                authorization_url: "https://auth.openai.com/api/accounts/authorize".into(),
                device_authorization_url: None,
                token_url: "https://auth.openai.com/api/accounts/oauth/token".into(),
                client_id: FIRST_REGISTRATION_CLIENT_ID.into(),
                resource: Some("https://api.openai.com/v1".into()),
                scopes: [
                    "openid",
                    "profile",
                    "email",
                    "offline_access",
                    "resource.invoke",
                    "chatgpt.tokens.use.direct",
                ]
                .map(str::to_owned)
                .to_vec(),
                redirect_port: None,
                credentials_store: OAuthCredentialsStore::Keyring,
                delivery: Default::default(),
                registration: Some(OAuthRegistration {
                    name: "SayCode".into(),
                    issuer: "https://auth.openai.com".into(),
                    required_scope: "chatgpt.tokens.use.direct".into(),
                }),
            })),
            ..Default::default()
        }
    }

    /// How this provider registers the program, when it does.
    pub fn oauth_registration(&self) -> Option<&OAuthRegistration> {
        match self.gateway_oauth.as_ref()? {
            GatewayOAuthConfig::OAuth(settings) => settings.registration.as_ref(),
            GatewayOAuthConfig::Export { .. } => None,
        }
    }
}

#[cfg(test)]
#[path = "saycode_registration_tests.rs"]
mod tests;
