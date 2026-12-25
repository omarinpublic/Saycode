//! Colours and signs: full colour, 256, 16 and none, on a dark or a light window.

use ratatui::style::Color;
use ratatui::style::Style;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::text::Span;

use crate::color::is_light;
use crate::terminal_palette::StdoutColorLevel;
use crate::terminal_palette::best_color_for_level;
use crate::terminal_palette::default_bg;
use crate::terminal_palette::effective_stdout_color_level;
use crate::wrapping::RtOptions;
use crate::wrapping::word_wrap_lines;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    /// The terminal's own text colour.
    Text,
    Strong,
    Quiet,
    Faint,
    /// Lines and cells that are not lit.
    Unlit,
    /// Pink: SayCode itself, and what waits for the person.
    Accent,
    Good,
    Bad,
    Care,
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    /// None when the terminal does not say its background: then only the theme's own colours are used.
    pub(crate) light: Option<bool>,
    pub(crate) level: StdoutColorLevel,
    /// Letters in place of drawn signs.
    pub(crate) plain: bool,
}

impl Look {
    pub(crate) fn now() -> Self {
        let level = effective_stdout_color_level();
        Self {
            light: default_bg().map(is_light),
            level,
            plain: level == StdoutColorLevel::Unknown || asks_for_letters(),
        }
    }

    pub(crate) fn style(&self, tone: Tone) -> Style {
        let style = Style::default();
        if tone == Tone::Text {
            return style;
        }
        let weight = match tone {
            Tone::Strong | Tone::Accent | Tone::Bad | Tone::Care => style.bold(),
            Tone::Faint | Tone::Unlit => style.dim(),
            Tone::Text | Tone::Quiet | Tone::Good => style,
        };
        match (self.level, self.light) {
            (StdoutColorLevel::Unknown, _) => weight,
            (StdoutColorLevel::Ansi16, _) | (_, None) => self.theme_colour(tone, weight),
            (level, Some(light)) => {
                let (dark_window, light_window) = match tone {
                    Tone::Text | Tone::Strong => ((242, 242, 242), (10, 10, 10)),
                    Tone::Quiet => ((150, 150, 154), (102, 102, 106)),
                    Tone::Faint => ((98, 98, 104), (130, 130, 136)),
                    Tone::Unlit => ((58, 58, 64), (218, 218, 222)),
                    Tone::Accent => ((255, 79, 139), (196, 29, 92)),
                    Tone::Good => ((69, 215, 162), (18, 138, 92)),
                    Tone::Bad => ((255, 123, 123), (198, 40, 40)),
                    Tone::Care => ((240, 194, 90), (138, 90, 0)),
                };
                let colour = if light { light_window } else { dark_window };
                let style = if tone == Tone::Strong {
                    style.bold()
                } else {
                    style
                };
                style.fg(best_color_for_level(colour, level))
            }
        }
    }

    /// The sixteen colours of the person's own theme. Bright ones only on a window known to be dark.
    fn theme_colour(&self, tone: Tone, weight: Style) -> Style {
        let dark = self.light == Some(false);
        match tone {
            Tone::Text | Tone::Strong | Tone::Quiet | Tone::Faint | Tone::Unlit => weight,
            Tone::Accent if dark => weight.fg(Color::LightMagenta),
            Tone::Accent => weight.fg(Color::Magenta),
            Tone::Good if dark => weight.fg(Color::LightGreen),
            Tone::Good => weight.fg(Color::Green),
            Tone::Bad if dark => weight.fg(Color::LightRed),
            Tone::Bad => weight.fg(Color::Red),
            Tone::Care if dark => weight.fg(Color::LightYellow),
            // Yellow disappears on a light window. The sign and the words stay.
            Tone::Care => weight,
        }
    }

    pub(crate) fn span(&self, text: impl Into<String>, tone: Tone) -> Span<'static> {
        Span::styled(text.into(), self.style(tone))
    }

    fn sign(&self, drawn: &'static str, letter: &'static str) -> &'static str {
        if self.plain { letter } else { drawn }
    }

    pub(crate) fn passed(&self) -> &'static str {
        self.sign("✓", "v")
    }

    pub(crate) fn failed(&self) -> &'static str {
        self.sign("✗", "x")
    }

    pub(crate) fn open(&self) -> &'static str {
        self.sign("○", "o")
    }

    pub(crate) fn read(&self) -> &'static str {
        self.sign("·", ".")
    }

    pub(crate) fn changed(&self) -> &'static str {
        self.sign("♦", "!")
    }

    pub(crate) fn side(&self) -> &'static str {
        self.sign("│", "|")
    }

    pub(crate) fn lit_cell(&self) -> &'static str {
        self.sign("▄", "#")
    }

    pub(crate) fn unlit_cell(&self) -> &'static str {
        self.sign("▄", ".")
    }

    pub(crate) fn cells(&self, lit: usize, all: usize) -> Vec<Span<'static>> {
        let lit = lit.min(all);
        vec![
            self.span(self.lit_cell().repeat(lit), Tone::Strong),
            self.span(self.unlit_cell().repeat(all - lit), Tone::Unlit),
        ]
    }
}

fn asks_for_letters() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        std::env::var_os("SAYCODE_ASCII").is_some_and(|value| value == "1")
            || std::env::var_os("TERM").is_some_and(|value| value == "linux")
    })
}

/// The coloured edge a plan has in its first two columns.
pub(crate) fn plan_edge() -> Span<'static> {
    let look = Look::now();
    if look.plain {
        "  ".into()
    } else {
        look.span("▌ ", Tone::Accent)
    }
}

/// `text` over as many rows as it needs. The first starts with `start`, the others under its text.
pub(crate) fn rows(
    start: Vec<Span<'static>>,
    text: Span<'static>,
    width: usize,
) -> Vec<Line<'static>> {
    let start = Line::from(start);
    let under = Line::from(" ".repeat(start.width()));
    word_wrap_lines(
        [Line::from(text)],
        RtOptions::new(width.max(start.width() + 8))
            .initial_indent(start)
            .subsequent_indent(under)
            .break_words(/*break_words*/ true),
    )
}
