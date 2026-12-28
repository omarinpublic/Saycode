use pretty_assertions::assert_eq;

use super::*;
use crate::app_event::AppEvent;
use crate::app_event_sender::AppEventSender;
use crate::saycode::live::parse;
use crate::terminal_palette::StdoutColorLevel;
use crate::tui::FrameRequester;

fn row(header: &str, quiet: Option<u64>, now: Instant) -> StatusIndicatorWidget {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<AppEvent>();
    let mut row = StatusIndicatorWidget::new(
        AppEventSender::new(tx),
        FrameRequester::test_dummy(),
        /*animations_enabled*/ true,
        Default::default(),
    );
    row.header = header.to_string();
    row.quiet_since = quiet.and_then(|seconds| now.checked_sub(Duration::from_secs(seconds)));
    row
}

fn plain() -> Look {
    Look {
        light: None,
        level: StdoutColorLevel::Unknown,
        plain: true,
    }
}

fn header(header: &str, quiet: Option<u64>, job: Option<&str>) -> Option<String> {
    // Far enough from the start of the machine's clock to go back from.
    let now = Instant::now() + Duration::from_secs(3600);
    let job = job.map(|job| parse(job).expect("a job"));
    Work::of(
        &row(header, quiet, now),
        job,
        now,
        /*running*/ None,
        plain(),
    )
    .header
}

#[test]
fn a_silent_wait_says_so_after_five_seconds() {
    assert_eq!(header("Working", Some(4), None), None);
    assert_eq!(
        header("Working", Some(12), None).as_deref(),
        Some("Still thinking, 12 s")
    );
    assert_eq!(header("Working", None, None), None);
    // What the engine says itself is not replaced.
    assert_eq!(header("Reading the header", Some(12), None), None);
}

#[test]
fn a_running_job_says_what_it_does_and_shows_its_stages_and_limit() {
    let job = r#"{"started":1,"doing":"checking the page","cost":{"limit":30},"stages":[{"name":"look","start":1}]}"#;
    assert_eq!(
        header("Working", Some(12), Some(job)).as_deref(),
        Some("Checking the page")
    );
    let now = Instant::now();
    let work = Work::of(
        &row("Working", None, now),
        parse(job),
        now,
        /*running*/ None,
        plain(),
    );
    assert!(work.light.is_none());
    let lines = work.stages(/*width*/ 80);
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[3].to_string(), "Stops at 30 credits");
    assert!(work.stages(/*width*/ 30).is_empty());
}

#[test]
fn a_running_job_shows_what_is_still_open_and_that_it_was_followed_up() {
    let job = r#"{"started":1,"doing":"working","follow":[{"n":1},{"n":2}],"wishes":[
        {"n":1,"text":"A pricing page","state":"done"},{"n":2,"text":"Arabic too","state":"open"},
        {"n":3,"text":"The key","state":"needs you"},{"n":4,"text":"b","state":"open"},{"n":5,"text":"c","state":"open"},
        {"n":6,"text":"d","state":"open"},{"n":7,"text":"e","state":"open"}]}"#;
    // "working" says nothing, so a silence still shows how long it is.
    assert_eq!(
        header("Working", Some(12), Some(job)).as_deref(),
        Some("Still thinking, 12 s")
    );
    let now = Instant::now();
    let work = Work::of(
        &row("Working", None, now),
        parse(job),
        now,
        /*running*/ None,
        plain(),
    );
    let shown: Vec<String> = work
        .stages(/*width*/ 80)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        shown,
        [
            "",
            "o Arabic too",
            "o b",
            "o c",
            "o d",
            "1 more",
            "Followed up 2 times"
        ]
    );
    assert!(work.stages(/*width*/ 30).is_empty());
}

#[test]
fn the_light_gathers_first_then_shows_thinking_then_what_is_done() {
    let look = Look {
        light: Some(false),
        level: StdoutColorLevel::TrueColor,
        plain: false,
    };
    let now = Instant::now();
    let shown = |header: &str, ms: u64| {
        let running = Some(Duration::from_millis(ms));
        Work::of(&row(header, None, now), None, now, running, look.clone()).light
    };
    let of = |kind, ms: u64| Some(strip(kind, Some(Duration::from_millis(ms)), &look));
    assert_eq!(shown("Working", 450), of(Light::GettingReady, 450));
    assert_eq!(shown("Working", 4_000), of(Light::Thinking, 4_000));
    assert_eq!(shown("Reading the header", 450), of(Light::Reading, 450));
    assert_eq!(shown(WRITING, 450), of(Light::Writing, 450));
}
