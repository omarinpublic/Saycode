//! SayCode: plain words for the person when an answer fails. The log keeps the full error.
//!
//! The VS Code panel looks for "network" and "timed out" to know that it should carry on by itself
//! when the connection is back, so those words stay in the texts about the connection.

use crate::error::CodexErr;
use crate::error::CodexErrorDetails;
use http::StatusCode;
use serde_json::Value;

const SIGN_IN: &str =
    "Your Saywork sign-in is no longer valid. Run `saycode login` in a terminal, then try again.";
const PLAN: &str = "Your plan has nothing left for this. See your plan at https://getsaywork.com.";
const TOO_MANY: &str = "Too many requests just now. Wait a minute, then try again.";
const SERVER_DOWN: &str =
    "Saywork could not answer just now. Your work is safe. Try again in a minute.";
const NO_NETWORK: &str = "No connection to Saywork. Check your network, then try again. Your files and this conversation are kept.";
const TIMED_OUT: &str =
    "The request timed out: Saywork did not answer. Your work is safe. Try again.";
const CUT_OFF: &str =
    "The answer was cut off by a network problem. What was done so far is kept. Try again.";
const TOO_LONG: &str = "This message does not fit: the conversation ran out of room in the model's context window, even after SayCode shortened it. Send the message in smaller parts, or put the long text in a file and name the file.";

impl CodexErr {
    /// What to show in place of the raw error. `None` when its own text already reads well.
    pub fn saycode_words(&self) -> Option<String> {
        let words = match self.details() {
            CodexErrorDetails::UnexpectedStatus(error) => {
                if let Some(message) = &error.user_message {
                    return Some(message.clone());
                }
                return Some(words_for_status(error.status, server_message(&error.body)));
            }
            CodexErrorDetails::RetryLimit(error) => {
                return Some(words_for_status(error.status, error.message.clone()));
            }
            CodexErrorDetails::InvalidRequest(body) => return server_message(body),
            CodexErrorDetails::Stream(message) => return Some(words_for_stream(message)),
            CodexErrorDetails::InternalServerError => SERVER_DOWN,
            CodexErrorDetails::ConnectionFailed(_) => NO_NETWORK,
            CodexErrorDetails::RequestTimeout => TIMED_OUT,
            CodexErrorDetails::ContextWindowExceeded => TOO_LONG,
            CodexErrorDetails::UsageNotIncluded => PLAN,
            _ => return None,
        };
        Some(words.to_string())
    }
}

fn words_for_status(status: StatusCode, message: Option<String>) -> String {
    if status == StatusCode::UNAUTHORIZED {
        return SIGN_IN.to_string();
    }
    if status.is_server_error() {
        return SERVER_DOWN.to_string();
    }
    message.unwrap_or_else(|| match status {
        StatusCode::PAYMENT_REQUIRED => PLAN.to_string(),
        StatusCode::TOO_MANY_REQUESTS => TOO_MANY.to_string(),
        _ => format!(
            "Saywork did not accept this request ({}). Try again, or start a new chat.",
            status.as_u16()
        ),
    })
}

/// A broken stream carries either a sentence from the server or the words of the network code.
fn words_for_stream(message: &str) -> String {
    const NETWORK_CODE: [&str; 9] = [
        "stream",
        "websocket",
        "for sse",
        "sending request",
        "connection",
        "transport",
        "decoding",
        "timeout",
        "response.completed",
    ];
    let message = message.trim();
    let lower = message.to_ascii_lowercase();
    if !message.contains(' ') || NETWORK_CODE.iter().any(|word| lower.contains(word)) {
        CUT_OFF.to_string()
    } else {
        message.to_string()
    }
}

/// The sentence a server put in its error body, if there is one.
pub fn server_message(body: &str) -> Option<String> {
    let body = serde_json::from_str::<Value>(body).ok()?;
    ["/error/message", "/message", "/error"]
        .into_iter()
        .filter_map(|path| body.pointer(path)?.as_str())
        .map(str::trim)
        // A single word is a code, not a sentence.
        .find(|message| message.contains(' '))
        .map(str::to_string)
}

#[cfg(test)]
#[path = "saycode_words_tests.rs"]
mod tests;
