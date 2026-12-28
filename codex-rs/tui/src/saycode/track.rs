//! The stages of a job as lines of cells. A finished stage is full. The one that runs shows a single cell, because
//! nobody knows how far it is; it never shows more than what really happened.

use std::time::Duration;

use ratatui::text::Line;
use ratatui::text::Span;

use super::live::Stage;
use super::live::StageState;
use super::look::Look;
use super::look::Tone;

const GAP: usize = 2;
/// Below this the window shows only the chat and the box.
pub(crate) const NARROWEST: usize = 40;

pub(crate) fn track(
    stages: &[Stage],
    running: Option<Duration>,
    width: usize,
    look: &Look,
) -> Vec<Line<'static>> {
    if stages.is_empty() || width < NARROWEST {
        return Vec::new();
    }
    let each = (width / stages.len()).saturating_sub(GAP).min(16);
    if each < 6 {
        // No room for a column each: only where it is now, in words.
        return stages
            .iter()
            .position(|stage| stage.state == StageState::Now)
            .map(|at| {
                Line::from(vec![
                    look.span(stages[at].name, Tone::Strong),
                    look.span(
                        format!("  step {} of {}", at + 1, stages.len()),
                        Tone::Quiet,
                    ),
                ])
            })
            .into_iter()
            .collect();
    }
    let mut names = Vec::new();
    let mut cells: Vec<Span<'static>> = Vec::new();
    for stage in stages {
        let now = stage.state == StageState::Now;
        names.push(look.span(
            format!("{:<width$}", stage.name, width = each + GAP),
            if now { Tone::Strong } else { Tone::Quiet },
        ));
        let (lit, tone) = match stage.state {
            StageState::Done => (each, Tone::Good),
            // The last lit cell turns faint and back, once a second.
            StageState::Now if running.is_some_and(|running| running.subsec_millis() >= 500) => {
                (1, Tone::Faint)
            }
            StageState::Now => (1, Tone::Strong),
            StageState::Later => (0, Tone::Unlit),
        };
        cells.push(look.span(look.lit_cell().repeat(lit), tone));
        cells.push(look.span(look.unlit_cell().repeat(each - lit), Tone::Unlit));
        cells.push(" ".repeat(GAP).into());
    }
    vec![Line::from(names), Line::from(cells)]
}
