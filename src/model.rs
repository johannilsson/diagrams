//! A diagram as the layouts read it. `source` reads and checks the TOML and
//! builds these, so every id an edge or a node names is one that exists, and
//! nothing a kind does not draw is set.

use serde::Deserialize;

/// What a diagram draws: the `kind` at the top of its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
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

/// A checked diagram, ready to draw. Only [`parse`](crate::parse) makes one.
#[derive(Debug, Clone)]
pub struct Diagram {
    pub(crate) kind: Kind,
    /// What the picture shows, in a sentence: the SVG's `<title>` and `aria-label`.
    pub(crate) title: String,
    pub(crate) theme: Theme,
    /// Fill the whole picture with the theme's background.
    pub(crate) background: bool,
    /// `line`: a label after the last stop, at the end of the track.
    pub(crate) end: Option<String>,
    /// `line` and `stack`: the tone of what sets none.
    pub(crate) tone: Tone,
    /// `compare` only.
    pub(crate) panels: Vec<Panel>,
    /// Empty for `compare`.
    pub(crate) graph: Graph,
}

impl Diagram {
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// What the picture shows, in a sentence.
    pub fn title(&self) -> &str {
        &self.title
    }
}

/// Kept here for the layouts' tests, which read a source into a graph.
#[cfg(test)]
pub use crate::source::parse;
