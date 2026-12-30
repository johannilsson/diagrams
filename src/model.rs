//! A diagram as the layouts read it. `source` reads and checks a source and
//! builds these, so every id an edge or a node names is one that exists, and
//! nothing a kind does not draw is set.

use std::collections::BTreeMap;

/// What a diagram draws: the `kind` at the top of its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    /// Boxes and labelled arrows, laid out in layers.
    Flow,
    /// Two or more flows side by side, each under its own title.
    Compare,
    /// Stops on one track, in order, with notes under each.
    Line,
    /// Layers from top to bottom.
    Stack,
    /// Messages between participants, in the order they are sent.
    Sequence,
}

/// What a mark means. Each has one fixed hue that reads on light and dark grounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Tone {
    #[default]
    Plain,
    Muted,
    Accent,
    Good,
    Bad,
    Warn,
}

/// The outline of a node in `flow`, `compare` and `sequence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// A box with slightly rounded corners.
    #[default]
    Box,
    /// A pill: ends rounded right through, for a start, an end, or a person.
    Round,
    /// A decision.
    Diamond,
    /// A store: a database, a bucket, a queue that keeps what it holds.
    Cylinder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Right,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
}

/// What an edge draws at one of its ends, in `flow` and `compare`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Marker {
    /// A filled arrowhead: where the edge goes.
    Arrow,
    /// A hollow triangle: in a class diagram, the class extended or the interface implemented.
    Triangle,
    /// A hollow diamond: the whole that holds the part (aggregation).
    Diamond,
    /// A filled diamond: the whole that owns the part (composition).
    FilledDiamond,
}

/// The markers at an edge's two ends; at an end without one, the line meets the
/// box and stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    /// Where it meets `to`.
    pub head: Option<Marker>,
    /// Where it leaves `from`.
    pub tail: Option<Marker>,
}

impl Marks {
    pub const NONE: Marks = Marks { head: None, tail: None };
}

impl Default for Marks {
    fn default() -> Self {
        Marks { head: Some(Marker::Arrow), tail: None }
    }
}

/// The texts beside an edge's two ends, each about the node there: in a class
/// diagram, how many of it there are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EndLabels {
    pub head: Option<String>,
    pub tail: Option<String>,
}

/// How `flow` draws its edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Routing {
    /// Smooth curves through the waypoints.
    Curved,
    /// Straight runs and right-angled turns, with rounded corners.
    Orthogonal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Its own light and dark colours (prefers-color-scheme), for use as an image file.
    #[default]
    Auto,
    /// The surrounding text colour (currentColor), for SVG pasted into a page.
    Inherit,
}

/// Light or dark colours, for a picture whose viewer cannot choose: see
/// [`Diagram::render_in`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    /// For a light ground.
    Light,
    /// For a dark ground.
    Dark,
}

/// Where the colours of a picture come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Theme(Theme),
    /// The `auto` theme's colours for one scheme, and nothing that asks for the other.
    Only(Scheme),
}

/// A colour a picture is drawn in, which `colors:` can set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Paint {
    /// Text and lines.
    Ink,
    /// The ground under them.
    Bg,
    Accent,
    Good,
    Bad,
    Warn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb([u8; 3]);

impl Rgb {
    /// The colour `#rrggbb` or `#rgb` is.
    pub fn from_hex(s: &str) -> Option<Rgb> {
        let digits: Vec<u8> = s.strip_prefix('#')?.chars().map(|c| Some(c.to_digit(16)? as u8)).collect::<Option<_>>()?;
        match digits[..] {
            [r, g, b] => Some(Rgb([r, g, b].map(|d| d * 17))),
            [r, r2, g, g2, b, b2] => Some(Rgb([r * 16 + r2, g * 16 + g2, b * 16 + b2])),
            _ => None,
        }
    }

    /// `percent` of this colour and the rest of `other`, as CSS's `color-mix` in sRGB is.
    pub fn mixed(self, percent: u8, other: Rgb) -> Rgb {
        let share = f64::from(percent) / 100.0;
        Rgb(std::array::from_fn(|i| (f64::from(self.0[i]) * share + f64::from(other.0[i]) * (1.0 - share)).round() as u8))
    }
}

impl std::fmt::Display for Rgb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Rgb([r, g, b]) = self;
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}

/// What a source has a paint be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shade {
    pub light: Rgb,
    /// In dark mode, where it is another there.
    pub dark: Option<Rgb>,
}

/// The paints a source sets; the others are as the theme has them. In the `auto` theme,
/// `Ink` and `Bg` have their dark; in `inherit` they are not here, and no other has one.
pub type Palette = BTreeMap<Paint, Shade>;

/// What a source sets with one of a few words.
pub trait Word: Sized + 'static {
    /// Every word, as an error lists them.
    const WORDS: &'static [&'static str];
    /// What `word` means, if it is one of them.
    fn from_word(word: &str) -> Option<Self>;
    /// The word for it.
    fn word(self) -> &'static str;
}

macro_rules! words {
    ($($type:ident { $($word:literal => $variant:ident),+ })+) => {$(
        impl Word for $type {
            const WORDS: &'static [&'static str] = &[$($word),+];

            fn from_word(word: &str) -> Option<$type> {
                match word {
                    $($word => Some($type::$variant),)+
                    _ => None,
                }
            }

            fn word(self) -> &'static str {
                match self { $($type::$variant => $word),+ }
            }
        }
    )+};
}

words! {
    Kind { "flow" => Flow, "compare" => Compare, "sequence" => Sequence, "line" => Line, "stack" => Stack }
    Tone { "plain" => Plain, "muted" => Muted, "accent" => Accent, "good" => Good, "bad" => Bad, "warn" => Warn }
    Shape { "box" => Box, "round" => Round, "diamond" => Diamond, "cylinder" => Cylinder }
    Direction { "right" => Right, "down" => Down }
    Routing { "curved" => Curved, "orthogonal" => Orthogonal }
    Theme { "auto" => Auto, "inherit" => Inherit }
    Scheme { "light" => Light, "dark" => Dark }
    Paint { "ink" => Ink, "bg" => Bg, "accent" => Accent, "good" => Good, "bad" => Bad, "warn" => Warn }
}

/// What a node's box shows, in `flow`, `compare` and `sequence`.
#[derive(Debug, Clone)]
pub struct Face {
    /// Its own `label`, or its id. A `\n` starts a new line.
    pub label: String,
    /// What the node is, in small capitals between the label and the note.
    pub tag: Option<String>,
    /// Smaller, muted text under the label.
    pub note: Option<String>,
    pub tone: Tone,
    pub shape: Shape,
}

/// A node of a `flow`.
#[derive(Debug, Clone)]
pub struct Node {
    pub id: String,
    pub face: Face,
    /// The id of the innermost group this node is drawn inside.
    pub group: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub tone: Tone,
    pub style: LineStyle,
    /// Other than the default in `flow` and `compare` only.
    pub marks: Marks,
    /// `flow` and `compare` only.
    pub end_labels: EndLabels,
}

impl Edge {
    /// Lay out ordinary arrows in the direction they point. Other markers
    /// retain written order so a base class or owner can come first.
    pub fn into_flow_edge(mut self) -> Self {
        if self.marks.tail == Some(Marker::Arrow) && self.marks.head.is_none() {
            std::mem::swap(&mut self.from, &mut self.to);
            std::mem::swap(&mut self.end_labels.tail, &mut self.end_labels.head);
            self.marks = Marks::default();
        }
        self
    }
}

#[derive(Debug, Clone)]
pub struct Group {
    pub id: String,
    pub label: Option<String>,
    pub tone: Tone,
    /// The id of the group this one is drawn right inside, which comes before it.
    pub within: Option<String>,
}

/// A note beside a node of a `flow`, on a sheet of its own.
#[derive(Debug, Clone)]
pub struct Aside {
    pub text: String,
    /// The node it is on, by index: no other note is on that one.
    pub on: usize,
    pub tone: Tone,
}

/// One flow: what `flow` draws, and what each panel of `compare` holds. `line`
/// and `stack` keep their stops and edges here too, with no groups.
#[derive(Debug, Clone, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
    pub notes: Vec<Aside>,
    pub direction: Direction,
    /// `curved` when not given; a `compare` panel's is already its own or the top's.
    pub routing: Option<Routing>,
}

#[derive(Debug, Clone)]
pub struct Panel {
    pub title: String,
    /// A line under the panel, such as its conclusion.
    pub footer: Option<String>,
    pub footer_tone: Tone,
    pub graph: Graph,
}

/// A stop of a `line`.
#[derive(Debug, Clone)]
pub struct Stop {
    /// Its own `label`, or its id. A `\n` starts a new line.
    pub label: String,
    pub note: Option<String>,
    /// The diagram's tone when it sets none.
    pub tone: Tone,
}

/// An edge of a `line`, between two of its stops.
#[derive(Debug, Clone)]
pub struct Link {
    /// Indices into the line's stops, never the same one.
    pub from: usize,
    pub to: usize,
    pub label: Option<String>,
    pub tone: Tone,
    pub style: LineStyle,
}

/// `line`: stops on one track, in order, and arcs between them.
#[derive(Debug, Clone)]
pub struct Line {
    pub stops: Vec<Stop>,
    pub links: Vec<Link>,
    /// A label before the first stop, at the start of the track.
    pub start: Option<String>,
    /// A label after the last stop, at the end of the track.
    pub end: Option<String>,
}

/// `stack`: layers from top to bottom.
#[derive(Debug, Clone)]
pub struct Stack {
    pub layers: Vec<Layer>,
    pub tone: Tone,
}

/// No mark and an explicit plain surface differ inside a tinted block.
#[derive(Debug, Clone)]
pub struct Layer {
    pub tone: Option<Tone>,
    pub content: Content,
}

#[derive(Debug, Clone)]
pub enum Content {
    Component { label: String, note: Option<String> },
    Container { direction: Direction, heading: Option<String>, children: Vec<Layer> },
}

/// A message of a `sequence`.
#[derive(Debug, Clone)]
pub struct Message {
    /// Indices into the sequence's participants; the same one for a message to itself.
    pub from: usize,
    pub to: usize,
    pub label: Option<String>,
    pub tone: Tone,
    pub style: LineStyle,
}

/// Some of a `sequence`'s steps, and when they happen: what a `loop` or an `opt`
/// holds, or one of the ways an `alt` can go.
#[derive(Debug, Clone)]
pub struct Branch {
    pub when: String,
    pub tone: Tone,
    /// One or more.
    pub steps: Vec<Step>,
}

/// A box around some of a `sequence`'s steps.
#[derive(Debug, Clone)]
pub enum Frame {
    /// Steps that repeat.
    Loop(Branch),
    /// Steps that may not happen.
    Opt(Branch),
    /// Two or more, of which one happens.
    Alt(Vec<Branch>),
}

impl Frame {
    /// The word at its top left.
    pub fn keyword(&self) -> &'static str {
        match self {
            Frame::Loop(_) => "loop",
            Frame::Opt(_) => "opt",
            Frame::Alt(_) => "alt",
        }
    }

    pub fn branches(&self) -> &[Branch] {
        match self {
            Frame::Loop(b) | Frame::Opt(b) => std::slice::from_ref(b),
            Frame::Alt(b) => b,
        }
    }
}

/// A remark over one or more of a `sequence`'s lifelines.
#[derive(Debug, Clone)]
pub struct Remark {
    pub text: String,
    /// The leftmost and the rightmost participant it is over, by index; the same
    /// one for a remark about one.
    pub from: usize,
    pub to: usize,
    pub tone: Tone,
}

#[derive(Debug, Clone)]
pub enum Step {
    Message(Message),
    Frame(Frame),
    Remark(Remark),
}

/// `sequence`: participants side by side, and what they say to each other, downward.
#[derive(Debug, Clone)]
pub struct Sequence {
    /// From left to right.
    pub participants: Vec<Face>,
    /// In the order they happen, one or more.
    pub steps: Vec<Step>,
}

/// What a diagram draws: each kind holds only what it has.
#[derive(Debug, Clone)]
pub enum Body {
    Flow(Graph),
    /// Two or more.
    Compare(Vec<Panel>),
    Line(Line),
    Stack(Stack),
    Sequence(Sequence),
}

/// A checked diagram, ready to draw. Only [`parse`](crate::parse) makes one.
#[derive(Debug, Clone)]
pub struct Diagram {
    /// What the picture shows, in a sentence: the SVG's `<title>` and `aria-label`.
    pub(crate) title: String,
    pub(crate) theme: Theme,
    pub(crate) palette: Palette,
    /// Fill the whole picture with the theme's background.
    pub(crate) background: bool,
    pub(crate) body: Body,
}

impl Diagram {
    /// Which kind of diagram it is: its source's `kind`.
    #[must_use]
    pub fn kind(&self) -> Kind {
        match self.body {
            Body::Flow(_) => Kind::Flow,
            Body::Compare(_) => Kind::Compare,
            Body::Line(_) => Kind::Line,
            Body::Stack(_) => Kind::Stack,
            Body::Sequence(_) => Kind::Sequence,
        }
    }

    /// What the picture shows, in a sentence.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The graph of a `flow`, for the layouts' tests.
    #[cfg(test)]
    pub(crate) fn graph(&self) -> &Graph {
        match &self.body {
            Body::Flow(g) => g,
            _ => panic!("not a flow"),
        }
    }

    #[cfg(test)]
    pub(crate) fn into_graph(self) -> Graph {
        match self.body {
            Body::Flow(g) => g,
            _ => panic!("not a flow"),
        }
    }

    #[cfg(test)]
    pub(crate) fn into_line(self) -> Line {
        match self.body {
            Body::Line(l) => l,
            _ => panic!("not a line"),
        }
    }

    #[cfg(test)]
    pub(crate) fn into_stack(self) -> Stack {
        match self.body {
            Body::Stack(s) => s,
            _ => panic!("not a stack"),
        }
    }

    #[cfg(test)]
    pub(crate) fn into_sequence(self) -> Sequence {
        match self.body {
            Body::Sequence(s) => s,
            _ => panic!("not a sequence"),
        }
    }

    #[cfg(test)]
    pub(crate) fn into_panels(self) -> Vec<Panel> {
        match self.body {
            Body::Compare(p) => p,
            _ => panic!("not a compare"),
        }
    }
}
