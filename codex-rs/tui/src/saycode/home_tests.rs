use pretty_assertions::assert_eq;

use super::*;
use crate::terminal_palette::StdoutColorLevel;

fn full() -> Look {
    Look {
        light: Some(false),
        level: StdoutColorLevel::TrueColor,
        plain: false,
    }
}

fn job(title: &str, running: bool, at: i64) -> Job {
    Job {
        title: title.to_string(),
        running,
        at,
    }
}

fn text(lines: &[Line<'static>]) -> Vec<String> {
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn saycode_home_shows_the_wordmark_what_to_do_and_the_last_chats() {
    let jobs = [
        job("Add Arabic to the menu page", true, 9_990),
        job("Why is the build slow?", false, 2_000),
    ];
    let drawn = text(&lines(&jobs, 10_000, 110, 30, &full()));
    assert!(drawn.iter().any(|row| row.contains(&format!("{DO}{THEN}"))));
    assert!(drawn.iter().any(|row| row.contains("████████  ████████")));
    assert!(drawn.iter().any(|row| row.contains('▀')));
    let rows: Vec<_> = drawn
        .iter()
        .skip_while(|row| !row.contains("Your jobs"))
        .collect();
    assert_eq!(rows.len(), 3);
    assert!(rows[1].contains("Add Arabic to the menu page") && rows[1].contains("Working"));
    assert!(rows[1].trim_end().ends_with("now"));
    assert!(rows[2].trim_end().ends_with("2h"));
}

#[test]
fn saycode_home_stays_inside_every_window() {
    let long = "a very long title ".repeat(20);
    let jobs: Vec<_> = (0..9).map(|n| job(&long, n == 0, n)).collect();
    for look in [
        full(),
        Look {
            light: None,
            level: StdoutColorLevel::Unknown,
            plain: true,
        },
    ] {
        for width in 0..170 {
            for height in 0..40 {
                let drawn = lines(&jobs, 1_000_000, width, height, &look);
                assert!(
                    drawn.len() <= height,
                    "{width}x{height}: {} rows",
                    drawn.len()
                );
                for line in &drawn {
                    assert!(line.width() <= width, "{width}x{height}: {line}");
                }
            }
        }
    }
}

#[test]
fn saycode_home_without_chats_promises_no_list() {
    let drawn = text(&lines(&[], 0, 110, 30, &full()));
    assert!(!drawn.iter().any(|row| row.contains("Your jobs")));
}

#[test]
fn saycode_home_tells_ages_and_access_in_short_words() {
    let ages = [0, 59, 60, 3_599, 3_600, 86_399, 86_400].map(|gone| age(100_000 - gone, 100_000));
    assert_eq!(ages, ["now", "now", "1m", "59m", "1h", "23h", "1d"]);
    assert_eq!(age(200, 100), "now");
    assert_eq!(
        access_words("workspace-write [workdir] (network access enabled)"),
        Some("Works freely")
    );
    assert_eq!(access_words("read-only"), Some("Only reads"));
    assert_eq!(access_words("something else"), None);
}
