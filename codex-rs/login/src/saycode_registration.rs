//! SayCode (PATCHES.md #32): "Sign in with ChatGPT" for open-source programs. The program registers
//! itself by name at the first sign-in, gets a number back, and uses that number from then on.
//! <https://developers.openai.com/siwc/token-sharing-open-source/sign-in>
//!
//! The number, this computer's id and who signed in stay after a sign-out. No token is kept here.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use codex_http_client::HttpClient;
use codex_model_provider_info::FIRST_REGISTRATION_CLIENT_ID;
use codex_model_provider_info::OAuthRegistration;
use codex_utils_path::write_atomically;
use jsonwebtoken::Algorithm;
use jsonwebtoken::DecodingKey;
use jsonwebtoken::Validation;
use jsonwebtoken::jwk::Jwk;
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use uuid::Uuid;

use super::HTTP_TIMEOUT;
use super::OAuthSessionManager;
use super::callback::AuthorizationCallback;
use super::storage;
use super::token::TokenResponse;
use crate::oauth::OAuthError;
use crate::oauth::TokenRejection;
use crate::oauth::generate_state;

const STORE_FILE: &str = "saycode_registrations.json";
const REVOKE_TIMEOUT: Duration = Duration::from_secs(/*secs*/ 5);
/// Waiting time before each try to end the session.
const REVOKE_TRIES: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_millis(/*millis*/ 500),
    Duration::from_secs(/*secs*/ 1),
];

#[derive(Default, Deserialize, Serialize)]
struct Store {
    /// This computer, for the issuer. It says nothing about the computer or the person.
    #[serde(default)]
    host_id: String,
    #[serde(default)]
    clients: BTreeMap<String, Registered>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Registered {
    client_id: String,
    subject: String,
}

/// What the issuer publishes about itself.
#[derive(Deserialize)]
struct Issuer {
    issuer: String,
    jwks_uri: String,
    revocation_endpoint: Option<String>,
}

#[derive(Deserialize)]
struct PublishedKeys {
    keys: Vec<Value>,
}

#[derive(Deserialize)]
struct Identity {
    sub: String,
    nonce: Option<String>,
}

/// One sign-in, from the page to the moment its tokens may be kept.
pub(super) struct Registration<'a> {
    config: &'a OAuthRegistration,
    store_path: PathBuf,
    credential_id: String,
    host_id: String,
    known: Option<Registered>,
    nonce: String,
}

impl<'a> Registration<'a> {
    /// Nothing for a provider that has a client number of its own.
    pub(super) async fn begin(manager: &'a OAuthSessionManager) -> io::Result<Option<Self>> {
        let Some(config) = manager.state.config.registration.as_ref() else {
            return Ok(None);
        };
        let _store_lock = storage::lock_credentials(&manager.state.codex_home).await?;
        let store_path = store_path(&manager.state.codex_home);
        let credential_id = manager.credential_id();
        let mut store = read_store(&store_path)?;
        if store.host_id.is_empty() {
            store.host_id = format!("urn:uuid:{}", Uuid::new_v4());
            write_store(&store_path, &store)?;
        }
        Ok(Some(Self {
            config,
            known: store.clients.remove(&credential_id),
            store_path,
            credential_id,
            host_id: store.host_id,
            nonce: generate_state(),
        }))
    }

    pub(super) fn client_id(&self) -> &str {
        match &self.known {
            Some(known) => &known.client_id,
            None => FIRST_REGISTRATION_CLIENT_ID,
        }
    }

    /// The name goes along only the first time.
    pub(super) fn parameters(&self) -> Vec<(&str, &str)> {
        let mut parameters = vec![
            ("ext_agent_host_id", self.host_id.as_str()),
            ("nonce", self.nonce.as_str()),
        ];
        if self.known.is_none() {
            parameters.push(("agent_name_hint", self.config.name.as_str()));
        }
        parameters
    }

    /// The number to ask the tokens with. A first registration without one is not finished, and a
    /// later sign-in may never swap it.
    pub(super) fn issued_client_id(&self, callback: &AuthorizationCallback) -> io::Result<String> {
        if callback
            .issuer
            .as_ref()
            .is_some_and(|issuer| *issuer != self.config.issuer)
        {
            return Err(refused("the sign-in was answered by another issuer"));
        }
        let issued = callback
            .client_id
            .as_deref()
            .filter(|issued| !issued.is_empty() && *issued != FIRST_REGISTRATION_CLIENT_ID);
        match (&self.known, issued) {
            (Some(known), Some(issued)) if known.client_id != issued => {
                Err(refused("the sign-in came back for another program"))
            }
            (Some(known), _) => Ok(known.client_id.clone()),
            (None, Some(issued)) => Ok(issued.to_owned()),
            (None, None) => Err(refused("the program was not registered")),
        }
    }

    /// The issuer's keys of this moment. Asked for before the store is locked for the exchange.
    pub(super) async fn published_keys(&self, client: &HttpClient) -> io::Result<Vec<Value>> {
        let issuer = published_issuer(client, self.config, HTTP_TIMEOUT).await?;
        let published: PublishedKeys = get_json(client, &issuer.jwks_uri, HTTP_TIMEOUT).await?;
        Ok(published.keys)
    }

    /// When the issuer does not know the number any more, the next sign-in registers again.
    pub(super) fn exchange_failed(&self, error: &OAuthError) -> io::Result<()> {
        match error {
            OAuthError::Rejected(rejection)
                if rejection.detail.error_code() == Some("invalid_client") =>
            {
                self.remember(/*registered*/ None)
            }
            _ => Ok(()),
        }
    }

    /// Tokens may only be kept when the issuer proves who signed in, it is the same person as
    /// before, and this person allowed the use of the plan. Call it with the store locked.
    pub(super) fn accept(
        &self,
        client_id: &str,
        keys: &[Value],
        response: &TokenResponse,
    ) -> io::Result<()> {
        let subject = self.identity(client_id, keys, response.id_token.as_deref())?;
        if self
            .known
            .as_ref()
            .is_some_and(|known| known.subject != subject)
        {
            // One number belongs to one person. Forget it, so the next sign-in registers this one.
            self.remember(/*registered*/ None)?;
            return Err(refused("somebody else signed in"));
        }
        self.remember(Some(Registered {
            client_id: client_id.to_owned(),
            subject,
        }))?;
        if grants(self.config, response.scope.as_deref()) {
            Ok(())
        } else {
            Err(refused("the use of the plan was not allowed"))
        }
    }

    fn identity(
        &self,
        client_id: &str,
        keys: &[Value],
        id_token: Option<&str>,
    ) -> io::Result<String> {
        // Never pass on the library's error: it can hold parts of the token.
        let unproven = || refused("the issuer did not prove who signed in");
        let id_token = id_token.ok_or_else(unproven)?;
        let key_id = jsonwebtoken::decode_header(id_token)
            .ok()
            .and_then(|header| header.kid)
            .ok_or_else(unproven)?;
        let key = keys
            .iter()
            .find(|key| key.get("kid").and_then(Value::as_str) == Some(key_id.as_str()))
            .and_then(|key| serde_json::from_value::<Jwk>(key.clone()).ok())
            .and_then(|key| DecodingKey::from_jwk(&key).ok())
            .ok_or_else(unproven)?;
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[client_id]);
        validation.set_issuer(&[self.config.issuer.as_str()]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        let identity = jsonwebtoken::decode::<Identity>(id_token, &key, &validation)
            .map_err(|_| unproven())?
            .claims;
        if identity.sub.is_empty() || identity.nonce.as_ref() != Some(&self.nonce) {
            return Err(unproven());
        }
        Ok(identity.sub)
    }

    fn remember(&self, registered: Option<Registered>) -> io::Result<()> {
        let mut store = read_store(&self.store_path)?;
        match registered {
            Some(client) => store.clients.insert(self.credential_id.clone(), client),
            None => store.clients.remove(&self.credential_id),
        };
        write_store(&self.store_path, &store)
    }
}

impl OAuthSessionManager {
    /// The number to renew tokens with.
    pub(super) fn registered_client_id(&self) -> io::Result<Option<String>> {
        if self.state.config.registration.is_none() {
            return Ok(Some(self.state.config.client_id.clone()));
        }
        Ok(read_store(&store_path(&self.state.codex_home))?
            .clients
            .remove(&self.credential_id())
            .map(|registered| registered.client_id))
    }

    /// The renewed tokens still carry the permission. An answer that names no scopes keeps them.
    pub(super) fn still_allowed(&self, response: &TokenResponse) -> bool {
        match (&self.state.config.registration, response.scope.as_deref()) {
            (Some(config), Some(scope)) => grants(config, Some(scope)),
            (None, _) | (_, None) => true,
        }
    }

    /// The issuer says that this session is over, and only a new sign-in helps.
    pub(super) fn session_ended(&self, rejection: &TokenRejection) -> bool {
        self.state.config.registration.is_some()
            && rejection.status.is_client_error()
            && matches!(
                rejection.detail.error_code(),
                Some(
                    "invalid_grant"
                        | "invalid_refresh_token"
                        | "token_expired"
                        | "refresh_token_expired"
                        | "refresh_token_invalidated"
                        | "refresh_token_reused"
                )
            )
    }

    /// Ends the session at the issuer and then forgets the tokens, whatever the issuer said.
    /// Returns whether the issuer confirmed that nothing can use this session any more.
    pub async fn logout_and_revoke(&self) -> io::Result<bool> {
        let revoked = {
            // A renewal at the same moment would leave a token that is not ended.
            let _store_lock = storage::lock_credentials(&self.state.codex_home).await?;
            match self.load_token_async().await? {
                None => true,
                Some(token) => match token.refresh_token {
                    Some(refresh_token) => self.revoke(&refresh_token).await,
                    None => false,
                },
            }
        };
        self.logout().await?;
        Ok(revoked)
    }

    async fn revoke(&self, refresh_token: &str) -> bool {
        let Some(config) = self.state.config.registration.as_ref() else {
            return false;
        };
        let Ok(Some(client_id)) = self.registered_client_id() else {
            return false;
        };
        for wait in REVOKE_TRIES {
            tokio::time::sleep(wait).await;
            // Not reached, or it has a problem of its own: try again while the token is here.
            if let Ok(confirmed) = self.try_revoke(config, &client_id, refresh_token).await {
                return confirmed;
            }
        }
        false
    }

    async fn try_revoke(
        &self,
        config: &OAuthRegistration,
        client_id: &str,
        refresh_token: &str,
    ) -> io::Result<bool> {
        let client = &self.state.http_client;
        let Some(endpoint) = published_issuer(client, config, REVOKE_TIMEOUT)
            .await?
            .revocation_endpoint
        else {
            return Ok(false);
        };
        let form = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("token", refresh_token)
            .append_pair("token_type_hint", "refresh_token")
            .append_pair("client_id", client_id)
            .finish();
        let response = client
            .post(&endpoint)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .timeout(REVOKE_TIMEOUT)
            .body(form)
            .send()
            .await
            .map_err(|_| io::Error::other("the issuer was not reached"))?;
        if response.status().is_server_error() {
            return Err(io::Error::other("the issuer could not end the session"));
        }
        Ok(response.status().is_success())
    }
}

fn grants(config: &OAuthRegistration, scope: Option<&str>) -> bool {
    scope.is_some_and(|scope| {
        scope
            .split_ascii_whitespace()
            .any(|granted| granted == config.required_scope)
    })
}

/// Every address must be the issuer's own: tokens and keys go nowhere else.
async fn published_issuer(
    client: &HttpClient,
    config: &OAuthRegistration,
    timeout: Duration,
) -> io::Result<Issuer> {
    let address = format!(
        "{}/.well-known/openid-configuration",
        config.issuer.trim_end_matches('/')
    );
    let issuer: Issuer = get_json(client, &address, timeout).await?;
    let own = |address: &str| {
        let origin = |address: &str| {
            codex_http_client::validate_endpoint_url(address, "issuer")
                .ok()
                .map(|url| url.origin())
        };
        origin(address).is_some_and(|found| Some(found) == origin(&config.issuer))
    };
    if issuer.issuer != config.issuer
        || !own(&issuer.jwks_uri)
        || !issuer.revocation_endpoint.as_deref().is_none_or(own)
    {
        return Err(refused("the issuer does not describe itself"));
    }
    Ok(issuer)
}

async fn get_json<T: DeserializeOwned>(
    client: &HttpClient,
    address: &str,
    timeout: Duration,
) -> io::Result<T> {
    let failed = || io::Error::other("the issuer was not reached");
    let response = client
        .get(address)
        .timeout(timeout)
        .send()
        .await
        .map_err(|_| failed())?;
    if !response.status().is_success() {
        return Err(failed());
    }
    response.json().await.map_err(|_| failed())
}

fn refused(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

fn store_path(codex_home: &Path) -> PathBuf {
    codex_home.join("secrets").join(STORE_FILE)
}

fn read_store(path: &Path) -> io::Result<Store> {
    match std::fs::read(path) {
        // A broken file is no dead end: the program registers again.
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Store::default()),
        Err(error) => Err(error),
    }
}

fn write_store(path: &Path, store: &Store) -> io::Result<()> {
    write_atomically(path, &serde_json::to_string(store)?)
}

#[cfg(test)]
#[path = "saycode_registration_tests.rs"]
mod tests;
