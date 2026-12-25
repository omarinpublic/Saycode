//! What the working line adds: the light, words for a silent wait, and the stages of a running job.
//! A child of status_indicator_widget.rs, so upstream's line needs only a few calls.

use std::time::Duration;
use std::time::Instant;

use ratatui::text::Line;
use ratatui::text::Span;

use super::StatusIndicatorWidget;
use crate::motion::MotionMode;
use crate::saycode::light::Light;
use crate::saycode::light::strip;
use crate::saycode::live::LiveJob;
use crate::saycode::live::StageState;
use crate::saycode::live::job_in_turn;
use crate::saycode::look::Look;
use crate::saycode::look::Tone;
use crate::saycode::track::track;
use crate::text_formatting::capitalize_first;

/// A silent screen is never longer than this.
pub(super) const QUIET: Duration = Duration::from_secs(5);
/// So long the light still gathers.
const READY: Duration = Duration::from_secs(2);
/// Upstream's word for "nothing special to say".
const NOTHING_TO_SAY: &str = "Working";

pub(super) struct Work {
    pub(super) light: Option<Vec<Span<'static>>>,
    /// In place of upstream's "Working".
    pub(super) header: Option<String>,
    job: Option<LiveJob>,
    running: Option<Duration>,
    look: Look,
}

impl Work {
    pub(super) fn now(
        row: &StatusIndicatorWidget,
        turn: Duration,
        now: Instant,
        motion: MotionMode,
    ) -> Self {
        Self::of(
            row,
            job_in_turn(turn),
            now,
            (motion == MotionMode::Animated).then_some(turn),
            Look::now(),
        )
    }

    pub(super) fn of(
        row: &StatusIndicatorWidget,
        job: Option<LiveJob>,
        now: Instant,
        running: Option<Duration>,
        look: Look,
    ) -> Self {
        let quiet = row
            .quiet_since
            .map(|since| now.saturating_duration_since(since))
            .filter(|quiet| *quiet >= QUIET);
        let header = if row.header != NOTHING_TO_SAY {
            None
        } else if let Some(job) = job.as_ref().filter(|job| !job.doing.is_empty()) {
            Some(capitalize_first(&job.doing))
        } else {
            quiet.map(|quiet| format!("Still thinking, {} s", quiet.as_secs()))
        };
        let turn = running.unwrap_or(READY);
        let stage = job
            .as_ref()
            .and_then(|job| {
                job.stages
                    .iter()
                    .find(|stage| stage.state == StageState::Now)
            })
            .map(|stage| stage.name);
        let kind = match stage {
            Some("Build" | "Fix") => Light::Writing,
            Some("Check") => Light::Checking,
            Some("Review") => Light::Reviewing,
            None if row.header.starts_with(WRITING) => Light::Writing,
            None if row.header == NOTHING_TO_SAY && turn < READY => Light::GettingReady,
            None if row.header == NOTHING_TO_SAY => Light::Thinking,
            _ => Light::Reading,
        };
        Self {
            // Without colour or drawn signs upstream's dot stays.
            light: (!look.plain).then(|| strip(kind, running, &look)),
            header,
            job,
            running,
            look,
        }
    }

    pub(super) fn stages(&self, width: usize) -> Vec<Line<'static>> {
        let Some(job) = &self.job else {
            return Vec::new();
        };
        let mut lines = track(&job.stages, self.running, width, &self.look);
        if lines.is_empty() {
            return lines;
        }
        lines.insert(/*index*/ 0, Line::default());
        if let Some(limit) = job.limit {
            lines.push(
                self.look
                    .span(format!("Stops at {limit} credits"), Tone::Quiet)
                    .into(),
            );
        }
        lines
    }
}

pub(crate) const WRITING: &str = "Writing a large file";

#[cfg(test)]
#[path = "work_tests.rs"]
mod tests;
