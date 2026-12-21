//! What is wrong with a source, and where: the line and column, and that line
//! with a mark under the part that is wrong.

use std::fmt;
use std::ops::Range;

/// Why a source cannot be drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    message: String,
    at: Option<At>,
}

/// A place in a source, both counted from 1; the column in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub line: usize,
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

    /// The same error, said of a part of the diagram: `panel "Before": ...`.
    pub(crate) fn within(mut self, what: &str) -> Error {
        self.message = format!("{what}: {}", self.message);
        self
    }

    /// What is wrong, without the place.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Where in the source, when the error is about one place in it.
    pub fn location(&self) -> Option<Location> {
        self.at.as_ref().map(|a| a.location)
    }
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
        let Some(at) = &self.at else { return f.write_str(&self.message) };
        let Location { line, column } = at.location;
        let gutter = " ".repeat(line.to_string().len());
        write!(f, "{line}:{column}: {}\n{gutter} |\n{line} | {}\n{gutter} | {}{}", self.message, at.text, " ".repeat(column - 1), "^".repeat(at.width))
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_shows_its_line_and_marks_the_wrong_part() {
        let src = "a = 1\nto = \"zz\"\n";
        let e = Error::at(src, 11..15, "no node has the id \"zz\"");
        assert_eq!(e.location(), Some(Location { line: 2, column: 6 }));
        assert_eq!(e.to_string(), "2:6: no node has the id \"zz\"\n  |\n2 | to = \"zz\"\n  |      ^^^^");
    }

    #[test]
    fn columns_count_characters_and_a_span_past_its_line_is_cut_there() {
        let src = "név = \"x\"\nb";
        let e = Error::at(src, 7..100, "m");
        assert_eq!(e.location(), Some(Location { line: 1, column: 7 }));
        assert!(e.to_string().ends_with("|       ^^^"), "{e}");
    }

    #[test]
    fn an_error_about_no_place_is_its_message() {
        assert_eq!(Error::new("m").within("panel \"p\"").to_string(), "panel \"p\": m");
    }
}
