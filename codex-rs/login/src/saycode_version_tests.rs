use super::*;
use pretty_assertions::assert_eq;

fn installed(root: &Path, folder: &str, text: &str) -> PathBuf {
    let bin = root.join(folder);
    std::fs::create_dir_all(&bin).expect("folder");
    std::fs::write(root.join(FILE), text).expect("version.json");
    bin.join("saycode")
}

#[test]
fn saycode_version_comes_from_the_installers_file() {
    let root = tempfile::tempdir().expect("temp folder");
    let program = installed(
        root.path(),
        "bin",
        r#"{"version":"3.0.0-beta.13","engine":"x"}"#,
    );
    assert_eq!(version_beside(&program), Some("3.0.0-beta.13".to_string()));
    // Beside the program itself, too, and that one counts first.
    std::fs::write(root.path().join("bin").join(FILE), r#"{"version":"3.1.0"}"#).expect("file");
    assert_eq!(version_beside(&program), Some("3.1.0".to_string()));
}

#[test]
fn saycode_version_reads_a_file_with_a_byte_order_mark() {
    let root = tempfile::tempdir().expect("temp folder");
    let program = installed(root.path(), "bin", "\u{feff}{\"version\":\"3.0.0\"}");
    assert_eq!(version_beside(&program), Some("3.0.0".to_string()));
}

#[test]
fn saycode_version_does_not_ask_a_strange_parent_folder() {
    let root = tempfile::tempdir().expect("temp folder");
    let program = installed(root.path(), "debug", r#"{"version":"9.9.9"}"#);
    assert_eq!(version_beside(&program), None);
}

#[test]
fn saycode_version_ignores_a_damaged_or_strange_file() {
    let root = tempfile::tempdir().expect("temp folder");
    for text in [
        "",
        "{",
        "[]",
        r#"{"version":3}"#,
        r#"{"version":""}"#,
        r#"{"version":"3.0.0\u001b[31m"}"#,
        r#"{"version":"3.0.0 and more"}"#,
        r#"{"version":"3.00000000000000000000000000000000000000000"}"#,
    ] {
        let program = installed(root.path(), "bin", text);
        assert_eq!(version_beside(&program), None, "{text}");
    }
}

#[test]
fn saycode_version_is_the_engines_without_an_installer() {
    assert_eq!(saycode_version(), env!("CARGO_PKG_VERSION"));
}
