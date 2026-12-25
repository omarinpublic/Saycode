//! SayCode patch (PATCHES.md #23): a conversation the server calls too long is shortened and the work goes on.

use anyhow::Result;
use codex_core::TurnInputRequest;
use codex_model_provider_info::ModelProviderInfo;
use codex_model_provider_info::built_in_model_providers;
use codex_protocol::protocol::EventMsg;
use codex_protocol::user_input::UserInput;
use core_test_support::responses::ev_assistant_message;
use core_test_support::responses::ev_completed;
use core_test_support::responses::sse;
use core_test_support::responses::sse_response;
use core_test_support::skip_if_no_network;
use core_test_support::test_codex::TestCodex;
use core_test_support::test_codex::test_codex;
use core_test_support::wait_for_event;
use pretty_assertions::assert_eq;
use std::sync::Arc;
use std::sync::Mutex;
use wiremock::Mock;
use wiremock::MockServer;
use wiremock::Request;
use wiremock::ResponseTemplate;
use wiremock::matchers::method;
use wiremock::matchers::path_regex;

/// Refused answers that are still to come, and every request body so far.
#[derive(Default)]
struct Asked {
    refuse: usize,
    bodies: Vec<String>,
}

async fn chat(server: &MockServer) -> Result<(TestCodex, Arc<Mutex<Asked>>)> {
    let asked = Arc::new(Mutex::new(Asked::default()));
    let seen = Arc::clone(&asked);
    Mock::given(method("POST"))
        .and(path_regex(".*/responses$"))
        .respond_with(move |request: &Request| {
            let mut asked = seen.lock().expect("lock");
            asked
                .bodies
                .push(String::from_utf8_lossy(&request.body).into_owned());
            if asked.refuse > 0 {
                asked.refuse -= 1;
                return ResponseTemplate::new(400).set_body_json(serde_json::json!({"error": {
                    "message": "This model's maximum context length is 196608 tokens.",
                    "type": "invalid_request_error",
                    "code": "context_length_exceeded",
                }}));
            }
            let id = format!("r{}", asked.bodies.len());
            sse_response(sse(vec![
                ev_assistant_message(&id, &format!("answer {id}")),
                ev_completed(&id),
            ]))
        })
        .mount(server)
        .await;
    let mut provider: ModelProviderInfo =
        built_in_model_providers(/*openai_base_url*/ None)["openai"].clone();
    // Any other name than upstream's: the chat is summarised here, as with Saywork's server.
    provider.name = "Saywork (test)".into();
    provider.base_url = Some(format!("{}/v1", server.uri()));
    provider.supports_websockets = false;
    provider.stream_max_retries = Some(0);
    let test = test_codex()
        .with_config(move |config| config.model_provider = provider)
        .build(server)
        .await?;
    Ok((test, asked))
}

/// The end of one turn: the answer, or the error the person sees.
async fn say(test: &TestCodex, text: &str) -> Result<Result<Option<String>, String>> {
    test.codex
        .start_or_steer_turn(TurnInputRequest::user_input(vec![UserInput::Text {
            text: text.into(),
            text_elements: Vec::new(),
        }]))
        .await?;
    let mut error = None;
    loop {
        match wait_for_event(&test.codex, |_| true).await {
            EventMsg::Error(event) => error = Some(event.message),
            EventMsg::TurnComplete(done) => {
                return Ok(match error {
                    Some(error) => Err(error),
                    None => Ok(done.last_agent_message),
                });
            }
            _ => {}
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn saycode_too_long_is_shortened_and_goes_on() -> Result<()> {
    skip_if_no_network!(Ok(()));
    let server = MockServer::start().await;
    let (test, asked) = chat(&server).await?;
    let first = say(&test, "FIRST never delete b.txt").await?;
    assert_eq!(first, Ok(Some("answer r1".to_string())));

    // The question is refused, the summary is not.
    asked.lock().expect("lock").refuse = 1;
    let answer = say(&test, "SECOND go on").await?;
    assert_eq!(answer, Ok(Some("answer r4".to_string())));
    let asked = asked.lock().expect("lock");
    assert_eq!(asked.bodies.len(), 4);
    let last = &asked.bodies[3];
    assert!(last.contains("FIRST never delete b.txt") && last.contains("SECOND go on"));
    assert!(last.contains("answer r3"), "the summary is in the request");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn saycode_too_long_for_a_summary_goes_on_without_one() -> Result<()> {
    skip_if_no_network!(Ok(()));
    let server = MockServer::start().await;
    let (test, asked) = chat(&server).await?;
    for step in 0..12 {
        let answer = say(&test, &format!("STEP {step}.")).await?;
        assert!(answer.is_ok(), "{answer:?}");
    }

    // The question and all eight tries for a summary.
    asked.lock().expect("lock").refuse = 9;
    let answer = say(&test, "LAST go on").await?;
    assert!(answer.is_ok(), "{answer:?}");
    let asked = asked.lock().expect("lock");
    assert_eq!(asked.bodies.len(), 12 + 9 + 1);
    let last = &asked.bodies[21];
    assert!(last.contains("STEP 0.") && last.contains("LAST go on") && last.contains("left out"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn saycode_too_long_for_everything_never_kills_the_chat() -> Result<()> {
    skip_if_no_network!(Ok(()));
    let server = MockServer::start().await;
    let (test, asked) = chat(&server).await?;
    let first = say(&test, "FIRST").await?;
    assert_eq!(first, Ok(Some("answer r1".to_string())));

    asked.lock().expect("lock").refuse = usize::MAX;
    let refused = say(&test, "SECOND").await?;
    let error = refused.expect_err("refused for good");
    assert!(error.contains("does not fit"), "{error}");
    assert!(!error.to_lowercase().contains("new chat"), "{error}");
    let requests = asked.lock().expect("lock").bodies.len();
    assert!(requests < 25, "{requests} requests");

    asked.lock().expect("lock").refuse = 0;
    let answer = say(&test, "THIRD").await?;
    assert!(answer.is_ok(), "{answer:?}");
    let asked = asked.lock().expect("lock");
    let last = &asked.bodies[asked.bodies.len() - 1];
    assert!(last.contains("FIRST") && last.contains("THIRD"));
    Ok(())
}
