use super::extract_prompt_request_with_offset;
use pretty_assertions::assert_eq;

#[test]
fn extract_prompt_request_returns_text_after_last_delimiter() {
    // Chats from before the name change carry the old marker, and one chat can have both.
    for (first, second) in [
        ("Codex", "Codex"),
        ("SayCode", "SayCode"),
        ("Codex", "SayCode"),
        ("SayCode", "Codex"),
    ] {
        let message = format!(
            "# Context\n## My request for {first}:\nFirst\n## My request for {second}:\n  Second\n"
        );

        assert_eq!(
            extract_prompt_request_with_offset(&message),
            ("Second", message.find("Second").expect("request offset"))
        );
    }
}
