use super::*;
use crate::error::RetryLimitReachedError;
use crate::error::UnexpectedResponseError;
use pretty_assertions::assert_eq;

fn answered(status: StatusCode, body: &str) -> CodexErr {
    CodexErr::UnexpectedStatus(UnexpectedResponseError {
        status,
        body: body.to_string(),
        user_message: None,
        url: Some("https://api.getsaywork.com/api/saycode/v1/responses".to_string()),
        cf_ray: Some("ray".to_string()),
        request_id: Some("req".to_string()),
        identity_authorization_error: None,
        identity_error_code: None,
    })
}

fn shown(error: &CodexErr) -> String {
    error.to_error_event(/*message_prefix*/ None).message
}

#[test]
fn saycode_shows_no_address_status_or_json() {
    let body = r#"{"error":{"message":"You have used this month's plan.","code":"limit"}}"#;
    assert_eq!(
        [
            shown(&answered(StatusCode::UNAUTHORIZED, body)),
            shown(&answered(StatusCode::PAYMENT_REQUIRED, body)),
            shown(&answered(StatusCode::PAYMENT_REQUIRED, "")),
            shown(&answered(StatusCode::BAD_GATEWAY, "<html>nginx</html>")),
            shown(&CodexErr::InternalServerError),
        ],
        [
            SIGN_IN,
            "You have used this month's plan.",
            PLAN,
            SERVER_DOWN,
            SERVER_DOWN,
        ]
        .map(str::to_string)
    );
}

#[test]
fn saycode_keeps_the_servers_own_words_for_too_many_requests() {
    let limited = |message: Option<&str>| {
        CodexErr::RetryLimit(RetryLimitReachedError {
            status: StatusCode::TOO_MANY_REQUESTS,
            request_id: None,
            message: message.map(str::to_string),
        })
    };
    assert_eq!(
        shown(&limited(Some("Wait 20 seconds, please."))),
        "Wait 20 seconds, please."
    );
    assert_eq!(shown(&limited(/*message*/ None)), TOO_MANY);
}

#[test]
fn saycode_says_network_when_it_is_the_network() {
    for raw in [
        "stream closed before response.completed",
        "idle timeout waiting for SSE",
        "error sending request for url (https://api.getsaywork.com/)",
        "",
    ] {
        assert_eq!(shown(&CodexErr::Stream(raw.to_string())), CUT_OFF, "{raw}");
    }
    assert_eq!(
        shown(&CodexErr::Stream("The picture is too large.".to_string())),
        "The picture is too large."
    );
    assert_eq!(shown(&CodexErr::RequestTimeout), TIMED_OUT);
}

#[test]
fn saycode_does_not_ask_again_when_the_plan_is_used_up() {
    let error = answered(StatusCode::PAYMENT_REQUIRED, "");
    assert_eq!(error.retry_delay(/*retry_count*/ 1), None);
}

#[test]
fn saycode_reads_a_servers_sentence_and_skips_codes() {
    assert_eq!(
        server_message(r#"{"error":"Too many chats at once."}"#),
        Some("Too many chats at once.".to_string())
    );
    assert_eq!(server_message(r#"{"error":"unauthorized"}"#), None);
    assert_eq!(server_message("<html>"), None);
}
