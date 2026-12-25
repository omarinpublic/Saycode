//! SayCode's yes or no question. The companion sends it in one fixed form (`questionText` in its approvals.mjs):
//!
//! ```text
//! <title>
//!
//! What: deploy (high risk)
//! Where: <target>
//!
//! Exactly this:
//! <every word of what will happen>
//! ```
//!
//! This only gives it colours and a side line. Every word stays, and nothing here decides anything.

use ratatui::text::Line;

use super::light::Light;
use super::light::light;
use super::look::Look;
use super::look::Tone;
use super::look::rows;

pub(crate) fn lines(message: &str, width: usize, look: &Look) -> Option<Vec<Line<'static>>> {
    let (head, content) = message.split_once("\n\nExactly this:\n")?;
    let (title, facts) = head.split_once("\n\nWhat: ")?;
    let (what, place) = facts.split_once("\nWhere: ")?;
    let mut out = Vec::new();
    let mut push = |start: Vec<_>, text: &str, tone| {
        for line in text.split('\n') {
            // A tab has no width of its own in a terminal cell.
            let line = line.replace('\t', "    ");
            out.extend(rows(start.clone(), look.span(line, tone), width));
        }
    };
    let light = light(Light::NeedsYou, /*running*/ None, look);
    push(vec![light, " ".into()], title, Tone::Strong);
    push(vec![look.span("What: ", Tone::Quiet)], what, Tone::Text);
    push(vec![look.span("Where: ", Tone::Quiet)], place, Tone::Text);
    push(Vec::new(), "", Tone::Text);
    push(Vec::new(), "Exactly this:", Tone::Quiet);
    push(
        vec![look.span(format!("{} ", look.side()), Tone::Accent)],
        content,
        Tone::Text,
    );
    if what.starts_with("delete ") {
        push(Vec::new(), "", Tone::Text);
        push(Vec::new(), "! Cannot be undone", Tone::Care);
    } else if what.contains("(high risk)") {
        push(Vec::new(), "", Tone::Text);
        push(
            Vec::new(),
            "! High risk. Read it before you say yes",
            Tone::Care,
        );
    }
    Some(out)
}

/// In place of the last row when a question is taller than the room it has: nobody says yes to text they cannot see.
pub(crate) fn hidden_rows(hidden: usize) -> Line<'static> {
    Look::now()
        .span(
            format!("! {hidden} more rows. Make the window taller to read all of it"),
            Tone::Care,
        )
        .into()
}
