//! From a source to a checked diagram: `read_text` reads its lines, and `check` checks
//! what they say.

use crate::error::Error;
use crate::model::Diagram;
use crate::{check, read_text};

/// Reads and checks a diagram's source, the lines README.md describes.
///
/// # Errors
///
/// When the source has a line, a word or a value the format does not have, names
/// an id that does not exist, or sets something its kind does not draw. The error
/// says where, when it is about one place.
pub fn parse(src: &str) -> Result<Diagram, Error> {
    // Some editors start a file with a mark that is no part of its text.
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    check::diagram(src, read_text::read(src)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_byte_order_mark_is_no_part_of_a_source() {
        assert!(parse("\u{feff}stack\ntitle: t\na\n").is_ok());
    }
}
