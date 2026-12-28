//! A pretend issuer that signs identities, and a person who says yes on its page.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use codex_keyring_store::tests::MockKeyringStore;
use codex_model_provider_info::OAuthCredentialsStore;
use codex_model_provider_info::OAuthRegistration;
use pretty_assertions::assert_eq;
use pretty_assertions::assert_ne;
use serde_json::json;
use tempfile::TempDir;
use wiremock::Mock;
use wiremock::MockServer;
use wiremock::ResponseTemplate;
use wiremock::matchers::method;
use wiremock::matchers::path;

use crate::OAuthSessionConfig;
use crate::OAuthSessionManager;
use crate::OAuthSessionStatus;
use crate::test_support::transport_default_auth_route_config;

const PLAN: &str = "chatgpt.tokens.use.direct";
const MODULUS: &str = "tjHtKQF_UYvQPiBA7uXiIdKP8_OErabrX6Udn5csTpURAopQ1frvjOpJMPJbhyTOtyYVNI5jL8TgiVwjaHLMuaBHfiCsJC3m5wDUdz9HCcJp6MQCkQgIH679eIZoT7MyQxNk7DoHIrVFUr3LzfWwRQyVYY51vMPeySWvBCePH6zu69qsLDUo3-jXJETYpNn0iiPB7D0lu_ev0zEAn4jFmIAwKSBBFaOLJysJ6LM84kJ7TXX0OxsX-veMCKYkBNgFM9Sh4DjUjgHoBSD9TJWbWoHX-_iktV5H1qtzwSP4fwiyFoq_ql6MRM7ftRHD9FBAQBnY-DuQJdzhpdeDs28fJw";
const OTHER_MODULUS: &str = "9HdCF3K8l-bAdRx2dlrAbn72juYSqpNrpCi4kO6_-0C4Mv8jZ4tv38pEY4_BvajIwPVOWQGkWOX34Xge2e3GkGSLxMWf_3ixWiX28QS82u0JQeux1RC-loZf4O21SFZtWb4GjxL_yak6R7waqZfZzGuRDmYxaJK1TN-VQ-2x4kBAQ4HrosIcPxRVWVHzDbcrqJ1_Jv7kAaORQPyfBo-O32dS1tTHME3F_muV5EZIU8z3B9YaMMmjHPqixBBowD00JlCKeFhiS3drUVWjiyP8yp8A6nsaXWQXZitte8qeQigrV2QhGqrKj-2yhzl-tPswRgLt4KvukD0M5UvfO7ZFsQ";
/// Made for this test only. It opens nothing.
const TEST_KEY_PEM: &[u8] = br#"-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC2Me0pAX9Ri9A+
IEDu5eIh0o/z84StputfpR2flyxOlRECilDV+u+M6kkw8luHJM63JhU0jmMvxOCJ
XCNocsy5oEd+IKwkLebnANR3P0cJwmnoxAKRCAgfrv14hmhPszJDE2TsOgcitUVS
vcvN9bBFDJVhjnW8w97JJa8EJ48frO7r2qwsNSjf6NckRNik2fSKI8HsPSW796/T
MQCfiMWYgDApIEEVo4snKwnoszziQntNdfQ7Gxf694wIpiQE2AUz1KHgONSOAegF
IP1MlZtagdf7+KS1XkfWq3PBI/h/CLIWir+qXoxEzt+1EcP0UEBAGdj4O5Al3OGl
14Ozbx8nAgMBAAECggEABHCRA+fKb3VFvM3SZz/o08Qqx9oOSKEBqVH/t8zaQov1
Xyd5ss0rmzZ2VCADxPZLp0DhUWeK2TYl9pLtNfVeMcPLGjK3nyYTM1vc0Y8ULxOy
uv5Txa75a7Q67v3vesm2FtZZJjx/wgPCzbJcTgeHpRcaaMcs7U2klyg47JP+M9pb
VCnGPog3KJ02KI3WoeVJs7t/s75uWEy+vvqvH7vTjxXBew/Ah8hPfQkdta3kcFFl
oK5t3+RgQg227aNqAuZaIsXDxhjmiTchFGnNTUg+hvqFyarEVy0k9x6vjv7hzkK5
hq2bJcdVzqOO7ZX++Nu+flBjxqXZa1WHGSXyRErRqQKBgQD3u0uw6xIJY+cwMv0q
1fi3USfFswdzjz7sE81MgiukhHgNiaiAki0zBPO+l08wAeeo9dYW2iTWYMEgqM8v
B3pdwGw2kB5neSIL2WTTKTIrtxCWl+nozJckPmBtzRe75UcQhdLwBEzF0xStYXaU
sEn/QzMDU06fwH+DdZSVhBD0ywKBgQC8RqnYvZ32eYrn5txocMvSx56e47+KTZGk
2pJVoXWbuO48demhfWV4I2bItK5AI4wK6nNfVL0qSjob+BIA9kEdaXw1eVpI1cUK
5EKKyTZDCgbaco5VAWLtsQkH7ZCtRN9SJuYBcMWy5Eic50FTrWMr+q0cpr+5OSFY
oUQlc1JPlQKBgQCNQX3KVm+FbTKw+BIFb9aO6LaN8yRnjyFoyW3Bl2O9Pk+aIIk1
LqSZN9SoM2zSyfNHE05M33wrxSW6MqdYgKIUfRj3D7xWceqo6P+lrBLQfGT4CY01
0hrIbszbLxu+ZuDbmgMKGtmP32kl57IO3GqFI9MdrU3ip4fN9KiRjKmCewKBgDFg
CrznhVyVJWOJvLW7FwjxBt0+dwXrL83e8E96p2AuUHQUrC+ItiqahiMOl0AE0n4u
XBFdJLrJepHJLdeIvSzcdBGGALJnNWSU1gqVmCBeqctyDXenhG03Z1nn6HA4RqTB
xMIN9BrlGVHkp9Is/3wSIoIIDPGjVOZsbHWx1509AoGARphk8ic8FnMCF7IMK6yf
qA0zPzkJurBudLJKIA1VqIkWU3yLLaeKbBOJkRGFTJUO5DrLXWmqyUrf780RKmZx
B/srRJQAfE0p80yTkWkaoMLs/AImzbgn7HLZHdIijOxcgfCsETTLeFIRWK0UPXPu
0t3nDSkeiv4voizvHDN1lvY=
-----END PRIVATE KEY-----
"#;

type Query = HashMap<String, String>;

/// What the issuer answers in one sign-in.
#[derive(Clone)]
struct Answer {
    /// The number in the callback.
    client_id: Option<&'static str>,
    /// Who says to answer, in the callback.
    answers: Option<&'static str>,
    /// The number that the identity is made for.
    audience: &'static str,
    subject: &'static str,
    scope: &'static str,
    nonce: Option<&'static str>,
    issuer: Option<&'static str>,
    expires_in: i64,
}

impl Default for Answer {
    fn default() -> Self {
        Self {
            client_id: Some("oaiapp_one"),
            answers: None,
            audience: "oaiapp_one",
            subject: "user_one",
            scope: "openid offline_access chatgpt.tokens.use.direct",
            nonce: None,
            issuer: None,
            expires_in: 3600,
        }
    }
}

struct Pretend {
    server: MockServer,
    home: TempDir,
}

impl Pretend {
    async fn start(modulus: &str) -> Self {
        let server = MockServer::start().await;
        let site = server.uri();
        Mock::given(method("GET"))
            .and(path("/.well-known/openid-configuration"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "issuer": site,
                "jwks_uri": format!("{site}/.well-known/jwks.json"),
                "revocation_endpoint": format!("{site}/revoke"),
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/.well-known/jwks.json"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "keys": [
                    { "kid": "of-another-kind", "kty": "new", "alg": "unknown" },
                    {
                        "kid": "test-key", "kty": "RSA", "use": "sig", "alg": "RS256",
                        "n": modulus, "e": "AQAB",
                    },
                ],
            })))
            .mount(&server)
            .await;
        Self {
            server,
            home: tempfile::tempdir().unwrap(),
        }
    }

    fn manager(&self) -> OAuthSessionManager {
        let site = self.server.uri();
        let config = OAuthSessionConfig {
            authorization_url: format!("{site}/authorize"),
            device_authorization_url: None,
            token_url: format!("{site}/token"),
            client_id: "dynamic_agent_client".to_string(),
            resource: Some("https://api.example.test/v1".to_string()),
            scopes: vec!["openid".to_string(), PLAN.to_string()],
            redirect_port: None,
            credentials_store: OAuthCredentialsStore::File,
            registration: Some(OAuthRegistration {
                name: "SayCode".to_string(),
                issuer: site,
                required_scope: PLAN.to_string(),
            }),
        };
        OAuthSessionManager::new(
            config,
            self.home.path().to_path_buf(),
            transport_default_auth_route_config().http_client_factory(),
            Arc::new(MockKeyringStore::default()),
        )
        .unwrap()
    }

    fn identity(&self, answer: &Answer, nonce: &str) -> String {
        let site = self.server.uri();
        let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256);
        header.kid = Some("test-key".to_string());
        let claims = json!({
            "iss": answer.issuer.unwrap_or(&site),
            "aud": answer.audience,
            "sub": answer.subject,
            "nonce": answer.nonce.unwrap_or(nonce),
            "exp": Utc::now().timestamp() + answer.expires_in,
        });
        let key = jsonwebtoken::EncodingKey::from_rsa_pem(TEST_KEY_PEM).unwrap();
        jsonwebtoken::encode(&header, &claims, &key).unwrap()
    }

    /// Returns what the page was asked, and how the sign-in ended.
    async fn sign_in(
        &self,
        manager: &OAuthSessionManager,
        answer: Answer,
    ) -> (Query, std::io::Result<()>) {
        let (page_tx, page_rx) = tokio::sync::oneshot::channel();
        let login = manager.login_with_browser(std::future::pending(), |url| {
            let _ = page_tx.send(url.clone());
        });
        let person = async {
            let page: url::Url = page_rx.await.unwrap();
            let asked: Query = page.query_pairs().into_owned().collect();
            let tokens = json!({
                "access_token": "access-FAKE",
                "refresh_token": "refresh-FAKE",
                "id_token": self.identity(&answer, &asked["nonce"]),
                "token_type": "Bearer",
                "expires_in": 3600,
                "scope": answer.scope,
            });
            let token_endpoint = Mock::given(method("POST"))
                .and(path("/token"))
                .respond_with(ResponseTemplate::new(200).set_body_json(tokens))
                .mount_as_scoped(&self.server)
                .await;
            let mut back = url::Url::parse(&asked["redirect_uri"]).unwrap();
            back.query_pairs_mut()
                .append_pair("code", "code-FAKE")
                .append_pair("state", &asked["state"]);
            for (name, value) in [("client_id", answer.client_id), ("iss", answer.answers)] {
                if let Some(value) = value {
                    back.query_pairs_mut().append_pair(name, value);
                }
            }
            let _ = crate::auth::default_client::create_client_without_request_logging()
                .get(back)
                .send()
                .await;
            (asked, token_endpoint)
        };
        let (result, (asked, _token_endpoint)) = tokio::join!(login, person);
        (asked, result)
    }

    /// The forms that were sent to one address.
    async fn sent(&self, to: &str) -> Vec<Query> {
        let requests = self.server.received_requests().await.unwrap();
        requests
            .iter()
            .filter(|request| request.url.path() == to)
            .map(|request| {
                url::form_urlencoded::parse(&request.body)
                    .into_owned()
                    .collect()
            })
            .collect()
    }
}

#[tokio::test]
async fn saycode_registers_by_name_once_and_keeps_its_number_after_a_sign_out() {
    let pretend = Pretend::start(MODULUS).await;
    let manager = pretend.manager();
    let (first, result) = pretend.sign_in(&manager, Answer::default()).await;
    result.unwrap();
    assert_eq!(first["client_id"], "dynamic_agent_client");
    assert_eq!(first["agent_name_hint"], "SayCode");
    assert!(first["ext_agent_host_id"].starts_with("urn:uuid:"));
    assert!(first["redirect_uri"].starts_with("http://127.0.0.1:"));
    assert!(first["redirect_uri"].ends_with("/auth/callback"));
    assert_eq!(
        manager.status().await.unwrap(),
        OAuthSessionStatus::Succeeded
    );
    let access_token = manager.resolve_access_token().await.unwrap();
    assert_eq!(access_token, "access-FAKE");
    let kept = pretend
        .home
        .path()
        .join("secrets/saycode_registrations.json");
    assert!(!std::fs::read_to_string(kept).unwrap().contains("FAKE"));

    Mock::given(method("POST"))
        .and(path("/revoke"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&pretend.server)
        .await;
    assert!(manager.logout_and_revoke().await.unwrap());
    let ended = [
        ("token", "refresh-FAKE"),
        ("token_type_hint", "refresh_token"),
        ("client_id", "oaiapp_one"),
    ]
    .map(|(name, value)| (name.to_string(), value.to_string()));
    assert_eq!(pretend.sent("/revoke").await, vec![Query::from(ended)]);

    // A later sign-in may leave the number out.
    let again = Answer {
        client_id: None,
        ..Default::default()
    };
    let (second, result) = pretend.sign_in(&pretend.manager(), again).await;
    result.unwrap();
    assert_eq!(second["client_id"], "oaiapp_one");
    assert_eq!(second["ext_agent_host_id"], first["ext_agent_host_id"]);
    assert_eq!(second.get("agent_name_hint"), None);
    assert_ne!(second["nonce"], first["nonce"]);
    let exchanged = pretend.sent("/token").await;
    assert_eq!(exchanged.len(), 2);
    for grant in exchanged {
        assert_eq!(grant["client_id"], "oaiapp_one");
        assert_eq!(grant["resource"], "https://api.example.test/v1");
    }
}

#[tokio::test]
async fn an_unproven_identity_or_a_missing_permission_is_no_sign_in() {
    let refused = [
        Answer {
            client_id: None,
            ..Default::default()
        },
        Answer {
            client_id: Some("dynamic_agent_client"),
            audience: "dynamic_agent_client",
            ..Default::default()
        },
        Answer {
            answers: Some("https://elsewhere.example.test"),
            ..Default::default()
        },
        Answer {
            audience: "oaiapp_somebody",
            ..Default::default()
        },
        Answer {
            nonce: Some("of-another-sign-in"),
            ..Default::default()
        },
        Answer {
            issuer: Some("https://elsewhere.example.test"),
            ..Default::default()
        },
        Answer {
            expires_in: -3600,
            ..Default::default()
        },
        Answer {
            scope: "openid offline_access",
            ..Default::default()
        },
    ];
    for (index, answer) in refused.into_iter().enumerate() {
        let pretend = Pretend::start(MODULUS).await;
        let manager = pretend.manager();
        let (_, result) = pretend.sign_in(&manager, answer).await;
        assert!(result.is_err(), "answer {index}");
        assert!(manager.load_token().unwrap().is_none(), "answer {index}");
    }

    let forged = Pretend::start(OTHER_MODULUS).await;
    let manager = forged.manager();
    let (_, result) = forged.sign_in(&manager, Answer::default()).await;
    assert!(result.is_err());
    assert!(manager.load_token().unwrap().is_none());
}

#[tokio::test]
async fn another_number_is_refused_and_another_person_registers_again() {
    let pretend = Pretend::start(MODULUS).await;
    let manager = pretend.manager();
    let (_, result) = pretend.sign_in(&manager, Answer::default()).await;
    result.unwrap();
    manager.logout().await.unwrap();

    let swapped = Answer {
        client_id: Some("oaiapp_two"),
        audience: "oaiapp_two",
        subject: "user_two",
        ..Default::default()
    };
    let (_, result) = pretend.sign_in(&manager, swapped.clone()).await;
    assert!(result.is_err());
    // The number was not even used to ask for tokens.
    assert_eq!(pretend.sent("/token").await.len(), 1);

    let somebody_else = Answer {
        subject: "user_two",
        ..Default::default()
    };
    let (_, result) = pretend.sign_in(&manager, somebody_else).await;
    assert!(result.is_err());
    assert!(manager.load_token().unwrap().is_none());
    let (asked, result) = pretend.sign_in(&manager, swapped).await;
    result.unwrap();
    assert_eq!(asked["client_id"], "dynamic_agent_client");
}

#[tokio::test]
async fn a_session_that_openai_ended_needs_a_new_sign_in_and_opens_no_page() {
    let pretend = Pretend::start(MODULUS).await;
    let manager = pretend.manager();
    let (_, result) = pretend.sign_in(&manager, Answer::default()).await;
    result.unwrap();
    let ended = Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": "refresh_token_invalidated",
        })))
        .mount_as_scoped(&pretend.server)
        .await;
    let error = manager
        .refresh_access_token("access-FAKE")
        .await
        .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    drop(ended);
    let renewals = pretend.sent("/token").await;
    assert_eq!(renewals[1]["grant_type"], "refresh_token");
    assert_eq!(renewals[1]["client_id"], "oaiapp_one");
    assert_eq!(renewals.len(), 2);

    // OpenAI is not reached: the tokens go anyway, and the caller hears it.
    assert!(!manager.logout_and_revoke().await.unwrap());
    assert!(manager.load_token().unwrap().is_none());
}
