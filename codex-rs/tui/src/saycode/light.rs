//! The pixel light: braille dots, three rows high. What moves says what SayCode is doing, also without colour.
//! The same pictures as the extension's light, in whole numbers only: docs/design/saycode-final/term/light.js draws
//! them dot for dot, and the expected pictures in the tests come from it.

use std::time::Duration;

use ratatui::text::Span;

use super::look::Look;
use super::look::Tone;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Light {
    /// Pixels gather in the middle.
    GettingReady,
    /// Pixels flow along two streams.
    Thinking,
    /// A column goes along the lines.
    Reading,
    /// Lines that fill up.
    Writing,
    /// Row after row is passed.
    Checking,
    /// A frame that looks at one place after the other.
    Reviewing,
    /// A pink pulse.
    NeedsYou,
    Done,
    Failed,
    Stopped,
    Waiting,
}

/// Cells of the light beside the working line, and of the one in a list or on a card.
const STRIP: usize = 6;
const SMALL: usize = 2;
/// The moment a moving light shows when nothing may move.
const STILL: usize = 1200;

/// The light of a list or a card. `running` is how long the work has been going, or None for a picture that stands still.
pub(crate) fn light(kind: Light, running: Option<Duration>, look: &Look) -> Span<'static> {
    let tone = tone(kind);
    if look.plain {
        return look.span(letter(kind, look), tone);
    }
    let text: String = cells(kind, moment(running), SMALL)
        .into_iter()
        .map(|(cell, _)| cell)
        .collect();
    look.span(text, tone)
}

/// The wide light beside the working line. A cell with a pink pixel is pink.
pub(crate) fn strip(kind: Light, running: Option<Duration>, look: &Look) -> Vec<Span<'static>> {
    if look.plain {
        return vec![look.span(letter(kind, look), tone(kind))];
    }
    cells(kind, moment(running), STRIP)
        .into_iter()
        .map(|(cell, pink)| {
            let tone = if pink { Tone::Accent } else { tone(kind) };
            look.span(cell.to_string(), tone)
        })
        .collect()
}

fn moment(running: Option<Duration>) -> usize {
    running.map_or(STILL, |running| running.as_millis() as usize)
}

fn tone(kind: Light) -> Tone {
    match kind {
        Light::Done => Tone::Good,
        Light::Failed => Tone::Bad,
        Light::NeedsYou => Tone::Accent,
        Light::Stopped | Light::Waiting => Tone::Quiet,
        Light::GettingReady
        | Light::Thinking
        | Light::Reading
        | Light::Writing
        | Light::Checking
        | Light::Reviewing => Tone::Strong,
    }
}

fn letter(kind: Light, look: &Look) -> &'static str {
    match kind {
        Light::Done => look.passed(),
        Light::Failed => look.failed(),
        Light::NeedsYou => "?",
        Light::Stopped => "-",
        Light::Waiting => look.open(),
        Light::GettingReady
        | Light::Thinking
        | Light::Reading
        | Light::Writing
        | Light::Checking
        | Light::Reviewing => "*",
    }
}

/// A number from 0 to 255 that is always the same for the same pixel.
fn seed(pixel: usize, use_for: usize) -> usize {
    let mixed = (pixel * 73 + use_for * 151 + 17) as u32;
    (mixed.wrapping_mul(0x9e37_79b1) >> 24) as usize
}

/// The lit dots of `cols` by three, row after row: None is dark, Some(true) is pink.
fn dots(kind: Light, ms: usize, cols: usize) -> Vec<Option<bool>> {
    const WAVE: [usize; 6] = [1, 0, 0, 1, 2, 2];
    let mut on = vec![None; cols * 3];
    let mut put = |x: usize, y: usize, pink: bool| {
        if x < cols && y < 3 {
            let dot = &mut on[y * cols + x];
            *dot = Some(pink || *dot == Some(true));
        }
    };
    let every = (0..3).flat_map(|y| (0..cols).map(move |x| (x, y)));
    let middle = cols / 2;
    match kind {
        Light::GettingReady => {
            for pixel in 0..cols.max(8) {
                let way = (ms / 4 + seed(pixel, /*use_for*/ 1)) % 256;
                let away = middle - 1 - way * middle / 256;
                let x = if pixel % 2 == 1 {
                    middle + away
                } else {
                    middle - 1 - away
                };
                let y = if way < 150 {
                    (seed(pixel, /*use_for*/ 2) + ms / 100) % 3
                } else {
                    1
                };
                put(x, y, pixel % 7 == 3);
            }
        }
        Light::Thinking => {
            let sway = if cols < 8 { 100 } else { 500 };
            for pixel in 0..cols.max(8) {
                let pace = 45 + seed(pixel, /*use_for*/ 1) / 6;
                let x = (ms / pace + seed(pixel, /*use_for*/ 2)) % (cols + 2);
                let y = WAVE[(x + ms / sway + pixel % 2 * 3) % 6];
                put(x, y, pixel % 7 == 3);
            }
        }
        Light::Reading => {
            let at = ms / 90 % (cols + 1);
            for (x, y) in every {
                if x == at {
                    put(x, y, y == 1);
                } else if x + 1 == at || (x + y * 2).is_multiple_of(4) {
                    put(x, y, /*pink*/ false);
                }
            }
        }
        Light::Writing => {
            let step = ms / 90;
            let at = step % cols;
            let line = step / cols;
            for (x, y) in every {
                if y == 2 && x == at {
                    put(x, y, /*pink*/ true);
                } else if (y < 2 || x < at) && (x + (line + y) * 5) % 7 != 6 {
                    put(x, y, /*pink*/ false);
                }
            }
        }
        Light::Checking => {
            let pace = if cols < 8 { 100 } else { 300 };
            let at = ms / pace % 3;
            for (x, y) in every {
                if y == at || (x + y).is_multiple_of(2) {
                    put(x, y, y == at && x == ms / 45 % cols);
                }
            }
        }
        Light::Reviewing => {
            let wide = if cols < 8 { 2 } else { 4 };
            let way = cols - wide;
            let step = ms / 100 % (way * 2);
            let left = if step <= way { step } else { way * 2 - step };
            for (x, y) in every {
                let lit = if (left..left + wide).contains(&x) {
                    x == left || x == left + wide - 1 || y != 1
                } else {
                    (x + y * 2).is_multiple_of(4)
                };
                if lit {
                    put(x, y, /*pink*/ false);
                }
            }
        }
        Light::NeedsYou => {
            let core = if cols < 8 { 0 } else { 1 };
            let ring = core + 1 + ms / 100 % (middle - core);
            for (x, y) in every {
                let away = ((2 * x + 1).abs_diff(cols) - 1) / 2 + y.abs_diff(1);
                if away <= core || away == ring {
                    put(x, y, /*pink*/ true);
                }
            }
        }
        Light::Waiting => {
            let at = ms / 100 % cols;
            for (x, y) in every {
                if (y == 1 && x.is_multiple_of(2)) || (y == 0 && x == at) {
                    put(x, y, /*pink*/ false);
                }
            }
        }
        Light::Done => {
            for (x, y) in [(0, 1), (1, 2), (2, 1), (3, 0)] {
                put(middle - 2 + x, y, /*pink*/ false);
            }
        }
        Light::Failed => {
            for (x, y) in [(0, 0), (1, 1), (2, 1), (3, 0), (0, 2), (3, 2)] {
                put(middle - 2 + x, y, /*pink*/ false);
            }
        }
        Light::Stopped => {
            for (x, y) in every {
                if (middle - 2..middle + 2).contains(&x)
                    && (x == middle - 2 || x == middle + 1 || y != 1)
                {
                    put(x, y, /*pink*/ false);
                }
            }
        }
    }
    on
}

/// Braille cells, each with whether it holds a pink pixel.
/// A cell is two dots wide. Its last row stays empty, so lights under each other never touch.
fn cells(kind: Light, ms: usize, count: usize) -> Vec<(char, bool)> {
    const DOTS: [[u32; 2]; 3] = [[1, 8], [2, 16], [4, 32]];
    let cols = count * 2;
    let on = dots(kind, ms, cols);
    (0..count)
        .map(|cell| {
            let mut code = 0x2800_u32;
            let mut pink = false;
            for (y, row) in DOTS.iter().enumerate() {
                for (x, bit) in row.iter().enumerate() {
                    if let Some(is_pink) = on[y * cols + cell * 2 + x] {
                        code |= bit;
                        pink |= is_pink;
                    }
                }
            }
            (char::from_u32(code).unwrap_or(' '), pink)
        })
        .collect()
}
