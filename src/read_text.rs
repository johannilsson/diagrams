//! Reading text, the format docs/format.md describes: the kind on the first line, then
//! lines of `what [tone]: text`, where indentation means "belongs to". They become
//! the parts `check` takes, each with where it is in the source.

use crate::check::{BranchAt, ColorAt, EdgeAt, FlowParts, GroupAt, NodeAt, NoteAt, PanelParts, Parts, Placed, Span, StepAt, Written};
use crate::edge::{self, Arrow, Ends};
use crate::error::Error;
use crate::model::{
    Content, Direction, Edge, Face, Group, Kind, Layer, Node, Paint, Rgb, Routing, Shade, Shape, Stack, Stop, Theme, Tone, Word,
};
use crate::node;
use std::iter::Peekable;

/// How deep lines may belong to lines: far past any picture that can be read, and
/// little enough to walk by recursion.
const DEEPEST: usize = 40;

/// Count only Stack containers. A component's properties can still follow.
const STACK_DEPTH: usize = 8;

/// The parts of a diagram written as text.
pub fn read(src: &str) -> Result<Written, Error> {
    let r = Reader { src };
    let items = r.items()?;
    let Some((first, rest)) = items.split_first() else {
        return Err(Error::new(format!("the source is empty: {KINDS}")));
    };
    let kind = r.kind(first)?;
    let mut set = Settings::default();
    let parts = match kind {
        Kind::Flow => {
            let flow = r.flow(rest, Scope::Flow, &mut set)?;
            Parts::Flow { flow, direction: set.direction.take().unwrap_or_default(), routing: set.routing.take() }
        }
        Kind::Compare => {
            let panels = r.panels(rest, &mut set)?;
            Parts::Compare { panels, direction: set.direction.take(), routing: set.routing.take() }
        }
        Kind::Line => {
            let (stops, edges) = r.stops(rest, &mut set)?;
            Parts::Line { stops, edges, start: set.start.take(), end: set.end.take(), tone: set.tone.take().unwrap_or_default() }
        }
        Kind::Stack => {
            let mut ids = vec![];
            let mut layers = vec![];
            for item in rest {
                let h = r.head(item)?;
                if !r.setting(Scope::Stack, &h, &item.under, &mut set)? {
                    let layer = r.layer(&h, &item.under, &mut ids, 0)?;
                    if !crate::stack::fits(&layer) {
                        return Err(r.err(&h.span, "this block is too wide to draw accurately: use fewer columns or nested rows"));
                    }
                    layers.push(layer);
                }
            }
            Parts::Stack { stack: Stack { layers, tone: set.tone.take().unwrap_or_default() }, ids }
        }
        Kind::Sequence => r.sequence(rest, &mut set)?,
    };
    let title = set.title.ok_or_else(|| r.err(&first.span, "no `title`: add a line `title: ...` that says what the picture shows"))?;
    let (theme, background) = (set.theme.unwrap_or_default(), set.background.unwrap_or_default());
    Ok(Written { title, theme, colors: set.colors.unwrap_or_default(), background, parts })
}

const KINDS: &str = "the first line is the kind alone: `flow`, `compare`, `sequence`, `line` or `stack`";

/// A line, and the lines that belong to it: those after it, indented further.
struct Item<'a> {
    text: &'a str,
    span: Span,
    under: Vec<Item<'a>>,
}

struct Line<'a> {
    text: &'a str,
    span: Span,
    indent: usize,
}

/// A line taken apart: `what [marks]: text`.
struct Head<'a> {
    what: &'a str,
    span: Span,
    tone: Option<Placed<Tone>>,
    shape: Option<Placed<Shape>>,
    /// What follows the first colon, when there is one. It may be empty.
    text: Option<Placed<&'a str>>,
}

/// Which lines a part of the source takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Flow,
    Compare,
    Panel,
    Line,
    Stack,
    Sequence,
}

impl Scope {
    /// Whether `word`, one of `SETTINGS`, is a setting here.
    fn takes(self, word: &str) -> bool {
        match word {
            "title" | "theme" | "colors" | "background" => self != Scope::Panel,
            "direction" | "routing" => matches!(self, Scope::Flow | Scope::Compare | Scope::Panel),
            "tone" => matches!(self, Scope::Line | Scope::Stack),
            "start" | "end" => self == Scope::Line,
            "footer" => self == Scope::Panel,
            _ => false,
        }
    }

    /// Where its settings go.
    fn top(self) -> &'static str {
        if self == Scope::Panel { "at the top of its panel" } else { "at the top, under the kind" }
    }

    /// Whether `word` means something of its own, so that no node can have it as
    /// its id. It is one list for every kind, so that a word in the wrong place is
    /// an error rather than a node; only `start` and `end`, good ids in a `flow`,
    /// are not in it where nothing is written so.
    fn reserves(self, word: &str) -> bool {
        match word {
            "start" => self == Scope::Line,
            "end" => matches!(self, Scope::Line | Scope::Sequence),
            _ => SETTINGS.contains(&word) || ["panel", "group", "note", "tag", "label", "loop", "opt", "alt", "else"].contains(&word),
        }
    }
}

const SETTINGS: [&str; 10] = ["title", "theme", "colors", "background", "direction", "routing", "tone", "start", "end", "footer"];

/// Why `word`, one of `SETTINGS`, is no setting where the scope does not take it.
fn refusal(word: &str) -> String {
    let why = match word {
        "direction" | "routing" => "is only for `flow` and `compare`",
        "tone" => "for the whole diagram is only for `line` and `stack`; give each node its own: `id [good]: Label`",
        "footer" => "belongs in a panel of a `compare`, indented under its `panel: ...`",
        "end" => "closes nothing here: a frame ends where the indentation does",
        _ => return format!("`{word}` is for the whole diagram: put it {}", Scope::Compare.top()),
    };
    format!("`{word}` {why}")
}

/// The settings of the diagram, or of a panel: each once, above what is drawn.
#[derive(Default)]
struct Settings {
    /// Whether a line that is no setting has been read: no setting comes after it.
    ended: bool,
    title: Option<Placed<String>>,
    theme: Option<Theme>,
    colors: Option<Vec<ColorAt>>,
    background: Option<bool>,
    direction: Option<Direction>,
    routing: Option<Routing>,
    tone: Option<Tone>,
    start: Option<String>,
    end: Option<String>,
    footer: Option<String>,
    footer_tone: Tone,
}

/// What a node can show: all of a `Face`, or only what a `Stop` has.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shows {
    Face,
    Stop,
}

/// Whether a line is a comment: a `#` with a space after it, or alone. Without the
/// space it can be the start of a line of text, such as `#1 slow`.
fn is_comment(line: &str) -> bool {
    line.strip_prefix('#').is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// The colour, or the two, that a line of `colors:` gives.
fn shade(text: &str) -> Option<Shade> {
    let (light, dark) = match text.split_once(',') {
        None => (text, None),
        Some((light, dark)) => (light, Some(Rgb::from_hex(dark.trim_start().strip_prefix("dark ")?.trim_start())?)),
    };
    Some(Shade { light: Rgb::from_hex(light.trim_end())?, dark })
}

const HASH: &str = "a comment has a space after its `#`: `# like this`";

/// Whether `s` can be a node's or a group's id. It starts and ends with a letter or
/// a digit, so that another format's `a --> b` is not an edge from `a-`, and holds
/// no `--` or `..`, so that `a--b` is a mistake that shows and not a node.
fn is_id(s: &str) -> bool {
    let ends = |c: char| c.is_alphanumeric() || c == '_';
    s.starts_with(ends) && s.ends_with(ends) && s.chars().all(|c| ends(c) || c == '-' || c == '.') && !holds_line(s)
}

/// Whether `s` has the line of an arrow in it, which there goes between spaces.
fn holds_line(s: &str) -> bool {
    s.contains("--") || s.contains("..")
}

/// `s` without the white space around it, and where what is left is, when `s`
/// starts at `at`.
pub fn trimmed(s: &str, at: usize) -> (&str, Span) {
    let start = at + (s.len() - s.trim_start().len());
    let t = s.trim();
    (t, start..start + t.len())
}

/// What follows `first second` in a line about that: the ids of `note on a`.
fn after<'a>(h: &Head<'a>, first: &str, second: &str) -> Option<Placed<&'a str>> {
    let rest = h.what.strip_prefix(first)?.strip_prefix(' ')?.trim_start().strip_prefix(second)?;
    if !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    let (value, span) = trimmed(rest, h.span.end - rest.len());
    Some(Placed { value, span })
}

struct Reader<'a> {
    src: &'a str,
}

impl<'a> Reader<'a> {
    fn err(&self, span: &Span, message: impl Into<String>) -> Error {
        Error::at(self.src, span.clone(), message)
    }

    /// The source's lines without the blank ones and the comments, each with those
    /// that belong to it.
    fn items(&self) -> Result<Vec<Item<'a>>, Error> {
        let mut lines = vec![];
        let mut at = 0;
        for raw in self.src.split_inclusive('\n') {
            let (text, span) = trimmed(raw, at);
            if !text.is_empty() && !is_comment(text) {
                let before = &raw[..span.start - at];
                if let Some(i) = before.find(|c| c != ' ') {
                    return Err(self.err(&(at + i..span.start), "indent with spaces: nothing else says how far in a line is"));
                }
                lines.push(Line { text, span, indent: before.len() });
            }
            at += raw.len();
        }
        self.block(&mut lines.into_iter().peekable(), 0, 0)
    }

    /// The lines from here on that are indented by `indent`, with what is under each.
    fn block(&self, lines: &mut Peekable<impl Iterator<Item = Line<'a>>>, indent: usize, depth: usize) -> Result<Vec<Item<'a>>, Error> {
        let mut out = vec![];
        while let Some(line) = lines.next_if(|l| l.indent >= indent) {
            if line.indent > indent {
                return Err(self.err(&line.span, "this line lines up with none above it: indent it like the lines it goes with"));
            }
            let under = match lines.peek() {
                Some(next) if next.indent > indent => {
                    if depth == DEEPEST {
                        return Err(self.err(&next.span, format!("more than {DEEPEST} levels of indentation")));
                    }
                    let deeper = next.indent;
                    self.block(lines, deeper, depth + 1)?
                }
                _ => vec![],
            };
            out.push(Item { text: line.text, span: line.span, under });
        }
        Ok(out)
    }

    fn kind(&self, first: &Item) -> Result<Kind, Error> {
        let why = if first.text.starts_with('#') { HASH } else { KINDS };
        let kind = Kind::from_word(first.text).ok_or_else(|| self.err(&first.span, why))?;
        match first.under.first() {
            Some(under) => Err(self.err(&under.span, "nothing belongs to the kind: start this line at the left edge")),
            None => Ok(kind),
        }
    }

    fn head(&self, item: &Item<'a>) -> Result<Head<'a>, Error> {
        let (line, at) = (item.text, item.span.start);
        if line.starts_with('#') {
            return Err(self.err(&item.span, HASH));
        }
        // Past an edge's ends: a text in quotes there can hold a `:` or a `[`.
        let past = edge::ends(line).map_or(0, |e| e.to.span.end);
        let end = line[past..].find([':', '[']).map_or(line.len(), |i| past + i);
        let (what, span) = trimmed(&line[..end], at);
        if what.is_empty() {
            return Err(self.err(&item.span, "a line starts with what it is about: `id: Label`, `a -> b: text`"));
        }
        let mut head = Head { what, span, tone: None, shape: None, text: None };
        let mut rest_at = end;
        if line[end..].starts_with('[') {
            let open = end + 1;
            let Some(len) = line[open..].find(']') else {
                return Err(self.err(&(at + end..item.span.end), "this `[` has no `]` after it"));
            };
            self.marks(&line[open..open + len], at + open, &mut head)?;
            rest_at = open + len + 1;
        }
        let (rest, rest_span) = trimmed(&line[rest_at..], at + rest_at);
        if let Some(text) = rest.strip_prefix(':') {
            let (value, span) = trimmed(text, rest_span.start + 1);
            head.text = Some(Placed { value, span });
        } else if !rest.is_empty() {
            return Err(self.err(&rest_span, "after the `]` comes `: text`, or nothing"));
        }
        Ok(head)
    }

    /// The words in a line's brackets: a tone, a shape, or one of each.
    fn marks(&self, inside: &str, at: usize, head: &mut Head) -> Result<(), Error> {
        let mut from = at;
        for part in inside.split(',') {
            let (mark, span) = trimmed(part, from);
            from += part.len() + 1;
            let twice = |what| Err(self.err(&span, format!("a second {what} in the same brackets")));
            if let Some(value) = Tone::from_word(mark) {
                if head.tone.is_some() {
                    return twice("tone");
                }
                head.tone = Some(Placed { value, span });
            } else if let Some(value) = Shape::from_word(mark) {
                if head.shape.is_some() {
                    return twice("shape");
                }
                head.shape = Some(Placed { value, span });
            } else {
                let why = format!("is not a tone ({}) or a shape ({})", Tone::WORDS.join(", "), Shape::WORDS.join(", "));
                // Empty brackets have nothing to mark but themselves.
                let span = if mark.is_empty() { at - 1..at + inside.len() + 1 } else { span };
                return Err(self.err(&span, format!("{mark:?} {why}")));
            }
        }
        Ok(())
    }

    /// A line's tone, where a shape means nothing.
    fn tone(&self, h: &Head) -> Result<Tone, Error> {
        match &h.shape {
            Some(shape) => Err(self.err(&shape.span, "only a node has a shape")),
            None => Ok(h.tone.as_ref().map_or(Tone::Plain, |t| t.value)),
        }
    }

    /// That a line has no brackets, where they mean nothing.
    fn unmarked(&self, h: &Head) -> Result<(), Error> {
        let marks = h.tone.as_ref().map(|t| &t.span).into_iter().chain(h.shape.as_ref().map(|s| &s.span));
        match marks.min_by_key(|s| s.start) {
            Some(span) => Err(self.err(span, format!("`{}` takes no brackets", h.what))),
            None => Ok(()),
        }
    }

    /// The text of a line that has one, going on over the lines under it. Where it
    /// is empty, it is placed at what it is the text of; else at its first line.
    fn text(&self, h: &Head<'a>, under: &[Item<'a>]) -> Result<Placed<String>, Error> {
        let Some(first) = &h.text else {
            return Err(self.err(&h.span, format!("`{}` needs a text: `{}: ...`", h.what, h.what)));
        };
        let mut lines: Vec<&str> = Some(first.value).filter(|t| !t.is_empty()).into_iter().collect();
        let mut span = if lines.is_empty() { h.span.clone() } else { first.span.clone() };
        for more in under {
            if let Some(further) = more.under.first() {
                return Err(self.err(&further.span, "a text goes on in lines that line up: this one is further in than the one before it"));
            }
            if lines.is_empty() {
                span = more.span.clone();
            }
            lines.push(more.text);
        }
        Ok(Placed { value: lines.join("\n"), span })
    }

    /// The label of a line that holds other lines: after its colon, or in a `label: ...`
    /// under it, which can have several lines. Whoever reads the lines under it skips that one.
    fn label(&self, h: &Head<'a>, under: &[Item<'a>]) -> Result<Option<Placed<String>>, Error> {
        let own = h.text.as_ref().filter(|t| !t.value.is_empty());
        let mut label = own.map(|t| Placed { value: t.value.to_string(), span: t.span.clone() });
        for item in under {
            let l = self.head(item)?;
            if l.what == "label" {
                self.unmarked(&l)?;
                self.once(&l, &mut label, self.said(&l, &item.under)?)?;
            }
        }
        Ok(label)
    }

    /// The label of a line that needs one; empty, as `text` gives it, when there is none.
    fn titled(&self, h: &Head<'a>, under: &[Item<'a>]) -> Result<Placed<String>, Error> {
        match self.label(h, under)? {
            Some(label) => Ok(label),
            None => self.text(h, &[]),
        }
    }

    /// The text of a line that can go without.
    fn maybe_text(&self, h: &Head<'a>, under: &[Item<'a>]) -> Result<Option<String>, Error> {
        match (&h.text, under.first()) {
            (Some(_), _) => Ok(Some(self.text(h, under)?.value).filter(|t| !t.is_empty())),
            (None, Some(more)) => Err(self.err(&more.span, "nothing goes under this line's `a -> b`: a text for it starts after a `:`")),
            (None, None) => Ok(None),
        }
    }

    /// A text that must say something.
    fn said(&self, h: &Head<'a>, under: &[Item<'a>]) -> Result<Placed<String>, Error> {
        let text = self.text(h, under)?;
        if text.value.is_empty() { Err(self.err(&text.span, format!("`{}` is empty", h.what))) } else { Ok(text) }
    }

    /// Whether the line is a setting; then it is in `set`. After one that is not, none may come.
    fn setting(&self, scope: Scope, h: &Head<'a>, under: &[Item<'a>], set: &mut Settings) -> Result<bool, Error> {
        let Some(first) = h.what.split_whitespace().next().filter(|w| SETTINGS.contains(w) && scope.reserves(w)) else {
            set.ended = true;
            return Ok(false);
        };
        // `title -> a` is an edge, to be told that no node has that id.
        if edge::has_arrow(h.what) {
            return Ok(false);
        }
        if !scope.takes(first) {
            return Err(self.err(&h.span, refusal(first)));
        }
        if first != h.what {
            return Err(self.colon(h, first));
        }
        if set.ended {
            return Err(self.err(&h.span, format!("`{first}` is a setting, and they come first: put it {}", scope.top())));
        }
        if first == "footer" {
            set.footer_tone = self.tone(h)?;
        } else {
            self.unmarked(h)?;
        }
        let said = || self.said(h, under);
        match first {
            "title" => {
                // As part of the title it would be missed: no picture shows its title.
                let setting = |i: &&Item| i.text.split_once(':').is_some_and(|(w, _)| scope.takes(w.trim_end()));
                if let Some(lost) = under.iter().find(setting) {
                    return Err(self.err(&lost.span, "indented, this is more of the title: start it at the left edge"));
                }
                self.once(h, &mut set.title, self.text(h, under)?)
            }
            "theme" => self.once(h, &mut set.theme, self.choice(h, under)?),
            "colors" => self.once(h, &mut set.colors, self.colors(h, under)?),
            "background" => {
                let on = match said()?.value.as_str() {
                    "true" => true,
                    "false" => false,
                    other => return Err(self.err(&self.text(h, under)?.span, format!("{other:?}: `background` is `true` or `false`"))),
                };
                self.once(h, &mut set.background, on)
            }
            "direction" => self.once(h, &mut set.direction, self.choice(h, under)?),
            "routing" => self.once(h, &mut set.routing, self.choice(h, under)?),
            "tone" => self.once(h, &mut set.tone, self.choice(h, under)?),
            "start" => self.once(h, &mut set.start, said()?.value),
            "end" => self.once(h, &mut set.end, said()?.value),
            "footer" => self.once(h, &mut set.footer, said()?.value),
            _ => unreachable!("`Scope::takes` takes only these"),
        }?;
        Ok(true)
    }

    /// The lines under `colors:`.
    fn colors(&self, h: &Head<'a>, under: &[Item<'a>]) -> Result<Vec<ColorAt>, Error> {
        match &h.text {
            None => return Err(self.err(&h.span, "`colors` ends in a colon: `colors:`, and under it lines such as `accent: #7a3cff`")),
            Some(text) if !text.value.is_empty() => {
                return Err(self.err(&text.span, "each colour goes on a line of its own under `colors:`, such as `accent: #7a3cff`"));
            }
            Some(_) if under.is_empty() => {
                return Err(self.err(&h.span, "`colors` is empty: indent its colours under it, such as `accent: #7a3cff`"));
            }
            Some(_) => {}
        }
        let mut out: Vec<ColorAt> = vec![];
        for item in under {
            let c = self.head(item)?;
            let Some(paint) = Paint::from_word(c.what) else {
                return Err(self.err(&c.span, format!("{:?} is not a colour to set ({})", c.what, Paint::WORDS.join(", "))));
            };
            self.unmarked(&c)?;
            if out.iter().any(|o| o.paint == paint) {
                return Err(self.err(&c.span, format!("a second `{}`", c.what)));
            }
            let text = self.text(&c, &item.under)?;
            let Some(shade) = shade(&text.value) else {
                let how = "a colour is `#7a3cff`, or `#7a3cff, dark #a98bff` with another for dark mode";
                return Err(self.err(&text.span, format!("{:?}: {how}", text.value)));
            };
            out.push(ColorAt { paint, shade, span: text.span });
        }
        Ok(out)
    }

    /// A setting's value, one of a few words.
    fn choice<T: Word>(&self, h: &Head<'a>, under: &[Item<'a>]) -> Result<T, Error> {
        let text = self.text(h, under)?;
        let one_of = || format!("`{}` is `{}`, not {:?}", h.what, T::WORDS.join("` or `"), text.value);
        T::from_word(&text.value).ok_or_else(|| self.err(&text.span, one_of()))
    }

    fn once<T>(&self, h: &Head, slot: &mut Option<T>, value: T) -> Result<(), Error> {
        match slot.replace(value) {
            Some(_) => Err(self.err(&h.span, format!("a second `{}`", h.what))),
            None => Ok(()),
        }
    }

    /// `loop every 2 s` for `loop: every 2 s`.
    fn colon(&self, h: &Head, word: &str) -> Error {
        self.err(&h.span, format!("`{word}` takes its text after a colon: `{word}: ...`"))
    }

    /// Whether the line is an edge, and which.
    fn edge(&self, h: &Head<'a>, under: &[Item<'a>]) -> Result<Option<EdgeAt>, Error> {
        if !edge::has_arrow(h.what) {
            // Another format's arrow, or half of one of ours.
            return if h.what.contains(['<', '>']) { Err(self.bad_edge(h)) } else { Ok(None) };
        }
        let Some(Ends { from, arrow: Arrow { style, marks }, labels: end_labels, to }) = edge::ends(h.what) else {
            return Err(self.bad_edge(h));
        };
        if !is_id(from.value) || !is_id(to.value) || to.span.end != h.what.len() {
            return Err(self.bad_edge(h));
        }
        let (tone, label) = (self.tone(h)?, self.maybe_text(h, under)?);
        let edge = Edge { from: from.value.into(), to: to.value.into(), label, tone, style, marks, end_labels };
        let here = |s: Span| h.span.start + s.start..h.span.start + s.end;
        Ok(Some(EdgeAt { edge, from: here(from.span), to: here(to.span) }))
    }

    fn bad_edge(&self, h: &Head) -> Error {
        let how = "write an edge as `from -> to`, or `from ..> to` (dashed), or with a class diagram's arrow such as `base <|-- sub`, with text at an end in quotes, as in `whole '1' *-- '1..*' part`, and an optional `[tone]` and `: text` after it";
        self.err(&h.span, format!("{:?}: {how}", h.what))
    }

    /// A line that is nothing else is a node, if what it starts with can be its id.
    fn node(&self, scope: Scope, h: &Head<'a>, under: &[Item<'a>], shows: Shows) -> Result<NodeAt<Face>, Error> {
        let first = h.what.split_whitespace().next().expect("`head` refuses a line about nothing");
        // Drawn, these would be a box that says `#7a3cff`, and one with an odd line under it.
        if Paint::from_word(h.what).is_some() && h.text.as_ref().is_some_and(|t| shade(t.value).is_some()) {
            return Err(self.err(
                &h.span,
                format!(
                    "a colour is set under `colors:`: indent this there (for a node, put its text in a `label: ...` under `{}`)",
                    h.what
                ),
            ));
        }
        let is_colour = |i: &Item| i.text.split_once(':').is_some_and(|(w, _)| Paint::WORDS.contains(&w.trim_end()));
        if ["color", "colour", "colours"].contains(&h.what) && under.iter().any(is_colour) {
            return Err(self.err(&h.span, "colours are set under `colors:`, spelled so"));
        }
        if scope.reserves(first) {
            let why = match first {
                "note" => match scope {
                    Scope::Flow | Scope::Panel => {
                        "says which node it is on: `note on id: ...`; or indent it under its node, to be in its box"
                    }
                    Scope::Sequence => "says which nodes it is over: `note over id: ...`; or indent it under its node, to be in its box",
                    Scope::Compare | Scope::Line | Scope::Stack => "is part of a node: indent it under the node, as `note: ...`",
                },
                "tag" => "is part of a node: indent it under the node",
                "label" => "is for the line it is under: a node, a group, a panel or a frame",
                "group" => "is only for `flow`, `compare` and `stack`",
                "panel" => "is only for `compare`",
                _ => "is a frame around some of the messages of a `sequence`",
            };
            return Err(self.err(&h.span, format!("`{first}` {why}")));
        }
        if !is_id(h.what) {
            if holds_line(h.what) {
                let why = "is not an id: `--` and `..` are the lines of arrows, which go between spaces: `a -- b`, `a <|-- b`";
                return Err(self.err(&h.span, format!("{:?} {why}", h.what)));
            }
            let why = "is not an id: an id is one word of letters, digits, `-`, `_` and `.`, and a node is `id: Label`";
            return Err(self.err(&h.span, format!("{:?} {why}", h.what)));
        }
        if let (Shows::Stop, Some(shape)) = (shows, &h.shape) {
            return Err(self.err(&shape.span, "a shape is only for `flow`, `compare` and `sequence`"));
        }
        let label = self.label(h, under)?;
        let (mut tag, mut note) = (None, None);
        for item in under {
            let d = self.head(item)?;
            match d.what {
                "label" => {}
                "tag" if shows == Shows::Stop => {
                    return Err(self.err(&d.span, "`tag` is only for `flow`, `compare` and `sequence`"));
                }
                "tag" | "note" => {
                    self.unmarked(&d)?;
                    self.once(&d, if d.what == "tag" { &mut tag } else { &mut note }, self.said(&d, &item.under)?.value)?;
                }
                _ => {
                    let takes = match shows {
                        Shows::Face => "`tag: ...`, `note: ...`",
                        Shows::Stop => "`note: ...`",
                    };
                    return Err(self.err(
                        &item.span,
                        format!("under a node come {takes} and, for a label of several lines, `label: ...`; anything else lines up with the node"),
                    ));
                }
            }
        }
        let tone = h.tone.as_ref().map_or(Tone::Plain, |t| t.value);
        let shape = h.shape.as_ref().map_or(Shape::Box, |s| s.value);
        let face = Face { label: label.map_or_else(|| h.what.to_string(), |l| l.value), tag, note, tone, shape };
        // Line and Stack decide how much room to give their text in layout.
        let node = match shows {
            Shows::Face => node::broken(face),
            Shows::Stop => face,
        };
        Ok(NodeAt { node, id: h.what.to_string(), span: h.span.clone(), group: None })
    }

    /// What a `flow` or a panel holds, with its settings put in `set`.
    fn flow(&self, items: &[Item<'a>], scope: Scope, set: &mut Settings) -> Result<FlowParts, Error> {
        let mut out = FlowParts::default();
        for item in items {
            let h = self.head(item)?;
            // A panel's `label` is its title, which `panels` has read.
            if (scope == Scope::Panel && h.what == "label") || self.setting(scope, &h, &item.under, set)? {
                continue;
            }
            if let Some(edge) = self.edge(&h, &item.under)? {
                out.edges.push(edge);
            } else if let Some(on) = after(&h, "note", "on") {
                if !is_id(on.value) {
                    return Err(self.err(&on.span, format!("a note is on one node, by its id, not {:?}", on.value)));
                }
                let on = Placed { value: on.value.to_string(), span: on.span };
                out.notes.push(NoteAt { text: self.text(&h, &item.under)?, on, tone: self.tone(&h)? });
            } else if after(&h, "note", "over").is_some() {
                return Err(self.err(&h.span, "`note over` is for a `sequence`; here a note is on one node: `note on id: ...`"));
            } else if h.what == "group" || h.what.starts_with("group ") {
                self.group(&h, &item.under, None, scope, &mut out)?;
            } else {
                out.nodes.push(in_group(self.node(scope, &h, &item.under, Shows::Face)?, None));
            }
        }
        Ok(out)
    }

    /// A group, and all in it. `within` is the id of the group it is in.
    fn group(&self, h: &Head<'a>, under: &[Item<'a>], within: Option<&str>, scope: Scope, out: &mut FlowParts) -> Result<(), Error> {
        let (id, id_at) = trimmed(&h.what["group".len()..], h.span.start + "group".len());
        if !is_id(id) {
            return Err(self.err(&h.span, "a group is `group id: Label`, and its id one word"));
        }
        let label = self.label(h, under)?.map(|l| l.value);
        out.groups.push(GroupAt {
            group: Group { id: id.to_string(), label, tone: self.tone(h)?, within: within.map(str::to_string) },
            id: id_at.clone(),
        });
        for item in under {
            let n = self.head(item)?;
            if n.what == "label" {
                continue;
            }
            let first = n.what.split_whitespace().next();
            if let Some(word) = first.filter(|w| scope.reserves(w) && SETTINGS.contains(w))
                && !edge::has_arrow(n.what)
            {
                let why = match word {
                    "tone" => format!("a group's tone goes in its brackets: `group {id} [good]: ...`"),
                    _ if scope.takes(word) => format!("`{word}` is not for a group: put it {}", scope.top()),
                    _ => refusal(word),
                };
                return Err(self.err(&n.span, why));
            }
            if edge::has_arrow(n.what) || first == Some("note") {
                return Err(self.err(&item.span, "a group holds only nodes and groups: line this up with the outermost `group`"));
            }
            if first == Some("group") {
                self.group(&n, &item.under, Some(id), scope, out)?;
                continue;
            }
            let node = self.node(scope, &n, &item.under, Shows::Face)?;
            out.nodes.push(in_group(node, Some(id.to_string())));
        }
        Ok(())
    }

    fn panels(&self, items: &[Item<'a>], set: &mut Settings) -> Result<Vec<PanelParts>, Error> {
        let mut out = vec![];
        for item in items {
            let h = self.head(item)?;
            if self.setting(Scope::Compare, &h, &item.under, set)? {
                continue;
            }
            match h.what.split_whitespace().next() {
                Some("panel") if h.what == "panel" => {}
                Some("panel") => return Err(self.colon(&h, "panel")),
                _ => return Err(self.err(&h.span, "in a `compare` this goes inside a panel: indent it under a `panel: Title`")),
            }
            self.unmarked(&h)?;
            let title = self.titled(&h, &item.under)?;
            if title.value.is_empty() {
                return Err(self.err(&title.span, "a panel needs a title: `panel: Title`"));
            }
            let mut own = Settings::default();
            let flow = self.flow(&item.under, Scope::Panel, &mut own)?;
            let Settings { direction, routing, footer, footer_tone, .. } = own;
            out.push(PanelParts { title, footer, footer_tone, direction, routing, flow });
        }
        Ok(out)
    }

    /// `row` was already a layer id. Only children other than its properties
    /// turn that id into an anonymous container.
    fn layer(&self, h: &Head<'a>, under: &[Item<'a>], ids: &mut Vec<Placed<String>>, depth: usize) -> Result<Layer, Error> {
        if self.edge(h, under)?.is_some() {
            return Err(self.err(&h.span, "a `stack` draws no edges: its layers are in order"));
        }
        let word = h.what.split_whitespace().next().expect("a head has a word");
        if Scope::Stack.reserves(word) && SETTINGS.contains(&word) {
            let why = match word {
                "tone" => "put `tone` at the top of the stack or use brackets on the container, as in `row [good]`".to_string(),
                _ if Scope::Stack.takes(word) => format!("put `{word}` at the top of the stack, before its layers"),
                _ => refusal(word),
            };
            return Err(self.err(&h.span, why));
        }
        let property = |item: &Item<'a>| self.head(item).is_ok_and(|d| matches!(d.what, "label" | "note"));
        let direction = match word {
            "group" => Some(Direction::Down),
            "row" if h.what != "row" || !under.iter().all(property) => Some(Direction::Right),
            _ => None,
        };
        let tone = h.tone.as_ref().map(|t| t.value);
        let Some(direction) = direction else {
            let NodeAt { node, id, span, .. } = self.node(Scope::Stack, h, under, Shows::Stop)?;
            ids.push(Placed { value: id, span });
            return Ok(Layer { tone, content: Content::Component { label: node.label, note: node.note } });
        };
        if depth == STACK_DEPTH {
            return Err(self.err(&h.span, format!("a stack takes at most {STACK_DEPTH} levels of rows and groups")));
        }
        self.tone(h)?;
        let (id, span) = trimmed(&h.what[word.len()..], h.span.start + word.len());
        let label = self.label(h, under)?;
        let heading = if id.is_empty() {
            if label.is_some() {
                return Err(self.err(&h.span, format!("a heading needs an id: `{word} id: Label`")));
            }
            None
        } else {
            if !is_id(id) {
                return Err(self.err(&span, format!("a `{word}` id is one word")));
            }
            ids.push(Placed { value: id.to_string(), span });
            Some(label.map_or_else(|| id.to_string(), |l| l.value))
        };
        let mut children = vec![];
        for item in under {
            let child = self.head(item)?;
            if child.what != "label" {
                children.push(self.layer(&child, &item.under, ids, depth + 1)?);
            }
        }
        if children.is_empty() {
            return Err(self.err(&h.span, format!("empty `{word}`: indent at least one layer under it")));
        }
        Ok(Layer { tone, content: Content::Container { direction, heading, children } })
    }

    /// A line's stops and edges.
    fn stops(&self, items: &[Item<'a>], set: &mut Settings) -> Result<(Vec<NodeAt<Stop>>, Vec<EdgeAt>), Error> {
        let scope = Scope::Line;
        let (mut stops, mut edges) = (vec![], vec![]);
        for item in items {
            let h = self.head(item)?;
            if self.setting(scope, &h, &item.under, set)? {
                continue;
            }
            if let Some(edge) = self.edge(&h, &item.under)? {
                edges.push(edge);
            } else {
                let NodeAt { node: Face { label, note, tone, .. }, id, span, .. } = self.node(scope, &h, &item.under, Shows::Stop)?;
                stops.push(NodeAt { node: Stop { label, note, tone }, id, span, group: None });
            }
        }
        Ok((stops, edges))
    }

    fn sequence(&self, items: &[Item<'a>], set: &mut Settings) -> Result<Parts, Error> {
        let (mut participants, mut steps) = (vec![], vec![]);
        for item in items {
            let h = self.head(item)?;
            if !self.setting(Scope::Sequence, &h, &item.under, set)? && !self.step(&h, &item.under, &mut steps)? {
                participants.push(self.node(Scope::Sequence, &h, &item.under, Shows::Face)?);
            }
        }
        Ok(Parts::Sequence { participants, steps })
    }

    /// The steps in a frame, or in one of an `alt`'s branches.
    fn branch(&self, word: &'static str, h: &Head<'a>, under: &[Item<'a>]) -> Result<BranchAt, Error> {
        let when = self.titled(h, under)?;
        let mut steps = vec![];
        for item in under {
            let h = self.head(item)?;
            if h.what == "label" {
                continue;
            }
            if h.what == "end" {
                return Err(self.err(&h.span, "a frame needs no `end`: it ends where the indentation does"));
            }
            if !self.step(&h, &item.under, &mut steps)? {
                return Err(
                    self.err(&item.span, format!("a frame holds messages, notes and frames: line this up with the `{word}` if it is none"))
                );
            }
        }
        Ok(BranchAt { word, when, tone: self.tone(h)?, steps, span: h.span.clone() })
    }

    /// Whether the line is a step; then it is the last of `steps`.
    fn step(&self, h: &Head<'a>, under: &[Item<'a>], steps: &mut Vec<StepAt>) -> Result<bool, Error> {
        if let Some(message) = self.edge(h, under)? {
            steps.push(StepAt::Message(message));
            return Ok(true);
        }
        if let Some(over) = after(h, "note", "over") {
            let mut from = over.span.start;
            let mut ids = vec![];
            for part in over.value.split(',') {
                let (id, span) = trimmed(part, from);
                from += part.len() + 1;
                if !is_id(id) {
                    let at = if over.value.is_empty() { &h.span } else { &over.span };
                    return Err(self.err(at, "a note is over a node, or several: `note over a, b: ...`"));
                }
                ids.push(Placed { value: id.to_string(), span });
            }
            steps.push(StepAt::Note { text: self.text(h, under)?, over: ids, tone: self.tone(h)? });
            return Ok(true);
        }
        if after(h, "note", "on").is_some() {
            return Err(self.err(&h.span, "`note on` is for a `flow`; in a `sequence` a note is over its nodes: `note over id: ...`"));
        }
        let first = h.what.split_whitespace().next().expect("`head` refuses a line about nothing");
        let Some(word) = ["loop", "opt", "alt", "else"].into_iter().find(|w| *w == first) else { return Ok(false) };
        if h.what != word {
            return Err(self.colon(h, word));
        }
        let branch = self.branch(word, h, under)?;
        match word {
            "loop" => steps.push(StepAt::Loop(branch)),
            "opt" => steps.push(StepAt::Opt(branch)),
            "alt" => steps.push(StepAt::Alt { branches: vec![branch], span: h.span.clone() }),
            _ => match steps.last_mut() {
                Some(StepAt::Alt { branches, .. }) => branches.push(branch),
                _ => return Err(self.err(&h.span, "an `else` comes right after an `alt`, and lines up with it")),
            },
        }
        Ok(true)
    }
}

fn in_group(n: NodeAt<Face>, group: Option<String>) -> NodeAt<Node> {
    let NodeAt { node: face, id, span, .. } = n;
    NodeAt { node: Node { id: id.clone(), face, group: group.clone() }, id, span, group }
}

#[cfg(test)]
mod tests {
    use crate::model::{Body, Direction, Edge, Frame, LineStyle, Marker, Marks, Routing, Shape, Step, Tone};
    use crate::source::parse;

    #[test]
    fn stack_containers_validate_their_children_at_the_source() {
        for (body, place, why) in [
            ("row clients: Clients", (3, 1), "empty `row`"),
            ("row\n  group", (4, 3), "empty `group`"),
            ("group g\n  label: Header", (3, 1), "empty `group`"),
            ("group g\n  row x\n    g", (5, 5), "two nodes"),
            ("row\n  a\n  a -> b", (5, 3), "draws no edges"),
            ("group g\n  title: t", (4, 3), "put `title` at the top of the stack"),
            ("row\n  tone: good\n  b", (4, 3), "use brackets on the container"),
            ("group\n  row\n    theme: light", (5, 5), "put `theme` at the top of the stack"),
            ("group\n  direction: down", (4, 3), "only for `flow` and `compare`"),
            ("row several words\n  a", (3, 5), "one word"),
            ("group [round]\n  x", (3, 8), "only a node has a shape"),
        ] {
            refused(&format!("stack\ntitle: t\n{body}"), place, why);
        }
    }

    #[test]
    fn only_containers_count_towards_stack_depth() {
        let mut src = String::from("stack\ntitle: T\n");
        for i in 0..8 {
            let word = if i % 2 == 0 { "row" } else { "group" };
            src += &format!("{}{word}\n", " ".repeat(i));
        }
        let leaf = "        row\n         label: Last\n         note: Still fits";
        assert!(parse(&format!("{src}{leaf}")).unwrap().render().contains("Still fits"));
        refused(&format!("{src}        row\n         a"), (11, 9), "at most 8 levels");
    }

    #[test]
    fn rows_can_exhaust_coordinate_precision_even_within_the_depth_limit() {
        let mut src = String::from("stack\ntitle: T\n");
        for i in 0..8 {
            let indent = " ".repeat(i);
            src += &format!("{indent}row\n");
            for j in 0..50 {
                src += &format!("{indent} n{i}_{j}\n");
            }
        }
        refused(&src, (3, 1), "too wide to draw accurately");
    }

    #[test]
    fn row_remains_an_id() {
        for body in ["row", "row: Old row", "row [good]\n  label: Old row\n  note: Still here"] {
            for kind in ["stack", "line"] {
                let svg = parse(&format!("{kind}\ntitle: t\n{body}")).unwrap().render();
                let other = if body == "row" { "x: row".to_string() } else { body.replacen("row", "x", 1) };
                assert_eq!(svg, parse(&format!("{kind}\ntitle: t\n{other}")).unwrap().render());
            }
        }
    }

    /// That `parse` refuses `src` with `what`, at `place`.
    fn refused(src: &str, place: (usize, usize), what: &str) {
        let e = parse(src).err().unwrap_or_else(|| panic!("no error, expected {what:?}, in:\n{src}"));
        let at = e.location().unwrap_or_else(|| panic!("no location: {e}"));
        assert!(e.message().contains(what), "{e}\ndoes not say {what:?}");
        assert_eq!((at.line, at.column), place, "{e}");
    }

    /// `from` in `src`, once, turned into `to`.
    fn with(src: &str, from: &str, to: &str) -> String {
        assert_eq!(src.matches(from).count(), 1, "{from:?} should be there once");
        src.replace(from, to)
    }

    const FLOW: &str = "\
# A comment.
flow
title: A title: with a colon, a # and a [bracket]
direction: down

a: A
group g [accent]: The group
  b [cylinder, good]: \"B\" \\n C:\\dir
    tag: store
    note: one
      two
  # A comment between nodes.
  c-1.x_y
d [warn]
  label: first
    second

a -> b: GET: /x
b ..> c-1.x_y [bad]: it failed
  twice
c-1.x_y->d
note on b [warn]: slow
  at night
";

    #[test]
    fn a_flow_reads_as_it_is_written() {
        let d = parse(FLOW).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(d.title(), "A title: with a colon, a # and a [bracket]");
        let g = d.graph();
        assert_eq!((g.direction, g.routing), (Direction::Down, None));
        let labels: Vec<&str> = g.nodes.iter().map(|n| n.face.label.as_str()).collect();
        assert_eq!(labels, ["A", "\"B\" \\n C:\\dir", "c-1.x_y", "first\nsecond"], "in order, as they are, or the id");
        let b = &g.nodes[1];
        assert_eq!((b.face.shape, b.face.tone), (Shape::Cylinder, Tone::Good));
        assert_eq!((b.face.tag.as_deref(), b.face.note.as_deref()), (Some("store"), Some("one\ntwo")));
        let groups: Vec<Option<&str>> = g.nodes.iter().map(|n| n.group.as_deref()).collect();
        assert_eq!(groups, [None, Some("g"), Some("g"), None]);
        assert_eq!((g.groups[0].label.as_deref(), g.groups[0].tone), (Some("The group"), Tone::Accent));
        let edges: Vec<_> = g.edges.iter().map(|e| (e.from.as_str(), e.to.as_str(), e.label.as_deref(), e.tone, e.style)).collect();
        assert_eq!(
            edges,
            [
                ("a", "b", Some("GET: /x"), Tone::Plain, LineStyle::Solid),
                ("b", "c-1.x_y", Some("it failed\ntwice"), Tone::Bad, LineStyle::Dashed),
                ("c-1.x_y", "d", None, Tone::Plain, LineStyle::Solid),
            ]
        );
        assert_eq!((g.notes[0].on, g.notes[0].text.as_str(), g.notes[0].tone), (1, "slow\nat night", Tone::Warn));
    }

    #[test]
    fn windows_line_ends_and_a_missing_last_one_change_nothing() {
        let want = format!("{:?}", parse(FLOW).unwrap());
        assert_eq!(format!("{:?}", parse(&FLOW.replace('\n', "\r\n")).unwrap()), want);
        assert_eq!(format!("{:?}", parse(FLOW.trim_end()).unwrap()), want);
    }

    #[test]
    fn colours_are_read_and_their_names_stay_ids() {
        let src = "flow\ntitle: t\ncolors:\n  ink: #2b1d0e, dark #F3E9DC\n  accent: #73f\n  warn: #b36b00 ,dark  #ffb84d\naccent: Accent\nink\naccent -> ink\n";
        let d = parse(src).unwrap_or_else(|e| panic!("{e}"));
        let set: Vec<String> =
            d.palette.iter().map(|(p, s)| format!("{p:?} {} {}", s.light, s.dark.map_or("-".into(), |d| d.to_string()))).collect();
        assert_eq!(set, ["Ink #2b1d0e #f3e9dc", "Accent #7733ff -", "Warn #b36b00 #ffb84d"]);
        let ids: Vec<&str> = d.graph().nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["accent", "ink"]);
        for (kind, more) in [("line", ""), ("stack", ""), ("sequence", "bad -> bad: hi\n")] {
            parse(&format!("{kind}\ntitle: t\ncolors:\n  bad: #123\nbad: Bad\n  note: n\n{more}"))
                .unwrap_or_else(|e| panic!("{kind}: {e}"));
        }
        for id in ["color", "colour", "colours"] {
            for line in ["label: C", "tag: column", "note: ink or bg"] {
                parse(&format!("flow\ntitle: t\n{id}: C\n  {line}\n").replace("C\n  label", "\n  label")).unwrap_or_else(|e| panic!("{e}"));
            }
        }
        parse("flow\ntitle: t\ncolor\nbad\n  label: #123\n").expect("a node, and a node that says `#123`");
    }

    #[test]
    fn wrong_colours_say_what_is_wrong_and_where() {
        let cases = [
            ("colors:\n  acent: #7a3cff", (4, 3), "\"acent\" is not a colour to set (ink, bg, accent, good, bad, warn)"),
            ("colors:\n  muted: #7a3cff", (4, 3), "is not a colour to set"),
            ("colors:\n  accent: 7a3cff", (4, 11), "a colour is `#7a3cff`"),
            ("colors:\n  accent: #7a3cf", (4, 11), "a colour is `#7a3cff`"),
            ("colors:\n  accent: #7a3cfé", (4, 11), "a colour is `#7a3cff`"),
            ("colors:\n  accent: red;}", (4, 11), "a colour is `#7a3cff`"),
            ("colors:\n  accent: dark #7a3cff", (4, 11), "a colour is `#7a3cff`"),
            ("colors:\n  accent: #7a3cff, #a98bff", (4, 11), "a colour is `#7a3cff`"),
            ("colors:\n  accent: #7a3cff, dark#a98bff", (4, 11), "a colour is `#7a3cff`"),
            ("colors:\n  accent:", (4, 3), "a colour is `#7a3cff`"),
            ("colors:\n  accent", (4, 3), "`accent` needs a text"),
            ("colors:\n  accent [good]: #7a3cff", (4, 11), "`accent` takes no brackets"),
            ("colors:\n  accent: #7a3cff\n  accent: #7a3cff", (5, 3), "a second `accent`"),
            ("colors:\n  accent: #7a3cff\ncolors:\n  bad: #7a3cff", (5, 1), "a second `colors`"),
            ("colors:", (3, 1), "`colors` is empty"),
            ("colors: #7a3cff", (3, 9), "on a line of its own"),
            ("colors", (3, 1), "`colors` ends in a colon"),
            ("colors -> a", (3, 1), "no node has the id \"colors\""),
            ("accent: #7a3cff", (3, 1), "a colour is set under `colors:`"),
            ("ink: #fff, dark #000", (3, 1), "a colour is set under `colors:`"),
            ("colours:\n  accent: #7a3cff", (3, 1), "under `colors:`, spelled so"),
            ("color:\n  accent: #7a3cff", (3, 1), "under `colors:`, spelled so"),
            ("group g\n  colors:\n    bad: #7a3cff", (4, 3), "`colors` is not for a group: put it at the top, under the kind"),
            ("colors:\n  ink: #2b1d0e", (4, 8), "`ink` needs a colour for dark mode too: `ink: #2b1d0e, dark #...`"),
            ("colors:\n  accent: #7a3cff\n  bg: #fff", (5, 7), "`bg` needs a colour for dark mode too"),
            ("theme: inherit\ncolors:\n  ink: #fff, dark #000", (5, 8), "`ink` is the page's own"),
            ("theme: inherit\ncolors:\n  bg: #fff", (5, 7), "`bg` is the page's own"),
            ("colors:\n  bad: #fff, dark #000\ntheme: inherit", (4, 8), "cannot tell whether the page is dark"),
        ];
        for (lines, place, what) in cases {
            refused(&format!("flow\ntitle: t\n{lines}\na: A\n"), place, what);
        }
        refused(
            "compare\ntitle: t\npanel: A\n  colors:\n    bad: #fff\n  a\npanel: B\n  b\n",
            (4, 3),
            "`colors` is for the whole diagram: put it at the top, under the kind",
        );
        refused("flow\ntitle: t\n  colors:\n    bad: #fff\na\n", (3, 3), "this is more of the title");
        refused("stack\ntitle: t\nbad: #fff\n", (3, 1), "a colour is set under `colors:`");
    }

    #[test]
    fn a_setting_comes_before_what_is_drawn() {
        for (src, line) in [
            ("flow\ntitle: t\na\ntheme: auto\n", 4),
            ("flow\na\ntitle: t\n", 3),
            ("flow\ntitle: t\na -> b\ncolors:\n  bad: #fff\na\nb\n", 4),
            ("flow\ntitle: t\ngroup g\n  a\nrouting: curved\n", 5),
            ("flow\ntitle: t\nnote on a: n\ndirection: down\na\n", 4),
            ("compare\ntitle: t\npanel: A\n  a\nbackground: true\npanel: B\n  b\n", 5),
            ("line\ntitle: t\na\nend: e\n", 4),
            ("stack\ntitle: t\na\ntone: good\n", 4),
            ("sequence\ntitle: t\na -> a: x\ntheme: auto\na\n", 4),
        ] {
            refused(src, (line, 1), "is a setting, and they come first: put it at the top, under the kind");
        }
        for setting in ["footer: f", "direction: down", "routing: curved"] {
            let src = format!("compare\ntitle: t\npanel: A\n  a\n  {setting}\npanel: B\n  b\n");
            refused(&src, (5, 3), "put it at the top of its panel");
        }
        for (setting, what) in [
            ("direction: down", "`direction` is not for a group: put it at the top of its panel"),
            ("footer: f", "`footer` is not for a group: put it at the top of its panel"),
            ("theme: auto", "`theme` is for the whole diagram: put it at the top, under the kind"),
        ] {
            let src = format!("compare\ntitle: t\npanel: A\n  group g\n    a\n    {setting}\npanel: B\n  b\n");
            refused(&src, (6, 5), what);
        }
        refused("flow\ntitle: t\ngroup g\n  a\n  footer: f\n", (5, 3), "`footer` belongs in a panel");
        // Each panel starts anew, and its title is no part of what is drawn.
        parse("compare\ntitle: t\npanel:\n  label: A\n  footer: f\n  a\npanel: B\n  footer: g\n  b\n").expect("settings first");
        // No blank line is needed, and one between the settings ends nothing.
        parse("flow\n\ntitle: t\n\n# Why.\ndirection: down\na\n").expect("blank lines mean nothing");
    }

    #[test]
    fn a_wrong_flow_says_what_is_wrong_and_where() {
        let cases = [
            ("flow\n", "flows\n", (2, 1), "the first line is the kind alone"),
            ("flow\n", "kind = \"flow\"\n", (2, 1), "the first line is the kind alone"),
            ("flow\n", "kind: flow\n", (2, 1), "the first line is the kind alone"),
            ("direction: down", "  direction: down", (4, 3), "this is more of the title"),
            ("direction: down", "direction: up", (4, 12), "`direction` is `right` or `down`, not \"up\""),
            ("direction: down", "direction: down\ndirection: down", (5, 1), "a second `direction`"),
            ("direction: down", "direction [good]: down", (4, 12), "`direction` takes no brackets"),
            ("direction: down", "direction down", (4, 1), "`direction` takes its text after a colon"),
            ("direction: down", "direction", (4, 1), "`direction` needs a text"),
            ("direction: down", "direction:\n  up", (5, 3), "not \"up\""),
            ("direction: down", "background: yes", (4, 13), "`background` is `true` or `false`"),
            ("direction: down", "tone: good", (4, 1), "`tone` for the whole diagram is only for `line` and `stack`"),
            ("direction: down", "footer: x", (4, 1), "belongs in a panel"),
            ("title: A title: with a colon, a # and a [bracket]", "title:", (3, 1), "`title` is empty"),
            ("title: A title: with a colon, a # and a [bracket]\n", "", (2, 1), "no `title`"),
            ("a: A", "a: A\na: B", (7, 1), "two nodes have the id \"a\""),
            ("a: A", "a b: A", (6, 1), "\"a b\" is not an id"),
            ("a: A", "a: A\n  more", (7, 3), "under a node come"),
            ("a: A", "a: A\n  tag: x\n  tag: y", (8, 3), "a second `tag`"),
            ("a: A", "a: A\n  label: y", (7, 3), "a second `label`"),
            ("a: A", "a: A\n  tag:", (7, 3), "`tag` is empty"),
            ("a: A", "a: A\n  tag [bad]: x", (7, 8), "`tag` takes no brackets"),
            ("a: A", "a [red]: A", (6, 4), "\"red\" is not a tone"),
            ("a: A", "a [good, bad]: A", (6, 10), "a second tone"),
            ("a: A", "a [box,round]: A", (6, 8), "a second shape"),
            ("a: A", "a []: A", (6, 3), "is not a tone"),
            ("a: A", "a [good: A", (6, 3), "has no `]`"),
            ("a: A", "a [good] A", (6, 10), "after the `]` comes `: text`"),
            ("a: A", "a: A\n#b: B", (7, 1), "a comment has a space after its `#`"),
            ("# A comment.", "#A comment.", (1, 1), "a comment has a space after its `#`"),
            ("a: A", "a: A\n: x", (7, 1), "a line starts with what it is about"),
            ("a: A", "a: A\nnote: x", (7, 1), "`note on id: ...`"),
            ("a: A", "a: A\ntag: x", (7, 1), "indent it under the node"),
            ("a: A", "a: A\nloop: x", (7, 1), "is a frame"),
            ("a: A", "a: A\npanel: x", (7, 1), "`panel` is only for `compare`"),
            ("a: A", "\ta: A", (6, 1), "indent with spaces"),
            ("group g [accent]: The group", "group [accent]: The group", (7, 1), "a group is `group id: Label`"),
            ("group g [accent]: The group", "group g: G\n  tone: good", (8, 3), "a group's tone goes in its brackets"),
            (
                "group g [accent]: The group",
                "group g: G\n  direction: down",
                (8, 3),
                "`direction` is not for a group: put it at the top, under the kind",
            ),
            ("group g [accent]: The group", "group g: G\n  label: H", (8, 3), "a second `label`"),
            ("a: A", "a: A\nlabel: x", (7, 1), "`label` is for the line it is under"),
            ("group g [accent]", "group g [round]", (7, 10), "only a node has a shape"),
            ("group g [accent]: The group", "group h: H\ngroup g: G", (7, 7), "group \"h\" has no nodes"),
            ("group g [accent]: The group", "group g: G\n  x\ngroup g: G", (9, 7), "two groups have the id \"g\""),
            ("note on b [warn]", "note on b: x\nnote on b", (23, 9), "two notes are on \"b\""),
            ("  c-1.x_y\n", "  c-1.x_y\n  a -> b\n", (14, 3), "a group holds only nodes"),
            ("  c-1.x_y\n", " c-1.x_y\n", (13, 2), "lines up with none above it"),
            ("a -> b: GET: /x", "a -> zz: GET", (18, 6), "no node has the id \"zz\""),
            ("a -> b: GET: /x", "zz -> b", (18, 1), "no node has the id \"zz\""),
            ("a -> b: GET: /x", "a -> title", (18, 6), "no node has the id \"title\""),
            ("a -> b: GET: /x", "title -> a", (18, 1), "no node has the id \"title\""),
            ("a -> b: GET: /x", "a -> a", (18, 6), "from a node to itself"),
            ("a -> b: GET: /x", "a --> b: x", (18, 1), "write an edge as"),
            ("a -> b: GET: /x", "a => b: x", (18, 1), "write an edge as"),
            ("a -> b: GET: /x", "a -> b -> d", (18, 1), "write an edge as"),
            ("a -> b: GET: /x", "a -> b # why", (18, 1), "write an edge as"),
            ("a -> b: GET: /x", "a ->", (18, 1), "write an edge as"),
            ("a -> b: GET: /x", "a -> b [round]: x", (18, 9), "only a node has a shape"),
            ("a -> b: GET: /x", "a -> b\n  GET", (19, 3), "starts after a `:`"),
            ("  twice\n", "  twice\n    more\n", (21, 5), "in lines that line up"),
            ("note on b [warn]", "note on zz [warn]", (22, 9), "a note is on \"zz\""),
            ("note on b [warn]", "note on a, b", (22, 9), "a note is on one node"),
            ("note on b [warn]", "note over b", (22, 1), "`note over` is for a `sequence`"),
            ("note on b [warn]: slow\n  at night", "note on b:", (22, 1), "`note` is empty"),
            ("note on b [warn]: slow\n  at night", "note on b", (22, 1), "needs a text"),
        ];
        for (from, to, place, what) in cases {
            // `flow` is in its first line and in nothing else that starts one.
            refused(&if from == "flow\n" { FLOW.replacen(from, to, 1) } else { with(FLOW, from, to) }, place, what);
        }
        refused("flow\n  title: t\n  a\n", (2, 3), "nothing belongs to the kind");
        assert!(parse("").unwrap_err().message().contains("the source is empty"));
        assert!(parse("flow\ntitle: t\n").unwrap_err().message().contains("no nodes"));
    }

    const CLASSES: &str = "\
flow
title: t
a: A
b: B

a '1' *-- '1..*' b [good]: contains: x
  and more
a ..|> b
a -- b
a \"n: [1] -> m\" <|.. b
";

    #[test]
    fn an_edge_takes_a_class_diagrams_arrow_and_texts_at_its_ends() {
        let g = parse(CLASSES).unwrap_or_else(|e| panic!("{e}")).into_graph();
        let marks: Vec<(LineStyle, Marks)> = g.edges.iter().map(|e| (e.style, e.marks)).collect();
        let (none, filled, triangle) = (None, Some(Marker::FilledDiamond), Some(Marker::Triangle));
        assert_eq!(
            marks,
            [
                (LineStyle::Solid, Marks { head: none, tail: filled }),
                (LineStyle::Dashed, Marks { head: triangle, tail: none }),
                (LineStyle::Solid, Marks { head: none, tail: none }),
                (LineStyle::Dashed, Marks { head: none, tail: triangle }),
            ]
        );
        let texts = |e: &Edge| (e.end_labels.tail.clone().unwrap_or_default(), e.end_labels.head.clone().unwrap_or_default());
        assert_eq!(texts(&g.edges[0]), ("1".into(), "1..*".into()));
        assert_eq!((g.edges[0].tone, g.edges[0].label.as_deref()), (Tone::Good, Some("contains: x\nand more")));
        assert_eq!(texts(&g.edges[1]), (String::new(), String::new()));
        assert_eq!(texts(&g.edges[3]), ("n: [1] -> m".into(), String::new()), "in quotes `:` and `[` are text");
    }

    #[test]
    fn a_wrong_class_diagrams_arrow_says_what_is_wrong_and_where() {
        let cases = [
            ("a -- b", "a -- zz", (9, 6), "no node has the id \"zz\""),
            ("a -- b", "a '1' -- '2' zz", (9, 14), "no node has the id \"zz\""),
            ("a -- b", "a --> b", (9, 1), "write an edge as"),
            ("a -- b", "a <| b", (9, 1), "write an edge as"),
            ("a -- b", "a ==> b", (9, 1), "write an edge as"),
            ("a -- b", "a <|--b", (9, 1), "write an edge as"),
            ("a -- b", "a<|--b", (9, 1), "write an edge as"),
            ("a -- b", "a--b", (9, 1), "which go between spaces"),
            ("a -- b", "a*--b", (9, 1), "which go between spaces"),
            ("a -- b", "a..b", (9, 1), "which go between spaces"),
            ("a -- b", "a -- b b", (9, 1), "write an edge as"),
            ("a -- b", "a 1 -- b", (9, 1), "write an edge as"),
            ("a -- b", "a -- 1 b", (9, 1), "write an edge as"),
            ("a -- b", "a '1 -- b", (9, 1), "write an edge as"),
            ("a -- b", "a -- b '1'", (9, 1), "write an edge as"),
            ("a -- b", "'a' -- b", (9, 1), "write an edge as"),
            ("a -- b", "a -- b [round]", (9, 9), "only a node has a shape"),
            ("a -- b", "group g: G\n  a -- b", (10, 3), "a group holds only nodes"),
            ("a -- b", "title -- b", (9, 1), "no node has the id \"title\""),
        ];
        for (from, to, place, what) in cases {
            refused(&with(CLASSES, from, to), place, what);
        }
        for kind in ["line", "sequence"] {
            for edge in ["a *-- b", "a '1' -> b"] {
                let src = format!("{kind}\ntitle: t\na\nb\n{edge}: x\n");
                refused(&src, (5, 1), &format!("a `{kind}` draws only `->` and `..>`"));
            }
        }
    }

    #[test]
    fn a_text_may_start_on_the_line_under_its_colon() {
        let d = parse("flow\ntitle:\n  A title\na:\n  note:\n    one\n    two\n").unwrap();
        assert_eq!((d.title(), d.graph().nodes[0].face.label.as_str()), ("A title", "a"));
        assert_eq!(d.graph().nodes[0].face.note.as_deref(), Some("one\ntwo"));
    }

    #[test]
    fn a_line_of_text_may_start_with_a_hash() {
        let d = parse("#\nflow\ntitle: t\na\n  note: Ranked\n    #1 slow\n    # A comment.\n    #\n    #2 costly\n").unwrap();
        assert_eq!(d.graph().nodes[0].face.note.as_deref(), Some("Ranked\n#1 slow\n#2 costly"));
    }

    #[test]
    fn what_holds_lines_takes_a_label_of_several() {
        let label = "label:\n    two\n    lines";
        let d = parse(&format!("flow\ntitle: t\ngroup g\n  {label}\n  a\n")).unwrap();
        assert_eq!((d.graph().groups[0].label.as_deref(), d.graph().nodes.len()), (Some("two\nlines"), 1));
        let d = parse(&format!("compare\ntitle: t\npanel\n  {label}\n  a\npanel: P\n  a\n")).unwrap();
        let Body::Compare(panels) = &d.body else { panic!("not a compare") };
        assert_eq!((panels[0].title.as_str(), panels[0].graph.nodes.len()), ("two\nlines", 1));
        let src = format!("sequence\ntitle: t\na\nalt\n  {label}\n  a -> a\nelse [bad]\n  {label}\n  a -> a\n");
        let s = parse(&src).unwrap().into_sequence();
        let [Step::Frame(Frame::Alt(ways))] = &s.steps[..] else { panic!("{:?}", s.steps) };
        assert!(ways.iter().all(|w| w.when == "two\nlines" && w.steps.len() == 1), "{ways:?}");
        refused("sequence\ntitle: t\na\nloop: x\n  label: y\n  a -> a\n", (5, 3), "a second `label`");
        refused("sequence\ntitle: t\na\nloop:\n  label: y\n", (4, 1), "nothing happens in");
    }

    #[test]
    fn a_group_holds_groups_and_a_node_is_in_the_innermost() {
        let d = parse("flow\ntitle: t\ngroup g: G\n  a\n  group h [good]\n    label: H\n    group i\n      b\n  c\nd\n").unwrap();
        let g = d.graph();
        let nodes: Vec<_> = g.nodes.iter().map(|n| (n.id.as_str(), n.group.as_deref())).collect();
        assert_eq!(nodes, [("a", Some("g")), ("b", Some("i")), ("c", Some("g")), ("d", None)]);
        let groups: Vec<_> = g.groups.iter().map(|g| (g.id.as_str(), g.within.as_deref(), g.tone)).collect();
        assert_eq!(groups, [("g", None, Tone::Plain), ("h", Some("g"), Tone::Good), ("i", Some("h"), Tone::Plain)]);
        let wrong = |src: &str| parse(src).unwrap_err().to_string();
        let empty = wrong("flow\ntitle: t\ngroup g\n  a\n  group h\n");
        assert!(empty.contains("group \"h\" has no nodes"), "{empty}");
        let twice = wrong("flow\ntitle: t\ngroup g\n  group g\n    a\n");
        assert!(twice.contains("two groups have the id \"g\""), "{twice}");
        let edge = wrong("flow\ntitle: t\ngroup g\n  group h\n    a\n    b\n    a -> b\n");
        assert!(edge.contains("line this up with the outermost `group`"), "{edge}");
    }

    #[test]
    fn lines_nested_past_reading_are_an_error_and_not_a_crash() {
        let mut src = String::from("sequence\ntitle: t\na\n");
        for depth in 0..3000 {
            src += &format!("{}loop: x\n", " ".repeat(depth));
        }
        refused(&src, (45, 42), "more than 40 levels");
    }

    const COMPARE: &str = "\
compare
title: t
direction: down
routing: orthogonal

panel: One
  footer [bad]: So so
  a: A
  b: B
  a -> b
panel: Two
  direction: right
  routing: curved
  group g: G
    a: A
  note on a: here
";

    #[test]
    fn panels_take_the_settings_of_the_whole_and_their_own() {
        let d = parse(COMPARE).unwrap_or_else(|e| panic!("{e}"));
        let Body::Compare(p) = &d.body else { panic!("not a compare") };
        assert_eq!((p[0].title.as_str(), p[0].footer.as_deref(), p[0].footer_tone), ("One", Some("So so"), Tone::Bad));
        assert_eq!((p[0].graph.direction, p[0].graph.routing), (Direction::Down, Some(Routing::Orthogonal)));
        assert_eq!((p[1].graph.direction, p[1].graph.routing), (Direction::Right, Some(Routing::Curved)));
        assert_eq!((p[1].graph.groups.len(), p[1].graph.notes.len(), p[1].footer.as_deref()), (1, 1, None));
        let cases = [
            ("panel: One", "panel One", (6, 1), "`panel` takes its text after a colon"),
            ("panel: One", "panel:", (6, 1), "a panel needs a title"),
            ("panel: One", "panel [good]: One", (6, 8), "takes no brackets"),
            ("panel: One", "x: X\npanel: One", (6, 1), "this goes inside a panel"),
            ("panel: One", "a -> b\npanel: One", (6, 1), "this goes inside a panel"),
            ("  a -> b", "  a -> zz", (10, 8), "panel \"One\": edge \"a\" -> \"zz\""),
            ("  footer [bad]: So so", "  theme: auto", (7, 3), "put it at the top, under the kind"),
        ];
        for (from, to, place, what) in cases {
            refused(&with(COMPARE, from, to), place, what);
        }
        let one = &COMPARE[..COMPARE.find("panel: Two").unwrap()];
        assert!(parse(one).unwrap_err().message().contains("at least two panels, found 1"));
    }

    const SEQUENCE: &str = "\
sequence
title: t
a: A
b: B
c: C

a -> b: hi
loop [warn]: often
  b -> b
  alt [good]: yes
    b ..> a [good]: ok
  else: no
    note over c, a: neither
  opt: maybe
    a -> c
note over b: done
";

    #[test]
    fn a_sequence_keeps_its_steps_in_order_and_nested() {
        let s = parse(SEQUENCE).unwrap_or_else(|e| panic!("{e}")).into_sequence();
        let [Step::Message(hi), Step::Frame(Frame::Loop(often)), Step::Remark(done)] = &s.steps[..] else { panic!("{:?}", s.steps) };
        assert_eq!((hi.from, hi.to, hi.label.as_deref()), (0, 1, Some("hi")));
        assert_eq!((often.when.as_str(), often.tone), ("often", Tone::Warn));
        assert_eq!((done.from, done.to, done.text.as_str()), (1, 1, "done"));
        let [Step::Message(itself), Step::Frame(Frame::Alt(ways)), Step::Frame(Frame::Opt(maybe))] = &often.steps[..] else {
            panic!("{:?}", often.steps)
        };
        assert_eq!((itself.from, itself.to, maybe.steps.len()), (1, 1, 1));
        let whens: Vec<(&str, Tone)> = ways.iter().map(|b| (b.when.as_str(), b.tone)).collect();
        assert_eq!(whens, [("yes", Tone::Good), ("no", Tone::Plain)]);
        assert!(matches!(&ways[1].steps[..], [Step::Remark(r)] if (r.from, r.to) == (0, 2)));
    }

    #[test]
    fn a_wrong_sequence_says_what_is_wrong_and_where() {
        let cases = [
            ("loop [warn]: often", "loop often", (8, 1), "`loop` takes its text after a colon"),
            ("loop [warn]: often", "loop", (8, 1), "`loop` needs a text"),
            ("loop [warn]: often", "loop:", (8, 1), "`loop` is empty"),
            ("loop [warn]: often", "loop [round]: often", (8, 7), "only a node has a shape"),
            ("  else: no\n", "  else: no\n    d: D\n", (13, 5), "a frame holds messages, notes and frames"),
            ("  else: no\n", "    else: no\n", (12, 5), "an `else` comes right after an `alt`"),
            ("  else: no\n    note over c, a: neither\n", "", (10, 3), "needs at least two branches, found 1"),
            ("    note over c, a: neither\n", "", (12, 3), "nothing happens in \"no\""),
            ("    a -> c\n", "    a -> c\n  end\n", (16, 3), "a frame needs no `end`"),
            ("note over b: done", "end", (16, 1), "a frame ends where the indentation does"),
            ("note over b", "note over b, zz", (16, 14), "a note is over \"zz\""),
            ("note over b", "note over b,", (16, 11), "a note is over a node, or several"),
            ("note over b", "note over", (16, 1), "a note is over a node, or several"),
            ("note over b", "note on b", (16, 1), "`note on` is for a `flow`"),
            ("note over b", "note", (16, 1), "`note over id: ...`"),
            ("a -> b: hi", "a -> zz: hi", (7, 6), "no node has the id \"zz\""),
            ("a: A", "group g: G\n  a: A", (3, 1), "`group` is only for `flow`, `compare` and `stack`"),
            ("title: t", "title: t\ndirection: down", (3, 1), "`direction` is only for `flow` and `compare`"),
        ];
        for (from, to, place, what) in cases {
            refused(&with(SEQUENCE, from, to), place, what);
        }
        assert!(parse("sequence\ntitle: t\na\n").unwrap_err().message().contains("no messages"));
    }

    #[test]
    fn a_line_and_a_stack_take_what_they_draw() {
        let line = "line\ntitle: t\ntone: accent\nstart: commit\nend: live\na: A\n  note: x\nb [bad]: B\nb ..> a: undo\n";
        let d = parse(line).unwrap_or_else(|e| panic!("{e}"));
        let Body::Line(l) = &d.body else { panic!("not a line") };
        assert_eq!((l.start.as_deref(), l.end.as_deref()), (Some("commit"), Some("live")));
        assert_eq!(l.links.len(), 1);
        assert_eq!((l.links[0].from, l.links[0].to), (1, 0), "a link points at its stops");
        let stops: Vec<_> = l.stops.iter().map(|s| (s.label.as_str(), s.note.as_deref(), s.tone)).collect();
        assert_eq!(stops, [("A", Some("x"), Tone::Accent), ("B", None, Tone::Bad)]);
        refused(&with(line, "  note: x", "  tag: x"), (7, 3), "`tag` is only for");
        refused(&with(line, "a: A", "a [round]: A"), (6, 4), "a shape is only for");
        refused(&with(line, "end: live", "end [good]: live"), (5, 6), "`end` takes no brackets");
        refused(&with(line, "start: commit", "start [good]: commit"), (4, 8), "`start` takes no brackets");
        refused(&with(line, "b ..> a", "start -> a"), (9, 1), "no node has the id \"start\"");
        let stack = line.replace("line\n", "stack\n").replace("start: commit\nend: live\n", "");
        refused(&stack, (7, 1), "a `stack` draws no edges");
        let stack = with(&stack, "b ..> a: undo\n", "");
        let Body::Stack(s) = parse(&stack).unwrap().body else { panic!("not a stack") };
        assert_eq!(s.layers.len(), 2);
    }

    #[test]
    fn start_and_end_are_nodes_where_they_are_nothing_else() {
        let d = parse("flow\ntitle: t\nstart\nend [round]: Done\nstart -> end\n").unwrap();
        assert_eq!(d.graph().nodes[1].face.label, "Done");
    }

    /// A source broken anywhere is read or refused, never a crash, and what is
    /// read draws.
    #[test]
    fn broken_sources_never_panic() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let bits = [
            " ",
            "\n",
            ":",
            "[",
            "]",
            ",",
            "->",
            "..>",
            "#",
            "é",
            "\t",
            "  ",
            "note on a",
            "else: x\n",
            "alt: y\n",
            "end",
            "\r",
            "\u{a0}",
            "'",
            " -- ",
            "<|",
        ];
        let (mut read, mut refused) = (0, 0);
        for _ in 0..3000 {
            let mut src: Vec<char> = [FLOW, COMPARE, SEQUENCE, CLASSES][next(4)].chars().collect();
            for _ in 0..=next(3) {
                let at = next(src.len());
                match next(3) {
                    0 => drop(src.remove(at)),
                    1 => drop(src.splice(at..at, bits[next(bits.len())].chars())),
                    _ => drop(src.splice(at..(at + next(30)).min(src.len()), [])),
                }
            }
            let src: String = src.into_iter().collect();
            match parse(&src) {
                Ok(d) => {
                    assert!(d.render().starts_with("<svg"));
                    read += 1;
                }
                Err(e) => {
                    assert!(e.to_string().contains(e.message()));
                    refused += 1;
                }
            }
        }
        assert!(read > 200 && refused > 200, "{read} read and {refused} refused: too few of one to show anything");
    }
}
