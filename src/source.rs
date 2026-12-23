//! From a source to a checked diagram. A source is lines of text, which `read_text`
//! reads, or TOML, which `read_toml` reads; `check` then takes both the same way.

use crate::error::Error;
use crate::model::Diagram;
use crate::{check, read_text, read_toml};

/// Reads and checks a diagram's source: the lines README.md describes, or the
/// same diagram in TOML.
///
/// # Errors
///
/// When the source has a line, a key or a value the format does not have, names
/// an id that does not exist, or sets something its kind does not draw. The error
/// says where, when it is about one place.
pub fn parse(src: &str) -> Result<Diagram, Error> {
    // Some editors start a file with a mark that is no part of its text.
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let written = match form(src) {
        Form::Text => read_text::read(src)?,
        Form::Toml => read_toml::read(src)?,
    };
    check::diagram(src, written)
}

/// What a source is written in.
#[derive(Debug, PartialEq, Eq)]
enum Form {
    Text,
    Toml,
}

/// Told by the first line that is not a comment: in text it is the kind and
/// nothing else, and in TOML it is `key = ...` or a `[table]`.
fn form(src: &str) -> Form {
    let first = src.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or("");
    let keyed = first.split_once('=').is_some_and(|(key, _)| !key.contains(':'));
    if keyed || first.starts_with('[') { Form::Toml } else { Form::Text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_line_tells_text_from_toml() {
        for toml in ["kind = \"flow\"", "# c\n\n  title = \"a: b\"", "[nodes]\na = \"A\"", "kind=1"] {
            assert_eq!(form(toml), Form::Toml, "{toml}");
        }
        for text in ["", "# only = a comment", "flow", "flows\nkind = \"flow\"", "title: a = b"] {
            assert_eq!(form(text), Form::Text, "{text}");
        }
    }

    #[test]
    fn a_byte_order_mark_is_no_part_of_either_form() {
        for src in ["stack\ntitle: t\na\n", "kind = \"stack\"\ntitle = \"t\"\n[nodes]\na = \"A\"\n"] {
            assert!(parse(&format!("\u{feff}{src}")).is_ok(), "{src}");
        }
    }
}
