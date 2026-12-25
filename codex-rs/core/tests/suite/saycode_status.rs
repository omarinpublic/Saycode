//! SayCode patch (PATCHES.md #31): the server tells what a step waits for, and nothing else about the turn changes.

use anyhow::Result;
use codex_core::TurnInputRequest;
use codex_protocol::items::TurnItem;
use codex_protocol::protocol::EventMsg;
use codex_protocol::user_input::UserInput;
use core_test_support::responses;
use core_test_support::skip_if_no_network;
use core_test_support::test_codex::test_codex;
use core_test_support::wait_for_event_match;
use pretty_assertions::assert_eq;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn saycode_status_reaches_the_client_and_leaves_the_answer_alone() -> Result<()> {
    skip_if_no_network!(Ok(()));
    let server = responses::start_mock_server().await;
    let mut answer = responses::ev_assistant_message("msg-1", "Answer");
    answer["item"]["phase"] = json!("final_answer");
    let display = json!({
        "version": 1, "mode": "show", "trustedContacts": "skip",
        "annotation": {"kind": "wellbeingHelpline", "subject": "answer"}
    });
    responses::mount_sse_once(
        &server,
        responses::sse(vec![
            responses::ev_response_created("resp-1"),
            json!({"type": "response.metadata", "metadata": {"openai_chatgpt_moderation_metadata": {
                "final_answer_moderation": {"item_id": "msg-1", "moderated": true, "display": display},
            }}}),
            json!({"type": "response.in_progress", "saycode": {"state": "dreaming"}}),
            json!({"type": "response.in_progress", "saycode": {"state": "waiting", "seconds": 10}}),
            answer,
            responses::ev_completed("resp-1"),
        ]),
    )
    .await;
    let test = test_codex().build_with_auto_env(&server).await?;
    test.codex
        .start_or_steer_turn(TurnInputRequest::user_input(vec![UserInput::Text {
            text: "test".into(),
            text_elements: Vec::new(),
        }]))
        .await?;

    let status = wait_for_event_match(&test.codex, |event| match event {
        EventMsg::TurnModerationMetadata(told) => told.metadata.get("saycode").cloned(),
        _ => None,
    })
    .await;
    assert_eq!(status, json!({"state": "waiting", "seconds": 10}));

    let item = wait_for_event_match(&test.codex, |event| match event {
        EventMsg::ItemCompleted(done) if done.item.id() == "msg-1" => Some(done.item.clone()),
        _ => None,
    })
    .await;
    let TurnItem::AgentMessage(message) = item else {
        panic!("expected the answer");
    };
    assert_eq!(
        serde_json::to_value(&message)?["moderation"],
        json!({"moderated": true, "display": display})
    );
    Ok(())
}
