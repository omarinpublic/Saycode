//! The proof card. The companion's done-gate sends it as text at the end of a turn (`proofCard` in its runrecord.mjs):
//! a title, then lines that each start with a known word. Here the same facts get rows, signs and colours. Text that is
//! not a card stays as it came.

use ratatui::text::Line;
use ratatui::text::Span;

use super::light::Light;
use super::light::light;
use super::look::Look;
use super::look::Tone;
use super::look::rows;

/// The card's word, the word a person reads and its light. The work goes on by itself, so nobody reads "Not finished".
const TITLES: [(&str, &str, Light); 6] = [
    ("Done", "Done", Light::Done),
    ("Stopped", "Stopped", Light::Stopped),
    ("Did not work", "Did not work", Light::Failed),
    ("Not finished", "Still open", Light::Waiting),
    ("Still open", "Still open", Light::Waiting),
    ("Changed, not proven", "Changed, not proven", Light::Waiting),
];
const LABELS: [&str; 15] = [
    "Changed",
    "Checked",
    "Still open",
    "Only you can do",
    "Left over",
    "Worked out again from the request",
    "Failing",
    "Pictures",
    "Changed in other apps",
    "Read from",
    "Seen",
    "Not tested",
    "Chosen for you",
    "Price range shown before",
    "Used",
];
const NOTHING_LEFT: &str = "nothing that SayCode knows of.";
/// The one line without a label: how often SayCode sent the agent back to work.
const FOLLOWED: &str = "SayCode followed up ";

/// Rows for a message that holds a card, or None when it holds none.
pub(crate) fn card(message: &str, width: usize, look: &Look) -> Option<Vec<Line<'static>>> {
    let parts: Vec<&str> = message.split("\n\n").collect();
    let at = parts.iter().position(|part| read_card(part).is_some())?;
    let mut out = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            out.push(Line::default());
        }
        match read_card(part) {
            Some(card) if index == at => draw(&card, width, look, &mut out),
            _ => {
                for line in part.lines() {
                    out.extend(rows(vec!["  ".into()], look.span(line, Tone::Quiet), width));
                }
            }
        }
    }
    Some(out)
}

struct Card<'a> {
    title: &'static str,
    light: Light,
    why: &'a str,
    facts: Vec<(&'static str, &'a str)>,
}

fn read_card(text: &str) -> Option<Card<'_>> {
    let mut lines = text.lines();
    let first = lines.next()?;
    let (word, title, light) = TITLES
        .into_iter()
        .find(|(word, _, _)| first == *word || first.starts_with(&format!("{word}: ")))?;
    let facts: Vec<_> = lines
        .map(|line| {
            if line.starts_with(FOLLOWED) {
                return Some((FOLLOWED, line));
            }
            let (label, fact) = line.split_once(": ")?;
            let label = LABELS.into_iter().find(|known| *known == label)?;
            Some((label, fact))
        })
        .collect::<Option<_>>()?;
    // One word alone, such as "Done", is not a card.
    if facts.is_empty() {
        return None;
    }
    Some(Card {
        title,
        light,
        why: first[word.len()..].trim_start_matches(": "),
        facts,
    })
}

fn draw(card: &Card<'_>, width: usize, look: &Look, out: &mut Vec<Line<'static>>) {
    out.push(Line::from(vec![
        light(card.light, /*running*/ None, look),
        " ".into(),
        look.span(card.title, Tone::Strong),
    ]));
    let quiet = |text: &str| look.span(text, Tone::Quiet);
    if !card.why.is_empty() {
        out.extend(rows(vec!["  ".into()], quiet(card.why), width));
    }
    out.push(Line::default());
    let sign = |sign: &str, tone| vec![look.span(format!("  {sign} "), tone)];
    for (label, fact) in &card.facts {
        match *label {
            "Checked" | "Failing" => {
                let start = if *label == "Checked" {
                    sign(look.passed(), Tone::Good)
                } else {
                    sign(look.failed(), Tone::Bad)
                };
                for claim in fact.split("; ") {
                    out.extend(rows(start.clone(), claim.to_string().into(), width));
                }
            }
            "Changed" => {
                for file in fact.split("), ") {
                    out.push(changed_file(file, width, look));
                }
            }
            "Still open" | "Only you can do" => {
                let (start, before) = if *label == "Still open" {
                    (sign(look.open(), Tone::Care), "")
                } else {
                    (sign("?", Tone::Accent), "Only you can do this: ")
                };
                for wish in fact.split("; ") {
                    out.extend(rows(start.clone(), format!("{before}{wish}").into(), width));
                }
            }
            "Changed in other apps" => {
                for change in fact.split("; ") {
                    out.extend(rows(
                        sign(look.changed(), Tone::Care),
                        change.to_string().into(),
                        width,
                    ));
                }
            }
            "Read from" => out.extend(rows(
                sign(look.read(), Tone::Faint),
                quiet(&format!("Read from {fact}")),
                width,
            )),
            "Not tested" if *fact == NOTHING_LEFT => {
                out.extend(rows(
                    vec!["  ".into()],
                    quiet("Nothing known is left untested."),
                    width,
                ));
            }
            "Not tested" => {
                out.push(Line::default());
                out.push(Line::from(vec![
                    "  ".into(),
                    look.span(*label, Tone::Strong),
                ]));
                out.extend(rows(
                    sign(look.open(), Tone::Care),
                    fact.to_string().into(),
                    width,
                ));
            }
            "Price range shown before" => {
                out.push(Line::default());
                out.extend(rows(
                    vec!["  ".into()],
                    quiet(&format!("It said {fact}")),
                    width,
                ));
            }
            FOLLOWED => out.extend(rows(vec!["  ".into()], quiet(fact), width)),
            "Used" => receipt(fact, width, look, out),
            _ => out.extend(rows(
                vec!["  ".into(), look.span(format!("{label}  "), Tone::Faint)],
                quiet(fact),
                width,
            )),
        }
    }
}

/// `src/app.js (+3 -1, sign-in`: the name, what it gained and lost, and the places that need care.
fn changed_file(text: &str, width: usize, look: &Look) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = vec!["  ".into()];
    let parsed = text.rsplit_once(" (+").and_then(|(name, rest)| {
        let rest = rest.trim_end_matches(')');
        let (counts, areas) = rest.split_once(", ").unwrap_or((rest, ""));
        let (add, del) = counts.split_once(" -")?;
        Some((name, add, del, areas))
    });
    match parsed {
        Some((name, add, del, areas)) => {
            spans.push(look.span(name, Tone::Text));
            spans.push(look.span(format!("  +{add}"), Tone::Good));
            spans.push(look.span(format!(" -{del}"), Tone::Bad));
            if !areas.is_empty() {
                spans.push(look.span(format!("  {areas}"), Tone::Care));
            }
        }
        None => spans.push(look.span(text, Tone::Quiet)),
    }
    crate::line_truncation::truncate_line_with_ellipsis_if_overflow(Line::from(spans), width)
}

/// `14 credits of 30`: the number and a bar up to the limit.
fn receipt(fact: &str, width: usize, look: &Look, out: &mut Vec<Line<'static>>) {
    out.push(Line::from(vec![
        "  ".into(),
        look.span(format!("Used {fact}"), Tone::Strong),
    ]));
    let numbers: Vec<f64> = fact
        .split_whitespace()
        .filter_map(|word| word.parse().ok())
        .collect();
    if let [used, limit] = numbers[..]
        && used >= 0.0
        && limit > 0.0
    {
        let all = width.saturating_sub(4).min(60);
        let lit = (used / limit * all as f64).round() as usize;
        let mut spans = vec!["  ".into()];
        spans.extend(look.cells(lit, all));
        out.push(Line::from(spans));
    }
}
