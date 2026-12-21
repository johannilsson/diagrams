//! A diagram as the layouts read it. `source` reads and checks the TOML and
//! builds these, so every id an edge or a node names is one that exists, and
//! nothing a kind does not draw is set.
//!
//! [`Diagram::render`] is here too: it hands each kind to its layout, then draws
//! what that laid out inside the margin.

use serde::Deserialize;

use crate::geom::Picture;
use crate::svg::Svg;
use crate::{compare, flow, line, stack};

/// Space around the whole picture.
const MARGIN: f64 = 16.0;

/// Draws `p` inside the margin, and gives its size.
fn put(p: &impl Picture, s: &mut Svg) -> (f64, f64) {
    p.draw(s, MARGIN, MARGIN);
    p.size()
}

/// What a diagram draws: the `kind` at the top of its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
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
}

/// What a mark means. Each has one fixed hue that reads on light and dark grounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Plain,
    Muted,
    Accent,
    Good,
    Bad,
    Warn,
}

/// The outline of a node in `flow` and `compare`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Right,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
}

/// How `flow` draws its edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Routing {
    /// Smooth curves through the waypoints.
    Curved,
    /// Straight runs and right-angled turns, with rounded corners.
    Orthogonal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Its own light and dark colours (prefers-color-scheme), for use as an image file.
    #[default]
    Auto,
    /// The surrounding text colour (currentColor), for SVG pasted into a page.
    Inherit,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: String,
    /// Defaults to the id. A `\n` starts a new line.
    pub label: Option<String>,
    /// What the node is, in small capitals between the label and the note.
    /// `flow` and `compare` only.
    pub tag: Option<String>,
    /// Smaller, muted text under the label.
    pub note: Option<String>,
    pub tone: Tone,
    /// `flow` and `compare` only.
    pub shape: Shape,
    /// The id of a group this node is drawn inside.
    pub group: Option<String>,
}

impl Node {
    pub fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.id)
    }
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub tone: Tone,
    pub style: LineStyle,
}

#[derive(Debug, Clone)]
pub struct Group {
    pub id: String,
    pub label: Option<String>,
    pub tone: Tone,
}

/// One flow: what `flow` draws, and what each panel of `compare` holds. `line`
/// and `stack` keep their stops and edges here too, with no groups.
#[derive(Debug, Clone, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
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

/// A stop of a `line`, or a layer of a `stack`.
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
    /// A label after the last stop, at the end of the track.
    pub end: Option<String>,
    /// The track's.
    pub tone: Tone,
}

/// `stack`: layers from top to bottom.
#[derive(Debug, Clone)]
pub struct Stack {
    pub layers: Vec<Stop>,
}

/// What a diagram draws: each kind holds only what it has.
#[derive(Debug, Clone)]
pub enum Body {
    Flow(Graph),
    /// Two or more.
    Compare(Vec<Panel>),
    Line(Line),
    Stack(Stack),
}

/// A checked diagram, ready to draw. Only [`parse`](crate::parse) makes one.
#[derive(Debug, Clone)]
pub struct Diagram {
    /// What the picture shows, in a sentence: the SVG's `<title>` and `aria-label`.
    pub(crate) title: String,
    pub(crate) theme: Theme,
    /// Fill the whole picture with the theme's background.
    pub(crate) background: bool,
    pub(crate) body: Body,
}

impl Diagram {
    /// The diagram as one self-contained SVG document.
    #[must_use]
    pub fn render(&self) -> String {
        let mut s = Svg::new();
        // Each kind lays itself out from (0, 0), then draws inside the margin.
        let (w, h) = match &self.body {
            Body::Flow(g) => put(&flow::layout(g), &mut s),
            Body::Compare(panels) => put(&compare::layout(panels), &mut s),
            Body::Line(line) => put(&line::layout(line), &mut s),
            Body::Stack(stack) => put(&stack::layout(stack), &mut s),
        };
        s.finish(w + 2.0 * MARGIN, h + 2.0 * MARGIN, &self.title, self.theme, self.background)
    }

    /// Which kind of diagram it is: its source's `kind`.
    #[must_use]
    pub fn kind(&self) -> Kind {
        match self.body {
            Body::Flow(_) => Kind::Flow,
            Body::Compare(_) => Kind::Compare,
            Body::Line(_) => Kind::Line,
            Body::Stack(_) => Kind::Stack,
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
    pub(crate) fn into_panels(self) -> Vec<Panel> {
        match self.body {
            Body::Compare(p) => p,
            _ => panic!("not a compare"),
        }
    }
}

/// Kept here for the layouts' tests, which read a source into a graph.
#[cfg(test)]
pub use crate::source::parse;
