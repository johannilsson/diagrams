//! Reading a source: the TOML of each kind into a type of its own, which takes
//! only the keys that kind draws, then checked and turned into a
//! `model::Diagram`. Every id keeps where it is in the source, so an error points
//! at the place that is wrong.

use crate::error::Error;
use crate::model::{
    Body, Diagram, Direction, Edge, EndLabels, Graph, Group, Kind, Line, LineStyle, Link, Marker, Marks, Node, Panel, Routing, Shape,
    Stack, Stop, Theme, Tone,
};
use serde::de::{self, DeserializeOwned, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;
use std::ops::Range;
use toml::Spanned;

type Span = Range<usize>;

/// Reads and checks a diagram's TOML source.
///
/// # Errors
///
/// When the source is not TOML, has a key or value the format does not have,
/// names an id that does not exist, or sets a key its kind does not draw. The
/// error says where, when it is about one place.
pub fn parse(src: &str) -> Result<Diagram, Error> {
    /// Only the kind, to know which type reads the rest.
    #[derive(Deserialize)]
    struct Probe {
        kind: Kind,
    }
    let kind = read::<Probe>(src, None)?.kind;
    let r = Reader { src };
    match kind {
        Kind::Flow => r.flow(read(src, Some(kind))?),
        Kind::Compare => r.compare(read(src, Some(kind))?),
        Kind::Line => r.line(read(src, Some(kind))?),
        Kind::Stack => r.stack(read(src, Some(kind))?),
    }
}

// The documents, one per kind, as written: the full forms and the short ones.

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlowDoc {
    #[serde(rename = "kind")]
    _kind: IgnoredAny,
    title: Spanned<String>,
    #[serde(default)]
    theme: Theme,
    #[serde(default)]
    background: bool,
    #[serde(default)]
    direction: Direction,
    routing: Option<Routing>,
    #[serde(default)]
    node: Vec<Spanned<FlowNode>>,
    #[serde(default)]
    nodes: Short<FlowNode>,
    #[serde(default)]
    edge: Vec<FlowEdge>,
    #[serde(default)]
    edges: Vec<Spanned<String>>,
    #[serde(default)]
    group: Vec<Spanned<FullGroup>>,
    #[serde(default)]
    groups: Short<FullGroup>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompareDoc {
    #[serde(rename = "kind")]
    _kind: IgnoredAny,
    title: Spanned<String>,
    #[serde(default)]
    theme: Theme,
    #[serde(default)]
    background: bool,
    /// The defaults for the panels.
    direction: Option<Direction>,
    routing: Option<Routing>,
    #[serde(default)]
    panel: Vec<PanelDoc>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PanelDoc {
    title: Spanned<String>,
    footer: Option<String>,
    #[serde(default)]
    footer_tone: Tone,
    direction: Option<Direction>,
    routing: Option<Routing>,
    #[serde(default)]
    node: Vec<Spanned<FlowNode>>,
    #[serde(default)]
    nodes: Short<FlowNode>,
    #[serde(default)]
    edge: Vec<FlowEdge>,
    #[serde(default)]
    edges: Vec<Spanned<String>>,
    #[serde(default)]
    group: Vec<Spanned<FullGroup>>,
    #[serde(default)]
    groups: Short<FullGroup>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineDoc {
    #[serde(rename = "kind")]
    _kind: IgnoredAny,
    title: Spanned<String>,
    #[serde(default)]
    theme: Theme,
    #[serde(default)]
    background: bool,
    #[serde(default)]
    tone: Tone,
    end: Option<String>,
    #[serde(default)]
    node: Vec<Spanned<PlainNode>>,
    #[serde(default)]
    nodes: Short<PlainNode>,
    #[serde(default)]
    edge: Vec<PlainEdge>,
    #[serde(default)]
    edges: Vec<Spanned<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StackDoc {
    #[serde(rename = "kind")]
    _kind: IgnoredAny,
    title: Spanned<String>,
    #[serde(default)]
    theme: Theme,
    #[serde(default)]
    background: bool,
    #[serde(default)]
    tone: Tone,
    #[serde(default)]
    node: Vec<Spanned<PlainNode>>,
    #[serde(default)]
    nodes: Short<PlainNode>,
}

/// A node of `flow` and `compare`. The id is in the table in the full form, and
/// the key before it in the short form, where the table must leave it out.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct FlowNode {
    id: Option<Spanned<String>>,
    label: Option<String>,
    tag: Option<String>,
    note: Option<String>,
    #[serde(default)]
    tone: Tone,
    #[serde(default)]
    shape: Shape,
    group: Option<Spanned<String>>,
}

/// A stop of `line`, a layer of `stack`.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct PlainNode {
    id: Option<Spanned<String>>,
    label: Option<String>,
    note: Option<String>,
    #[serde(default)]
    tone: Tone,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct FullGroup {
    id: Option<Spanned<String>>,
    label: Option<String>,
    #[serde(default)]
    tone: Tone,
}

/// An edge of `flow` and `compare`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlowEdge {
    from: Spanned<String>,
    to: Spanned<String>,
    label: Option<String>,
    #[serde(default)]
    tone: Tone,
    #[serde(default)]
    style: LineStyle,
    #[serde(default = "default_head", deserialize_with = "marker")]
    head: Option<Marker>,
    #[serde(default, deserialize_with = "marker")]
    tail: Option<Marker>,
    head_label: Option<String>,
    tail_label: Option<String>,
}

/// An arc of `line`, which always ends in an arrowhead.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlainEdge {
    from: Spanned<String>,
    to: Spanned<String>,
    label: Option<String>,
    #[serde(default)]
    tone: Tone,
    #[serde(default)]
    style: LineStyle,
}

fn default_head() -> Option<Marker> {
    Marks::default().head
}

/// `head` or `tail`: a marker's name, or `none`.
fn marker<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Marker>, D::Error> {
    let name = String::deserialize(d)?;
    if name == "none" {
        return Ok(None);
    }
    Marker::deserialize(de::value::StrDeserializer::<de::value::Error>::new(&name))
        .map(Some)
        .map_err(|_| de::Error::custom(format!("{name:?} is not a marker (none, arrow, triangle, diamond, filled-diamond)")))
}

/// What a short form's entry can be: `id = "Label"` or `id = { ... }`.
trait Entry: DeserializeOwned {
    /// What it is called in an error: "node", "group".
    const WHAT: &'static str;
    fn labelled(label: String) -> Self;
    /// The `id` in its table: the full form's, which the short form leaves out.
    fn id(&self) -> Option<&Spanned<String>>;
    fn take_id(&mut self) -> Option<Spanned<String>>;
}

/// The three kinds of entry differ only in their type and what they are called.
macro_rules! entry {
    ($t:ty, $what:literal) => {
        impl Entry for $t {
            const WHAT: &'static str = $what;
            fn labelled(label: String) -> Self {
                Self { label: Some(label), ..Self::default() }
            }
            fn id(&self) -> Option<&Spanned<String>> {
                self.id.as_ref()
            }
            fn take_id(&mut self) -> Option<Spanned<String>> {
                self.id.take()
            }
        }
    };
}

entry!(FlowNode, "node");
entry!(PlainNode, "node");
entry!(FullGroup, "group");

/// `[nodes]` or `[groups]`: each id, where it is, and what it holds, in the
/// order written.
struct Short<T>(Vec<(Spanned<String>, T)>);

impl<T> Default for Short<T> {
    fn default() -> Self {
        Short(vec![])
    }
}

impl<'de, T: Entry> Deserialize<'de> for Short<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Entries<T>(PhantomData<T>);
        impl<'de, T: Entry> Visitor<'de> for Entries<T> {
            type Value = Short<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "a table of {}s, each `id = \"Label\"` or `id = {{ ... }}`", T::WHAT)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Short<T>, A::Error> {
                let mut out = vec![];
                while let Some(id) = map.next_key::<Spanned<String>>()? {
                    let entry = map.next_value_seed(OneEntry::<T>(id.get_ref(), PhantomData))?;
                    out.push((id, entry));
                }
                Ok(Short(out))
            }
        }
        d.deserialize_map(Entries(PhantomData))
    }
}

/// One entry of a short form, which needs its id to say what is wrong with it.
struct OneEntry<'a, T>(&'a str, PhantomData<T>);

impl<'de, T: Entry> DeserializeSeed<'de> for OneEntry<'_, T> {
    type Value = T;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<T, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de, T: Entry> Visitor<'de> for OneEntry<'_, T> {
    type Value = T;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {:?}: give a label in quotes, or a table such as {{ label = \"...\" }}", T::WHAT, self.0)
    }
    fn visit_str<E: de::Error>(self, label: &str) -> Result<T, E> {
        Ok(T::labelled(label.to_string()))
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
        let (what, id) = (T::WHAT, self.0);
        let t = T::deserialize(de::value::MapAccessDeserializer::new(map)).map_err(|e| de::Error::custom(format!("{what} {id:?}: {e}")))?;
        if t.id().is_some() {
            return Err(de::Error::custom(format!("{what} {id:?}: the key before `=` is the id; leave `id` out of the table")));
        }
        Ok(t)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, _: A) -> Result<T, A::Error> {
        let (what, id) = (T::WHAT, self.0);
        Err(de::Error::custom(format!(
            "{what} {id:?} is a list, and a {what} is a label or a table. In TOML every key after a [table] line belongs to that table: put `{id} = [...]` above the first [table] line"
        )))
    }
}

/// How toml's error for a key a struct does not take starts.
const UNKNOWN: &str = "unknown field `";

/// The source as one kind's document, or what is wrong with it, where.
fn read<T: DeserializeOwned>(src: &str, kind: Option<Kind>) -> Result<T, Error> {
    toml::from_str(src).map_err(|e| {
        let message = e.message().trim_end();
        let Some(span) = e.span() else { return Error::new(message) };
        // An unknown key: toml points at the table it is in, so find the key,
        // and say which kinds take it, if any do.
        // A short entry's error starts with what it is about: `node "a": `.
        if let Some(at) = message.find(UNKNOWN)
            && let Some(key) = message[at + UNKNOWN.len()..].split('`').next()
        {
            let span = key_in(src, span.clone(), key).unwrap_or(span);
            let message = match kind.and_then(|k| unknown_key(k, key)) {
                Some(why) => format!("{}{why}", &message[..at]),
                None => message.to_string(),
            };
            return Error::at(src, span, message);
        }
        Error::at(src, span, message)
    })
}

/// Why `key` is not a key of `kind`, when another kind takes it.
fn unknown_key(kind: Kind, key: &str) -> Option<String> {
    let flowish = matches!(kind, Kind::Flow | Kind::Compare);
    let why = match key {
        "edge" | "edges" if kind == Kind::Stack => return Some("`stack` draws no edges: its layers are in order".into()),
        "node" | "nodes" | "edge" | "edges" | "group" | "groups" if kind == Kind::Compare => "goes inside each [[panel]] of a `compare`",
        "tag" | "shape" | "group" | "groups" | "direction" | "routing" | "head" | "tail" | "head_label" | "tail_label" if !flowish => {
            "is only for `flow` and `compare`"
        }
        "end" => "is only for `line`",
        "panel" => "is only for `compare`",
        "footer" | "footer_tone" => "belongs to a [[panel]] of a `compare`",
        "tone" if flowish => "for the whole diagram is only for `line` and `stack`; give each node its own",
        _ => return None,
    };
    Some(format!("`{key}` {why}"))
}

/// Where `key = ` is in the table that starts at `table`: on its first line from
/// there, or on the lines after it up to the next [table] line.
fn key_in(src: &str, table: Span, key: &str) -> Option<Span> {
    let mut at = table.start.min(src.len());
    for (i, line) in src[at..].split_inclusive('\n').enumerate() {
        if i > 0 && line.trim_start().starts_with('[') {
            return None;
        }
        let mut from = 0;
        while let Some(k) = line[from..].find(key).map(|k| from + k) {
            let before = line[..k].trim_end();
            let after = line[k + key.len()..].trim_start();
            if (before.is_empty() || before.ends_with(['{', ','])) && after.starts_with('=') {
                return Some(at + k..at + k + key.len());
            }
            from = k + key.len();
        }
        at += line.len();
    }
    None
}

/// `s` without the white space around it, and where what is left is, when `s`
/// starts at `at`.
fn trimmed(s: &str, at: usize) -> Word<'_> {
    let start = at + (s.len() - s.trim_start().len());
    let t = s.trim();
    Word { text: t, at: start..start + t.len() }
}

/// A word of an edge string, and where it is.
struct Word<'a> {
    text: &'a str,
    at: Span,
}

/// An edge string up to its `[tone]` or its `: label`.
struct EdgeWords<'a> {
    words: Vec<Token<'a>>,
    /// Where what is after them starts.
    end: usize,
}

enum Token<'a> {
    /// An id or an arrow.
    Bare(Word<'a>),
    /// Text in quotes, `'1..*'` or `"1..*"`: an end's label, without the quotes.
    Quoted(&'a str),
}

/// None when a quote is not closed. A quote opens only where a word starts, and
/// in quotes `:` and `[` are text.
fn edge_words(s: &str) -> Option<EdgeWords<'_>> {
    /// The word being read, by where its text starts.
    enum In {
        Space,
        Bare(usize),
        Quoted(char, usize),
    }
    let mut words = vec![];
    let mut state = In::Space;
    for (i, c) in s.char_indices() {
        let ends = matches!(c, ':' | '[');
        state = match state {
            In::Quoted(quote, a) if c == quote => {
                words.push(Token::Quoted(&s[a..i]));
                In::Space
            }
            In::Quoted(..) => continue,
            In::Bare(a) if ends || c.is_whitespace() => {
                words.push(Token::Bare(Word { text: &s[a..i], at: a..i }));
                In::Space
            }
            In::Bare(_) => continue,
            In::Space if matches!(c, '\'' | '"') => In::Quoted(c, i + c.len_utf8()),
            In::Space if ends || c.is_whitespace() => In::Space,
            In::Space => In::Bare(i),
        };
        if ends && matches!(state, In::Space) {
            return Some(EdgeWords { words, end: i });
        }
    }
    match state {
        In::Space => {}
        In::Bare(a) => words.push(Token::Bare(Word { text: &s[a..], at: a..s.len() })),
        In::Quoted(..) => return None,
    }
    Some(EdgeWords { words, end: s.len() })
}

/// A label as it was given, or none where it holds nothing to draw.
fn text_or_none(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// What an edge string's arrow says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Arrow {
    style: LineStyle,
    marks: Marks,
}

/// Each marker as an arrow writes it at its head and, its mirror image, at its tail.
const WRITTEN: [(&str, &str, Marker); 4] =
    [("|>", "<|", Marker::Triangle), (">", "<", Marker::Arrow), ("*", "*", Marker::FilledDiamond), ("o", "o", Marker::Diamond)];

/// An arrow in an edge string: an optional marker for the tail, the line, an
/// optional marker for the head. `--` (or `-`) is solid and `..` dashed: `->`,
/// `..>`, `<|--`, `*--`, `..|>`, `--`.
fn arrow_of(a: &str) -> Option<Arrow> {
    let (rest, tail) = WRITTEN.iter().find_map(|(_, l, m)| Some((a.strip_prefix(l)?, Some(*m)))).unwrap_or((a, None));
    let (line, head) = WRITTEN.iter().find_map(|(r, _, m)| Some((rest.strip_suffix(r)?, Some(*m)))).unwrap_or((rest, None));
    let style = match line {
        "-" | "--" => LineStyle::Solid,
        ".." => LineStyle::Dashed,
        _ => return None,
    };
    Some(Arrow { style, marks: Marks { head, tail } })
}

/// The two ids of an edge string with what is between them.
struct EdgeEnds<'a> {
    from: Word<'a>,
    arrow: Arrow,
    end_labels: EndLabels,
    to: Word<'a>,
}

/// `from -> to`, or with an end's label in quotes on either side of the arrow:
/// `from '1' *-- '1..*' to`. `s` holds only that, and `words` are its words.
fn edge_ends<'a>(s: &'a str, words: Vec<Token<'a>>) -> Option<EdgeEnds<'a>> {
    let mut bare = vec![];
    let mut end_labels = EndLabels::default();
    for word in words {
        match word {
            Token::Bare(w) => bare.push(w),
            // After the first id, or after the arrow, and only once there.
            Token::Quoted(q) => {
                let label = match bare.len() {
                    1 => &mut end_labels.tail,
                    2 => &mut end_labels.head,
                    _ => return None,
                };
                if label.replace(q.to_string()).is_some() {
                    return None;
                }
            }
        }
    }
    let labelled = end_labels != EndLabels::default();
    let end_labels =
        EndLabels { head: end_labels.head.as_deref().and_then(text_or_none), tail: end_labels.tail.as_deref().and_then(text_or_none) };
    // The arrow is a word of its own; `->` and `..>` may also go without spaces.
    match <[Word; 3]>::try_from(bare) {
        Ok([from, arrow, to]) => Some(EdgeEnds { from, arrow: arrow_of(arrow.text)?, end_labels, to }),
        Err(_) if labelled => None,
        Err(_) => {
            let (at, len, style) = match (s.find("..>"), s.find("->")) {
                (Some(i), _) => (i, 3, LineStyle::Dashed),
                (None, Some(i)) => (i, 2, LineStyle::Solid),
                (None, None) => return None,
            };
            let arrow = Arrow { style, marks: Marks::default() };
            Some(EdgeEnds { from: trimmed(&s[..at], 0), arrow, end_labels, to: trimmed(&s[at + len..], at + len) })
        }
    }
}

/// An edge string: what `edge_ends` reads, then an optional `[tone]`, then an
/// optional `: label`. With the edge, where its two ids are in `s`.
fn short_edge(s: &str) -> Result<(Edge, Span, Span), String> {
    let bad = || {
        format!(
            "edge {s:?}: write it as \"from -> to\" or \"from ..> to\" (dashed), or with a class diagram's arrow such as \"base <|-- sub\", with text at an end in quotes, as in \"whole '1' *-- '1..*' part\", an optional [tone] after it and \": label\" at the end"
        )
    };
    let EdgeWords { words, end } = edge_words(s).ok_or_else(bad)?;
    let (ends, rest) = s.split_at(end);
    let (tone, label) = match rest.split_once(':') {
        Some((t, l)) => (t, text_or_none(l)),
        None => (rest, None),
    };
    let tone = if tone.is_empty() {
        Tone::Plain
    } else {
        let t = tone.trim().strip_prefix('[').and_then(|t| t.strip_suffix(']')).ok_or_else(bad)?.trim();
        Tone::deserialize(de::value::StrDeserializer::<de::value::Error>::new(t))
            .map_err(|_| format!("edge {s:?}: {t:?} is not a tone (plain, muted, accent, good, bad, warn)"))?
    };
    let EdgeEnds { from, arrow: Arrow { style, marks }, end_labels, to } = edge_ends(ends, words).ok_or_else(bad)?;
    let id = |x: &str| !x.is_empty() && !x.contains(char::is_whitespace);
    if !id(from.text) || !id(to.text) {
        return Err(bad());
    }
    Ok((Edge { from: from.text.into(), to: to.text.into(), label, tone, style, marks, end_labels }, from.at, to.at))
}

// What the checks work on: the diagram's parts, with where their ids are.

/// A node as written, and what it becomes once checked.
trait Written: Entry {
    type Node;
    /// The node, under the id checked for it, and the group it names, if any.
    fn into_node(self, id: String) -> (Self::Node, Option<Spanned<String>>);
}

impl Written for FlowNode {
    type Node = Node;
    fn into_node(self, id: String) -> (Node, Option<Spanned<String>>) {
        let group = self.group.as_ref().map(|g| g.get_ref().clone());
        (Node { id, label: self.label, tag: self.tag, note: self.note, tone: self.tone, shape: self.shape, group }, self.group)
    }
}

/// A stop's tone is left as written here; `Reader::stops` gives it the diagram's.
impl Written for PlainNode {
    type Node = Stop;
    fn into_node(self, id: String) -> (Stop, Option<Spanned<String>>) {
        (Stop { label: self.label.unwrap_or(id), note: self.note, tone: self.tone }, None)
    }
}

struct NodeAt<T> {
    node: T,
    id: String,
    span: Span,
    /// The group it names, and where.
    group: Option<Spanned<String>>,
}

struct EdgeAt {
    edge: Edge,
    from: Span,
    to: Span,
}

/// An [[edge]] as written, and what it becomes.
trait WrittenEdge {
    fn into_edge(self) -> EdgeAt;
}

impl WrittenEdge for FlowEdge {
    fn into_edge(self) -> EdgeAt {
        let (from, to) = (self.from.span(), self.to.span());
        let edge = Edge {
            from: self.from.into_inner(),
            to: self.to.into_inner(),
            label: self.label,
            tone: self.tone,
            style: self.style,
            marks: Marks { head: self.head, tail: self.tail },
            end_labels: EndLabels {
                head: self.head_label.as_deref().and_then(text_or_none),
                tail: self.tail_label.as_deref().and_then(text_or_none),
            },
        };
        EdgeAt { edge, from, to }
    }
}

impl WrittenEdge for PlainEdge {
    fn into_edge(self) -> EdgeAt {
        let Self { from, to, label, tone, style } = self;
        let marks = Marks::default();
        FlowEdge { from, to, label, tone, style, head: marks.head, tail: marks.tail, head_label: None, tail_label: None }.into_edge()
    }
}

struct GroupAt {
    group: Group,
    id: Span,
}

/// A flow's keys, as `flow` and each [[panel]] of `compare` write them.
struct FlowParts {
    node: Vec<Spanned<FlowNode>>,
    nodes: Short<FlowNode>,
    edge: Vec<FlowEdge>,
    edges: Vec<Spanned<String>>,
    group: Vec<Spanned<FullGroup>>,
    groups: Short<FullGroup>,
}

struct Reader<'a> {
    src: &'a str,
}

impl Reader<'_> {
    fn err(&self, span: Span, message: impl Into<String>) -> Error {
        Error::at(self.src, span, message)
    }

    fn title(&self, t: Spanned<String>) -> Result<String, Error> {
        if t.get_ref().trim().is_empty() {
            return Err(self.err(t.span(), "`title` is empty: say in a sentence what the picture shows"));
        }
        Ok(t.into_inner())
    }

    /// An id: the key of a short entry, or the `id` of a full one, which it must have.
    fn id(&self, what: &str, short: Option<Spanned<String>>, full: Option<Spanned<String>>, table: Span) -> Result<(String, Span), Error> {
        let id = short.or(full).ok_or_else(|| self.err(table, format!("a [[{what}]] has no `id`")))?;
        if id.get_ref().is_empty() {
            return Err(self.err(id.span(), format!("a [[{what}]] has an empty id")));
        }
        Ok((id.get_ref().clone(), id.span()))
    }

    /// Short entries first, then full ones, each in the order written.
    fn nodes<T: Written>(&self, short: Short<T>, full: Vec<Spanned<T>>) -> Result<Vec<NodeAt<T::Node>>, Error> {
        let short = short.0.into_iter().map(|(id, n)| {
            let table = id.span();
            (Some(id), n, table)
        });
        let full = full.into_iter().map(|n| {
            let table = n.span();
            (None, n.into_inner(), table)
        });
        short
            .chain(full)
            .map(|(short, mut n, table)| {
                let (id, span) = self.id("node", short, n.take_id(), table)?;
                let (node, group) = n.into_node(id.clone());
                Ok(NodeAt { node, id, span, group })
            })
            .collect()
    }

    fn groups(&self, short: Short<FullGroup>, full: Vec<Spanned<FullGroup>>) -> Result<Vec<GroupAt>, Error> {
        let short = short.0.into_iter().map(|(id, g)| {
            let table = id.span();
            (Some(id), g, table)
        });
        let full = full.into_iter().map(|g| {
            let table = g.span();
            (None, g.into_inner(), table)
        });
        short
            .chain(full)
            .map(|(short, mut g, table)| {
                let (id, span) = self.id("group", short, g.take_id(), table)?;
                Ok(GroupAt { group: Group { id, label: g.label, tone: g.tone }, id: span })
            })
            .collect()
    }

    fn edges<T: WrittenEdge>(&self, short: Vec<Spanned<String>>, full: Vec<T>) -> Result<Vec<EdgeAt>, Error> {
        let mut out = vec![];
        for s in short {
            let (edge, from, to) = short_edge(s.get_ref()).map_err(|e| self.err(s.span(), e))?;
            // Point at the id itself where the string is written as it reads: no escapes.
            let (start, raw) = (s.span().start, &self.src[s.span()]);
            let (from, to) = if raw.len() == s.get_ref().len() + 2 {
                (start + 1 + from.start..start + 1 + from.end, start + 1 + to.start..start + 1 + to.end)
            } else {
                (s.span(), s.span())
            };
            out.push(EdgeAt { edge, from, to });
        }
        out.extend(full.into_iter().map(WrittenEdge::into_edge));
        Ok(out)
    }

    /// Every id is unique, and every reference to one resolves.
    fn check<T>(&self, nodes: &[NodeAt<T>], edges: &[EdgeAt], groups: &[GroupAt]) -> Result<(), Error> {
        if nodes.is_empty() {
            return Err(Error::new("no [[node]]s"));
        }
        let mut ids = BTreeSet::new();
        for n in nodes {
            if !ids.insert(n.id.as_str()) {
                return Err(self.err(n.span.clone(), format!("two nodes have the id {:?}", n.id)));
            }
        }
        let mut declared = BTreeSet::new();
        for g in groups {
            if !declared.insert(g.group.id.as_str()) {
                return Err(self.err(g.id.clone(), format!("two groups have the id {:?}", g.group.id)));
            }
        }
        for n in nodes {
            if let Some(g) = &n.group
                && !declared.contains(g.get_ref().as_str())
            {
                return Err(self.err(g.span(), format!("node {:?} is in group {:?}, which no [[group]] declares", n.id, g.get_ref())));
            }
        }
        for g in groups {
            if !nodes.iter().any(|n| n.group.as_ref().is_some_and(|ng| *ng.get_ref() == g.group.id)) {
                return Err(self.err(g.id.clone(), format!("group {:?} has no nodes", g.group.id)));
            }
        }
        for e in edges {
            let (from, to) = (&e.edge.from, &e.edge.to);
            for (end, span) in [(from, &e.from), (to, &e.to)] {
                if !ids.contains(end.as_str()) {
                    return Err(self.err(span.clone(), format!("edge {from:?} -> {to:?}: no node has the id {end:?}")));
                }
            }
            if from == to {
                return Err(self.err(e.to.clone(), format!("edge {from:?} -> {to:?} goes from a node to itself")));
            }
        }
        Ok(())
    }

    fn flow_graph(&self, f: FlowParts, direction: Direction, routing: Option<Routing>) -> Result<Graph, Error> {
        let (nodes, edges, groups) = (self.nodes(f.nodes, f.node)?, self.edges(f.edges, f.edge)?, self.groups(f.groups, f.group)?);
        self.check(&nodes, &edges, &groups)?;
        Ok(Graph {
            nodes: nodes.into_iter().map(|n| n.node).collect(),
            edges: edges.into_iter().map(|e| e.edge).collect(),
            groups: groups.into_iter().map(|g| g.group).collect(),
            direction,
            routing,
        })
    }

    /// A line's stops or a stack's layers, checked, each in the diagram's tone where it sets none.
    fn stops(&self, nodes: &[NodeAt<Stop>], edges: &[EdgeAt], tone: Tone) -> Result<Vec<Stop>, Error> {
        self.check(nodes, edges, &[])?;
        Ok(nodes.iter().map(|n| Stop { tone: if n.node.tone == Tone::Plain { tone } else { n.node.tone }, ..n.node.clone() }).collect())
    }

    fn flow(&self, d: FlowDoc) -> Result<Diagram, Error> {
        let FlowDoc { _kind, title, theme, background, direction, routing, node, nodes, edge, edges, group, groups } = d;
        let title = self.title(title)?;
        let graph = self.flow_graph(FlowParts { node, nodes, edge, edges, group, groups }, direction, routing)?;
        Ok(Diagram { title, theme, background, body: Body::Flow(graph) })
    }

    fn compare(&self, d: CompareDoc) -> Result<Diagram, Error> {
        let title = self.title(d.title)?;
        if d.panel.len() < 2 {
            return Err(Error::new(format!("`compare` needs at least two [[panel]]s, found {}", d.panel.len())));
        }
        let mut panels = vec![];
        for p in d.panel {
            let PanelDoc { title, footer, footer_tone, direction, routing, node, nodes, edge, edges, group, groups } = p;
            let name = format!("panel {:?}", title.get_ref());
            let title = self.title(title)?;
            let (direction, routing) = (direction.or(d.direction).unwrap_or_default(), routing.or(d.routing));
            let parts = FlowParts { node, nodes, edge, edges, group, groups };
            let graph = self.flow_graph(parts, direction, routing).map_err(|e| e.within(&name))?;
            panels.push(Panel { title, footer, footer_tone, graph });
        }
        Ok(Diagram { title, theme: d.theme, background: d.background, body: Body::Compare(panels) })
    }

    fn line(&self, d: LineDoc) -> Result<Diagram, Error> {
        let title = self.title(d.title)?;
        let (nodes, edges) = (self.nodes(d.nodes, d.node)?, self.edges(d.edges, d.edge)?);
        let stops = self.stops(&nodes, &edges, d.tone)?;
        // The long form has no keys for these here; an edge string can still say them.
        if let Some(e) = edges.iter().find(|e| e.edge.marks != Marks::default() || e.edge.end_labels != EndLabels::default()) {
            let (from, to) = (&e.edge.from, &e.edge.to);
            let why = "a `line` draws only `->` and `..>`; the other arrows, and text at an end, are for `flow` and `compare`";
            return Err(self.err(e.from.start..e.to.end, format!("edge {from:?} to {to:?}: {why}")));
        }
        // If the check in `stops` ever changes, this panics rather than drawing a wrong line.
        let index: BTreeMap<&str, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let at = |id: &str| *index.get(id).expect("`stops` checked that every end names a stop");
        let links = edges
            .into_iter()
            .map(|e| Link { from: at(&e.edge.from), to: at(&e.edge.to), label: e.edge.label, tone: e.edge.tone, style: e.edge.style })
            .collect();
        Ok(Diagram { title, theme: d.theme, background: d.background, body: Body::Line(Line { stops, links, end: d.end, tone: d.tone }) })
    }

    fn stack(&self, d: StackDoc) -> Result<Diagram, Error> {
        let title = self.title(d.title)?;
        let layers = self.stops(&self.nodes(d.nodes, d.node)?, &[], d.tone)?;
        Ok(Diagram { title, theme: d.theme, background: d.background, body: Body::Stack(Stack { layers }) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is wrong, without the place: the place shows the source line, which
    /// would hold whatever word a test looks for.
    fn panels(d: &Diagram) -> &[Panel] {
        match &d.body {
            Body::Compare(p) => p,
            _ => panic!("not a compare"),
        }
    }

    fn stops(d: &Diagram) -> Vec<&str> {
        match &d.body {
            Body::Line(l) => l.stops.iter().map(|s| s.label.as_str()).collect(),
            Body::Stack(s) => s.layers.iter().map(|s| s.label.as_str()).collect(),
            _ => panic!("no stops"),
        }
    }

    fn err(src: &str) -> String {
        parse(src).unwrap_err().message().to_string()
    }

    fn at(src: &str) -> (usize, usize) {
        let e = parse(src).unwrap_err();
        let l = e.location().unwrap_or_else(|| panic!("no location: {e}"));
        (l.line, l.column)
    }

    const OK: &str = "kind = \"flow\"\ntitle = \"t\"\n[[node]]\nid = \"a\"\n[[node]]\nid = \"b\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n";

    #[test]
    fn a_small_flow_parses() {
        let d = parse(OK).unwrap();
        assert_eq!((d.kind(), d.graph().nodes.len(), d.graph().edges.len()), (Kind::Flow, 2, 1));
        assert_eq!(d.graph().nodes[0].label(), "a", "the label defaults to the id");
    }

    #[test]
    fn every_reference_must_resolve() {
        assert!(err(&OK.replace("to = \"b\"", "to = \"c\"")).contains("no node has the id \"c\""));
        assert!(err(&format!("{OK}[[node]]\nid = \"a\"\n")).contains("two nodes have the id \"a\""));
        assert!(err(&OK.replace("id = \"b\"", "id = \"b\"\ngroup = \"g\"")).contains("no [[group]] declares"));
        assert!(err(&format!("{OK}[[group]]\nid = \"g\"\n")).contains("group \"g\" has no nodes"));
        assert!(err(&OK.replace("to = \"b\"", "to = \"a\"")).contains("from a node to itself"));
    }

    #[test]
    fn misspelt_keys_and_values_are_errors_not_ignored() {
        assert!(err(&OK.replace("to = \"b\"", "to = \"b\"\ncolour = \"red\"")).contains("colour"));
        assert!(err(&OK.replace("kind = \"flow\"", "kind = \"flows\"")).contains("flows"));
        assert!(err(&OK.replace("to = \"b\"", "to = \"b\"\ntone = \"red\"")).contains("red"));
    }

    #[test]
    fn each_kind_takes_only_what_it_draws() {
        assert_eq!(err(&OK.replace("flow", "compare")), "`node` goes inside each [[panel]] of a `compare`");
        assert!(
            err("kind = \"compare\"\ntitle = \"t\"\n[[panel]]\ntitle = \"p\"\n[[panel.node]]\nid = \"a\"\n")
                .contains("at least two [[panel]]s, found 1")
        );
        assert!(err(&OK.replace("flow", "stack")).contains("draws no edges"));
        assert!(err(&format!("end = \"x\"\n{OK}")).contains("only for `line`"));
        let tagged = OK.replace("flow", "line").replace("id = \"b\"", "id = \"b\"\ntag = \"t\"");
        assert_eq!((err(&tagged), at(&tagged)), ("`tag` is only for `flow` and `compare`".into(), (7, 1)));
        assert!(parse(&OK.replace("id = \"b\"", "id = \"b\"\ntag = \"t\"")).is_ok());
        assert!(
            err(&OK
                .replace("flow", "stack")
                .replace("[[edge]]\nfrom = \"a\"\nto = \"b\"\n", "")
                .replace("id = \"b\"", "id = \"b\"\nshape = \"round\""))
            .contains("`shape` is only for")
        );
        assert!(err(&OK.replace("id = \"b\"", "id = \"b\"\nshape = \"circle\"")).contains("circle"));
        assert_eq!(parse(&OK.replace("id = \"b\"", "id = \"b\"\nshape = \"diamond\"")).unwrap().graph().nodes[1].shape, Shape::Diamond);
        assert!(err(&OK.replace("title = \"t\"", "title = \" \"")).contains("`title` is empty"));
        let tailed = OK.replace("flow", "line").replace("to = \"b\"", "to = \"b\"\ntail = \"diamond\"");
        assert_eq!((err(&tailed), at(&tailed)), ("`tail` is only for `flow` and `compare`".into(), (10, 1)));
        let owns = "kind = \"line\"\ntitle = \"t\"\nedges = [\"a -> b\", \"b *-- a\"]\n[nodes]\na = \"A\"\nb = \"B\"\n";
        assert_eq!(at(owns), (3, 21));
        assert!(err(owns).contains("a `line` draws only `->` and `..>`"), "{}", err(owns));
        let circle = OK.replace("to = \"b\"", "to = \"b\"\nhead = \"circle\"");
        assert_eq!(
            (err(&circle), at(&circle)),
            ("\"circle\" is not a marker (none, arrow, triangle, diamond, filled-diamond)".into(), (10, 8))
        );
    }

    #[test]
    fn edge_strings_take_a_class_diagrams_arrows() {
        use LineStyle::{Dashed, Solid};
        use Marker::{Arrow as Head, Diamond, FilledDiamond, Triangle};
        let edge = |s: &str| short_edge(s).unwrap_or_else(|e| panic!("{e}")).0;
        let cases = [
            ("->", None, Solid, Some(Head)),
            ("-->", None, Solid, Some(Head)),
            ("..>", None, Dashed, Some(Head)),
            ("--", None, Solid, None),
            ("..", None, Dashed, None),
            ("<|--", Some(Triangle), Solid, None),
            ("..|>", None, Dashed, Some(Triangle)),
            ("*--", Some(FilledDiamond), Solid, None),
            ("o--", Some(Diamond), Solid, None),
            ("--*", None, Solid, Some(FilledDiamond)),
            ("<-->", Some(Head), Solid, Some(Head)),
        ];
        for (a, tail, style, head) in cases {
            let e = edge(&format!("a {a} b"));
            assert_eq!((e.style, e.marks), (style, Marks { head, tail }), "{a}");
        }
        // The arrow decides only what is drawn: `from` is still the first id.
        let e = edge("base <|-- sub [accent]: one file");
        assert_eq!((e.from.as_str(), e.to.as_str(), e.tone, e.label.as_deref()), ("base", "sub", Tone::Accent, Some("one file")));
        let e = edge("a->b");
        assert_eq!((e.from.as_str(), e.to.as_str(), e.marks), ("a", "b", Marks::default()));
        for bad in ["a <| b", "a |> b", "a ==> b", "a --- b", "a <|--| b", "a o b"] {
            assert!(short_edge(bad).err().is_some_and(|e| e.contains("write it as")), "{bad}");
        }
        // The long form says the same.
        let full = parse(&OK.replace("to = \"b\"", "to = \"b\"\nhead = \"none\"\ntail = \"filled-diamond\"")).unwrap();
        assert_eq!(full.graph().edges[0].marks, edge("a *-- b").marks);
    }

    #[test]
    fn text_in_quotes_is_an_ends_label() {
        let edge = |s: &str| short_edge(s).unwrap_or_else(|e| panic!("{e}")).0;
        let ends = |s: &str| {
            let e = edge(s).end_labels;
            (e.tail.unwrap_or_default(), e.head.unwrap_or_default())
        };
        let texts = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(ends("a '1' *-- '1..*' b"), texts("1", "1..*"));
        assert_eq!(ends("a -> '1' b"), texts("", "1"));
        assert_eq!(ends("a '0..1' -- b"), texts("0..1", ""));
        assert_eq!(ends("a '' -> ' ' b"), texts("", ""));
        // In quotes `:`, `[` and the other quote are text; after them they are not.
        let e = edge("a \"1: it's [one]\" *-- 'n -> m' b [bad]: isn't 'it'");
        assert_eq!((e.end_labels.tail.as_deref(), e.end_labels.head.as_deref()), (Some("1: it's [one]"), Some("n -> m")));
        assert_eq!((e.tone, e.label.as_deref(), e.to.as_str()), (Tone::Bad, Some("isn't 'it'"), "b"));
        assert_eq!(edge("it's -> b").from, "it's", "a quote inside a word is a letter");
        for bad in ["'1' a -> b", "a -> b '1'", "a '1' '2' -> b", "a '1 -> b", "a '1'->b", "a '1' b", "a -> '1'"] {
            assert!(short_edge(bad).err().is_some_and(|e| e.contains("write it as")), "{bad}");
        }
        // The long form says the same.
        let full = parse(&OK.replace("to = \"b\"", "to = \"b\"\nhead_label = \"1..*\"\ntail_label = \"1\"")).unwrap();
        assert_eq!(full.graph().edges[0].end_labels, edge("a '1' -> '1..*' b").end_labels);
        let counted = "kind = \"line\"\ntitle = \"t\"\nedges = [\"b -> '1' a\"]\n[nodes]\na = \"A\"\nb = \"B\"\n";
        assert_eq!(at(counted), (3, 11));
        assert!(err(counted).contains("text at an end"), "{}", err(counted));
        let keyed = OK.replace("flow", "line").replace("to = \"b\"", "to = \"b\"\nhead_label = \"1\"");
        assert_eq!(err(&keyed), "`head_label` is only for `flow` and `compare`");
    }

    #[test]
    fn an_id_is_found_whatever_arrow_is_beside_it() {
        assert_eq!(at(&SHORT.replace("a -> b: GET: /x", "a '1' *-- 'some' zz")), (3, 28));
        assert_eq!(at(&SHORT.replace("a -> b: GET: /x", "a  <|--  zz")), (3, 20));
        assert_eq!(at(&SHORT.replace("a -> b: GET: /x", "zz->b")), (3, 11));
    }

    const SHORT: &str = "kind = \"flow\"\ntitle = \"t\"\nedges = [\"a -> b: GET: /x\", \"b ..> c [warn]\", \"c -> a [bad]: retry\"]\n[groups]\ng = \"G\"\nh = { label = \"H\", tone = \"accent\" }\n[nodes]\na = \"A\"\nb = { label = \"B\", tag = \"service\", group = \"g\" }\nc = { group = \"h\" }\n";
    const FULL: &str = "kind = \"flow\"\ntitle = \"t\"\n[[group]]\nid = \"g\"\nlabel = \"G\"\n[[group]]\nid = \"h\"\nlabel = \"H\"\ntone = \"accent\"\n[[node]]\nid = \"a\"\nlabel = \"A\"\n[[node]]\nid = \"b\"\nlabel = \"B\"\ntag = \"service\"\ngroup = \"g\"\n[[node]]\nid = \"c\"\ngroup = \"h\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nlabel = \"GET: /x\"\n[[edge]]\nfrom = \"b\"\nto = \"c\"\ntone = \"warn\"\nstyle = \"dashed\"\n[[edge]]\nfrom = \"c\"\nto = \"a\"\nlabel = \"retry\"\ntone = \"bad\"\n";

    fn lists(d: &Diagram) -> String {
        format!("{:?}\n{:?}\n{:?}", d.graph().nodes, d.graph().edges, d.graph().groups)
    }

    #[test]
    fn the_short_form_is_the_full_form_written_shorter() {
        assert_eq!(lists(&parse(SHORT).unwrap()), lists(&parse(FULL).unwrap()));
    }

    #[test]
    fn short_nodes_keep_the_order_they_are_written_in() {
        // A line's stops and a stack's layers come in this order, so it must not be sorted.
        let d =
            parse("kind = \"line\"\ntitle = \"t\"\n[nodes]\nzeta = \"Z\"\nalpha = \"A\"\nmid = \"M\"\n[[node]]\nid = \"last\"\n").unwrap();
        assert_eq!(stops(&d), ["Z", "A", "M", "last"], "and a stop with no label takes its id");
    }

    #[test]
    fn a_lines_links_point_at_their_stops() {
        let d =
            parse("kind = \"line\"\ntitle = \"t\"\nedges = [\"c -> b\", \"a -> c\"]\n[nodes]\na = \"A\"\nb = \"B\"\nc = \"C\"\n").unwrap();
        let Body::Line(line) = &d.body else { panic!("not a line") };
        let ends: Vec<(usize, usize)> = line.links.iter().map(|l| (l.from, l.to)).collect();
        assert_eq!(ends, [(2, 1), (0, 2)]);
    }

    #[test]
    fn a_wrong_short_form_says_what_is_wrong() {
        let with = |from: &str, to: &str| err(&SHORT.replace(from, to));
        assert!(with("a -> b: GET: /x", "a => b").contains("write it as \"from -> to\""));
        assert!(with("a -> b: GET: /x", "a -> b c").contains("write it as"));
        assert!(with("a -> b: GET: /x", "a -> b [red]").contains("\"red\" is not a tone"));
        assert!(with("a -> b: GET: /x", "a -> b [good").contains("write it as"));
        assert!(with("a -> b: GET: /x", "a -> nowhere").contains("nowhere"), "a short edge is checked like a full one");
        assert!(with("a = \"A\"", "a = { id = \"x\" }").contains("leave `id` out"));
        assert!(with("a = \"A\"", "a = { colour = \"red\" }").contains("colour"));
        assert!(with("a = \"A\"", "a = 3").contains("give a label in quotes"));
        assert!(err(&format!("{SHORT}edges = [\"a -> b\"]\n")).contains("put `edges = [...]` above the first [table] line"));
        assert!(with("g = \"G\"", "g = { tag = \"x\" }").contains("group \"g\""), "groups take only what groups have");
    }

    #[test]
    fn short_and_full_forms_mix_short_first() {
        let d = parse(&format!("{SHORT}[[node]]\nid = \"d\"\n[[edge]]\nfrom = \"d\"\nto = \"a\"\n")).unwrap();
        assert_eq!(d.graph().nodes.last().unwrap().id, "d");
        assert_eq!(d.graph().edges.iter().map(|e| e.from.as_str()).collect::<Vec<_>>(), ["a", "b", "c", "d"]);
    }

    #[test]
    fn panels_take_the_short_form_too() {
        let src = "kind = \"compare\"\ntitle = \"t\"\n[[panel]]\ntitle = \"One\"\nedges = [\"a -> b\"]\n[panel.nodes]\na = \"A\"\nb = \"B\"\n[[panel]]\ntitle = \"Two\"\nedges = [\"a -> zz\"]\n[panel.nodes]\na = \"A\"\n";
        let e = err(src);
        assert!(e.contains("panel \"Two\"") && e.contains("zz"), "{e}");
        let d = parse(&src.replace("a -> zz", "a -> a2").replace("[panel.nodes]\na = \"A\"\n", "[panel.nodes]\na = \"A\"\na2 = \"A2\"\n"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(panels(&d)[1].graph.nodes.len(), 2);
    }

    #[test]
    fn routing_is_for_flows_and_panels_take_it_from_the_top() {
        let err = err("kind = \"stack\"\ntitle = \"t\"\nrouting = \"orthogonal\"\n[[node]]\nid = \"a\"\n");
        assert!(err.contains("`routing` is only for `flow` and `compare`"), "{err}");
        let err = super::tests::err("kind = \"flow\"\ntitle = \"t\"\nrouting = \"square\"\n[[node]]\nid = \"a\"\n");
        assert!(err.contains("square"), "{err}");
        let panel = |r: &str| format!("[[panel]]\ntitle = \"p\"\n{r}[[panel.node]]\nid = \"a\"\n");
        let d = parse(&format!(
            "kind = \"compare\"\ntitle = \"t\"\nrouting = \"orthogonal\"\n{}{}",
            panel(""),
            panel("routing = \"curved\"\n")
        ))
        .unwrap();
        assert_eq!(panels(&d)[0].graph.routing, Some(Routing::Orthogonal));
        assert_eq!(panels(&d)[1].graph.routing, Some(Routing::Curved), "a panel's own routing wins");
        let d =
            parse(&format!("kind = \"compare\"\ntitle = \"t\"\ndirection = \"down\"\n{}{}", panel(""), panel("direction = \"right\"\n")))
                .unwrap();
        assert_eq!(
            (panels(&d)[0].graph.direction, panels(&d)[1].graph.direction),
            (Direction::Down, Direction::Right),
            "and so does its direction"
        );
    }

    #[test]
    fn every_error_points_at_the_place_that_is_wrong() {
        let cases = [
            (OK.replace("to = \"b\"", "to = \"zz\""), (9, 6), "no node has the id \"zz\""),
            (format!("{OK}[[node]]\nid = \"a\"\n"), (11, 6), "two nodes have the id \"a\""),
            (OK.replace("id = \"b\"", "id = \"b\"\ngroup = \"g\""), (7, 9), "which no [[group]] declares"),
            (format!("{OK}[[group]]\nid = \"g\"\n"), (11, 6), "group \"g\" has no nodes"),
            (OK.replace("kind = \"flow\"\ntitle = \"t\"", "kind = \"flow\"\ntitle = \"t\"\ncolour = 1"), (3, 1), "unknown field `colour`"),
            (OK.replace("title = \"t\"", "title = \" \""), (2, 9), "`title` is empty"),
            (OK.replace("[[node]]\nid = \"a\"", "[[node]]\nlabel = \"a\""), (3, 1), "a [[node]] has no `id`"),
            (SHORT.replace("a -> b: GET: /x", "a -> nowhere"), (3, 16), "no node has the id \"nowhere\""),
            (SHORT.replace("c = { group = \"h\" }", "c = { group = \"h\", colour = 1 }"), (10, 20), "node \"c\": unknown field `colour`"),
        ];
        for (src, place, what) in cases {
            assert_eq!(at(&src), place, "{what}");
            assert!(err(&src).contains(what), "{} does not say {what}", err(&src));
        }
    }

    #[test]
    fn a_key_the_kind_does_not_draw_says_which_kinds_do() {
        let line = "kind = \"line\"\ntitle = \"t\"\n[nodes]\na = \"A\"\n";
        assert_eq!(err(&line.replace("title", "direction = \"down\"\ntitle")), "`direction` is only for `flow` and `compare`");
        assert_eq!(
            err(&line.replace("[nodes]\na = \"A\"", "[nodes]\na = { label = \"A\", tag = \"x\" }")),
            "node \"a\": `tag` is only for `flow` and `compare`"
        );
        assert_eq!(
            err(&OK.replace("title", "tone = \"bad\"\ntitle")),
            "`tone` for the whole diagram is only for `line` and `stack`; give each node its own"
        );
        assert_eq!(err(&OK.replace("title", "footer = \"x\"\ntitle")), "`footer` belongs to a [[panel]] of a `compare`");
        let compare = "kind = \"compare\"\ntitle = \"t\"\nedges = [\"a -> b\"]\n";
        assert_eq!(err(compare), "`edges` goes inside each [[panel]] of a `compare`");
    }
}
