//! The opening screen (PATCHES.md #33): the wordmark among a few squares, what to do, and this project's last chats.
//! The drawing to match is `hero()` and `home` in docs/design/saycode-final/term/term.js.

use std::path::Path;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use codex_app_server_client::AppServerRequestHandle;
use codex_app_server_protocol::ClientRequest;
use codex_app_server_protocol::RequestId;
use codex_app_server_protocol::SortDirection;
use codex_app_server_protocol::Thread;
use codex_app_server_protocol::ThreadListCwdFilter;
use codex_app_server_protocol::ThreadListParams;
use codex_app_server_protocol::ThreadListResponse;
use codex_app_server_protocol::ThreadSortKey;
use codex_app_server_protocol::ThreadStatus;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::text::Span;
use ratatui::widgets::Widget;
use uuid::Uuid;

use super::light::Light;
use super::light::light;
use super::live::one_line;
use super::look::Look;
use super::look::Tone;
use crate::line_truncation::truncate_line_with_ellipsis_if_overflow;
use crate::tui::FrameRequester;

const SAY: [&str; 5] = [
    "████ ████ █  █",
    "█    █  █ █  █",
    "████ ████ ████",
    "   █ █  █  █  ",
    "████ █  █  █  ",
];
const CODE: [&str; 5] = [
    "████ ████ ███  ████",
    "█    █  █ █  █ █   ",
    "█    █  █ █  █ ███ ",
    "█    █  █ █  █ █   ",
    "████ ████ ███  ████",
];
const DO: &str = "Say what to build.";
const THEN: &str = " It builds it, and checks it.";
/// From here on the letters are drawn twice as wide.
const WIDE: usize = 76;
const FIELD_ROWS: usize = 11;
const SQUARES: usize = 70;
const MOST_JOBS: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    pub(crate) title: String,
    pub(crate) running: bool,
    /// Seconds since 1970.
    pub(crate) at: i64,
}

static JOBS: Mutex<Vec<Job>> = Mutex::new(Vec::new());

fn set_jobs(jobs: Vec<Job>) {
    *JOBS.lock().unwrap_or_else(PoisonError::into_inner) = jobs;
}

/// Asks for the last chats of this folder and draws again when they are there. Without an answer there is no list.
pub(crate) fn load(handle: AppServerRequestHandle, project: &Path, frames: FrameRequester) {
    let project = project.display().to_string();
    tokio::spawn(async move {
        let answer = handle
            .request_typed::<ThreadListResponse>(ClientRequest::ThreadList {
                request_id: RequestId::String(Uuid::new_v4().to_string()),
                params: ThreadListParams {
                    include_attached_threads: false,
                    current_account_only: false,
                    included_thread_ids: None,
                    excluded_thread_ids: None,
                    attached_to_thread_id: None,
                    originators: None,
                    cursor: None,
                    limit: Some(MOST_JOBS as u32 * 2),
                    sort_key: Some(ThreadSortKey::UpdatedAt),
                    sort_direction: Some(SortDirection::Desc),
                    model_providers: Some(Vec::new()),
                    source_kinds: None,
                    archived: Some(false),
                    section_id: None,
                    project_id: None,
                    parent_thread_id: None,
                    ancestor_thread_id: None,
                    cwd: Some(ThreadListCwdFilter::One(project)),
                    use_state_db_only: true,
                    search_term: None,
                },
            })
            .await;
        if let Ok(page) = answer {
            set_jobs(page.data.iter().filter_map(job).take(MOST_JOBS).collect());
            frames.schedule_frame();
        }
    });
}

fn job(thread: &Thread) -> Option<Job> {
    if thread.ephemeral || thread.parent_thread_id.is_some() {
        return None;
    }
    let title = one_line(thread.name.as_deref().unwrap_or(&thread.preview));
    (!title.is_empty()).then(|| Job {
        title,
        running: matches!(thread.status, ThreadStatus::Active { .. }),
        at: thread.updated_at,
    })
}

/// "now", "5m", "2h" or "3d".
pub(crate) fn age(at: i64, now: i64) -> String {
    match now.saturating_sub(at).max(0) {
        0..60 => "now".to_string(),
        seconds @ 60..3_600 => format!("{}m", seconds / 60),
        seconds @ 3_600..86_400 => format!("{}h", seconds / 3_600),
        seconds => format!("{}d", seconds / 86_400),
    }
}

/// Draws as much as there is room for: first the jobs give way, then the squares, then the wordmark.
pub(crate) fn paint(area: Rect, buffer: &mut Buffer) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64);
    let jobs = JOBS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let area = area.intersection(buffer.area);
    let lines = lines(
        &jobs,
        now,
        usize::from(area.width),
        usize::from(area.height),
        &Look::now(),
    );
    for (row, line) in (area.y..area.bottom()).zip(lines) {
        line.render(
            Rect {
                y: row,
                height: 1,
                ..area
            },
            buffer,
        );
    }
}

pub(crate) fn lines(
    jobs: &[Job],
    now: i64,
    width: usize,
    height: usize,
    look: &Look,
) -> Vec<Line<'static>> {
    let mut out = vec![Line::default()];
    let said = DO.chars().count() + THEN.chars().count();
    if width < said + 2 || height < 3 {
        return Vec::new();
    }
    if height > FIELD_ROWS && width > letters(width, 0).0 + 6 {
        out.extend(field(width, look));
    } else {
        out.push(centred_words(width, said, look));
    }
    let room = height.saturating_sub(out.len() + 3);
    if room > 0 && !jobs.is_empty() {
        out.push(Line::default());
        out.push(Line::from(vec![
            look.span("  Your jobs", Tone::Quiet),
            look.span("   /resume opens one", Tone::Faint),
        ]));
        out.extend(
            jobs.iter()
                .take(room)
                .map(|job| job_line(job, now, width, look)),
        );
    }
    out
}

fn centred_words(width: usize, said: usize, look: &Look) -> Line<'static> {
    Line::from(vec![
        Span::raw(" ".repeat((width - said) / 2)),
        look.span(DO, Tone::Strong),
        look.span(THEN, Tone::Quiet),
    ])
}

/// The width of the wordmark, and one row of it in its two halves.
fn letters(width: usize, row: usize) -> (usize, String, String) {
    let wide = width >= WIDE;
    let stretch = |text: &str| -> String {
        text.chars()
            .flat_map(|letter| std::iter::repeat_n(letter, if wide { 2 } else { 1 }))
            .collect()
    };
    let (say, code) = (stretch(SAY[row]), stretch(CODE[row]));
    let gap = if wide { 4 } else { 2 };
    (
        say.chars().count() + gap + code.chars().count(),
        say,
        code,
    )
}

fn field(width: usize, look: &Look) -> Vec<Line<'static>> {
    let mut cells = vec![vec![(' ', Tone::Text); width]; FIELD_ROWS];
    let word = letters(width, 0).0;
    let start = (width - word) / 2;
    // The places of the mock-up's squares, in whole numbers.
    if !look.plain {
        for square in 0..SQUARES {
            let x = (square * 618_034 % 1_000_000) * width / 1_000_000;
            let y = (square * 754_877 % 1_000_000) * FIELD_ROWS * 2 / 1_000_000;
            let row = y / 2;
            let over_word = (2..8).contains(&row) && x + 3 > start && x < start + word + 3;
            if over_word || row == FIELD_ROWS - 2 {
                continue;
            }
            let tone = match square * 13 % 9 {
                0 | 1 if x < width / 2 => Tone::Accent,
                0 | 1 => Tone::Good,
                _ => Tone::Unlit,
            };
            cells[row][x] = (if y % 2 == 1 { '▄' } else { '▀' }, tone);
        }
    }
    for row in 0..SAY.len() {
        let (_, say, code) = letters(width, row);
        for (x, letter) in say.chars().enumerate() {
            cells[row + 2][start + x] = (letter, Tone::Quiet);
        }
        let code_start = start + word - code.chars().count();
        for (x, letter) in code.chars().enumerate() {
            cells[row + 2][code_start + x] = (letter, Tone::Strong);
        }
    }
    let words = DO
        .chars()
        .map(|letter| (letter, Tone::Strong))
        .chain(THEN.chars().map(|letter| (letter, Tone::Quiet)));
    let from = (width - DO.chars().count() - THEN.chars().count()) / 2;
    for (x, cell) in words.enumerate() {
        cells[FIELD_ROWS - 2][from + x] = cell;
    }
    cells
        .into_iter()
        .map(|row| {
            let mut spans: Vec<Span<'static>> = Vec::new();
            for part in row.chunk_by(|a, b| a.1 == b.1) {
                let text: String = part.iter().map(|cell| cell.0).collect();
                spans.push(look.span(text, part[0].1));
            }
            Line::from(spans)
        })
        .collect()
}

fn job_line(job: &Job, now: i64, width: usize, look: &Look) -> Line<'static> {
    let (kind, word, tone) = if job.running {
        (Light::Writing, "Working", Tone::Strong)
    } else {
        (Light::Waiting, "", Tone::Text)
    };
    let end = format!("{word}{:>6}  ", age(job.at, now));
    let start = Line::from(vec![
        "  ".into(),
        light(kind, /*running*/ None, look),
        " ".into(),
        look.span(job.title.clone(), tone),
    ]);
    let mut line =
        truncate_line_with_ellipsis_if_overflow(start, width.saturating_sub(end.len() + 2));
    let gap = width.saturating_sub(line.width() + end.len());
    line.push_span(Span::raw(" ".repeat(gap)));
    line.push_span(look.span(end, Tone::Faint));
    line
}

/// The thin line above and below the message box.
pub(crate) fn rule(row: Rect, buffer: &mut Buffer) {
    let look = Look::now();
    let line = if look.plain { "-" } else { "─" };
    look.span(line.repeat(usize::from(row.width)), Tone::Unlit)
        .render(row, buffer);
}

/// What SayCode may do by itself, in the words of the app and the extension.
pub(crate) fn access_words(summary: &str) -> Option<&'static str> {
    if summary.starts_with("workspace-write") {
        Some("Works freely")
    } else if summary.starts_with("read-only") {
        Some("Only reads")
    } else {
        None
    }
}

#[cfg(test)]
#[path = "home_tests.rs"]
mod tests;
