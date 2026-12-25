use super::*;
use pretty_assertions::assert_eq;
use std::path::PathBuf;

fn light() -> WindowsSandboxConfig {
    WindowsSandboxConfig {
        mxc_selected: false,
        mode: Some(WindowsSandboxSetupMode::Unelevated),
        requirements: Some(None),
    }
}

fn installed(root: &Path) -> PathBuf {
    for name in PROGRAMS {
        std::fs::write(root.join(name), "").expect("program");
    }
    root.join("saycode.exe")
}

#[test]
fn saycode_fence_is_asked_about_once_and_then_told() {
    let (bin, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let program = installed(bin.path());
    let start = |may_ask| {
        next(
            &light(),
            /*full_access*/ false,
            may_ask,
            Some(&program),
            home.path(),
        )
    };
    // Something else is open: the question waits for another start.
    assert_eq!(start(false), Next::Say(LIGHT));
    assert_eq!(start(true), Next::Ask);
    assert_eq!(start(true), Next::Say(LIGHT));
}

#[test]
fn saycode_fence_without_its_programs_is_not_offered() {
    let (bin, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let program = bin.path().join("saycode.exe");
    std::fs::write(bin.path().join(PROGRAMS[0]), "").unwrap();
    assert_eq!(
        next(
            &light(),
            /*full_access*/ false,
            /*may_ask*/ true,
            Some(&program),
            home.path()
        ),
        Next::Say(LIGHT_ONLY)
    );
    assert!(!home.path().join(ASKED).exists());
}

#[test]
fn saycode_fence_says_nothing_where_it_is_full_or_not_the_persons_choice() {
    let (bin, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let program = installed(bin.path());
    let ask = |config: &WindowsSandboxConfig, full_access| {
        next(
            config,
            full_access,
            /*may_ask*/ true,
            Some(&program),
            home.path(),
        )
    };
    let mut full = light();
    full.mode = Some(WindowsSandboxSetupMode::Elevated);
    let mut organization = light();
    organization.requirements = Some(Some(vec![WindowsSandboxSetupMode::Unelevated]));
    assert_eq!(ask(&full, true), Next::Nothing);
    // The first command takes long, so that is said once.
    assert_eq!(ask(&full, false), Next::Say(FULL_FIRST));
    assert_eq!(ask(&full, false), Next::Nothing);
    assert_eq!(ask(&organization, false), Next::Nothing);
    assert_eq!(ask(&light(), true), Next::Nothing);
    assert!(!home.path().join(ASKED).exists());
}

#[test]
fn saycode_fence_setup_is_marked_as_only_that() {
    assert_eq!(preset().map(|preset| preset.id), Some(FENCE_ONLY));
}
