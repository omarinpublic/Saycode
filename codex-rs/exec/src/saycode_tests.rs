use super::*;
use pretty_assertions::assert_eq;
use serde_json::Value;
use serde_json::json;

fn item_completed(item: Value) -> ServerNotification {
    serde_json::from_value(json!({
        "method": "item/completed",
        "params": {"threadId": "t", "turnId": "u", "completedAtMs": 1, "item": item},
    }))
    .expect("item/completed")
}

fn turn_completed(status: &str, items: Value) -> ServerNotification {
    serde_json::from_value(json!({
        "method": "turn/completed",
        "params": {"threadId": "t", "turn": {"id": "u", "items": items, "status": status}},
    }))
    .expect("turn/completed")
}

#[test]
fn saycode_an_answer_without_words_is_not_a_success() {
    let mut answer = AnswerWatch::default();
    assert!(!answer.ended_empty(&item_completed(
        json!({"type": "agentMessage", "id": "a", "text": "  "})
    )));
    assert!(answer.ended_empty(&turn_completed("completed", json!([]))));
    // A failed turn says its own reason.
    assert!(!answer.ended_empty(&turn_completed("failed", json!([]))));
}

#[test]
fn saycode_an_answer_counts_wherever_it_arrives() {
    let said = json!({"type": "agentMessage", "id": "a", "text": "Done."});

    let mut answer = AnswerWatch::default();
    assert!(!answer.ended_empty(&turn_completed("completed", json!([said]))));

    assert!(!answer.ended_empty(&item_completed(said)));
    assert!(!answer.ended_empty(&turn_completed("completed", json!([]))));

    let mut answer = AnswerWatch::default();
    answer.missed_some();
    assert!(!answer.ended_empty(&turn_completed("completed", json!([]))));
}

#[test]
fn saycode_own_tools_are_told_apart_from_other_servers() {
    let status = |name: &str, status: &str, thread_id: &str| {
        serde_json::from_value::<ServerNotification>(json!({
            "method": "mcpServer/startupStatus/updated",
            "params": {"threadId": thread_id, "name": name, "status": status, "error": "no tools"},
        }))
        .expect("mcpServer/startupStatus/updated")
    };
    assert_eq!(
        own_tools(&status("saycode", "starting", "t"), "t"),
        Some(OwnTools::Starting)
    );
    assert_eq!(
        own_tools(&status("saycode", "failed", "t"), "t"),
        Some(OwnTools::Failed("no tools".to_string()))
    );
    assert_eq!(own_tools(&status("saycode", "ready", "t"), "t"), None);
    assert_eq!(own_tools(&status("other", "failed", "t"), "t"), None);
    assert_eq!(own_tools(&status("saycode", "failed", "helper"), "t"), None);
}

#[test]
fn saycode_a_message_that_cannot_work_is_refused_before_anything_is_sent() {
    let text = |text: String| UserInput::Text {
        text,
        text_elements: Vec::new(),
    };
    let picture = |path: std::path::PathBuf| UserInput::LocalImage { path, detail: None };
    assert_eq!(check_message(&[text("hi".into())]), Ok(()));
    assert!(check_message(&[text(" \n".into())]).is_err());
    let long = "é".repeat(MAX_USER_INPUT_TEXT_CHARS + 1);
    let said = check_message(&[text(long)]).expect_err("too long");
    assert!(said.contains("too long"), "{said}");

    let dir = tempfile::tempdir().expect("folder");
    let missing = dir.path().join("nope.png");
    let said = check_message(&[picture(missing), text("hi".into())]).expect_err("missing");
    assert!(said.contains("There is no picture"), "{said}");
    let broken = dir.path().join("fake.png");
    std::fs::write(&broken, "not a picture").expect("write");
    let said = check_message(&[picture(broken), text("hi".into())]).expect_err("broken");
    assert!(said.contains("is not a picture"), "{said}");
    let good = dir.path().join("صورة.webp");
    std::fs::write(&good, b"RIFF\x10\0\0\0WEBPVP8 ").expect("write");
    assert_eq!(check_message(&[picture(good), text(String::new())]), Ok(()));
}

#[test]
fn saycode_an_unknown_chat_is_said_in_words() {
    assert_eq!(
        refused("no rollout found for thread id 1-2"),
        "There is no chat 1-2 here. `saycode resume` lists your chats."
    );
    assert_eq!(refused("Busy."), "Busy.");
}

#[test]
fn saycode_exec_says_when_only_the_light_fence_is_there() {
    let profile = PermissionProfile::workspace_write();
    let light = WindowsSandboxLevel::RestrictedToken;
    assert!(light_fence(/*windows*/ true, light, &profile).is_some());
    assert_eq!(light_fence(/*windows*/ false, light, &profile), None);
    assert_eq!(
        light_fence(
            /*windows*/ true,
            WindowsSandboxLevel::Elevated,
            &profile
        ),
        None
    );
    assert_eq!(
        light_fence(/*windows*/ true, light, &PermissionProfile::Disabled),
        None
    );
}
