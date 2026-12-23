//! What is written of an edge: its two ids, the arrow between them, and the texts
//! at its ends. Both forms write it alike.

use crate::check::{Placed, trimmed};
use crate::model::{EndLabels, LineStyle, Marker, Marks};

/// The two ids of an edge with what is between them.
pub struct Ends<'a> {
    pub from: Placed<&'a str>,
    pub arrow: Arrow,
    pub labels: EndLabels,
    pub to: Placed<&'a str>,
}

/// What an arrow says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrow {
    pub style: LineStyle,
    pub marks: Marks,
}

/// Each marker as an arrow writes it at its head and, its mirror image, at its tail.
const WRITTEN: [(&str, &str, Marker); 4] =
    [("|>", "<|", Marker::Triangle), (">", "<", Marker::Arrow), ("*", "*", Marker::FilledDiamond), ("o", "o", Marker::Diamond)];

/// The arrow `a` is: an optional marker for the tail, the line, an optional marker
/// for the head. `--` (or `-`) is solid and `..` dashed: `->`, `..>`, `<|--`,
/// `*--`, `..|>`, `--`.
fn arrow_of(a: &str) -> Option<Arrow> {
    // Another format's, for `->` in one of its diagrams and `..>` in another.
    if a == "-->" {
        return None;
    }
    let (rest, tail) = WRITTEN.iter().find_map(|(_, l, m)| Some((a.strip_prefix(l)?, Some(*m)))).unwrap_or((a, None));
    let (line, head) = WRITTEN.iter().find_map(|(r, _, m)| Some((rest.strip_suffix(r)?, Some(*m)))).unwrap_or((rest, None));
    let style = match line {
        "-" | "--" => LineStyle::Solid,
        ".." => LineStyle::Dashed,
        _ => return None,
    };
    Some(Arrow { style, marks: Marks { head, tail } })
}

/// Whether `s` has an arrow in it, so that it is an edge or a mistake for one.
pub fn has_arrow(s: &str) -> bool {
    s.contains("->") || s.contains("..>") || s.split_whitespace().any(|w| arrow_of(w).is_some())
}

/// The next word of `s` from `at` on: up to white space or one of `stops`.
fn next_word<'a>(s: &'a str, at: usize, stops: &[char]) -> Placed<&'a str> {
    let (rest, span) = trimmed(&s[at..], at);
    let len = rest.find(|c: char| c.is_whitespace() || stops.contains(&c)).unwrap_or(rest.len());
    Placed { value: &rest[..len], span: span.start..span.start + len }
}

/// Text in quotes, `'1..*'` or `"1..*"`, and where what is after it starts.
struct Quoted<'a> {
    text: &'a str,
    end: usize,
}

/// The text in quotes that is next in `s` from `at` on. Only a word of its own
/// with another after it is one: an id in TOML may start with a quote too.
fn next_quoted(s: &str, at: usize) -> Option<Quoted<'_>> {
    let (rest, span) = trimmed(&s[at..], at);
    let quote = rest.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let (text, after) = rest[quote.len_utf8()..].split_once(quote)?;
    let another = after.starts_with(char::is_whitespace) && !after.trim_start().starts_with([':', '[']);
    another.then(|| Quoted { text, end: span.start + text.len() + 2 * quote.len_utf8() })
}

/// A label as it was given, or none where it holds nothing to draw.
pub fn label(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// The edge that `s` starts with: up to its second id, after which a `[` starts
/// its tone and a `:` its text.
pub fn ends(s: &str) -> Option<Ends<'_>> {
    spaced(s).or_else(|| unspaced(s))
}

/// `from -> to`, or with a text in quotes at either end: `from '1' *-- '1..*' to`.
fn spaced(s: &str) -> Option<Ends<'_>> {
    let from = next_word(s, 0, &[':']);
    let tail = next_quoted(s, from.span.end);
    let arrow = next_word(s, tail.as_ref().map_or(from.span.end, |q| q.end), &[]);
    let head = next_quoted(s, arrow.span.end);
    let to = next_word(s, head.as_ref().map_or(arrow.span.end, |q| q.end), &[':', '[']);
    let arrow = arrow_of(arrow.value)?;
    let text = |q: Option<Quoted>| q.and_then(|q| label(q.text));
    // `a-> --` is not spaced: its second id only looks like an arrow.
    (!to.value.is_empty()).then(|| Ends { from, arrow, labels: EndLabels { head: text(head), tail: text(tail) }, to })
}

/// `->` and `..>` may also go without spaces: `from->to`.
fn unspaced(s: &str) -> Option<Ends<'_>> {
    let s = s.split_once(':').map_or(s, |(ends, _)| ends);
    let (at, len, style) = match (s.find("..>"), s.find("->")) {
        (Some(i), _) => (i, 3, LineStyle::Dashed),
        (None, Some(i)) => (i, 2, LineStyle::Solid),
        (None, None) => return None,
    };
    let (value, span) = trimmed(&s[..at], 0);
    let to = next_word(s, at + len, &['[']);
    let one_word = !value.is_empty() && !value.contains(char::is_whitespace);
    (one_word && !to.value.is_empty()).then(|| Ends {
        from: Placed { value, span },
        arrow: Arrow { style, marks: Marks::default() },
        labels: EndLabels::default(),
        to,
    })
}
