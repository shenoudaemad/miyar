//! ANSI styling, only when the caller asked for it or stdout is a terminal.

use std::io::IsTerminal;

#[derive(Clone, Copy)]
pub struct Style {
    pub enabled: bool,
}

impl Style {
    pub fn auto(force: Option<bool>) -> Style {
        let enabled = match force {
            Some(v) => v,
            None => std::io::stdout().is_terminal(),
        };
        Style { enabled }
    }

    fn paint(&self, code: &str, s: &str) -> String {
        if self.enabled {
            format!("\x1b[{}m{}\x1b[0m", code, s)
        } else {
            s.to_string()
        }
    }

    pub fn bold(&self, s: &str) -> String {
        self.paint("1", s)
    }

    pub fn dim(&self, s: &str) -> String {
        self.paint("2", s)
    }

    pub fn title(&self, s: &str) -> String {
        self.paint("1;36", s)
    }

    pub fn ok(&self, s: &str) -> String {
        self.paint("32", s)
    }

    pub fn bad(&self, s: &str) -> String {
        self.paint("31", s)
    }

    pub fn warn(&self, s: &str) -> String {
        self.paint("33", s)
    }

    pub fn note(&self, s: &str) -> String {
        self.paint("36", s)
    }
}
