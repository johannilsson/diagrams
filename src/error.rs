//! What is wrong with a source, and where: the line and column, and that line
//! with a mark under the part that is wrong.

use crate::svg;
use std::fmt;
use std::ops::Range;
use std::path::Path;

/// Why a source cannot be drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    message: String,
    at: Option<At>,
}

/// A place in a source, both counted from 1; the column in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Location {
    /// The line, counted from 1.
    pub line: usize,
    /// The column on that line, in characters, counted from 1.
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct At {
    location: Location,
    /// The whole line the error is on, and how many of its characters to mark.
    text: String,
    width: usize,
}

impl Error {
    pub(crate) fn new(message: impl Into<String>) -> Error {
        Error { message: message.into(), at: None }
    }

    /// An error about the bytes `span` of `src`.
    pub(crate) fn at(src: &str, span: Range<usize>, message: impl Into<String>) -> Error {
        let start = floor_char_boundary(src, span.start.min(src.len()));
        let line_start = src[..start].rfind('\n').map_or(0, |i| i + 1);
        let line_end = src[start..].find('\n').map_or(src.len(), |i| start + i);
        let text = src[line_start..line_end].trim_end_matches('\r');
        let column = src[line_start..start].chars().count() + 1;
        let end = floor_char_boundary(src, span.end.clamp(start, line_end));
        let width = src[start..end].chars().count().max(1);
        let location = Location { line: src[..line_start].matches('\n').count() + 1, column };
        Error { message: message.into(), at: Some(At { location, text: text.to_string(), width }) }
    }

    /// The same error, said of a panel: `panel "Before": ...`.
    pub(crate) fn within_panel(mut self, title: &str) -> Error {
        self.message = format!("panel {title:?}: {}", self.message);
        self
    }

    /// What is wrong, without the place.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Where in the source, when the error is about one place in it.
    #[must_use]
    pub fn location(&self) -> Option<Location> {
        self.at.as_ref().map(|a| a.location)
    }

    /// The error as said of the file it is in, `file:line:column: message`, the
    /// way compilers write it, so editors can jump there.
    #[must_use]
    pub fn in_file<'a>(&'a self, file: &'a Path) -> InFile<'a> {
        InFile { error: self, file }
    }

    /// Writes the error after `place` when it has a location, or after
    /// `no_place` when it has none.
    fn write(&self, f: &mut fmt::Formatter<'_>, place: &str, no_place: &str) -> fmt::Result {
        let Some(at) = &self.at else { return write!(f, "{no_place}{}", visible(&self.message)) };
        let Location { line, column } = at.location;
        // The marks go under what is shown, where one character can be several.
        let mut chars = at.text.chars();
        let before = visible(&chars.by_ref().take(column - 1).collect::<String>());
        let marked = visible(&chars.by_ref().take(at.width).collect::<String>());
        let after = visible(chars.as_str());
        let gutter = " ".repeat(line.to_string().len());
        write!(
            f,
            "{place}{line}:{column}: {}\n{gutter} |\n{line} | {}\n{gutter} | {}{}",
            visible(&self.message),
            format_args!("{before}{marked}{after}"),
            " ".repeat(before.chars().count()),
            "^".repeat(marked.chars().count().max(1))
        )
    }
}

/// An [`Error`] with the file it is in: see [`Error::in_file`].
#[derive(Debug)]
pub struct InFile<'a> {
    error: &'a Error,
    file: &'a Path,
}

impl fmt::Display for InFile<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&visible(&self.file.display().to_string()))?;
        self.error.write(f, ":", ": ")
    }
}

/// `s` for a terminal, which would obey a control character: each is written as in Rust,
/// `\u{1b}`.
fn visible(s: &str) -> String {
    let show = |c: char| if c.is_control() || svg::is_unwritable(c) { c.escape_default().to_string() } else { c.to_string() };
    s.chars().map(show).collect()
}

fn floor_char_boundary(s: &str, mut i: usize) -> usize {
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// `line:column: message`, then the line itself with the wrong part marked; or
/// only the message, for an error about no one place.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f, "", "")
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_shows_its_line_and_marks_the_wrong_part() {
        let src = "a: A\na -> zz\n";
        let e = Error::at(src, 10..12, "no node has the id \"zz\"");
        assert_eq!(e.location(), Some(Location { line: 2, column: 6 }));
        assert_eq!(e.to_string(), "2:6: no node has the id \"zz\"\n  |\n2 | a -> zz\n  |      ^^");
    }

    #[test]
    fn columns_count_characters_and_a_span_past_its_line_is_cut_there() {
        let src = "név -> x\nb";
        let e = Error::at(src, 8..100, "m");
        assert_eq!(e.location(), Some(Location { line: 1, column: 8 }));
        assert!(e.to_string().ends_with("|        ^"), "{e}");
    }

    #[test]
    fn nothing_shown_reaches_the_terminal_as_a_control_character() {
        let e = Error::at("a\u{1b}[2J\tb\u{9b}c", 1..2, "m\u{1b}");
        assert_eq!(e.to_string(), "1:2: m\\u{1b}\n  |\n1 | a\\u{1b}[2J\\tb\\u{9b}c\n  |  ^^^^^^");
        let after_a_tab = Error::at("a\tb", 2..3, "m").to_string();
        assert!(after_a_tab.ends_with("1 | a\\tb\n  |    ^"), "the mark is under what is shown: {after_a_tab}");
        assert_eq!(Error::new("m\u{7}").in_file(Path::new("d\u{1b}\n")).to_string(), "d\\u{1b}\\n: m\\u{7}");
    }

    #[test]
    fn an_error_about_no_place_is_its_message() {
        assert_eq!(Error::new("m").within_panel("p").to_string(), "panel \"p\": m");
    }

    #[test]
    fn in_a_file_the_place_follows_the_file_name() {
        let file = Path::new("d/a.diagram");
        assert_eq!(Error::new("m").in_file(file).to_string(), "d/a.diagram: m");
        let e = Error::at("a: A\n", 0..1, "m");
        assert_eq!(e.in_file(file).to_string(), format!("d/a.diagram:{e}"));
        assert!(e.in_file(file).to_string().starts_with("d/a.diagram:1:1: m\n"), "{}", e.in_file(file));
    }
}
