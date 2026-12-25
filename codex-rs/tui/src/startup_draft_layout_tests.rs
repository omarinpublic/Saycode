//! Verify provisional composer geometry while startup owns the terminal.

use super::*;

/// SayCode's wordmark is drawn in blocks; upstream's blossom was drawn in dots.
fn has_wordmark(buffer: &Buffer) -> bool {
    assert!(!buffer.content.iter().any(|cell| {
        cell.symbol()
            .chars()
            .any(|ch| ('\u{2801}'..='\u{28ff}').contains(&ch))
    }));
    buffer.content.iter().any(|cell| cell.symbol() == "█")
}

#[test]
fn owned_startup_keeps_the_live_bottom_geometry() {
    let mut pump = crate::startup_draft::tests::quiet_startup_test_pump();
    pump.bottom_pane.set_status_line_enabled(/*enabled*/ true);
    pump.bottom_pane
        .set_composer_text("first line\nsecond line".into(), Vec::new(), Vec::new());
    pump.bottom_pane.set_footer_hint_override(Some(vec![
        ("Waiting for startup".into(), String::new()),
        ("esc".into(), "cancel".into()),
    ]));
    let layout = OwnedStartupLayout::new(&pump);
    let area = Rect::new(
        /*x*/ 0, /*y*/ 0, /*width*/ 48, /*height*/ 16,
    );
    let mut buffer = Buffer::empty(area);
    layout.render(area, &mut buffer);
    let frame = (area.y..area.bottom())
        .map(|y| {
            (area.x..area.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    insta::assert_snapshot!(
        "owned_startup_layout",
        format!("cursor={:?}\n{frame}", layout.cursor_pos(area))
            .replace(crate::version::CODEX_CLI_VERSION, "<VERSION>")
    );
}

#[test]
fn new_startup_decoration_tracks_draft_and_session_action() {
    let mut pump = crate::startup_draft::tests::quiet_startup_test_pump();
    let area = Rect::new(
        /*x*/ 0, /*y*/ 0, /*width*/ 80, /*height*/ 32,
    );
    let mut wordmark_visible = Vec::new();
    for (draft, action, pending) in [
        ("", StartupDraftSessionAction::New, false),
        (" ", StartupDraftSessionAction::New, false),
        ("", StartupDraftSessionAction::New, false),
        ("", StartupDraftSessionAction::New, true),
        ("", StartupDraftSessionAction::Resume, false),
        ("", StartupDraftSessionAction::Fork, false),
        ("", StartupDraftSessionAction::NewWhileRunning, false),
    ] {
        pump.session_action = action;
        pump.submission_pending = pending;
        pump.bottom_pane
            .set_composer_text(draft.into(), Vec::new(), Vec::new());
        let layout = OwnedStartupLayout::new(&pump);
        let mut buffer = Buffer::empty(area);
        layout.render(area, &mut buffer);
        wordmark_visible.push(has_wordmark(&buffer));
    }
    assert_eq!(
        wordmark_visible,
        [true, false, true, false, false, false, true]
    );
}

#[tokio::test]
async fn configured_welcome_opt_out_hides_the_wordmark() -> anyhow::Result<()> {
    use clap::Parser;
    use codex_config::LoaderOverrides;
    use crossterm::event::KeyModifiers;
    use crossterm::event::MouseButton;
    use crossterm::event::MouseEvent;
    use crossterm::event::MouseEventKind;
    let codex_home = tempfile::tempdir()?;
    let cli = crate::Cli::try_parse_from(["codex"])?;
    let area = Rect::new(
        /*x*/ 0, /*y*/ 0, /*width*/ 80, /*height*/ 44,
    );
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 40,
        row: 22,
        modifiers: KeyModifiers::NONE,
    };
    for (settings, shown) in [
        ("", true),
        ("[tui]\nanimations = false\n", true),
        ("[tui.effects]\nwelcome = false\n", false),
        (
            "[tui]\nanimations = false\n[tui.effects]\nwelcome = false\n",
            false,
        ),
    ] {
        std::fs::write(codex_home.path().join("config.toml"), settings)?;
        let presentation = crate::startup_presentation::load(
            &cli,
            codex_home.path(),
            LoaderOverrides {
                ignore_project_config: true,
                ..LoaderOverrides::without_managed_config_for_tests()
            },
            Vec::new(),
            /*config_cwd*/ None,
        )
        .await?;
        let mut pump = crate::startup_draft::tests::quiet_startup_test_pump();
        // The provisional frame uses the bootstrap value; subsequent frames use effective config.
        pump.motion = presentation.screen.welcome_motion;
        for effective in [false, true] {
            if effective {
                pump.apply_settings(&presentation.local_settings, codex_home.path());
            }
            let mut buffer = Buffer::empty(area);
            OwnedStartupLayout::new(&pump).render(area, &mut buffer);
            assert_eq!(
                has_wordmark(&buffer),
                shown,
                "settings: {settings}, effective: {effective}"
            );
            assert!(!pump.blossom.borrow_mut().handle_mouse(click));
        }
    }
    Ok(())
}
