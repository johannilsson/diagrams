//! From a source to a checked diagram: `read_text` reads its lines, and `check` checks
//! what they say.

use crate::error::Error;
use crate::model::Diagram;
use crate::{check, read_text, svg};

/// Reads and checks a diagram's source, the lines docs/format.md describes.
///
/// # Errors
///
/// When the source has a character no picture can show, or a line, a word or a value the format does not have, names
/// an id that does not exist, or sets something its kind does not draw. The error
/// says where, when it is about one place.
pub fn parse(src: &str) -> Result<Diagram, Error> {
    // Some editors start a file with a mark that is no part of its text.
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    if let Some((at, c)) = unwritable(src) {
        let message = format!("U+{:04X} is a character no picture can show: take it out", u32::from(c));
        return Err(Error::at(src, at..at + c.len_utf8(), message));
    }
    check::diagram(src, read_text::read(src)?)
}

/// The first character no picture can hold, and where it is. A return is one unless it
/// ends a line, as it does on Windows.
fn unwritable(src: &str) -> Option<(usize, char)> {
    src.char_indices().find(|&(i, c)| svg::is_unwritable(c) && !(c == '\r' && src[i + 1..].starts_with('\n')))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Also in a comment: an error that quotes the line would hand it to the terminal.
    #[test]
    fn a_control_character_is_an_error_where_it_is() {
        for c in ['\0', '\u{7}', '\u{1b}', '\r', '\u{7f}', '\u{85}', '\u{9b}', '\u{fffe}', '\u{ffff}'] {
            for (src, line, column) in [(format!("stack\ntitle: t\na: é{c}b\n"), 3, 5), (format!("# x{c}y\nstack\ntitle: t\na\n"), 1, 4)] {
                let e = parse(&src).expect_err("it holds a control character");
                let at = e.location().expect("it is in one place");
                assert_eq!((at.line, at.column), (line, column), "{c:?}");
                assert!(e.message().starts_with(&format!("U+{:04X} is", u32::from(c))), "{e}");
                assert!(!e.to_string().contains(c), "{c:?} is in {:?}", e.to_string());
            }
        }
        assert!(parse("stack\r\ntitle: a\tb\r\na: \u{202e}\u{200d}\u{2028}\r\n").is_ok(), "line ends, tabs and what scripts need");
    }

    #[test]
    fn a_byte_order_mark_is_no_part_of_a_source() {
        assert!(parse("\u{feff}stack\ntitle: t\na\n").is_ok());
    }
}
