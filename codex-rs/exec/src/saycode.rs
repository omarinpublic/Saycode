//! SayCode: what `saycode exec` says when the answer is empty and while its own tools start.

use codex_app_server_protocol::McpServerStartupState;
use codex_app_server_protocol::ServerNotification;
use codex_app_server_protocol::ThreadItemPayload;
use codex_app_server_protocol::TurnStatus;
use codex_protocol::config_types::WindowsSandboxLevel;
use codex_protocol::models::PermissionProfile;
use codex_protocol::user_input::MAX_USER_INPUT_TEXT_CHARS;
use codex_protocol::user_input::UserInput;
use std::io;
use std::io::Read;
use std::path::Path;

pub(crate) const EMPTY_ANSWER: &str =
    "SayCode got an empty answer, so nothing more was done. Try again.";

/// Remembers whether our turn said anything.
#[derive(Default)]
pub(crate) struct AnswerWatch {
    may_have_answered: bool,
}

impl AnswerWatch {
    /// Some messages were dropped on the way, so silence proves nothing.
    pub(crate) fn missed_some(&mut self) {
        self.may_have_answered = true;
    }

    /// Takes the notifications of our own turn. True when it is over and said nothing.
    pub(crate) fn ended_empty(&mut self, notification: &ServerNotification) -> bool {
        match notification {
            ServerNotification::ItemCompleted(completed) => {
                self.may_have_answered |= is_answer(&completed.item.payload);
                false
            }
            ServerNotification::TurnCompleted(completed) => {
                matches!(completed.turn.status, TurnStatus::Completed)
                    && !self.may_have_answered
                    && !completed
                        .turn
                        .items
                        .iter()
                        .any(|item| is_answer(&item.payload))
            }
            _ => false,
        }
    }
}

fn is_answer(item: &ThreadItemPayload) -> bool {
    match item {
        ThreadItemPayload::AgentMessage {
            text, questions, ..
        } => !text.trim().is_empty() || questions.is_some(),
        ThreadItemPayload::Plan { text, .. } => !text.trim().is_empty(),
        ThreadItemPayload::ExitedReviewMode { .. } | ThreadItemPayload::ImageGeneration(_) => true,
        _ => false,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum OwnTools {
    Starting,
    Failed(String),
}

/// News about SayCode's own tool server, which the first request waits for.
pub(crate) fn own_tools(notification: &ServerNotification, thread_id: &str) -> Option<OwnTools> {
    let ServerNotification::McpServerStatusUpdated(update) = notification else {
        return None;
    };
    if update.name != "saycode"
        || update
            .thread_id
            .as_deref()
            .is_some_and(|id| id != thread_id)
    {
        return None;
    }
    match update.status {
        McpServerStartupState::Starting => Some(OwnTools::Starting),
        McpServerStartupState::Failed => {
            Some(OwnTools::Failed(update.error.clone().unwrap_or_else(
                || "SayCode's own tools did not start.".to_string(),
            )))
        }
        McpServerStartupState::Ready | McpServerStartupState::Cancelled => None,
    }
}

pub(crate) fn no_folder(path: &Path, error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::NotFound {
        format!("There is no folder {}.", path.display())
    } else {
        format!("The folder {} cannot be opened: {error}", path.display())
    }
}

/// Why a chat could not be opened or a turn could not start.
pub(crate) fn refused(message: &str) -> String {
    match message.strip_prefix("no rollout found for thread id ") {
        Some(id) => {
            format!("There is no chat {id} here. `saycode resume` lists your chats.")
        }
        None => message.to_string(),
    }
}

/// A message that cannot work: nothing in it, too long, or with a picture that would silently be left out.
pub(crate) fn check_message(items: &[UserInput]) -> Result<(), String> {
    let mut has_picture = false;
    let mut letters = 0;
    for item in items {
        match item {
            UserInput::LocalImage { path, .. } => {
                has_picture = true;
                check_picture(path)?;
            }
            UserInput::Text { text, .. } if !text.trim().is_empty() => {
                letters += text.chars().count();
            }
            _ => {}
        }
    }
    if letters == 0 && !has_picture {
        return Err("The message is empty. Say what SayCode should do.".to_string());
    }
    if letters > MAX_USER_INPUT_TEXT_CHARS {
        return Err(format!(
            "The message is too long: {letters} characters, and {MAX_USER_INPUT_TEXT_CHARS} is the most. Put the text in a file and name the file in the message."
        ));
    }
    Ok(())
}

fn check_picture(path: &Path) -> Result<(), String> {
    let mut start = [0; 12];
    let read = std::fs::File::open(path)
        .and_then(|mut file| file.read(&mut start))
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => format!("There is no picture {}.", path.display()),
            _ => format!("The picture {} cannot be opened: {error}", path.display()),
        })?;
    let start = &start[..read];
    let known = [&b"\x89PNG"[..], b"\xff\xd8\xff", b"GIF8", b"BM"]
        .iter()
        .any(|sign| start.starts_with(sign))
        || (start.starts_with(b"RIFF") && start.ends_with(b"WEBP"));
    if known {
        Ok(())
    } else {
        Err(format!(
            "{} is not a picture SayCode can read. Use PNG, JPEG, GIF or WebP.",
            path.display()
        ))
    }
}

/// PATCHES.md #30: `exec` cannot ask an administrator, so it says when only the light fence is there.
pub(crate) fn light_fence(
    windows: bool,
    level: WindowsSandboxLevel,
    profile: &PermissionProfile,
) -> Option<&'static str> {
    (windows
        && level == WindowsSandboxLevel::RestrictedToken
        && *profile != PermissionProfile::Disabled)
        .then_some("light, it holds commands back less. For the full one start saycode and type /setup-default-sandbox")
}

#[cfg(test)]
#[path = "saycode_tests.rs"]
mod tests;
