//! The pixel light: two braille cells, four by three dots. What moves says what SayCode is doing, also without colour.

use std::time::Duration;

use ratatui::text::Span;

use super::look::Look;
use super::look::Tone;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Light {
    /// A column that moves.
    Reading,
    /// Dots that fill up.
    Writing,
    /// A row that moves.
    Checking,
    /// Every fourth dot.
    Reviewing,
    Done,
    Failed,
    Stopped,
    Waiting,
}

/// `running` is how long the work has been going, or None for a picture that stands still.
pub(crate) fn light(kind: Light, running: Option<Duration>, look: &Look) -> Span<'static> {
    let tone = match kind {
        Light::Done => Tone::Good,
        Light::Failed => Tone::Bad,
        Light::Stopped | Light::Waiting => Tone::Quiet,
        Light::Reading | Light::Writing | Light::Checking | Light::Reviewing => Tone::Strong,
    };
    if look.plain {
        let letter = match kind {
            Light::Done => look.passed(),
            Light::Failed => look.failed(),
            Light::Stopped => "-",
            Light::Waiting => look.open(),
            Light::Reading | Light::Writing | Light::Checking | Light::Reviewing => "*",
        };
        return look.span(letter, tone);
    }
    let ms = running.map(|running| running.as_millis() as usize);
    let on = |x: usize, y: usize| match kind {
        Light::Failed => (x + y).is_multiple_of(2),
        Light::Stopped => x == 0 || x == 3 || y != 1,
        Light::Waiting => y == 1 && (x == 1 || x == 2),
        Light::Done => matches!((x, y), (0, 1) | (1, 2) | (2, 1) | (3, 0)),
        Light::Reading => ms.is_none_or(|ms| x == ms / 200 % 4),
        Light::Checking => ms.is_none_or(|ms| y == ms / 300 % 3),
        Light::Reviewing => ms.is_none_or(|ms| (x + y) % 4 == ms / 200 % 4),
        Light::Writing => ms.is_none_or(|ms| y * 4 + x <= ms / 150 % 15),
    };
    // A braille cell is two dots wide. Its last row stays empty, so lights under each other never touch.
    const DOTS: [[u32; 2]; 3] = [[1, 8], [2, 16], [4, 32]];
    let text: String = [0, 2]
        .into_iter()
        .filter_map(|left| {
            let mut dots = 0_u32;
            for (y, row) in DOTS.iter().enumerate() {
                for (x, dot) in row.iter().enumerate() {
                    if on(left + x, y) {
                        dots |= dot;
                    }
                }
            }
            char::from_u32(0x2800 + dots)
        })
        .collect();
    look.span(text, tone)
}
