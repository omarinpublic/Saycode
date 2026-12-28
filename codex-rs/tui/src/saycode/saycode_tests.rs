//! What SayCode draws, and that it never says more than it knows. With `SAYCODE_FRAMES=<folder>` the screens are also
//! written there as text, at 80, 120 and 160 columns.

use std::collections::HashSet;
use std::time::Duration;

use pretty_assertions::assert_eq;
use ratatui::style::Style;
use ratatui::text::Line;

use super::light::Light;
use super::light::light;
use super::light::strip;
use super::live;
use super::live::Stage;
use super::live::StageState;
use super::look::Look;
use super::look::Tone;
use super::page;
use super::proof;
use super::question;
use super::rewind;
use super::track::track;
use crate::terminal_palette::StdoutColorLevel;

const LIGHTS: [Light; 11] = [
    Light::GettingReady,
    Light::Thinking,
    Light::Reading,
    Light::Writing,
    Light::Checking,
    Light::Reviewing,
    Light::NeedsYou,
    Light::Done,
    Light::Failed,
    Light::Stopped,
    Light::Waiting,
];

const CARD: &str = "Done\nChanged: src/header.js (+12 -3), src/pay.js (+4 -1, payments)\nChecked: node --test, passed at 14:02; npm run build, passed at 14:03\nChanged in other apps: created an issue in Linear\nRead from: Linear, Sentry\nNot tested: the page on a real phone.\nPrice range shown before: 8 to 20 credits\nUsed: 14 credits of 30";

const QUESTION: &str = "Put this project live?\n\nWhat: deploy (high risk)\nWhere: shop.example.com\n\nExactly this:\nindex.html 2,114 bytes\n\tassets/app.js 48,220 bytes\n\nافتح الصفحة الرئيسية";

const JOB: &str = r#"{"id":"a","started":1000,"doing":"building 4 parts\nat once","cost":{"low":8,"high":20,"limit":30},
"stages":[{"name":"look","start":1000,"end":2000},{"name":"plan","start":2000,"end":3000},{"name":"build","start":3000}]}"#;

fn full() -> Look {
    Look {
        light: Some(false),
        level: StdoutColorLevel::TrueColor,
        plain: false,
    }
}

fn letters() -> Look {
    Look {
        light: None,
        level: StdoutColorLevel::Unknown,
        plain: true,
    }
}

fn text(lines: &[Line<'_>]) -> String {
    lines
        .iter()
        .map(|line| line.to_string().trim_end().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

fn stages() -> Vec<Stage> {
    live::parse(JOB).expect("a job").stages
}

#[test]
fn every_light_differs_without_any_colour() {
    let pictures: HashSet<String> = LIGHTS
        .into_iter()
        .map(|kind| light(kind, Some(Duration::from_millis(450)), &full()).to_string())
        .collect();
    assert_eq!(pictures.len(), LIGHTS.len());
    assert!(
        LIGHTS
            .into_iter()
            .all(|kind| light(kind, /*running*/ None, &full()).width() == 2)
    );
    let letters: Vec<String> = LIGHTS
        .into_iter()
        .map(|kind| light(kind, /*running*/ None, &letters()).to_string())
        .collect();
    assert_eq!(
        letters,
        ["*", "*", "*", "*", "*", "*", "?", "v", "x", "-", "o"]
    );
}

#[test]
fn reduced_motion_is_one_picture_and_movement_changes_it() {
    let at = |ms| light(Light::Reading, Some(Duration::from_millis(ms)), &full()).to_string();
    assert_ne!(at(0), at(180));
    assert_eq!(at(0), at(450));
    let still = light(Light::Reading, /*running*/ None, &full());
    assert_eq!(still.to_string(), "⠅⠿");
}

#[test]
fn work_never_stands_still() {
    for kind in &LIGHTS[..7] {
        let small = |ms| light(*kind, Some(Duration::from_millis(ms)), &full()).to_string();
        let wide = |ms| strip(*kind, Some(Duration::from_millis(ms)), &full());
        for ms in (0..12_000).step_by(100) {
            assert_ne!(small(ms), small(ms + 100), "{kind:?} at {ms}");
            assert_ne!(wide(ms), wide(ms + 100), "{kind:?} at {ms}");
        }
    }
}

/// Dot for dot what docs/design/saycode-final/term/light.js draws at 450 ms, and which cells are pink there.
#[test]
fn the_wide_light_is_the_extensions_light() {
    let picture = |kind, look: &Look| {
        let spans = strip(kind, Some(Duration::from_millis(450)), look);
        let pink: String = spans
            .iter()
            .map(|span| {
                if span.style == look.style(Tone::Accent) {
                    '1'
                } else {
                    '0'
                }
            })
            .collect();
        (Line::from(spans).to_string(), pink)
    };
    for (kind, cells, pink) in [
        (Light::GettingReady, "⠐⠊⠒⠂⠊⠢", "010010"),
        (Light::Thinking, "⠢⠑⠀⠀⠔⠡", "010001"),
        (Light::Reading, "⠅⠂⠿⠂⠅⠂", "001000"),
        (Light::Writing, "⠯⠟⠿⠚⠙⠛", "001000"),
        (Light::Checking, "⠗⠗⠗⠗⠗⠗", "000001"),
        (Light::Reviewing, "⠅⠂⠯⠽⠅⠂", "000000"),
        (Light::Done, "⠀⠀⠢⠊⠀⠀", "000000"),
        (Light::Failed, "⠀⠀⠕⠪⠀⠀", "000000"),
        (Light::Stopped, "⠀⠀⠯⠽⠀⠀", "000000"),
        (Light::Waiting, "⠂⠂⠃⠂⠂⠂", "000000"),
    ] {
        assert_eq!(
            picture(kind, &full()),
            (cells.to_string(), pink.to_string()),
            "{kind:?}"
        );
    }
    // A cell that is not lit has the light's own colour too, so the whole of it is pink here.
    assert_eq!(
        picture(Light::NeedsYou, &full()),
        ("⠅⠀⠺⠗⠀⠨".to_string(), "111111".to_string())
    );
    assert_eq!(
        strip(Light::Thinking, /*running*/ None, &letters()).len(),
        1
    );
}

#[test]
fn stages_never_light_more_than_what_happened() {
    let lit = |line: &Line<'_>| {
        line.spans
            .iter()
            .filter(|span| span.content.contains('#'))
            .map(|span| span.content.len())
            .sum::<usize>()
    };
    for width in [40, 60, 80, 120, 160] {
        let lines = track(&stages(), /*running*/ None, width, &letters());
        assert!(lines.iter().all(|line| line.width() <= width), "{width}");
        assert_eq!(lines.len(), 2, "{width}");
        let each = (width / 5 - 2).min(16);
        // Two finished stages and one cell of the one that runs.
        assert_eq!(lit(&lines[1]), each * 2 + 1, "{width}");
    }
    assert!(
        track(
            &stages(),
            /*running*/ None,
            /*width*/ 39,
            &letters()
        )
        .is_empty()
    );
    assert!(track(&[], /*running*/ None, /*width*/ 80, &letters()).is_empty());
}

#[test]
fn too_narrow_for_cells_says_the_stage_in_words() {
    let mut six = stages();
    six.push(Stage {
        name: "Fix",
        state: StageState::Later,
    });
    let lines = track(&six, /*running*/ None, /*width*/ 44, &letters());
    assert_eq!(text(&lines), "Build  step 3 of 6");
}

#[test]
fn colours_fall_back_to_the_theme_and_then_to_nothing() {
    let style = |light, level| {
        Look {
            light,
            level,
            plain: false,
        }
        .style(Tone::Accent)
    };
    let mut seen = HashSet::new();
    for look in [
        style(Some(false), StdoutColorLevel::TrueColor),
        style(Some(true), StdoutColorLevel::TrueColor),
        style(Some(false), StdoutColorLevel::Ansi256),
        style(Some(false), StdoutColorLevel::Ansi16),
        style(Some(true), StdoutColorLevel::Ansi16),
        style(None, StdoutColorLevel::Unknown),
    ] {
        seen.insert(format!("{:?}", look.fg));
    }
    assert_eq!(seen.len(), 6);
    // An unknown background gets the theme's own colour, never one of ours that may not be readable on it.
    assert_eq!(
        style(None, StdoutColorLevel::TrueColor),
        style(None, StdoutColorLevel::Ansi16)
    );
    assert_eq!(letters().style(Tone::Good), Style::default());
}

#[test]
fn a_live_job_is_read_as_the_companion_writes_it() {
    let job = live::parse(JOB).expect("a job");
    assert_eq!(job.doing, "building 4 parts at once");
    assert_eq!(job.limit, Some(30));
    assert_eq!(
        job.stages
            .iter()
            .map(|stage| (stage.name, stage.state))
            .collect::<Vec<_>>(),
        [
            ("Look", StageState::Done),
            ("Plan", StageState::Done),
            ("Build", StageState::Now),
            ("Check", StageState::Later),
            ("Review", StageState::Later),
        ]
    );
    assert_eq!(live::parse("{"), None);
    assert_eq!(live::parse("{}"), None);
    let bare = live::parse(r#"{"started":5}"#).expect("a job");
    assert!(bare.stages.is_empty());
    assert_eq!(bare.limit, None);
}

#[test]
fn the_newest_job_file_wins_and_other_files_do_not_count() {
    let project = tempfile::tempdir().expect("temp dir");
    assert_eq!(live::newest(project.path()), None);
    let folder = project.path().join(".saycode").join("runs").join("live");
    std::fs::create_dir_all(&folder).expect("folder");
    for (name, content) in [
        ("a.json", r#"{"started":10,"doing":"old"}"#),
        ("b.json", r#"{"started":20,"doing":"new"}"#),
        ("c.txt", r#"{"started":30,"doing":"not a job"}"#),
        ("d.json", "half written {"),
    ] {
        std::fs::write(folder.join(name), content).expect("file");
    }
    assert_eq!(
        live::newest(project.path()).map(|job| job.doing),
        Some("new".to_string())
    );
}

#[test]
fn a_proof_card_keeps_every_fact() {
    let lines = proof::card(CARD, /*width*/ 80, &letters()).expect("a card");
    let shown = text(&lines);
    for fact in [
        "v Done",
        "src/header.js  +12 -3",
        "src/pay.js  +4 -1  payments",
        "v node --test, passed at 14:02",
        "v npm run build, passed at 14:03",
        "! created an issue in Linear",
        ". Read from Linear, Sentry",
        "o the page on a real phone.",
        "It said 8 to 20 credits",
        "Used 14 credits of 30",
    ] {
        assert!(shown.contains(fact), "{fact} is missing in\n{shown}");
    }
    let bar = lines.last().expect("the bar").to_string();
    assert_eq!(
        (bar.matches('#').count(), bar.matches('.').count()),
        (28, 32)
    );
}

#[test]
fn a_card_with_open_wishes_never_says_not_finished() {
    let card = "Not finished: the key is missing\nStill open: Arabic too; a sitemap\nOnly you can do: sign in to the shop\nLeft over: src/a.js:4\nSayCode followed up 2 times so you did not have to.\nNot tested: nothing that SayCode knows of.";
    let shown = text(&proof::card(card, /*width*/ 80, &letters()).expect("a card"));
    for fact in [
        "o Still open",
        "the key is missing",
        "o Arabic too",
        "o a sitemap",
        "? Only you can do this: sign in to the shop",
        "Left over  src/a.js:4",
        "SayCode followed up 2 times so you did not have to.",
    ] {
        assert!(shown.contains(fact), "{fact} is missing in\n{shown}");
    }
    assert!(!shown.contains("Not finished"));
}

#[test]
fn a_page_of_the_companion_is_read_row_by_row() {
    let read = page::parse(
        r#"{"title":"Powered by","note":"For this project","rows":[
            {"name":"SayCode 1 Beta","text":"Your Saywork plan","now":true,"next":["powered","saycode1"]},
            {"name":"Codex","off":"Not installed\nhere"},{"text":"npm test"},{}]}"#,
    )
    .expect("a page");
    assert_eq!((read.title.as_str(), read.rows.len()), ("Powered by", 3));
    assert!(read.rows[0].now);
    assert_eq!(read.rows[0].next, ["powered", "saycode1"]);
    assert_eq!(read.rows[1].off.as_deref(), Some("Not installed here"));
    assert_eq!(read.rows[2].name, "npm test");
    assert_eq!(page::parse("Unknown command: screen"), None);
    assert_eq!(page::parse("{}"), None);
}

#[test]
fn text_that_is_not_a_card_stays_as_it_came() {
    for message in [
        "Done",
        "Done: the build is green",
        "Changed: a.js (+1 -0)",
        "Done\nI also think: this is fine",
        "",
    ] {
        assert!(
            proof::card(message, /*width*/ 80, &letters()).is_none(),
            "{message}"
        );
    }
    let around = format!("A note first.\n\n{CARD}\n\nA risk after.");
    let shown = text(&proof::card(&around, /*width*/ 80, &letters()).expect("a card"));
    assert!(shown.starts_with("  A note first."));
    assert!(shown.ends_with("  A risk after."));
}

#[test]
fn the_question_shows_every_word_at_every_width() {
    for width in [24, 40, 80, 120, 160] {
        let lines = question::lines(QUESTION, width, &letters()).expect("a question");
        assert!(lines.iter().all(|line| line.width() <= width), "{width}");
        let shown = text(&lines).replace("| ", " ").replace('|', " ");
        let mut missing = words(QUESTION);
        let found: HashSet<String> = words(&shown).into_iter().collect();
        missing.retain(|word| !found.contains(word));
        assert_eq!(missing, Vec::<String>::new(), "{width}");
        assert!(shown.contains("High risk."), "{width}");
    }
    assert!(question::lines("Which colour?", /*width*/ 80, &letters()).is_none());
}

#[test]
fn deleting_says_that_it_cannot_be_undone() {
    let delete = QUESTION.replace("What: deploy", "What: delete");
    let shown = text(&question::lines(&delete, /*width*/ 80, &letters()).expect("a question"));
    assert!(shown.ends_with("! Cannot be undone"));
}

#[test]
fn rewind_lists_this_chat_and_nothing_already_taken_back() {
    let file = |turn: &str, thread: &str, undone: &str| {
        format!(
            r#"{{"v":1,"turn":"{turn}","thread":"{thread}","label":"fix the \"header\"\nnow","at":60000,"undone":{undone},
"files":{{"a":{{"file":"src/a.js"}},"b":{{"file":"src/b.js"}}}}}}"#
        )
    };
    let turn = rewind::parse(&file("t-1", "chat", "false"), "chat").expect("a turn");
    assert_eq!(turn.label, r#"fix the "header" now"#);
    assert_eq!(
        rewind::describe(&turn, /*now_ms*/ 200_000),
        "2 files, 2 min ago"
    );
    assert!(rewind::request(&turn).contains("(turn t-1)"));
    assert_eq!(rewind::parse(&file("t-1", "other", "false"), "chat"), None);
    assert_eq!(rewind::parse(&file("t-1", "chat", "true"), "chat"), None);
    assert_eq!(
        rewind::parse(&file("t 1; rm", "chat", "false"), "chat"),
        None
    );
}

#[test]
fn frames_are_printed_when_asked() {
    let Some(folder) = std::env::var_os("SAYCODE_FRAMES").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&folder).expect("folder");
    for (name, look) in [("signs", full()), ("letters", letters())] {
        for width in [80, 120, 160] {
            let mut out = vec![Line::from("LIGHTS")];
            for kind in LIGHTS {
                let mut picture = strip(kind, Some(Duration::from_millis(450)), &look);
                picture.push(format!("  {kind:?}").into());
                out.push(Line::from(picture));
            }
            out.extend([Line::default(), Line::from("STAGES")]);
            out.extend(track(&stages(), /*running*/ None, width, &look));
            out.extend([Line::default(), Line::from("QUESTION")]);
            out.extend(question::lines(QUESTION, width, &look).expect("a question"));
            out.push(question::hidden_rows(/*hidden*/ 7));
            out.extend([Line::default(), Line::from("PROOF CARD")]);
            out.extend(proof::card(CARD, width, &look).expect("a card"));
            std::fs::write(folder.join(format!("{name}-{width}.txt")), text(&out)).expect("frame");
        }
    }
}
