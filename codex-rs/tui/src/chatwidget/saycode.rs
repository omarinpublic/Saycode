//! SayCode's small additions to the chat (PATCHES.md #14, #31): saying what a long wait is for, `/rewind`, and the
//! companion's pages.

use std::time::Duration;
use std::time::Instant;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use codex_app_server_protocol::FileUpdateChange;
use codex_app_server_protocol::PatchChangeKind;
use codex_app_server_protocol::TurnModerationMetadataNotification;

use super::*;
use crate::saycode::page;
use crate::saycode::rewind;
use crate::status_indicator_widget::WRITING;

const LARGE_FILE: usize = 40;
const SWITCHING: &str = "Still no answer, trying another way";
const PAGE: &str = "saycode-page";

impl ChatWidget {
    /// Something arrived from the engine.
    pub(super) fn saycode_heard(&mut self) {
        self.bottom_pane
            .saycode_wait(/*heard*/ true, Instant::now());
    }

    /// The server's own line about the wait. It is no sign of an answer, so the wait goes on counting.
    pub(super) fn is_saycode_status(notification: &ServerNotification) -> bool {
        matches!(
            notification,
            ServerNotification::TurnModerationMetadata(told) if told.metadata.get("saycode").is_some()
        )
    }

    /// Shows what the step waits for, until the next thing arrives. False: the notification is about something else.
    pub(super) fn on_saycode_status(&mut self, told: &TurnModerationMetadataNotification) -> bool {
        let Some(status) = told.metadata.get("saycode") else {
            return false;
        };
        let this_turn = self.turn_lifecycle.agent_turn_running
            && self.last_turn_id() == Some(told.turn_id.as_str())
            && self
                .thread_id()
                .is_some_and(|id| id.to_string() == told.thread_id);
        // These have a line of their own that says more.
        let taken = self.status_state.compaction.is_some()
            || !self.status_state.pending_guardian_review_status.is_empty()
            || self.safety_recourse.is_some();
        if !this_turn || taken {
            return true;
        }
        let number = |name: &str| status.get(name).and_then(serde_json::Value::as_u64);
        let (header, silent) = match status.get("state").and_then(serde_json::Value::as_str) {
            // With "Working" the line says how long nothing has come, second by second (saycode/work.rs).
            Some("waiting") => ("Working".to_string(), number("seconds")),
            Some("switching") => (SWITCHING.to_string(), None),
            Some("writing") => match number("lines") {
                Some(lines) if lines >= LARGE_FILE as u64 => {
                    (format!("{WRITING}, {lines} lines so far"), None)
                }
                _ => return true,
            },
            _ => return true,
        };
        self.status_state.remember_retry_status_header();
        self.bottom_pane.ensure_status_indicator();
        self.set_status_header(header);
        if let Some(since) =
            silent.and_then(|seconds| Instant::now().checked_sub(Duration::from_secs(seconds)))
        {
            self.bottom_pane.saycode_wait(/*heard*/ true, since);
        }
        true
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

    /// `/day new ...`: the words behind the command go to the companion as they are.
    pub(super) fn open_saycode_page_with(&mut self, page: &str, given: &str) {
        self.open_saycode_page(
            std::iter::once(page)
                .chain(given.split_whitespace())
                .map(str::to_string)
                .collect(),
        );
    }

    pub(super) fn open_saycode_page(&mut self, words: Vec<String>) {
        let ask = page::new_ask();
        if !self
            .bottom_pane
            .replace_selection_view_if_active(PAGE, page_view(page::waiting()))
        {
            self.bottom_pane
                .show_selection_view(page_view(page::waiting()));
        }
        self.request_redraw();
        let project = self.config.cwd.as_path().to_path_buf();
        let chat = self.thread_id.map(|id| id.to_string()).unwrap_or_default();
        let tx = self.app_event_tx.clone();
        tokio::spawn(async move {
            let page = page::read(words, project, chat).await;
            tx.send(AppEvent::SaycodePage(page::Step::Show { ask, page }));
        });
    }

    pub(crate) fn on_saycode_page(&mut self, step: page::Step) {
        match step {
            page::Step::Ask(words) => self.open_saycode_page(words),
            // A page that was closed meanwhile, or asked again, does not come back by itself.
            page::Step::Show { ask, page } => {
                if page::is_newest(ask)
                    && self
                        .bottom_pane
                        .replace_selection_view_if_active(PAGE, page_view(page))
                {
                    self.request_redraw();
                }
            }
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

fn page_view(page: page::Page) -> SelectionViewParams {
    let items = page
        .rows
        .into_iter()
        .map(|row| {
            let next = row.next;
            SelectionItem {
                search_value: Some(format!("{} {}", row.name, row.text)),
                name: row.name,
                description: Some(row.text).filter(|text| !text.is_empty()),
                is_current: row.now,
                // A row that only says something cannot be chosen.
                is_disabled: next.is_empty(),
                disabled_reason: row.off,
                actions: vec![Box::new(move |tx| {
                    tx.send(AppEvent::SaycodePage(page::Step::Ask(next.clone())));
                })],
                ..Default::default()
            }
        })
        .collect::<Vec<_>>();
    SelectionViewParams {
        view_id: Some(PAGE),
        title: Some(page.title),
        subtitle: Some(page.note).filter(|note| !note.is_empty()),
        footer_hint: Some(standard_popup_hint_line()),
        // Long lists, such as models, are searched by typing.
        is_searchable: items.len() > 12,
        items,
        ..Default::default()
    }
}
