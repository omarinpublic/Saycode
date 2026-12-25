use crate::common::ResponseEvent;
use crate::sse::responses::ResponsesStreamEvent;
use crate::sse::responses::process_responses_event;
use pretty_assertions::assert_eq;
use serde_json::Value;
use serde_json::json;

/// What a client gets for one event of the server, or nothing.
fn told(event: Value) -> Option<Value> {
    let event: ResponsesStreamEvent = serde_json::from_value(event).expect("event");
    match process_responses_event(event) {
        Ok(Some(ResponseEvent::TurnModerationMetadata(told))) => Some(told.metadata),
        Ok(None) => None,
        other => panic!("unexpected: {other:?}"),
    }
}

fn status(saycode: Value) -> Option<Value> {
    told(json!({"type": "response.in_progress", "saycode": saycode}))
}

#[test]
fn saycode_status_goes_on_as_the_server_sent_it() {
    for sent in [
        json!({"state": "waiting", "seconds": 10}),
        json!({"state": "switching"}),
        json!({"state": "switching", "seconds": 5}),
        json!({"state": "writing", "lines": 120}),
    ] {
        assert_eq!(status(sent.clone()), Some(json!({"saycode": sent})));
    }
}

#[test]
fn saycode_status_carries_nothing_else() {
    let sent = json!({"state": "waiting", "seconds": 10, "model": "someone's", "note": {"a": 1}});
    assert_eq!(
        status(sent),
        Some(json!({"saycode": {"state": "waiting", "seconds": 10}}))
    );
}

#[test]
fn saycode_status_that_is_missing_or_wrong_changes_nothing() {
    assert_eq!(told(json!({"type": "response.in_progress"})), None);
    let response = json!({"id": "r1", "status": "in_progress"});
    assert_eq!(
        told(json!({"type": "response.in_progress", "response": response})),
        None
    );
    for wrong in [
        Value::Null,
        json!("waiting"),
        json!(7),
        json!([]),
        json!({}),
        json!({"state": 1}),
        json!({"state": "dreaming", "seconds": 3}),
        json!({"state": "waiting"}),
        json!({"state": "waiting", "seconds": "10"}),
        json!({"state": "waiting", "seconds": -1}),
        json!({"state": "waiting", "seconds": 1.5}),
        json!({"state": "waiting", "seconds": u64::MAX}),
        json!({"state": "switching", "seconds": "soon"}),
        json!({"state": "writing", "lines": null}),
        json!({"state": "writing"}),
    ] {
        assert_eq!(status(wrong.clone()), None, "{wrong}");
    }
    // Only this event carries it.
    let sent = json!({"state": "waiting", "seconds": 10});
    assert_eq!(
        told(json!({"type": "response.output_text.done", "saycode": sent})),
        None
    );
}
