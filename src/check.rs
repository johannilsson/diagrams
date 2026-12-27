//! A diagram as its source has it, and every check
//! that makes it a `model::Diagram`. Every id keeps where it is in the source, so an
//! error points at the place that is wrong.

use crate::error::Error;
use crate::model::{
    Aside, Body, Branch, Diagram, Direction, Edge, EndLabels, Face, Frame, Graph, Group, Line, Link, Marks, Message, Node, Paint, Palette,
    Panel, Remark, Routing, Sequence, Shade, Stack, Step, Stop, Theme, Tone, Word,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Where something is in the source, in bytes.
pub type Span = Range<usize>;

/// Something, and where it is written.
pub struct Placed<T> {
    pub value: T,
    pub span: Span,
}

pub struct NodeAt<T> {
    pub node: T,
    pub id: String,
    pub span: Span,
    /// The group it is in.
    pub group: Option<String>,
}

pub struct EdgeAt {
    pub edge: Edge,
    pub from: Span,
    pub to: Span,
}

pub struct GroupAt {
    pub group: Group,
    pub id: Span,
}

/// A note of a `flow`.
pub struct NoteAt {
    pub text: Placed<String>,
    pub on: Placed<String>,
    pub tone: Tone,
}

/// What a `flow` holds, and each panel of a `compare`.
#[derive(Default)]
pub struct FlowParts {
    pub nodes: Vec<NodeAt<Node>>,
    pub edges: Vec<EdgeAt>,
    pub notes: Vec<NoteAt>,
    pub groups: Vec<GroupAt>,
    /// The ids of its `path`, two or more, where it has one.
    pub path: Option<Vec<Placed<String>>>,
}

pub struct PanelParts {
    pub title: Placed<String>,
    pub footer: Option<String>,
    pub footer_tone: Tone,
    /// Its own, or else the `compare`'s.
    pub direction: Option<Direction>,
    pub routing: Option<Routing>,
    pub flow: FlowParts,
}

/// One entry among the messages of a `sequence`.
pub enum StepAt {
    Message(EdgeAt),
    Loop(BranchAt),
    Opt(BranchAt),
    Alt {
        branches: Vec<BranchAt>,
        span: Span,
    },
    Note {
        text: Placed<String>,
        /// One or more.
        over: Vec<Placed<String>>,
        tone: Tone,
    },
}

/// The steps of a frame or of one of its branches.
pub struct BranchAt {
    /// The word its `when` is written after.
    pub word: &'static str,
    pub when: Placed<String>,
    pub tone: Tone,
    pub steps: Vec<StepAt>,
    /// Where the steps are, or should be.
    pub span: Span,
}

/// What each kind holds.
pub enum Parts {
    Flow { flow: FlowParts, direction: Direction, routing: Option<Routing> },
    Compare { panels: Vec<PanelParts>, direction: Option<Direction>, routing: Option<Routing> },
    Line { stops: Vec<NodeAt<Stop>>, edges: Vec<EdgeAt>, start: Option<String>, end: Option<String>, tone: Tone },
    Stack { layers: Vec<NodeAt<Stop>>, tone: Tone },
    Sequence { participants: Vec<NodeAt<Face>>, steps: Vec<StepAt> },
}

/// A line of `colors:`.
pub struct ColorAt {
    pub paint: Paint,
    pub shade: Shade,
    /// Where its value is.
    pub span: Span,
}

/// A whole source, read and not yet checked.
pub struct Written {
    pub title: Placed<String>,
    pub theme: Theme,
    /// Each paint once, in the source's order.
    pub colors: Vec<ColorAt>,
    pub background: bool,
    pub parts: Parts,
}

/// The diagram `written` in `src` is, or what is wrong with it.
pub fn diagram(src: &str, written: Written) -> Result<Diagram, Error> {
    let Written { title, theme, colors, background, parts } = written;
    let c = Checker { src };
    let title = c.title(title)?;
    let palette = c.palette(theme, colors)?;
    let body = match parts {
        Parts::Flow { flow, direction, routing } => Body::Flow(c.graph(flow, direction, routing)?),
        Parts::Compare { panels, direction, routing } => Body::Compare(c.panels(panels, direction, routing)?),
        Parts::Line { stops: nodes, edges, start, end, tone } => {
            let stops = c.stops(&nodes, &edges, tone)?;
            let links = c.links(&nodes, edges)?;
            Body::Line(Line { stops, links, start, end })
        }
        Parts::Stack { layers, tone } => Body::Stack(Stack { layers: c.stops(&layers, &[], tone)? }),
        Parts::Sequence { participants, steps } => Body::Sequence(c.sequence(participants, steps)?),
    };
    Ok(Diagram { title, theme, palette, background, body })
}

/// Which participant each id is, from the left.
type Places<'a> = BTreeMap<&'a str, usize>;

struct Checker<'a> {
    src: &'a str,
}

impl Checker<'_> {
    fn err(&self, span: Span, message: impl Into<String>) -> Error {
        Error::at(self.src, span, message)
    }

    fn title(&self, t: Placed<String>) -> Result<String, Error> {
        if t.value.trim().is_empty() {
            return Err(self.err(t.span, "`title` is empty: say in a sentence what the picture shows"));
        }
        Ok(t.value)
    }

    /// That the colours suit the theme: what can be read in light and in dark.
    fn palette(&self, theme: Theme, colors: Vec<ColorAt>) -> Result<Palette, Error> {
        let mut palette = Palette::new();
        for ColorAt { paint, shade, span } in colors {
            let word = paint.word();
            let why = match (theme, paint, shade.dark) {
                (Theme::Auto, Paint::Ink | Paint::Bg, None) => {
                    format!("`{word}` needs a colour for dark mode too: `{word}: {}, dark #...`", shade.light)
                }
                (Theme::Inherit, Paint::Ink | Paint::Bg, _) => format!("with `theme: inherit`, `{word}` is the page's own: take this out"),
                (Theme::Inherit, _, Some(_)) => {
                    "`theme: inherit` cannot tell whether the page is dark: give one colour that reads on both".to_string()
                }
                _ => {
                    palette.insert(paint, shade);
                    continue;
                }
            };
            return Err(self.err(span, why));
        }
        Ok(palette)
    }

    /// Both ends of an edge are nodes, `known` by their ids.
    fn ends(&self, e: &EdgeAt, known: impl Fn(&str) -> bool) -> Result<(), Error> {
        let (from, to) = (&e.edge.from, &e.edge.to);
        for (end, span) in [(from, &e.from), (to, &e.to)] {
            if !known(end) {
                return Err(self.err(span.clone(), format!("edge {from:?} -> {to:?}: no node has the id {end:?}")));
            }
        }
        Ok(())
    }

    /// An edge of a kind that draws arrowheads only.
    fn plain(&self, e: &EdgeAt, kind: &str) -> Result<(), Error> {
        if e.edge.marks == Marks::default() && e.edge.end_labels == EndLabels::default() {
            return Ok(());
        }
        let (from, to) = (&e.edge.from, &e.edge.to);
        let why = format!("a `{kind}` draws only `->` and `..>`; the other arrows, and text at an end, are for `flow` and `compare`");
        Err(self.err(e.from.start..e.to.end, format!("edge {from:?} to {to:?}: {why}")))
    }

    /// Every id is unique, and every reference to one resolves.
    fn check<T>(&self, nodes: &[NodeAt<T>], edges: &[EdgeAt], groups: &[GroupAt]) -> Result<(), Error> {
        if nodes.is_empty() {
            return Err(Error::new("no nodes"));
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
        for g in groups {
            if !nodes.iter().any(|n| n.group.as_ref() == Some(&g.group.id)) {
                return Err(self.err(g.id.clone(), format!("group {:?} has no nodes", g.group.id)));
            }
        }
        for e in edges {
            let (from, to) = (&e.edge.from, &e.edge.to);
            self.ends(e, |id| ids.contains(id))?;
            if from == to {
                return Err(self.err(e.to.clone(), format!("edge {from:?} -> {to:?} goes from a node to itself")));
            }
        }
        Ok(())
    }

    fn graph(&self, f: FlowParts, direction: Direction, routing: Option<Routing>) -> Result<Graph, Error> {
        let FlowParts { nodes, edges, notes, groups, path } = f;
        self.check(&nodes, &edges, &groups)?;
        let notes = self.asides(notes, &nodes)?;
        let path = path.map_or(Ok(vec![]), |ids| self.path(&ids, &nodes, &edges))?;
        Ok(Graph {
            nodes: nodes.into_iter().map(|n| n.node).collect(),
            edges: edges.into_iter().map(|e| e.edge).collect(),
            groups: groups.into_iter().map(|g| g.group).collect(),
            notes,
            path,
            direction,
            routing,
        })
    }

    /// The edges a `path` takes from each of its ids to the next: of several, the first.
    fn path(&self, ids: &[Placed<String>], nodes: &[NodeAt<Node>], edges: &[EdgeAt]) -> Result<Vec<usize>, Error> {
        let mut seen = BTreeSet::new();
        for id in ids {
            if !nodes.iter().any(|n| n.id == id.value) {
                return Err(self.err(id.span.clone(), format!("the path goes to {:?}: no node has that id", id.value)));
            }
            if !seen.insert(&id.value) {
                return Err(
                    self.err(id.span.clone(), format!("the path goes to {:?} twice: it runs one way, so leave out the way back", id.value))
                );
            }
        }
        let step = |w: &[Placed<String>]| {
            let (from, to) = (&w[0].value, &w[1].value);
            let edge = |a: &str, b: &str| edges.iter().position(|e| e.edge.from == a && e.edge.to == b);
            edge(from, to).ok_or_else(|| {
                let how = if edge(to, from).is_some() { "only one the other way" } else { "write one, or take the path another way" };
                self.err(w[0].span.start..w[1].span.end, format!("the path goes {from} -> {to}, and no edge does: {how}"))
            })
        };
        ids.windows(2).map(step).collect()
    }

    /// What a note says, which must be something.
    fn note(&self, note: Placed<String>) -> Result<String, Error> {
        if note.value.trim().is_empty() {
            return Err(self.err(note.span, "`note` is empty: say what there is to note"));
        }
        Ok(note.value)
    }

    /// A flow's notes, each on a node of its own.
    fn asides(&self, notes: Vec<NoteAt>, nodes: &[NodeAt<Node>]) -> Result<Vec<Aside>, Error> {
        let mut taken = BTreeSet::new();
        let mut out = vec![];
        for NoteAt { text, on, tone } in notes {
            let id = &on.value;
            let i = nodes
                .iter()
                .position(|n| n.id == *id)
                .ok_or_else(|| self.err(on.span.clone(), format!("a note is on {id:?}: no node has that id")))?;
            if !taken.insert(i) {
                return Err(self.err(on.span.clone(), format!("two notes are on {id:?}: put both in one")));
            }
            out.push(Aside { text: self.note(text)?, on: i, tone });
        }
        Ok(out)
    }

    /// A line's stops or a stack's layers, checked, each in the diagram's tone where it sets none.
    fn stops(&self, nodes: &[NodeAt<Stop>], edges: &[EdgeAt], tone: Tone) -> Result<Vec<Stop>, Error> {
        self.check(nodes, edges, &[])?;
        Ok(nodes.iter().map(|n| Stop { tone: if n.node.tone == Tone::Plain { tone } else { n.node.tone }, ..n.node.clone() }).collect())
    }

    fn panels(&self, panels: Vec<PanelParts>, direction: Option<Direction>, routing: Option<Routing>) -> Result<Vec<Panel>, Error> {
        if panels.len() < 2 {
            return Err(Error::new(format!("`compare` needs at least two panels, found {}", panels.len())));
        }
        let mut out = vec![];
        for p in panels {
            let title = self.title(p.title)?;
            let (direction, routing) = (p.direction.or(direction).unwrap_or_default(), p.routing.or(routing));
            let graph = self.graph(p.flow, direction, routing).map_err(|e| e.within_panel(&title))?;
            out.push(Panel { title, footer: p.footer, footer_tone: p.footer_tone, graph });
        }
        Ok(out)
    }

    /// The links between a line's stops, `nodes`, which `stops` has checked.
    fn links(&self, nodes: &[NodeAt<Stop>], edges: Vec<EdgeAt>) -> Result<Vec<Link>, Error> {
        edges.iter().try_for_each(|e| self.plain(e, "line"))?;
        // If the check in `stops` ever changes, this panics rather than drawing a wrong line.
        let index: BTreeMap<&str, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let at = |id: &str| *index.get(id).expect("`stops` checked that every end names a stop");
        Ok(edges
            .into_iter()
            .map(|e| Link { from: at(&e.edge.from), to: at(&e.edge.to), label: e.edge.label, tone: e.edge.tone, style: e.edge.style })
            .collect())
    }

    fn sequence(&self, nodes: Vec<NodeAt<Face>>, steps: Vec<StepAt>) -> Result<Sequence, Error> {
        self.check(&nodes, &[], &[])?;
        let places: Places = nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let steps = self.steps(steps, &places)?;
        if steps.is_empty() {
            return Err(Error::new("no messages: a `sequence` needs at least one, such as `a -> b: hello`"));
        }
        Ok(Sequence { participants: nodes.into_iter().map(|n| n.node).collect(), steps })
    }

    fn steps(&self, steps: Vec<StepAt>, places: &Places) -> Result<Vec<Step>, Error> {
        steps.into_iter().map(|s| self.step(s, places)).collect()
    }

    fn step(&self, step: StepAt, places: &Places) -> Result<Step, Error> {
        Ok(match step {
            StepAt::Message(e) => Step::Message(self.message(e, places)?),
            StepAt::Loop(b) => Step::Frame(Frame::Loop(self.branch(b, places)?)),
            StepAt::Opt(b) => Step::Frame(Frame::Opt(self.branch(b, places)?)),
            StepAt::Alt { branches, span } => {
                if branches.len() < 2 {
                    let found = branches.len();
                    return Err(self.err(
                        span,
                        format!("an `alt` needs at least two branches, found {found}; use `opt` for steps that may not happen"),
                    ));
                }
                Step::Frame(Frame::Alt(branches.into_iter().map(|b| self.branch(b, places)).collect::<Result<_, _>>()?))
            }
            StepAt::Note { text, over, tone } => {
                let over = over.into_iter().map(|id| {
                    let place = places.get(id.value.as_str()).copied();
                    place.ok_or_else(|| self.err(id.span, format!("a note is over {:?}: no node has that id", id.value)))
                });
                let over = over.collect::<Result<BTreeSet<usize>, _>>()?;
                let (from, to) = over.first().zip(over.last()).expect("the reader gives a note at least one participant");
                Step::Remark(Remark { text: self.note(text)?, from: *from, to: *to, tone })
            }
        })
    }

    fn message(&self, e: EdgeAt, places: &Places) -> Result<Message, Error> {
        self.plain(&e, "sequence")?;
        self.ends(&e, |id| places.contains_key(id))?;
        let Edge { from, to, label, tone, style, .. } = e.edge;
        Ok(Message { from: places[from.as_str()], to: places[to.as_str()], label, tone, style })
    }

    fn branch(&self, b: BranchAt, places: &Places) -> Result<Branch, Error> {
        let BranchAt { word, when, tone, steps, span } = b;
        if when.value.trim().is_empty() {
            return Err(self.err(when.span, format!("`{word}` is empty: say when these steps happen")));
        }
        if steps.is_empty() {
            return Err(self.err(span, format!("nothing happens in {:?}: put its messages in it", when.value)));
        }
        Ok(Branch { when: when.value, tone, steps: self.steps(steps, places)? })
    }
}
