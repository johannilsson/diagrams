//! What is written of an edge: its two ids, the arrow between them, and the texts
//! at its ends.

use crate::check::Placed;
use crate::model::{EndLabels, LineStyle, Marker, Marks};
use crate::read_text::trimmed;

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

/// The next word of `s` from `at` on: up to white space, or to what starts the tone
/// or the text after an edge.
fn next_word(s: &str, at: usize) -> Placed<&str> {
    let (rest, span) = trimmed(&s[at..], at);
    let len = rest.find(|c: char| c.is_whitespace() || matches!(c, ':' | '[')).unwrap_or(rest.len());
    Placed { value: &rest[..len], span: span.start..span.start + len }
}

/// Text in quotes, `'1..*'` or `"1..*"`, and where what is after it starts.
struct Quoted<'a> {
    text: &'a str,
    end: usize,
}

/// The text in quotes that is next in `s` from `at` on. It has a space
/// after it, as the arrow has.
fn next_quoted(s: &str, at: usize) -> Option<Quoted<'_>> {
    let (rest, span) = trimmed(&s[at..], at);
    let quote = rest.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let (text, after) = rest[quote.len_utf8()..].split_once(quote)?;
    after.starts_with(char::is_whitespace).then(|| Quoted { text, end: span.start + text.len() + 2 * quote.len_utf8() })
}

/// A text at an end as it was given, or none where it holds nothing to draw.
fn label(s: &str) -> Option<String> {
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
    let from = next_word(s, 0);
    let tail = next_quoted(s, from.span.end);
    let arrow = next_word(s, tail.as_ref().map_or(from.span.end, |q| q.end));
    let head = next_quoted(s, arrow.span.end);
    let to = next_word(s, head.as_ref().map_or(arrow.span.end, |q| q.end));
    let arrow = arrow_of(arrow.value)?;
    let text = |q: Option<Quoted>| q.and_then(|q| label(q.text));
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
    let to = next_word(s, at + len);
    let one_word = !value.is_empty() && !value.contains(char::is_whitespace);
    (one_word && !to.value.is_empty()).then(|| Ends {
        from: Placed { value, span },
        arrow: Arrow { style, marks: Marks::default() },
        labels: EndLabels::default(),
        to,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrow_says_the_line_and_what_is_at_each_end() {
        use LineStyle::{Dashed, Solid};
        use Marker::{Arrow as Head, Diamond, FilledDiamond, Triangle};
        let cases = [
            ("->", None, Solid, Some(Head)),
            ("..>", None, Dashed, Some(Head)),
            ("--", None, Solid, None),
            ("..", None, Dashed, None),
            ("<--", Some(Head), Solid, None),
            ("<-->", Some(Head), Solid, Some(Head)),
            ("<|--", Some(Triangle), Solid, None),
            ("..|>", None, Dashed, Some(Triangle)),
            ("*--", Some(FilledDiamond), Solid, None),
            ("--*", None, Solid, Some(FilledDiamond)),
            ("o--", Some(Diamond), Solid, None),
            ("*..>", Some(FilledDiamond), Dashed, Some(Head)),
        ];
        for (a, tail, style, head) in cases {
            let s = format!("a {a} b");
            let e = ends(&s).unwrap_or_else(|| panic!("{a} is no arrow"));
            assert_eq!(e.arrow, Arrow { style, marks: Marks { head, tail } }, "{a}");
            assert_eq!((e.from.value, e.to.value), ("a", "b"), "`from` is the first id, whatever the arrow");
        }
        for bad in ["-->", "<|", "|>", "==>", "---", "<|--|", "o", "...", "<<--"] {
            assert!(ends(&format!("a {bad} b")).is_none(), "{bad}");
        }
    }

    #[test]
    fn text_in_quotes_is_beside_the_id_it_is_next_to() {
        let texts = |s: &str| ends(s).map(|e| (e.labels.tail.unwrap_or_default(), e.labels.head.unwrap_or_default()));
        let are = |tail: &str, head: &str| Some((tail.to_string(), head.to_string()));
        assert_eq!(texts("a '1' *-- '1..*' b"), are("1", "1..*"));
        assert_eq!(texts("a -> '1' b"), are("", "1"));
        assert_eq!(texts("a '0..1' -- b"), are("0..1", ""));
        assert_eq!(texts("a '' -> ' ' b"), are("", ""));
        assert_eq!(texts("a \"1: it's [one]\" *-- 'n -> m' b [bad]: isn't 'it'"), are("1: it's [one]", "n -> m"));
        for bad in ["a '1' '2' -> b", "a '1 -> b", "a '1'->b", "a '1'-- b", "a '1' b", "a --"] {
            assert!(ends(bad).is_none(), "{bad}");
        }
    }
}
