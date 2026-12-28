use super::*;
use pretty_assertions::assert_eq;

#[test]
fn the_person_reads_that_it_works_by_itself_and_only_a_yes_counts() {
    let words = words().unwrap();
    assert_eq!((words.v, words.lines.len()), (1, 4));
    assert!(words.lines[1].contains("in the background"));
    for (answer, yes) in [
        ("yes\n", true),
        ("Y\r\n", true),
        ("\n", false),
        ("no", false),
    ] {
        assert_eq!(is_yes(answer), yes, "{answer:?}");
    }
}

#[test]
fn a_yes_to_other_words_does_not_count() {
    let home = tempfile::tempdir().unwrap();
    assert!(!has_agreed(home.path(), /*version*/ 1));
    for (text, agreed) in [
        (r#"{"v":1,"at":5}"#, true),
        (r#"{"v":2}"#, false),
        ("", false),
    ] {
        std::fs::write(home.path().join(AGREED_FILE), text).unwrap();
        assert_eq!(
            has_agreed(home.path(), /*version*/ 1),
            agreed,
            "{text}"
        );
    }
}
