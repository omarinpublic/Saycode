//! SayCode's small additions to the chat (PATCHES.md #14): saying what a long wait is for, and `/rewind`.

use std::time::Instant;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use codex_app_server_protocol::FileUpdateChange;
use codex_app_server_protocol::PatchChangeKind;

use super::*;
use crate::saycode::rewind;
use crate::status_indicator_widget::WRITING;

const LARGE_FILE: usize = 40;

impl ChatWidget {
    /// Something arrived from the engine.
    pub(super) fn saycode_heard(&mut self) {
        self.bottom_pane
            .saycode_wait(/*heard*/ true, Instant::now());
    }

    /// Before each picture: a running command or tool is not silence, it has its own row.
    pub(super) fn saycode_tick(&mut self) {
        if !self.bottom_pane.is_task_running() {
            return;
        }
        crate::saycode::live::set_project(self.config.cwd.as_path());
        let busy = !self.running_commands.is_empty() || self.transcript.active_cell.is_some();
        self.bottom_pane.saycode_wait(busy, Instant::now());
    }

    /// The engine tells how a change grows while it is being written.
    pub(super) fn on_patch_growing(&mut self, changes: &[FileUpdateChange]) {
        let lines: usize = changes
            .iter()
            .map(|change| match change.kind {
                PatchChangeKind::Add => change.diff.lines().count(),
                PatchChangeKind::Delete => 0,
                PatchChangeKind::Update { .. } => change
                    .diff
                    .lines()
                    .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
                    .count(),
            })
            .sum();
        if lines >= LARGE_FILE {
            self.set_status_header(format!("{WRITING}, {lines} lines so far"));
        }
    }

    pub(super) fn on_patch_written(&mut self) {
        if self
            .bottom_pane
            .status_widget()
            .is_some_and(|status| status.header().starts_with(WRITING))
        {
            self.restore_reasoning_status_header();
        }
    }

    pub(super) fn open_rewind(&mut self) {
        let thread = self.thread_id.map(|id| id.to_string()).unwrap_or_default();
        let turns = rewind::turns(self.config.cwd.as_path(), &thread);
        let mode = self
            .active_collaboration_mask
            .clone()
            .or_else(|| collaboration_modes::default_mask(self.model_catalog.as_ref()));
        let Some(mode) = mode.filter(|_| !turns.is_empty()) else {
            self.add_info_message(
                "SayCode has changed no files in this chat that it can take back.".to_string(),
                Some("Esc twice goes back in the conversation itself.".to_string()),
            );
            return;
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|now| now.as_millis() as u64)
            .unwrap_or_default();
        let items = turns
            .into_iter()
            .map(|turn| {
                let mode = mode.clone();
                let request = rewind::request(&turn);
                SelectionItem {
                    name: if turn.label.is_empty() {
                        "A turn without words".to_string()
                    } else {
                        turn.label.clone()
                    },
                    description: Some(rewind::describe(&turn, now)),
                    search_value: Some(turn.label.clone()),
                    actions: vec![Box::new(move |tx| {
                        tx.send(AppEvent::SubmitUserMessageWithMode {
                            text: request.clone(),
                            collaboration_mode: mode.clone(),
                        });
                    })],
                    dismiss_on_select: true,
                    ..Default::default()
                }
            })
            .collect();
        self.bottom_pane.show_selection_view(SelectionViewParams {
            title: Some("Go back to before".to_string()),
            subtitle: Some(
                "Puts files back as they were. Files you changed since are left alone and named."
                    .to_string(),
            ),
            footer_hint: Some(standard_popup_hint_line()),
            items,
            ..Default::default()
        });
        self.request_redraw();
    }
}
