//! `flow`: nodes in layers along the direction of the arrows. Also lays out
//! each panel of `compare`.
//!
//! Layout, in the direction's own axes ("main" runs along the arrows, "cross"
//! across them):
//! 1. layers: the longest path from a node with no incoming edge; an edge that
//!    closes a cycle does not count, and is laid out reversed. Nodes take the
//!    even layers; the odd ones between hold labels and passing edges;
//! 2. waypoints: an edge gets one in each layer it crosses, its label's sized
//!    to the label, and they are ordered and placed like nodes;
//! 3. order within a layer: sweeps of barycentres, then a box goes to another place in its
//!    layer where fewer edges cross for it;
//! 4. cross position, in bands: each group one band across all layers, the
//!    nodes in no group in the bands between, and so again inside a group that has groups
//!    in it, which is placed before what is around it; then each node in no group slides
//!    toward its neighbours, blocked only by the groups that span its layer,
//!    nodes jammed against each other slide as one block, each to the median of
//!    what pulls it, so a fan sits over its middle branch, and each group slides
//!    whole toward what it is joined to; a note comes right after its node in
//!    the node's layer, and goes where it goes. Where that finds no rest, it goes
//!    on from the shortest placement it passed, by slides that shorten the edges only.
//!    Last, what is closed up is balanced (`balance`): lines straight, boxes over the middle of
//!    their branches, even gaps, though the picture may get a little larger for it. Where that
//!    makes more lines cross, or go behind a label, than the closed-up picture has, that one is drawn.
//!    Where an edge then goes through a group that holds neither of its ends, all is
//!    placed again, with each edge kept on one side of the groups it runs beside;
//! 5. edges: waypoints and ends move level with their neighbours where their
//!    layer and side allow, then one smooth path through them, with monotone
//!    slopes, straight out of and into the boxes. A curve keeps its place among
//!    the others in a layer, crosses a gap with no label in it in one go, and
//!    keeps a label it bends at on the slope. An edge turns past a group's box, not at
//!    its corner. A label that another edge runs behind slides along its own. With `routing = "orthogonal"`, runs
//!    along the axes instead: each turn takes a lane in the gap between two
//!    layers (shared by turns that could never touch, the outer of nested turns
//!    first), and a gap too narrow for its lanes is widened in a second pass.
//!    Two edges that trade lines in one gap first have one line moved a lane over.
//!    A direct route beside a detour may take the middle. Other ends are spread evenly.
//!
//! The text at an edge's end sits just past its marker, beside the line and
//! within its own box's side, so nothing else can be there: a layer is deep
//! enough along the arrows that every line runs straight past those texts, and a
//! box is as wide across them as its ends with their texts need.

mod balance;
mod tighten;

use crate::geom::{Anchor, Picture, Rect, Role, Text};
use crate::model::{Direction, Edge, EndLabels, Graph, Group, LineStyle, Marker, Marks, Node, Routing, Shape, Tone};
use crate::node::{self, cap};
use crate::shaft::{self, Curve, Shaft, on_curve};
use crate::sheet::{self, Sheet};
use crate::style::{self, GROUP_CORNER, TIE_DASH, TURN_CORNER};
use crate::svg::{self, Svg};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::ops::Range;

const GAP_CROSS: f64 = 14.0;
const GAP_MAIN: f64 = 64.0;
/// From a group's border to what it holds, across the arrows. Under its title too, which
/// gives an arrowhead its room.
const GROUP_PAD: f64 = 12.0;
/// The same along the arrows, where arrowheads come in: room for one that ends at a box
/// to stand clear of the border.
const GROUP_PAD_ALONG: f64 = 20.0;
/// What a group's title of one line takes at its top.
const GROUP_TITLE: f64 = 24.0;
/// Room above and below a label right under a group's border, where the arrows run down.
const LABEL_ROOM: f64 = 12.0;
/// The cross size of a waypoint without a label: the room an edge needs between nodes.
const WAYPOINT: f64 = 8.0;
/// How much shorter a picture has to get for its groups not to share their rows.
const WORTH_OWN_ROWS: f64 = 0.1;
/// The straight run out of a box and into one, so arrowheads meet boxes square.
const STUB: f64 = 10.0;
/// Curved: the steepest a piece of curve may run between two of its points,
/// across the arrows for each pixel along them; a gap is widened to keep to it.
const STEEP: f64 = 1.2;
/// From an arrowhead's tip to its box's outline.
const TIP_GAP: f64 = 2.0;
/// The least distance between two edge ends on one side of a box, routed
/// orthogonally: a little less than the room kept for an arrowhead, so more lines stay straight.
const SLOT_GAP: f64 = 12.0;
/// Curved, where the side has room: what is kept for an arrowhead and a little.
const CURVED_SLOT_GAP: f64 = 16.0;
/// How far a curve's end that is alone on its side may leave the middle, for the line to be straight:
/// as far as one of two on the other box is off its own.
const ALONE_OFF_MIDDLE: f64 = CURVED_SLOT_GAP / 2.0;
/// Routed orthogonally: the distance between two lanes of turns in one gap.
const LANE: f64 = 8.0;
/// Routed orthogonally: the least distance from a lane to the layer an arrowhead
/// meets, room for the corner and the head; and to a layer an edge only leaves.
const LANE_HEAD: f64 = 20.0;
const LANE_END: f64 = 8.0;
/// An edge whose ends are off level by less is made level where it can be.
const JOG: f64 = 4.0;
/// The least distance from an end to its box's corner, when it moves to stay level with what it heads for.
const CORNER_ROOM: f64 = 10.0;
/// From an edge's line to the text beside its end, and from its marker to that text.
const END_OFF: f64 = 4.0;
/// The least distance from a label that moves along its edge to all else, to the ends
/// of its edge, and between the places tried.
const LABEL_AIR: f64 = 4.0;
const LABEL_FROM_END: f64 = 24.0;
const LABEL_STEP: f64 = 4.0;
/// The rounds in which nodes and groups slide freely toward what they are joined
/// to: enough for every placement that comes to rest that way.
const FREE_ROUNDS: usize = 200;
/// All rounds, those of slides that must shorten the edges included. Over the
/// random graphs of seeds 0..5000, the last to come to rest took 411.
const MAX_ROUNDS: usize = 1000;

/// An edge off level by less across the arrows is as good as level.
const LEVEL: f64 = 0.01;
/// How often what is in groups and what is around them close up in turn.
const CLOSING_ROUNDS: usize = 8;
/// How often a placement is balanced, each time for where the edges leave their boxes in the last.
const BALANCING_ROUNDS: usize = 3;

pub struct Laid {
    pub w: f64,
    pub h: f64,
    nodes: Vec<LaidNode>,
    groups: Vec<LaidGroup>,
    edges: Vec<LaidEdge>,
    notes: Vec<LaidNote>,
    #[cfg(test)]
    shared: Shared,
    /// How it was placed, and on which side of the groups its edges go.
    #[cfg(test)]
    placed_by: (Ordering, Placing, Sides, Middles),
}

/// A note, and the line that ties it to its node: from the node's side to the sheet's.
#[derive(Clone)]
struct LaidNote {
    sheet: Sheet,
    tie: [(f64, f64); 2],
}

/// A node and the box it is drawn in.
#[derive(Debug)]
struct LaidNode {
    rect: Rect,
    node: Node,
}

/// A group's box around its members, and the title drawn inside its top.
#[derive(Clone)]
struct LaidGroup {
    rect: Rect,
    title: String,
    tone: Tone,
    /// The tone of the nearest group around it with a tint, which it stands on.
    under: Option<Tone>,
    /// From its left border, and its right one, to what it holds.
    side: f64,
}

#[derive(Clone)]
struct LaidEdge {
    /// End to end, from outline to outline, but `TIP_GAP` short of it at a marked head.
    curves: Vec<Curve>,
    label: Option<(f64, f64, String)>,
    tone: Tone,
    style: LineStyle,
    /// The markers it draws: not one it shares, at an end where it joins the edge
    /// that draws it.
    marks: Marks,
    /// The markers it shares so.
    joins: Marks,
    /// The texts beside its ends.
    end_labels: Vec<Text>,
}

/// How far behind an edge's end a line stops inside an arrowhead there, short of its tip:
/// that is as far from the outline at the tail as at the head.
fn stop_behind(at: DrawnEnd) -> f64 {
    match at {
        DrawnEnd::Head => style::HEAD_PAST,
        DrawnEnd::Tail => TIP_GAP + style::HEAD_PAST,
    }
}

impl LaidEdge {
    /// Its line as drawn: at an end with an arrowhead it stops inside that.
    fn line(&self) -> Vec<Curve> {
        let mut curves = self.curves.clone();
        if self.marks.head == Some(Marker::Arrow) {
            shaft::cut_short(&mut curves, stop_behind(DrawnEnd::Head));
        }
        if self.marks.tail == Some(Marker::Arrow) {
            shaft::cut_start(&mut curves, stop_behind(DrawnEnd::Tail));
        }
        curves
    }
}

/// The stretch of a node's side, across the arrows, that edge ends may use:
/// (start, length). Ends keep off a diamond's far corners and a pill's or a
/// cylinder's curved part, where a line would meet the outline nearly along it.
fn room(shape: Shape, r: &Rect, axes: Axes) -> (f64, f64) {
    let down = axes.down();
    let (lo, len) = if down { (r.x, r.w) } else { (r.y, r.h) };
    let rad = r.w.min(r.h) / 2.0;
    let keep = match shape {
        Shape::Box => 0.0,
        Shape::Diamond => len * 0.2,
        Shape::Round if 2.0 * rad >= len - 0.01 => len * 0.2,
        Shape::Round => rad / 2.0,
        Shape::Cylinder if down => 0.0,
        Shape::Cylinder => cap(r.w),
    };
    (lo + keep, len - 2.0 * keep)
}

/// How far inside its box's side, along the arrows, a node's outline is at
/// cross position `c`: where an edge's end on that side meets the outline.
fn inset(shape: Shape, r: &Rect, axes: Axes, c: f64) -> f64 {
    let down = axes.down();
    let (lo, len, depth) = if down { (r.x, r.w, r.h) } else { (r.y, r.h, r.w) };
    let t = (c - (lo + len / 2.0)).abs();
    match shape {
        Shape::Box => 0.0,
        Shape::Diamond => depth / 2.0 * (t / (len / 2.0)).min(1.0),
        Shape::Round => {
            let rad = r.w.min(r.h) / 2.0;
            let u = (t - (len / 2.0 - rad)).clamp(0.0, rad);
            rad - (rad * rad - u * u).sqrt()
        }
        Shape::Cylinder if down => {
            let q = (t / (len / 2.0)).min(1.0);
            cap(r.w) * (1.0 - (1.0 - q * q).sqrt())
        }
        Shape::Cylinder => 0.0,
    }
}

/// The middle value; of an even count, the mean of the two in the middle.
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n.is_multiple_of(2) { f64::midpoint(v[n / 2 - 1], v[n / 2]) } else { v[n / 2] }
}

/// The text beside one end of an edge, if it has one, at (0, 0): where it goes
/// is `end_label`'s to say.
fn end_text(e: &Edge, at: DrawnEnd) -> Option<Text> {
    let content = match at {
        DrawnEnd::Head => &e.end_labels.head,
        DrawnEnd::Tail => &e.end_labels.tail,
    };
    content.clone().map(|content| Text { x: 0.0, y: 0.0, content, role: Role::Label(e.tone), anchor: Anchor::Start })
}

fn marker_of(e: &Edge, at: DrawnEnd) -> Option<Marker> {
    match at {
        DrawnEnd::Head => e.marks.head,
        DrawnEnd::Tail => e.marks.tail,
    }
}

/// How long the marker at one end of an edge is along its line, and how wide.
fn marker_at(e: &Edge, at: DrawnEnd) -> (f64, f64) {
    marker_of(e, at).map_or((0.0, 0.0), svg::marker_size)
}

/// The box of a label centred at a point.
fn label_rect(x: f64, y: f64, s: &str, tone: Tone) -> Rect {
    let (w, h) = svg::knockout_size(s, tone);
    Rect { x: x - w / 2.0, y: y - h / 2.0, w, h }
}

/// The two axes: "main" along the arrows, "cross" across them.
#[derive(Clone, Copy)]
struct Axes(Direction);

impl Axes {
    fn down(self) -> bool {
        self.0 == Direction::Down
    }
    /// (main, cross) to (x, y).
    fn pt(self, main: f64, cross: f64) -> (f64, f64) {
        if self.down() { (cross, main) } else { (main, cross) }
    }
    fn main_of(self, p: (f64, f64)) -> f64 {
        if self.down() { p.1 } else { p.0 }
    }
    fn cross_of(self, p: (f64, f64)) -> f64 {
        if self.down() { p.0 } else { p.1 }
    }
    /// A box at `main`, `cross`, of `size` (main, cross).
    fn rect(self, main: f64, cross: f64, size: (f64, f64)) -> Rect {
        if self.down() { Rect { x: cross, y: main, w: size.1, h: size.0 } } else { Rect { x: main, y: cross, w: size.0, h: size.1 } }
    }
    /// A box's start and end along the arrows.
    fn lead(self, r: &Rect) -> f64 {
        if self.down() { r.y } else { r.x }
    }
    fn tail(self, r: &Rect) -> f64 {
        if self.down() { r.y + r.h } else { r.x + r.w }
    }
    /// A box's middle along the arrows.
    fn mid(self, r: &Rect) -> f64 {
        if self.down() { r.y + r.h / 2.0 } else { r.x + r.w / 2.0 }
    }
    /// A box's start and end across the arrows.
    fn across(self, r: &Rect) -> (f64, f64) {
        if self.down() { (r.x, r.x + r.w) } else { (r.y, r.y + r.h) }
    }
    /// A box's middle across the arrows.
    fn centre(self, r: &Rect) -> f64 {
        if self.down() { r.x + r.w / 2.0 } else { r.y + r.h / 2.0 }
    }
    /// Moves a box across the arrows, its middle to `c`.
    fn set(self, r: &mut Rect, c: f64) {
        if self.down() { r.x = c - r.w / 2.0 } else { r.y = c - r.h / 2.0 }
    }
}

/// Which group each group and node is in, by their places in the graph. A group comes
/// before those in it.
#[derive(Clone)]
struct Nest {
    /// The group around each group.
    outer: Vec<Option<usize>>,
    /// The innermost group around each node.
    node: Vec<Option<usize>>,
}

impl Nest {
    fn new(g: &Graph) -> Nest {
        let at = |id: &Option<String>| {
            id.as_ref()
                .map(|id| g.groups.iter().position(|gr| gr.id == *id).expect("the reader puts nodes and groups in groups it has read"))
        };
        Nest { outer: g.groups.iter().map(|gr| at(&gr.within)).collect(), node: g.nodes.iter().map(|n| at(&n.group)).collect() }
    }

    /// A group and all those around it, from the innermost out.
    fn outward(&self, from: Option<usize>) -> impl Iterator<Item = usize> {
        std::iter::successors(from, |&gr| self.outer[gr])
    }

    /// Whether what is in `inner` is in `group` too, at any depth.
    fn holds(&self, group: usize, inner: Option<usize>) -> bool {
        self.outward(inner).any(|gr| gr == group)
    }

    /// The innermost group that holds both.
    fn common(&self, a: Option<usize>, b: Option<usize>) -> Option<usize> {
        self.outward(a).find(|&gr| self.holds(gr, b))
    }

    /// Of the groups right inside `within`, or of the outermost ones, the one that holds what is in `inner`.
    fn part(&self, within: Option<usize>, inner: Option<usize>) -> Option<usize> {
        self.outward(inner).find(|&gr| self.outer[gr] == within)
    }

    /// The groups right inside `group`.
    fn inside(&self, group: usize) -> impl Iterator<Item = usize> {
        (group + 1..self.outer.len()).filter(move |&gr| self.outer[gr] == Some(group))
    }
}

/// What a vertex is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Node,
    /// A waypoint that holds an edge's label.
    Label,
    /// A waypoint where an edge passes.
    Pass,
    /// The note on this node.
    NoteOn(usize),
}

/// What the layout orders and places: the nodes, in input order, then the
/// waypoints of the edges, then the notes. Sizes are (main, cross).
#[derive(Clone)]
struct Verts {
    size: Vec<(f64, f64)>,
    nest: Nest,
    /// The innermost group each is in; at one `level`, the group there that holds it.
    group: Vec<Option<usize>>,
    /// Those that take part: all, but at the `level` of a group only what is in it.
    here: Vec<usize>,
    layer: Vec<usize>,
    /// The room past each side of each node, along the arrows, that the texts at
    /// its edges' ends take. None at waypoints.
    beyond: Vec<Beyond>,
    what: Vec<Use>,
    /// The one-layer steps that order and place everything, earlier end first.
    segs: Vec<(usize, usize)>,
    /// Each vertex's neighbours along `segs`: in the layer before, in the layer
    /// after, and both. In the order of `segs`, which sums and ties depend on.
    ins: Vec<Vec<usize>>,
    outs: Vec<Vec<usize>>,
    nbrs: Vec<Vec<usize>>,
    /// The nodes are the first `real`.
    real: usize,
    /// Layers.
    count: usize,
}

/// Which steps count at one level of the groups.
#[derive(Clone, Copy)]
enum Steps {
    /// Those between two that are in the group.
    Inside,
    /// Those out of it as well.
    OutToo,
}

impl Verts {
    /// What is right inside `within`, or in no group: each group there as one, and only
    /// `steps` of what it holds. So each level is placed as if it were a picture.
    fn level(&self, within: Option<usize>, steps: Steps) -> Verts {
        let is_here = |u: usize| within.is_none_or(|gr| self.nest.holds(gr, self.group[u]));
        let counts = |a: usize, b: usize| match steps {
            Steps::Inside => is_here(a) && is_here(b),
            Steps::OutToo => is_here(a) || is_here(b),
        };
        let among = |lists: &[Vec<usize>]| -> Vec<Vec<usize>> {
            let kept = |u: usize, to: &[usize]| to.iter().copied().filter(|&o| counts(u, o)).collect();
            lists.iter().enumerate().map(|(u, to)| kept(u, to)).collect()
        };
        Verts {
            group: self.group.iter().map(|&gr| self.nest.part(within, gr)).collect(),
            here: (0..self.len()).filter(|&u| is_here(u)).collect(),
            segs: self.segs.iter().copied().filter(|&(a, b)| counts(a, b)).collect(),
            ins: among(&self.ins),
            outs: among(&self.outs),
            nbrs: among(&self.nbrs),
            ..self.clone()
        }
    }

    fn len(&self) -> usize {
        self.size.len()
    }

    /// The notes: each one's vertex, and its node's.
    fn notes(&self) -> impl Iterator<Item = (usize, usize)> {
        self.what.iter().enumerate().filter_map(|(u, what)| match what {
            Use::NoteOn(node) => Some((u, *node)),
            Use::Node | Use::Label | Use::Pass => None,
        })
    }
}

/// Room before and after something, along the arrows.
#[derive(Debug, Clone, Copy, Default)]
struct Beyond {
    before: f64,
    after: f64,
}

impl Beyond {
    fn with(self, o: Beyond) -> Beyond {
        Beyond { before: self.before.max(o.before), after: self.after.max(o.after) }
    }
}

/// An end of an edge as drawn, whichever way it is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DrawnEnd {
    Head,
    Tail,
}

/// How far apart the ends on a crowded side keep, and from the corners, so each
/// text is beside its own line and within the side, and no two markers touch.
#[derive(Debug, Clone, Copy)]
struct Crowd {
    gap: f64,
    margin: f64,
}

impl Crowd {
    /// None for a side with no text and no class diagram's marker at any end: it
    /// needs no more than it had.
    fn new(g: &Graph, lays: &[Lay], side: SideKey, slots: &[Vec<usize>], axes: Axes) -> Option<Crowd> {
        let end = |e: usize| (&g.edges[e], lays[e].drawn_end(side));
        // The edges of one slot show one marker.
        let mut halves: Vec<f64> = slots.iter().map(|s| end(s[0])).map(|(e, at)| marker_at(e, at).1 / 2.0).collect();
        halves.sort_by(|a, b| b.total_cmp(a));
        let across = |t: Text| if axes.down() { t.rect().w } else { t.rect().h };
        let widest = slots.iter().flatten().map(|&e| end(e)).filter_map(|(e, at)| end_text(e, at)).map(across).reduce(f64::max);
        if let Some(text) = widest {
            // Beside its line: above one that runs right, to the right of one that
            // runs down; and clear of the marker on the line next to it.
            let room = END_OFF + text;
            return Some(Crowd { gap: room + halves[0].max(END_OFF) + 2.0, margin: room.max(CORNER_ROOM) });
        }
        // Arrowheads alone may stand closer than the room kept for them, which they do
        // not fill: they point at the box, and read apart even where their backs overlap.
        let plain = |(e, at): (&Edge, DrawnEnd)| match at {
            DrawnEnd::Head => matches!(e.marks.head, None | Some(Marker::Arrow)),
            DrawnEnd::Tail => e.marks.tail.is_none(),
        };
        if slots.iter().all(|s| plain(end(s[0]))) {
            return None;
        }
        Some(Crowd { gap: (halves.iter().take(2).sum::<f64>() + 1.0).max(SLOT_GAP), margin: CORNER_ROOM })
    }
    /// The least length of a side with `slots` ends.
    fn length(self, slots: usize) -> f64 {
        (slots - 1) as f64 * self.gap + 2.0 * self.margin
    }
}

/// An edge as laid out: from its earlier end to its later one.
#[derive(Clone)]
struct Lay {
    /// At each end in layout order, whether to try the middle beside a detour.
    through: [bool; 2],
    /// Whether what is beside it there gives way.
    firm: bool,
    /// Whether it is one answer of a choice.
    answer: bool,
    a: usize,
    b: usize,
    /// False for an edge that closes a cycle: laid out reversed, then drawn the
    /// right way round.
    forward: bool,
    /// Its waypoints, from `a` to `b`.
    chain: Vec<usize>,
    /// The waypoint that is its label.
    label: Option<usize>,
}

impl Lay {
    /// Keep a decision's answer by the diamond, even on a return.
    fn long_return(&self, g: &Graph) -> bool {
        !self.forward && self.chain.len() >= 3 && g.nodes[self.b].face.shape != Shape::Diamond
    }

    /// Its ends as drawn: from, to.
    fn ends(&self) -> (usize, usize) {
        if self.forward { (self.a, self.b) } else { (self.b, self.a) }
    }
    /// Whether its arrowhead meets that side.
    fn arrives(&self, side: SideKey) -> bool {
        if self.forward { side.end == End::Arriving && self.b == side.node } else { side.end == End::Leaving && self.a == side.node }
    }
    /// Which end it draws at that side, one of its own two.
    fn drawn_end(&self, side: SideKey) -> DrawnEnd {
        if self.arrives(side) { DrawnEnd::Head } else { DrawnEnd::Tail }
    }
    /// The two sides it meets.
    fn sides(&self) -> [SideKey; 2] {
        [SideKey { node: self.a, end: End::Leaving }, SideKey { node: self.b, end: End::Arriving }]
    }
    /// The point after its start, and the one before its end.
    fn next(&self) -> usize {
        self.chain.first().copied().unwrap_or(self.b)
    }
    fn prev(&self) -> usize {
        self.chain.last().copied().unwrap_or(self.a)
    }
}

/// Where a depth-first walk is with a node.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    New,
    /// On the walk's path: an edge to it closes a cycle.
    OnStack,
    Done,
}

/// A node on the path the depth-first walk in `layers` is on.
struct Frame {
    node: usize,
    /// How many of its out-edges are done.
    next: usize,
}

/// The layer of each node, and which edges count for layering (false: closes a cycle).
fn layers(n: usize, ends: &[(usize, usize)]) -> (Vec<usize>, Vec<bool>) {
    let mut out: Vec<Vec<usize>> = vec![vec![]; n];
    for (i, &(a, _)) in ends.iter().enumerate() {
        out[a].push(i);
    }
    // Depth-first from each node in input order; an edge to a node on the stack is a back edge.
    let mut forward = vec![true; ends.len()];
    let mut state = vec![Visit::New; n];
    let mut stack: Vec<Frame> = vec![];
    for root in 0..n {
        if state[root] != Visit::New {
            continue;
        }
        state[root] = Visit::OnStack;
        stack.push(Frame { node: root, next: 0 });
        while let Some(Frame { node, next }) = stack.last_mut() {
            let Some(&i) = out[*node].get(*next) else {
                state[*node] = Visit::Done;
                stack.pop();
                continue;
            };
            *next += 1;
            let b = ends[i].1;
            match state[b] {
                Visit::New => {
                    state[b] = Visit::OnStack;
                    stack.push(Frame { node: b, next: 0 });
                }
                Visit::OnStack => forward[i] = false,
                Visit::Done => {}
            }
        }
    }
    let mut layer = longest_paths(n, ends, &forward).expect("without the edges that close a cycle there is none");
    // Of two nodes with edges both ways, the walk puts the one it reaches first before the other.
    // That can draw the other far from what else leads to it. So where something does, and the
    // edges are shorter in all with the two the other way around, they are.
    let span = |layer: &[usize]| ends.iter().map(|&(a, b)| layer[a].abs_diff(layer[b])).sum::<usize>();
    for i in 0..ends.len() {
        let (a, b) = ends[i];
        if forward[i] || !ends.contains(&(b, a)) {
            continue;
        }
        let between = |&end: &(usize, usize)| end == (a, b) || end == (b, a);
        let mut turned: Vec<bool> = ends.iter().zip(&forward).map(|(end, &f)| if between(end) { !f } else { f }).collect();
        let led_to = ends.iter().zip(&turned).any(|(end, &forward)| forward && end.1 == a);
        if !led_to || longest_paths(n, ends, &turned).is_none() {
            continue;
        }
        // Another edge may have closed a cycle only by way of these two, and does not now.
        for k in (0..ends.len()).filter(|&k| !between(&ends[k])) {
            if !turned[k] {
                turned[k] = true;
                turned[k] = longest_paths(n, ends, &turned).is_some();
            }
        }
        if let Some(other) = longest_paths(n, ends, &turned).filter(|other| span(other) < span(&layer)) {
            (layer, forward) = (other, turned);
        }
    }
    (layer, forward)
}

/// The layer of each node: the longest path to it over the `forward` edges, in topological
/// order (Kahn, ties by input order). None where they close a cycle.
fn longest_paths(n: usize, ends: &[(usize, usize)], forward: &[bool]) -> Option<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![vec![]; n];
    let mut indeg = vec![0usize; n];
    for (&(a, b), _) in ends.iter().zip(forward).filter(|(_, forward)| **forward) {
        out[a].push(b);
        indeg[b] += 1;
    }
    let mut layer = vec![0usize; n];
    let mut done = 0;
    let mut ready: BTreeSet<usize> = (0..n).filter(|v| indeg[*v] == 0).collect();
    while let Some(v) = ready.pop_first() {
        done += 1;
        for &b in &out[v] {
            layer[b] = layer[b].max(layer[v] + 1);
            indeg[b] -= 1;
            if indeg[b] == 0 {
                ready.insert(b);
            }
        }
    }
    (done == n).then_some(layer)
}

/// Steps 1–2, layers and the waypoints of the edges.
fn vertices(g: &Graph, axes: Axes) -> (Verts, Vec<Lay>) {
    let idx: BTreeMap<&str, usize> = g.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    let at = |id: &str| *idx.get(id).expect("parse checked that every edge's ends name nodes");
    let ends: Vec<(usize, usize)> = g.edges.iter().map(|e| (at(&e.from), at(&e.to))).collect();
    let (layer, forward) = layers(g.nodes.len(), &ends);
    // Nodes go in the even layers; the odd layers between hold edge labels and
    // the points where edges pass, so a label is placed like a node and can never
    // sit on a node, a group's border or another label.
    let mut layer: Vec<usize> = layer.into_iter().map(|l| 2 * l).collect();
    let count = layer.iter().max().map_or(0, |m| m + 1);
    let real = g.nodes.len();
    let mut size: Vec<(f64, f64)> = g
        .nodes
        .iter()
        .map(|n| {
            let (w, h) = node::size(&n.face);
            if axes.down() { (h, w) } else { (w, h) }
        })
        .collect();
    let nest = Nest::new(g);
    let mut group = nest.node.clone();
    let mut what = vec![Use::Node; real];

    // Every edge is laid out from its earlier end to its later one. It gets a
    // waypoint in each layer it crosses, ordered and placed like a node, so it
    // goes around the nodes there. Its label, if any, is the waypoint in the
    // middle label layer, or in the one next to a diamond it leaves, and as big as
    // the label.
    let mut segs: Vec<(usize, usize)> = vec![];
    let mut lays = Vec::with_capacity(g.edges.len());
    for (e, (&(from, to), &forward)) in g.edges.iter().zip(ends.iter().zip(&forward)) {
        let (a, b) = if forward { (from, to) } else { (to, from) };
        let span = layer[b] - layer[a];
        let label_at = if g.nodes[from].face.shape == Shape::Diamond {
            // The answer to a decision is read beside it.
            if forward { 1 } else { span - 1 }
        } else if (span / 2) % 2 == 1 {
            span / 2
        } else {
            span / 2 - 1
        };
        let (mut chain, mut label) = (vec![], None);
        let mut prev = a;
        for k in 1..span {
            let v = size.len();
            let lab = if k == label_at { e.label.as_deref() } else { None };
            size.push(match lab {
                Some(l) => {
                    let (lw, lh) = svg::knockout_size(l, e.tone);
                    if axes.down() { (lh, lw) } else { (lw, lh) }
                }
                None => (0.0, WAYPOINT),
            });
            if lab.is_some() {
                label = Some(v);
            }
            what.push(if lab.is_some() { Use::Label } else { Use::Pass });
            group.push(nest.common(group[a], group[b]));
            layer.push(layer[a] + k);
            chain.push(v);
            segs.push((prev, v));
            prev = v;
        }
        segs.push((prev, b));
        lays.push(Lay { through: [false; 2], firm: false, answer: is_answer(g, e), a, b, forward, chain, label });
    }
    for n in &g.notes {
        let (w, h) = sheet::size(&n.text);
        size.push(if axes.down() { (h, w) } else { (w, h) });
        what.push(Use::NoteOn(n.on));
        group.push(group[n.on]);
        layer.push(layer[n.on]);
    }
    // Right under a group's border, the lines above and below a text need more to be seen.
    if axes.down() {
        let last = |gr: usize| (0..real).filter(|&u| nest.holds(gr, nest.node[u])).map(|u| layer[u]).max();
        let ends: Vec<usize> = (0..g.groups.len()).filter_map(last).collect();
        for u in 0..size.len() {
            if what[u] == Use::Label && ends.contains(&(layer[u] - 1)) {
                size[u].0 += 2.0 * LABEL_ROOM;
            }
        }
    }
    let beyond = fit_sizes(g, &lays, &layer, &mut size, axes);
    let all = size.len();
    let (mut ins, mut outs, mut nbrs) = (vec![vec![]; all], vec![vec![]; all], vec![vec![]; all]);
    for &(a, b) in &segs {
        outs[a].push(b);
        ins[b].push(a);
        nbrs[a].push(b);
        nbrs[b].push(a);
    }
    (Verts { size, nest, group, here: (0..all).collect(), layer, beyond, what, segs, ins, outs, nbrs, real, count }, lays)
}

/// A side of a node whose ends need room of their own: a `Crowd`.
struct CrowdedSide {
    side: SideKey,
    /// The least length across the arrows of the part its ends may use.
    length: f64,
    /// How far past the side the texts at its ends reach.
    depth: f64,
}

fn crowded_sides(g: &Graph, lays: &[Lay], axes: Axes) -> Vec<CrowdedSide> {
    let mut sides: BTreeMap<SideKey, Vec<usize>> = BTreeMap::new();
    for (i, lay) in lays.iter().enumerate() {
        for side in lay.sides() {
            sides.entry(side).or_default().push(i);
        }
    }
    let crowded = |(side, edges): (SideKey, Vec<usize>)| {
        let slots = slots_on(g, lays, side, &edges);
        let crowd = Crowd::new(g, lays, side, &slots, axes)?;
        let reach = |&e: &usize| {
            let at = lays[e].drawn_end(side);
            let r = end_text(&g.edges[e], at)?.rect();
            Some(marker_at(&g.edges[e], at).0 + END_OFF + if axes.down() { r.h } else { r.w })
        };
        Some(CrowdedSide { side, length: crowd.length(slots.len()), depth: edges.iter().filter_map(reach).fold(0.0, f64::max) })
    };
    sides.into_iter().filter_map(crowded).collect()
}

/// The nodes' last sizes: each long enough across the arrows for its crowded
/// sides, and the boxes drawn together one size along them. A pill's ends round
/// off more of its side as it grows along the arrows, so the two go together,
/// until neither changes a size. Gives the room the texts take past each node.
fn fit_sizes(g: &Graph, lays: &[Lay], layer: &[usize], size: &mut [(f64, f64)], axes: Axes) -> Vec<Beyond> {
    let crowded = crowded_sides(g, lays, axes);
    loop {
        one_size_together(g, layer, size);
        let mut grown = false;
        for t in &crowded {
            let u = t.side.node;
            let shape = g.nodes[u].face.shape;
            let was = size[u].1;
            while room(shape, &axes.rect(0.0, 0.0, size[u]), axes).1 < t.length {
                size[u].1 += 1.0;
                grown = true;
            }
            // The text keeps its place in a shape whose ends grow with it.
            match shape {
                Shape::Round if !axes.down() => size[u].0 += size[u].1 - was,
                Shape::Cylinder if axes.down() => size[u].0 += 3.0 * (cap(size[u].1) - cap(was)),
                _ => {}
            }
        }
        if !grown {
            break;
        }
    }
    let mut beyond = vec![Beyond::default(); size.len()];
    for CrowdedSide { side, depth, .. } in crowded {
        beyond[side.node] = beyond[side.node].with(match side.end {
            End::Arriving => Beyond { before: depth, after: 0.0 },
            End::Leaving => Beyond { before: 0.0, after: depth },
        });
    }
    beyond
}

/// Boxes drawn together, in one layer and one group (or in no group), take
/// the size of the biggest of them along the arrows, so a column (or a row)
/// of them lines up on both sides, as a person would draw it. It costs no
/// room: the layer is that size already. A diamond keeps its proportions.
fn one_size_together(g: &Graph, layer: &[usize], size: &mut [(f64, f64)]) {
    let mut together: BTreeMap<(usize, Option<&str>), f64> = BTreeMap::new();
    let boxes =
        || g.nodes.iter().enumerate().filter(|(_, n)| n.face.shape != Shape::Diamond).map(|(u, n)| (u, (layer[u], n.group.as_deref())));
    for (u, key) in boxes() {
        let m = together.entry(key).or_insert(0.0);
        *m = m.max(size[u].0);
    }
    for (u, key) in boxes() {
        size[u].0 = together[&key];
    }
}

/// Step 3, the order within each layer: the layers' rows, in order, and each vertex's
/// rank, where it sits in its row (0 to 1). A note takes no part.
fn order(v: &Verts, work: &mut usize) -> (Vec<Vec<usize>>, Vec<f64>) {
    let mut rows: Vec<Vec<usize>> = vec![vec![]; v.count];
    for u in (0..v.len()).filter(|&u| !matches!(v.what[u], Use::NoteOn(_))) {
        rows[v.layer[u]].push(u);
    }
    let rank = sweep(v, &mut rows, &vec![vec![]; v.len()], work);
    (rows, rank)
}

/// Sweeps of barycentres over the rows, each of them in the order of its bands
/// before and after: `bands` has each vertex's band, and its band in that one, and so on
/// inward. The rank of each vertex. `work` is what `move_along` may still do.
fn sweep(v: &Verts, rows: &mut [Vec<usize>], bands: &[Vec<usize>], work: &mut usize) -> Vec<f64> {
    let mut rank = vec![0.0f64; v.len()];
    let set_rank = |row: &[usize], rank: &mut [f64]| {
        for (i, u) in row.iter().enumerate() {
            rank[*u] = (i as f64 + 0.5) / row.len() as f64;
        }
    };
    for row in &*rows {
        set_rank(row, &mut rank);
    }
    for sweep in 0..4 {
        let downward = sweep % 2 == 0;
        let order: Vec<usize> = if downward { (1..v.count).collect() } else { (0..v.count.saturating_sub(1)).rev().collect() };
        for l in order {
            let mut keyed: Vec<(f64, usize)> = rows[l]
                .iter()
                .map(|&u| {
                    let nb = if downward { &v.ins[u] } else { &v.outs[u] };
                    (if nb.is_empty() { rank[u] } else { nb.iter().map(|&o| rank[o]).sum::<f64>() / nb.len() as f64 }, u)
                })
                .collect();
            keyed.sort_by(|x, y| bands[x.1].cmp(&bands[y.1]).then(x.0.total_cmp(&y.0)).then(rank[x.1].total_cmp(&rank[y.1])));
            rows[l] = keyed.into_iter().map(|(_, u)| u).collect();
            set_rank(&rows[l], &mut rank);
        }
    }
    let swapped = swap_neighbours(v, rows, bands);
    if move_along(v, rows, bands, work) || swapped {
        for row in &*rows {
            set_rank(row, &mut rank);
        }
    }
    rank
}

/// How many times `swap_neighbours` goes over the rows.
const SWAPPING_ROUNDS: usize = 8;

/// Sweeps stop where two in a row are pulled to the same place, though the other way around
/// fewer edges cross. So neighbours in a row, of one band, change places where that is no
/// worse, and the first order with the fewest crossings stays. What did not help with that
/// goes back, so that all else is still in the order it was. Whether anything changed.
fn swap_neighbours(v: &Verts, rows: &mut [Vec<usize>], bands: &[Vec<usize>]) -> bool {
    // How many pairs of their edges cross with `x` before `y`.
    let crossed = |at: &[usize], x: usize, y: usize| {
        let on = |x: &[usize], y: &[usize]| x.iter().map(|&p| y.iter().filter(|&&q| at[q] < at[p]).count()).sum::<usize>();
        on(&v.ins[x], &v.ins[y]) + on(&v.outs[x], &v.outs[y])
    };
    let was = places_in(v, rows);
    let mut at = was.clone();
    let mut best: Option<Vec<Vec<usize>>> = None;
    // Crossings added and taken away since the best order.
    let (mut more, mut fewer) = (0, 0);
    for _ in 0..SWAPPING_ROUNDS {
        for row in &mut *rows {
            for i in 1..row.len() {
                let (a, b) = (row[i - 1], row[i]);
                let (now, then) = (crossed(&at, a, b), crossed(&at, b, a));
                if bands[a] == bands[b] && then <= now {
                    row.swap(i - 1, i);
                    (at[a], at[b]) = (i, i - 1);
                    (more, fewer) = (more + then, fewer + now);
                }
            }
        }
        if fewer > more {
            best = Some(rows.to_vec());
            (more, fewer) = (0, 0);
        }
    }
    let Some(best) = best else {
        for row in rows {
            row.sort_by_key(|&u| was[u]);
        }
        return false;
    };
    rows.clone_from_slice(&best);
    let mut at = places_in(v, rows);
    // Ends: each swap puts one pair more back in the order it had.
    let mut back = true;
    while back {
        back = false;
        for row in &mut *rows {
            for i in 1..row.len() {
                let (a, b) = (row[i - 1], row[i]);
                if bands[a] == bands[b] && was[b] < was[a] && crossed(&at, b, a) <= crossed(&at, a, b) {
                    row.swap(i - 1, i);
                    (at[a], at[b]) = (i, i - 1);
                    back = true;
                }
            }
        }
    }
    true
}

/// The most work in `move_along` for one picture, in vertices and edges looked at.
const MOST_MOVED: usize = 4_000_000;

/// The steps between the layers, by the layer they start in.
fn steps_by_layer(v: &Verts) -> Vec<Vec<(usize, usize)>> {
    let mut steps = vec![vec![]; v.count];
    for &(a, b) in &v.segs {
        steps[v.layer[a]].push((a, b));
    }
    steps
}

/// How many pairs of the steps out of one layer cross.
fn crossed(steps: &[(usize, usize)], at: &[usize]) -> usize {
    let mut ends: Vec<(usize, usize)> = steps.iter().map(|&(a, b)| (at[a], at[b])).collect();
    ends.sort_unstable();
    out_of_order(&mut ends.into_iter().map(|(_, b)| b).collect::<Vec<usize>>())
}

/// Where each vertex is in its row.
fn places_in(v: &Verts, rows: &[Vec<usize>]) -> Vec<usize> {
    let mut at = vec![0; v.len()];
    for (i, &u) in rows.iter().flat_map(|row| row.iter().enumerate()) {
        at[u] = i;
    }
    at
}

/// The points from a node on along its edges, in both directions, the nearest first.
fn points_from(v: &Verts, u: usize) -> Vec<usize> {
    let on = |next: &[Vec<usize>], first: usize| {
        std::iter::successors(Some(first), |&p| next[p].first().copied()).take_while(|&p| v.what[p] != Use::Node).collect::<Vec<usize>>()
    };
    let ins = v.ins[u].iter().flat_map(|&p| on(&v.ins, p));
    ins.chain(v.outs[u].iter().flat_map(|&p| on(&v.outs, p))).collect()
}

/// A node that changes places with its neighbour can cross more edges until the points of its
/// own have changed places too, so swaps alone miss an order that is better. Here each node goes
/// to every place in its row, within its band, and the points of its edges after it to where
/// they cross the least. It stays where fewer edges cross in all. Whether anything changed.
/// `work` is what may still be done, for the whole picture.
fn move_along(v: &Verts, rows: &mut [Vec<usize>], bands: &[Vec<usize>], work: &mut usize) -> bool {
    let steps = steps_by_layer(v);
    let mut at = places_in(v, rows);
    let mut counts: Vec<usize> = steps.iter().map(|s| crossed(s, &at)).collect();
    let busy = |u: usize| 1 + v.ins[u].len() + v.outs[u].len();
    let mut ever = false;
    loop {
        let mut changed = false;
        for u in 0..v.real {
            let points = points_from(v, u);
            // Where nothing crosses its edges, none crosses less with it elsewhere.
            let own: BTreeSet<usize> = points.iter().copied().chain([u]).collect();
            let is_own = |&&(a, b): &&(usize, usize)| own.contains(&a) || own.contains(&b);
            let tangled = |at: &[usize]| {
                steps.iter().zip(&counts).filter(|(_, count)| **count > 0).any(|(steps, _)| {
                    let over = |&(a, b): &(usize, usize), &(c, d): &(usize, usize)| {
                        (at[a] < at[c] && at[b] > at[d]) || (at[a] > at[c] && at[b] < at[d])
                    };
                    steps.iter().filter(is_own).any(|s| steps.iter().any(|o| over(s, o)))
                })
            };
            *work = work.saturating_sub(v.segs.len());
            if !tangled(&at) {
                continue;
            }
            // The gaps between layers that change with it: before each of its own, and after.
            let mut gaps: Vec<usize> = own.iter().flat_map(|&p| [v.layer[p].checked_sub(1), Some(v.layer[p])]).flatten().collect();
            gaps.sort_unstable();
            gaps.dedup();
            let looked_at: usize = gaps.iter().map(|&l| steps[l].len()).sum();
            for to in 0..rows[v.layer[u]].len() {
                if to == at[u] || bands[rows[v.layer[u]][to]] != bands[u] {
                    continue;
                }
                if *work == 0 {
                    return ever || changed;
                }
                let mut touched: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
                let mut go = |u: usize, to: usize, at: &mut [usize]| {
                    let row = touched.entry(v.layer[u]).or_insert_with(|| rows[v.layer[u]].clone());
                    row.remove(at[u]);
                    row.insert(to, u);
                    row.iter().enumerate().for_each(|(i, &o)| at[o] = i);
                    row.clone()
                };
                go(u, to, &mut at);
                for &p in &points {
                    // The row without it: it is taken to the end first.
                    let was = at[p];
                    let mut row = go(p, rows[v.layer[p]].len() - 1, &mut at);
                    row.pop();
                    // How many more cross with the one after the other in its row than before it.
                    let own = |x: usize, y: usize| {
                        let on = |x: &[usize], y: &[usize]| x.iter().map(|&p| y.iter().filter(|&&q| at[q] < at[p]).count()).sum::<usize>();
                        on(&v.ins[x], &v.ins[y]) + on(&v.outs[x], &v.outs[y])
                    };
                    *work = work.saturating_sub(row.iter().map(|&o| busy(o)).sum::<usize>());
                    let mut crossed: usize = row.iter().map(|&o| own(p, o)).sum();
                    let mut best: Option<(usize, usize, usize)> = None;
                    for i in 0..=row.len() {
                        let fits = (i == 0 || bands[row[i - 1]] <= bands[p]) && (i == row.len() || bands[p] <= bands[row[i]]);
                        let here = (crossed, i.abs_diff(was), i);
                        if fits && best.is_none_or(|b| here < b) {
                            best = Some(here);
                        }
                        if let Some(&o) = row.get(i) {
                            crossed = crossed + own(o, p) - own(p, o);
                        }
                    }
                    let (_, _, to) = best.expect("the place it had fits");
                    go(p, to, &mut at);
                }
                *work = work.saturating_sub(looked_at);
                let then: Vec<usize> = gaps.iter().map(|&l| crossed(&steps[l], &at)).collect();
                if then.iter().sum::<usize>() < gaps.iter().map(|&l| counts[l]).sum() {
                    gaps.iter().zip(then).for_each(|(&l, then)| counts[l] = then);
                    changed = true;
                    for (l, row) in touched {
                        rows[l] = row;
                    }
                } else {
                    for l in touched.into_keys() {
                        rows[l].iter().enumerate().for_each(|(i, &o)| at[o] = i);
                    }
                }
            }
        }
        if !changed {
            return ever;
        }
        ever = true;
    }
}

/// Steps 3 and 4 up to the positions: the rows, a note right after its node, and the bands.
fn rows_and_bands(g: &Graph, v: &Verts, ordering: Ordering, sides: Sides, axes: Axes) -> (Vec<Vec<usize>>, Vec<Band>) {
    // What `move_along` may do in all: half of it before the groups are kept together.
    let work = if ordering == Ordering::Moved { MOST_MOVED / 2 } else { 0 };
    let (rows, rank) = order(v, &mut { work });
    let mut sorted = Sorted { rows, rank, bands: vec![vec![]; v.len()], work };
    let bands = bands(g, v, None, &mut sorted, sides, axes);
    let mut rows = sorted.rows;
    for (u, node) in v.notes() {
        let row = &mut rows[v.layer[node]];
        let i = row.iter().position(|&o| o == node).expect("a node is in its layer's row");
        row.insert(i + 1, u);
    }
    (rows, bands)
}

/// Each layer along the arrows: where it starts, how deep it is, and where its boxes
/// and labels are centred, between the texts at their edges' ends.
struct Depths {
    start: Vec<f64>,
    extent: Vec<f64>,
    mid: Vec<f64>,
}

impl Depths {
    /// Where a vertex starts: a passing edge takes all of its layer.
    fn lead(&self, v: &Verts, u: usize) -> f64 {
        let l = v.layer[u];
        if v.what[u] == Use::Pass { self.start[l] } else { self.mid[l] - v.size[u].0 / 2.0 }
    }
}

/// Under a title that an edge is drawn through on its way down: enough line to see it
/// go on from the title into its marker.
const TITLE_AIR: f64 = 12.0;

/// On which side of a group an edge that runs beside it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Sides {
    /// Each point of the edge on the side its own neighbours pull it to.
    #[default]
    Pulled,
    /// All of them on one, so the edge does not go through the group between two.
    Kept,
}

/// How far the placement across the arrows goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Placing {
    /// All near what it is joined to.
    ClosedUp,
    /// Then arranged, with straight lines and even branches.
    #[default]
    Balanced,
}

/// How far the order in each layer goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Ordering {
    /// By what each is joined to.
    Swept,
    /// Then with nodes moved along their layers, for fewer crossings.
    #[default]
    Moved,
}

/// The rows of the layers, and where each vertex is across the arrows.
struct Placed {
    rows: Vec<Vec<usize>>,
    cross: Vec<f64>,
}

/// The edge that has the middle of a side, for the sides where one has it with another beside it.
type Middles = BTreeMap<SideKey, InMiddle>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InMiddle {
    edge: usize,
    hold: Hold,
}

/// What the layouts of one picture, of which one is drawn, have between them.
struct Orders {
    /// The edges that the layout being made holds to the middle of their sides.
    middle: Middles,
    /// The order in the layers, closed up, for each `Ordering` and `Sides`: the same however it is arranged after.
    closed_up: BTreeMap<(Ordering, Sides), Ordered>,
    /// What balancing may still do.
    work: usize,
}

impl Default for Orders {
    fn default() -> Orders {
        Orders { middle: Middles::new(), closed_up: BTreeMap::new(), work: balance::MOST_WORK }
    }
}

struct Ordered {
    rows: Vec<Vec<usize>>,
    bands: Vec<Band>,
    cross: Vec<f64>,
}

impl Orders {
    fn of(&mut self, g: &Graph, v: &Verts, room: &Room, axes: Axes, title_room: f64) -> &Ordered {
        self.closed_up.entry((room.ordering, room.sides)).or_insert_with(|| {
            let (rows, bands) = rows_and_bands(g, v, room.ordering, room.sides, axes);
            let mut cross = vec![0.0; v.len()];
            place(v, &rows, &bands, title_room, &mut cross);
            Ordered { rows, bands, cross }
        })
    }
}

/// What only a layout already routed shows the need for: mostly room.
#[derive(Default)]
struct Room<'g> {
    /// What each gap between layers is widened by; empty for none.
    gaps: Vec<f64>,
    /// The groups with an edge through their title.
    passed: BTreeSet<&'g str>,
    /// Kept once an edge goes through a group that holds neither of its ends.
    sides: Sides,
    ordering: Ordering,
    placing: Placing,
    /// Placed by the first layout with these `sides`. How far apart the layers are does not
    /// change it, so the next ones take it as it is.
    placed: Option<Placed>,
}

impl Room<'_> {
    /// The room under a group's title, more than any title has.
    fn under(&self, id: &str) -> f64 {
        if self.passed.contains(id) { TITLE_AIR } else { 0.0 }
    }
}

/// Main positions: each layer as deep as its deepest node or label. Also gives
/// a passing edge the layer's depth.
fn main_positions(g: &Graph, v: &mut Verts, room: &Room, axes: Axes) -> Depths {
    let mut extent = vec![0.0f64; v.count];
    for u in 0..v.len() {
        extent[v.layer[u]] = extent[v.layer[u]].max(v.size[u].0);
    }
    // The texts at the edges' ends are in the layer too, so every edge runs
    // straight past them.
    let mut beyond = vec![Beyond::default(); v.count];
    for u in 0..v.real {
        beyond[v.layer[u]] = beyond[v.layer[u]].with(v.beyond[u]);
    }
    let spans: Vec<(usize, usize)> = (0..g.groups.len()).map(|gr| layers_of(v, &members_of(v, gr))).collect();
    // When the arrows run down, a group's title sits before its first layer, and under it
    // those of the groups in it that start there too.
    let mut titles = vec![0.0; g.groups.len()];
    if axes.down() {
        let title_room = title_room(g);
        for gr in (0..titles.len()).rev() {
            let inner = v.nest.inside(gr).filter(|&i| spans[i].0 == spans[gr].0).map(|i| GROUP_PAD + titles[i]);
            titles[gr] = title_room + room.under(&g.groups[gr].id) + inner.fold(0.0, f64::max);
        }
    }
    let above = |l: usize| spans.iter().zip(&titles).filter(|(s, _)| s.0 == l).map(|(_, t)| *t).fold(0.0, f64::max);
    let place = |margin: &[Beyond], extra: &[f64]| {
        let deep: Vec<f64> =
            (0..v.count).map(|l| margin[l].before + beyond[l].before + extent[l] + beyond[l].after + margin[l].after).collect();
        let mut start = vec![0.0f64; v.count];
        for l in 1..v.count {
            let wider = extra.get(l - 1).copied().unwrap_or(0.0).max(0.0);
            start[l] = start[l - 1] + deep[l - 1] + GAP_MAIN / 2.0 + wider + above(l);
        }
        let mid = (0..v.count).map(|l| start[l] + margin[l].before + beyond[l].before + extent[l] / 2.0).collect();
        Depths { start, extent: deep, mid }
    };
    // Where the arrows run right, so does the title. Where it is longer than the group's
    // layers, the first and the last of them make up for it, so that its box ends before
    // the next layer; and so they do for the boxes of groups in it that start or end with
    // it. Measured without the wider gaps, which were worked out for these margins.
    let mut margin = vec![Beyond::default(); v.count];
    let depths = place(&margin, &[]);
    for (&(l0, l1), r) in spans.iter().zip(group_boxes(g, v, &depths, &vec![0.0; v.len()], room, axes)) {
        if !axes.down() {
            margin[l0].before = margin[l0].before.max(depths.start[l0] - axes.lead(&r) - GROUP_PAD_ALONG);
        }
        margin[l1].after = margin[l1].after.max(axes.tail(&r) - GROUP_PAD_ALONG - depths.start[l1] - depths.extent[l1]);
    }
    let depths = place(&margin, &room.gaps);
    // An edge passing a layer runs straight along all of it, clear of its nodes.
    for u in 0..v.len() {
        if v.what[u] == Use::Pass {
            v.size[u].0 = depths.extent[v.layer[u]];
        }
    }
    depths
}

/// All that is in a group, at any depth.
fn members_of(v: &Verts, group: usize) -> Vec<usize> {
    (0..v.len()).filter(|&u| v.nest.holds(group, v.group[u])).collect()
}

/// From a group's left and right borders to what it holds, and from its bottom one.
fn sides_of(axes: Axes) -> (f64, f64) {
    if axes.down() { (GROUP_PAD, GROUP_PAD_ALONG) } else { (GROUP_PAD_ALONG, GROUP_PAD) }
}

/// Each group's box: around its nodes, with the texts at their edges' ends, its notes, the
/// labels and points of the edges inside it, and the boxes of the groups in it, with its
/// title inside the top.
fn group_boxes(g: &Graph, v: &Verts, depths: &Depths, cross: &[f64], room: &Room, axes: Axes) -> Vec<Rect> {
    let mut held: Vec<Vec<Rect>> = vec![vec![]; g.groups.len()];
    for u in 0..v.len() {
        if let Some(gr) = v.group[u] {
            let Beyond { before, after } = v.beyond[u];
            held[gr].push(axes.rect(depths.lead(v, u) - before, cross[u], (before + v.size[u].0 + after, v.size[u].1)));
        }
    }
    let mut boxes = vec![];
    for (gr, group) in g.groups.iter().enumerate().rev() {
        let around = |lo: fn(&Rect) -> f64, hi: fn(&Rect) -> f64| {
            let all = || held[gr].iter();
            (all().map(lo).fold(f64::INFINITY, f64::min), all().map(hi).fold(f64::NEG_INFINITY, f64::max))
        };
        let (x0, x1) = around(|r| r.x, |r| r.x + r.w);
        let (y0, y1) = around(|r| r.y, |r| r.y + r.h);
        let (x0, x1) = widened(x0, x1, title_width(title_of(group)));
        let top = GROUP_PAD + title_height(title_of(group)) + room.under(&group.id);
        let (side, bottom) = sides_of(axes);
        let r = Rect { x: x0 - side, y: y0 - top, w: x1 - x0 + 2.0 * side, h: y1 - y0 + top + bottom };
        if let Some(outer) = v.nest.outer[gr] {
            // No arrowhead ends at a group's box, so it is as near the border around it along the arrows as across them.
            let (x, y) = (side - GROUP_PAD, bottom - GROUP_PAD);
            held[outer].push(Rect { x: r.x + x, y: r.y, w: r.w - 2.0 * x, h: r.h - y });
        }
        boxes.push(r);
    }
    boxes.reverse();
    boxes
}

/// What a group's title takes at its top, with every line it has.
fn title_height(title: &str) -> f64 {
    GROUP_TITLE + svg::block_size(title, Role::Group).1 - svg::block_size("", Role::Group).1
}

fn title_width(title: &str) -> f64 {
    svg::block_size(title, Role::Group).0
}

/// From `lo` to `hi`, or as much further to both sides as makes it `width`: what a
/// group's box holds, under a title of that width.
fn widened(lo: f64, hi: f64, width: f64) -> (f64, f64) {
    let short = (width - (hi - lo)).max(0.0);
    (lo - short / 2.0, hi + short / 2.0)
}

/// The room kept for a title: enough for the tallest, so that it is one for all groups.
fn title_room(g: &Graph) -> f64 {
    g.groups.iter().map(|gr| title_height(title_of(gr))).fold(GROUP_TITLE, f64::max)
}

fn title_of(gr: &Group) -> &str {
    gr.label.as_deref().unwrap_or(&gr.id)
}

/// The rows as they are being ordered, and what orders them.
struct Sorted {
    rows: Vec<Vec<usize>>,
    /// Where each vertex sits in its row, from 0 to 1.
    rank: Vec<f64>,
    /// The bands each vertex is kept in, from the outermost in, by number.
    bands: Vec<Vec<usize>>,
    /// What `move_along` may still do.
    work: usize,
}

/// A band across every layer: one group's, or nodes in no group.
struct Band {
    group: Option<usize>,
    /// All in it, at any depth.
    members: Vec<usize>,
    /// How wide its group's title is across the arrows, when that is the way it runs.
    title: f64,
    /// The bands inside it, where there are groups in its group.
    inner: Vec<Band>,
}

/// What a band's nodes take across the arrows, the boxes of the groups in it and its title too.
fn reach(v: &Verts, cross: &[f64], band: &Band, title_room: f64) -> (f64, f64) {
    let (lo, hi) =
        if band.inner.is_empty() { nodes_across(v, cross, &band.members) } else { held_across(v, cross, &band.inner, title_room) };
    widened(lo, hi, band.title)
}

fn nodes_across(v: &Verts, cross: &[f64], members: &[usize]) -> (f64, f64) {
    let lo = members.iter().map(|&u| cross[u]).fold(f64::INFINITY, f64::min);
    let hi = members.iter().map(|&u| cross[u] + v.size[u].1).fold(f64::NEG_INFINITY, f64::max);
    (lo, hi)
}

/// What the bands in a group take, the boxes of their groups included.
fn held_across(v: &Verts, cross: &[f64], bands: &[Band], title_room: f64) -> (f64, f64) {
    let parts =
        bands.iter().map(|b| if b.group.is_some() { box_across(v, cross, b, title_room) } else { nodes_across(v, cross, &b.members) });
    parts.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (a, b)| (lo.min(a), hi.max(b)))
}

/// The room a group's band takes across the arrows, for the box drawn around it.
fn box_across(v: &Verts, cross: &[f64], band: &Band, title_room: f64) -> (f64, f64) {
    let (lo, hi) = reach(v, cross, band, title_room);
    (lo - GROUP_PAD - title_room, hi + GROUP_PAD)
}

/// A group, or one node in no group with its note, and where it goes.
struct Block {
    key: f64,
    group: Option<usize>,
    members: Vec<usize>,
}

/// What keeps edges on one side of a group: the steps they take beside one, and the
/// steps of all edges, to count how many cross.
struct Around<'a> {
    v: &'a Verts,
    blocks: &'a [Block],
    block_of: &'a [usize],
    /// Where each vertex is in its row.
    in_row: Vec<usize>,
    /// For each block that is a group, the steps between two other blocks and between
    /// two layers that the group spans: from each block that has one, to which.
    beside: Vec<BTreeMap<usize, Vec<usize>>>,
    /// The same steps from each block: past which group, and to which block.
    past: Vec<Vec<Past>>,
    /// The blocks of the points next to each point of an edge, along that edge.
    trail: Vec<Vec<usize>>,
    /// The steps out of each layer.
    steps: Vec<Vec<(usize, usize)>>,
    /// The block of what is above the group whose level this is, and the block of what is
    /// below: they stay first and last. None at the outermost level.
    outside: Option<[usize; 2]>,
}

/// A step from a block past a group, to another block.
struct Past {
    group: usize,
    to: usize,
}

/// An order of the blocks, the place of each in it, and how many steps go through a group.
struct Tried {
    order: Vec<usize>,
    at: Vec<usize>,
    through: usize,
}

/// The blocks of one stretch of an order in another order, and how far from its key that
/// moves what it moves.
struct Moved {
    stretch: Range<usize>,
    order: Vec<usize>,
    /// The blocks that go over; the others in the stretch make way.
    goes: Vec<usize>,
    by: f64,
}

impl Moved {
    fn applied(&self, order: &[usize]) -> Vec<usize> {
        [&order[..self.stretch.start], &self.order, &order[self.stretch.end..]].concat()
    }
}

/// A move, and how many steps go through a group after it.
struct Outcome {
    through: usize,
    moved: Moved,
}

/// The best order a move leads to, so far: the steps through a group, the crossings, and how
/// far from its key the move takes what it moves.
struct Candidate {
    through: usize,
    crossings: usize,
    by: f64,
    order: Vec<usize>,
}

/// How many moves in a row may leave as many steps through a group as before, before
/// `around_groups` stops. Of 3000 random graphs with three or four groups, all but 382
/// have an order without any. With 16 it finds every one of them, with 8 it misses 2.
const IDLE_MOVES: usize = 16;

/// With three groups or more, how many blocks all the moves tried may take over before
/// `around_groups` settles for the best order so far. With fewer it goes on until there is none.
const MOST_TRIED: usize = 500_000;

/// How many steps `around_groups` may look at to count crossings. After that, of the moves that
/// leave as few steps through a group, it takes the one that moves the least.
const MOST_COMPARED: usize = 5_000_000;

impl Around<'_> {
    fn new<'a>(
        all: &Verts,
        v: &'a Verts,
        rows: &[Vec<usize>],
        block_of: &'a [usize],
        blocks: &'a [Block],
        outside: Option<[usize; 2]>,
    ) -> Around<'a> {
        let mut in_row = vec![0; v.len()];
        for (i, &u) in rows.iter().flat_map(|row| row.iter().enumerate()) {
            in_row[u] = i;
        }
        let mut steps = vec![vec![]; v.count];
        // In a group, also those that lead out of it, but not those that are all outside.
        let is_outside = |u: usize| outside.is_some_and(|o| o.contains(&block_of[u]));
        for &(a, b) in all.segs.iter().filter(|&&(a, b)| !(is_outside(a) && is_outside(b))) {
            steps[v.layer[a]].push((a, b));
        }
        let is_point = |u: usize| v.group[u].is_none() && matches!(v.what[u], Use::Label | Use::Pass);
        let mut trail = vec![vec![]; blocks.len()];
        for &(a, b) in v.segs.iter().filter(|&&(a, b)| is_point(a) && is_point(b)) {
            trail[block_of[a]].push(block_of[b]);
            trail[block_of[b]].push(block_of[a]);
        }
        let mut past: Vec<Vec<Past>> = blocks.iter().map(|_| vec![]).collect();
        let mut beside = vec![BTreeMap::new(); blocks.len()];
        for (group, block) in blocks.iter().enumerate().filter(|(_, b)| b.group.is_some()) {
            let joined: &mut BTreeMap<usize, Vec<usize>> = &mut beside[group];
            let (l0, l1) = layers_of(v, &block.members);
            // What an edge joins past a group inside this one keeps to one side of that, and so of this.
            let own = block.group.expect("only the groups are gone through");
            let inner = (own + 1..all.nest.outer.len()).filter(|&gr| all.nest.holds(own, Some(gr)));
            let past_inner: Vec<(usize, usize)> = inner.flat_map(|gr| one_side(all, gr, own)).collect();
            for &(a, b) in steps[l0..l1].iter().flatten().chain(&past_inner) {
                let ends = [block_of[a], block_of[b]];
                if ends.contains(&group) || ends[0] == ends[1] || (is_outside(a) && is_outside(b)) {
                    continue;
                }
                for [from, to] in [ends, [ends[1], ends[0]]] {
                    joined.entry(from).or_default().push(to);
                    past[from].push(Past { group, to });
                }
            }
        }
        Around { v, blocks, block_of, in_row, beside, past, trail, steps, outside }
    }

    /// How many steps go through a block they run beside, from one side to the other: none
    /// where that is no group.
    fn through(&self, at: &[usize], block: usize) -> usize {
        let above = |b: usize| at[b] < at[block];
        self.beside[block].iter().filter(|&(&b, _)| above(b)).map(|(_, to)| to.iter().filter(|&&o| !above(o)).count()).sum()
    }

    /// How many go through any group after a move. Only the steps from a block that goes
    /// over, and those past one, can change. `at` holds the places before it, and does so again.
    fn through_after(&self, now: &Tried, moved: &Moved, at: &mut [usize]) -> usize {
        let mut going = vec![false; at.len()];
        for &b in &moved.goes {
            going[b] = true;
        }
        let goes = |b: usize| going[b];
        let changing = |at: &[usize]| {
            let through = |b: usize, s: &Past| (at[b] < at[s.group]) != (at[s.to] < at[s.group]);
            // A step between two that go is there from both: once is enough.
            let once = |b: usize, s: &Past| !goes(s.group) && (b < s.to || !goes(s.to));
            let from = |&b: &usize| self.past[b].iter().filter(|s| once(b, s) && through(b, s)).count();
            moved.goes.iter().map(from).sum::<usize>() + moved.goes.iter().map(|&b| self.through(at, b)).sum::<usize>()
        };
        let elsewhere = now.through - changing(at);
        for (i, &k) in moved.stretch.clone().zip(&moved.order) {
            at[k] = i;
        }
        let through = elsewhere + changing(at);
        for &k in &moved.order {
            at[k] = now.at[k];
        }
        through
    }

    /// The band each vertex is in, by number, with the blocks in this order.
    fn band_of(&self, order: &[usize]) -> Vec<usize> {
        let mut band = vec![0; order.len()];
        let mut next = 0;
        for &k in order {
            let own = usize::from(self.blocks[k].group.is_some());
            band[k] = next + own;
            next += 2 * own;
        }
        self.block_of.iter().map(|&k| band[k]).collect()
    }

    /// How many pairs of steps cross.
    fn crossings(&self, order: &[usize]) -> usize {
        let place: Vec<usize> = self.band_of(order).iter().zip(&self.in_row).map(|(band, i)| band * self.v.len() + i).collect();
        let in_gap = |steps: &Vec<(usize, usize)>| {
            let mut ends: Vec<(usize, usize)> = steps.iter().map(|&(a, b)| (place[a], place[b])).collect();
            ends.sort_unstable();
            // Two cross where the one that starts first ends last.
            out_of_order(&mut ends.into_iter().map(|(_, to)| to).collect::<Vec<_>>())
        };
        self.steps.iter().map(in_gap).sum()
    }

    /// The moves that take a step out of a group: one of its ends goes over to the other
    /// side, with all it is joined to beside the group on the same side and the rest of the
    /// edges there; or the group goes over to the other side of all that.
    fn moves(&self, now: &Tried) -> Vec<Moved> {
        let (order, at) = (&now.order, &now.at);
        let mut moves = vec![];
        for (k, joined) in self.beside.iter().enumerate() {
            let above = |b: usize| at[b] < at[k];
            let far = |b: usize| (self.blocks[b].key - self.blocks[k].key).abs();
            let mut seen = vec![false; order.len()];
            for o in self.outside.into_iter().flatten() {
                seen[o] = true;
            }
            for (&start, _) in joined.iter().filter(|&(&b, to)| to.iter().any(|&o| above(o) != above(b))) {
                if seen[start] {
                    continue;
                }
                seen[start] = true;
                let mut moving = vec![start];
                let mut next = 0;
                while let Some(&b) = moving.get(next) {
                    next += 1;
                    for &o in joined.get(&b).into_iter().flatten().chain(&self.trail[b]) {
                        if above(o) == above(start) && !seen[o] {
                            seen[o] = true;
                            moving.push(o);
                        }
                    }
                }
                moving.sort_by_key(|&b| at[b]);
                let by = moving.iter().map(|&b| far(b)).sum();
                // From the group to the end of what moves, or the other way around: all else stays.
                let (first, last) = (at[moving[0]], at[moving[moving.len() - 1]]);
                let stretch = if above(start) { first..at[k] + 1 } else { at[k]..last + 1 };
                let mut left = moving.iter().copied().peekable();
                let stay = order[stretch.clone()].iter().copied().filter(|&b| left.next_if_eq(&b).is_none());
                let over: Vec<usize> =
                    if above(start) { stay.chain(moving.iter().copied()).collect() } else { moving.iter().copied().chain(stay).collect() };
                moves.push(Moved { stretch: stretch.clone(), order: over, goes: moving, by });

                let mut over = order[stretch.clone()].to_vec();
                let by = over.iter().map(|&b| far(b)).sum();
                if above(start) {
                    over.rotate_right(1);
                } else {
                    over.rotate_left(1);
                }
                moves.push(Moved { stretch, order: over, goes: vec![k], by });
            }
        }
        moves
    }
}

/// The pairs outside the group `outer` that have to be on one side of a group `inner` in it:
/// the steps between them, by way of what is in `outer`, run beside `inner`.
fn one_side(v: &Verts, inner: usize, outer: usize) -> Vec<(usize, usize)> {
    let (l0, l1) = layers_of(v, &members_of(v, inner));
    let beside = |u: usize| !v.nest.holds(inner, v.group[u]);
    // Each vertex leads to another it is on one side with, or to itself, the last of them.
    let mut to: Vec<usize> = (0..v.len()).collect();
    let last = |to: &[usize], mut u: usize| {
        while to[u] != u {
            u = to[u];
        }
        u
    };
    let mut join = |a: usize, b: usize| {
        let (a, b) = (last(&to, a), last(&to, b));
        to[a] = b;
    };
    for &(a, b) in v.segs.iter().filter(|&&(a, b)| l0 <= v.layer[a] && v.layer[b] <= l1 && beside(a) && beside(b)) {
        join(a, b);
    }
    // All of a group beside it is on one side of it.
    let mut first: BTreeMap<usize, usize> = BTreeMap::new();
    for u in (0..v.len()).filter(|&u| beside(u)) {
        if let Some(gr) = v.nest.part(v.nest.common(v.group[u], Some(inner)), v.group[u]) {
            join(u, *first.entry(gr).or_insert(u));
        }
    }
    let mut found: BTreeMap<usize, usize> = BTreeMap::new();
    let mut pairs = vec![];
    for u in (0..v.len()).filter(|&u| !v.nest.holds(outer, v.group[u])) {
        if let Some(before) = found.insert(last(&to, u), u) {
            pairs.push((before, u));
        }
    }
    pairs
}

/// How many pairs have the greater number first. Sorts them, to count by halves.
fn out_of_order(all: &mut [usize]) -> usize {
    if all.len() < 2 {
        return 0;
    }
    let (left, right) = all.split_at_mut(all.len() / 2);
    let within = out_of_order(left) + out_of_order(right);
    // Both halves are in order now: each on the right comes after all on the left that are greater.
    let mut i = 0;
    let mut between = 0;
    for r in &*right {
        while i < left.len() && left[i] <= *r {
            i += 1;
        }
        between += left.len() - i;
    }
    all.sort_unstable();
    within + between
}

/// The place each block has in an order of them.
fn places(order: &[usize]) -> Vec<usize> {
    let mut at = vec![0; order.len()];
    for (i, &k) in order.iter().enumerate() {
        at[k] = i;
    }
    at
}

/// The blocks in an order that keeps each edge on one side of a group it runs beside:
/// a step from one side to the other would go through the group's box. Of the moves that
/// help, the next is the one that leaves the fewest such steps, then the fewest crossings,
/// and then moves the least. With one group or two that always ends with none: what is
/// on the side of a group away from the other group can go over to the side toward it, and
/// still be on the same side of the other. With more groups there may be no such order:
/// of three all joined to each other in the same layers, one is in the middle.
fn around_groups(around: &Around, order: Vec<usize>) -> Vec<usize> {
    let mut seen = BTreeSet::from([order.clone()]);
    let at = places(&order);
    let through = order.iter().map(|&k| around.through(&at, k)).sum();
    let mut best = order.clone();
    let mut fewest = through;
    let mut now = Tried { order, at, through };
    let mut idle = 0;
    let bounded = around.blocks.iter().filter(|b| b.group.is_some()).count() > 2;
    let (mut tried, mut compared) = (0, 0);
    while fewest > 0 && idle < IDLE_MOVES && !(bounded && tried > MOST_TRIED) {
        let mut at = now.at.clone();
        let mut moves: Vec<Outcome> =
            around.moves(&now).into_iter().map(|moved| Outcome { through: around.through_after(&now, &moved, &mut at), moved }).collect();
        tried += moves.iter().map(|m| m.moved.goes.len()).sum::<usize>();
        moves.sort_by_key(|m| m.through);
        // The orders not seen yet with the fewest, each with its crossings.
        // For all the moves of a round or for none, so that they compare.
        let count_crossings = compared < MOST_COMPARED;
        let mut next: Option<Candidate> = None;
        for Outcome { through, moved } in moves {
            if next.as_ref().is_some_and(|b| through > b.through) {
                break;
            }
            let order = moved.applied(&now.order);
            if seen.contains(&order) {
                continue;
            }
            let crossings = if count_crossings { around.crossings(&order) } else { 0 };
            compared += if count_crossings { around.v.segs.len() } else { 0 };
            if next.as_ref().is_none_or(|b| crossings.cmp(&b.crossings).then(moved.by.total_cmp(&b.by)).is_lt()) {
                next = Some(Candidate { through, crossings, by: moved.by, order });
            }
        }
        let Some(Candidate { through, order, .. }) = next else { break };
        seen.insert(order.clone());
        if through < fewest {
            (fewest, best, idle) = (through, order.clone(), 0);
        } else {
            idle += 1;
        }
        now = Tried { at: places(&order), order, through };
    }
    best
}

/// The first and the last layer that `members` are in.
fn layers_of(v: &Verts, members: &[usize]) -> (usize, usize) {
    let l0 = members.iter().map(|&u| v.layer[u]).min().expect("not empty");
    let l1 = members.iter().map(|&u| v.layer[u]).max().expect("not empty");
    (l0, l1)
}

/// Step 4, cross positions, in bands, of what is right inside `within`. Each group is one band across every layer, so
/// its box can only hold its own nodes; the nodes in no group fill the bands
/// between. Bands are ordered by the mean rank of their nodes.
fn bands(g: &Graph, all: &Verts, within: Option<usize>, sorted: &mut Sorted, sides: Sides, axes: Axes) -> Vec<Band> {
    let v = &all.level(within, Steps::Inside);
    let mut blocks: Vec<Block> = vec![];
    let mut block_of = vec![0usize; v.len()];
    for &u in &v.here {
        let own = match (v.group[u], v.what[u]) {
            (Some(gr), _) => blocks.iter().position(|b| b.group == Some(gr)),
            (None, Use::NoteOn(node)) => Some(block_of[node]),
            (None, Use::Node | Use::Label | Use::Pass) => None,
        };
        block_of[u] = if let Some(k) = own {
            blocks[k].members.push(u);
            k
        } else {
            blocks.push(Block { key: 0.0, group: v.group[u], members: vec![u] });
            blocks.len() - 1
        };
    }
    for b in &mut blocks {
        // A note is left out: its node would count twice, and could pull its group past another.
        let ranks: Vec<f64> = b.members.iter().filter(|&&u| !matches!(v.what[u], Use::NoteOn(_))).map(|&u| sorted.rank[u]).collect();
        b.key = ranks.iter().sum::<f64>() / ranks.len() as f64;
    }
    // A node in no group goes beside the bands it is joined to: its key is the
    // mean of its neighbours' keys (twice, for chains of such nodes).
    for _ in 0..2 {
        let key_of: Vec<f64> = block_of.iter().map(|&k| blocks[k].key).collect();
        for b in blocks.iter_mut().filter(|b| b.group.is_none()) {
            let nb = &v.nbrs[b.members[0]];
            if !nb.is_empty() {
                b.key = nb.iter().map(|&o| key_of[o]).sum::<f64>() / nb.len() as f64;
            }
        }
    }
    // An edge out of a group keeps to one side of the groups in it too, so what is outside
    // has a place in the order as well, on the side of the group that it is on.
    let outside = within.filter(|_| sides == Sides::Kept).map(|gr| {
        let own = sorted.bands[v.here[0]][..=v.nest.outward(v.nest.outer[gr]).count()].to_vec();
        let ends = [blocks.len(), blocks.len() + 1];
        blocks.extend([f64::NEG_INFINITY, f64::INFINITY].map(|key| Block { key, group: None, members: vec![] }));
        for u in (0..v.len()).filter(|&u| !v.nest.holds(gr, all.group[u])) {
            block_of[u] = ends[usize::from(sorted.bands[u] > own)];
        }
        ends
    });
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by(|&x, &y| blocks[x].key.total_cmp(&blocks[y].key)); // stable: ties keep input order
    if sides == Sides::Kept {
        let around = Around::new(all, v, &sorted.rows, &block_of, &blocks, outside);
        order = around_groups(&around, order);
        // What went over to the other side of a group was ordered for the side it left.
        let band_of = around.band_of(&order);
        for &u in &v.here {
            sorted.bands[u].push(band_of[u]);
        }
        for row in &mut sorted.rows {
            row.sort_by(|&a, &b| sorted.bands[a].cmp(&sorted.bands[b]));
        }
        sorted.rank = sweep(all, &mut sorted.rows, &sorted.bands, &mut sorted.work);
    }
    let mut blocks: Vec<Option<Block>> = blocks.into_iter().map(Some).collect();
    let is_inside = |k: &usize| outside.is_none_or(|o| !o.contains(k));
    let blocks = order.into_iter().filter(is_inside).map(|k| blocks[k].take().expect("each block is in the order once"));
    let mut bands: Vec<Band> = vec![];
    for b in blocks {
        match bands.last_mut() {
            Some(last) if last.group.is_none() && b.group.is_none() => last.members.extend(b.members),
            _ => {
                let title = b.group.filter(|_| axes.down()).map_or(0.0, |gr| title_width(title_of(&g.groups[gr])));
                bands.push(Band { group: b.group, members: b.members, title, inner: vec![] });
            }
        }
    }
    for band in &mut bands {
        if let Some(gr) = band.group.filter(|&gr| v.nest.inside(gr).next().is_some()) {
            band.inner = self::bands(g, all, Some(gr), sorted, sides, axes);
        }
    }
    bands
}

/// Where everything goes across the arrows, and whether it all came to rest. What is in a
/// group with groups in it is first placed on its own, and moves as one with that. Then what
/// is in it slides toward what it is joined to outside, and what is around it closes up.
fn place(v: &Verts, rows: &[Vec<usize>], bands: &[Band], title_room: f64, cross: &mut [f64]) -> bool {
    let mut rests = place_level(v, rows, None, bands, title_room, cross);
    if bands.iter().all(|b| b.inner.is_empty()) {
        return rests;
    }
    let mut work = MOST_PULLED;
    for _ in 0..CLOSING_ROUNDS {
        let before = cross.to_vec();
        rests = close_up(v, rows, None, bands, title_room, cross);
        pull_together(v, bands, title_room, &mut work, cross);
        if work == 0 || cross.iter().zip(&before).all(|(a, b)| (a - b).abs() < 0.01) {
            break;
        }
    }
    straighten(v, bands, title_room, cross);
    centre_inside(v, bands, bands, title_room, cross);
    rests
}

/// What moves as one across the arrows, outside all groups: a group with all in it, or one
/// vertex with its note. It keeps clear of the others it shares a layer with.
struct Part {
    members: Vec<usize>,
    lo: f64,
    hi: f64,
    layers: (usize, usize),
}

fn parts_of(v: &Verts, bands: &[Band], title_room: f64, cross: &[f64]) -> Vec<Part> {
    let mut parts = vec![];
    for band in bands {
        if band.group.is_some() {
            let (lo, hi) = box_across(v, cross, band, title_room);
            parts.push(Part { members: band.members.clone(), lo, hi, layers: layers_of(v, &band.members) });
            continue;
        }
        for &u in band.members.iter().filter(|&&u| !matches!(v.what[u], Use::NoteOn(_))) {
            let members: Vec<usize> = [u].into_iter().chain(v.notes().filter(|n| n.1 == u).map(|n| n.0)).collect();
            let (lo, hi) = nodes_across(v, cross, &members);
            parts.push(Part { members, lo, hi, layers: (v.layer[u], v.layer[u]) });
        }
    }
    parts
}

/// How many parts, and pairs of them side by side, all the moves that pull parts together may
/// look at, so that a large picture is not slow. Each move shortens the edges by itself, so it
/// can stop after any.
const MOST_PULLED: usize = 2_000_000;

/// Slides move one thing at a time, and stop where a node between two groups is held by both:
/// each alone would only make another edge longer. Here any number of parts move as one,
/// for as long as some of them can go one way and shorten the edges in all, and there is `work` left.
fn pull_together(v: &Verts, bands: &[Band], title_room: f64, work: &mut usize, cross: &mut [f64]) {
    let mut parts = parts_of(v, bands, title_room, cross);
    let mut part_of = vec![0; v.len()];
    for (k, part) in parts.iter().enumerate() {
        for &u in &part.members {
            part_of[u] = k;
        }
    }
    let joined: Vec<(usize, usize)> = v.segs.iter().copied().filter(|&(a, b)| part_of[a] != part_of[b]).collect();
    // The parts next to each other in each layer, in order: no other two can be in each other's way.
    // Moves keep the order.
    let mut next: Vec<(usize, usize)> = vec![];
    for layer in 0..=parts.iter().map(|p| p.layers.1).max().unwrap_or(0) {
        let mut row: Vec<usize> = (0..parts.len()).filter(|&k| parts[k].layers.0 <= layer && layer <= parts[k].layers.1).collect();
        row.sort_by(|&a, &b| parts[a].lo.total_cmp(&parts[b].lo));
        next.extend(row.windows(2).map(|w| (w[0], w[1])));
    }
    next.sort_unstable();
    next.dedup();
    // Each move ends with an edge level or two parts side by side, so a few for each part do.
    for _ in 0..4 * parts.len() {
        if *work == 0 {
            break;
        }
        *work = work.saturating_sub(parts.len() + next.len());
        let moves = [-1.0, 1.0].into_iter().find_map(|way| {
            // How far each edge's second end is ahead of its first, and what each part has right ahead of it.
            let ahead = |&(a, b): &(usize, usize)| (cross[b] + v.size[b].1 / 2.0 - cross[a] - v.size[a].1 / 2.0) * way;
            // Each part, the one right ahead of it, and the room between them.
            let rooms: Vec<(usize, usize, f64)> = next
                .iter()
                .map(|&(a, b)| {
                    let room = (parts[b].lo - parts[a].hi - GAP_CROSS).max(0.0);
                    if way > 0.0 { (a, b, room) } else { (b, a, room) }
                })
                .collect();
            let mut net = Net::new(parts.len());
            for e in &joined {
                let (a, b, d) = (part_of[e.0], part_of[e.1], ahead(e));
                if d > LEVEL {
                    net.pulled(a, b);
                } else if d < -LEVEL {
                    net.pulled(b, a);
                } else {
                    net.level(a, b);
                }
            }
            for &(a, b, _) in rooms.iter().filter(|(_, _, room)| *room < LEVEL) {
                net.pushes(a, b);
            }
            let goes = net.best()?;
            let to_level = joined.iter().filter(|e| goes[part_of[e.0]] != goes[part_of[e.1]]).filter_map(|e| {
                let d = if goes[part_of[e.0]] { ahead(e) } else { -ahead(e) };
                (d > LEVEL).then_some(d)
            });
            let to_next = rooms.iter().filter(|(a, b, _)| goes[*a] && !goes[*b]).map(|(_, _, room)| *room);
            let far = to_level.chain(to_next).fold(f64::INFINITY, f64::min);
            Some((goes, far * way))
        });
        let Some((goes, shift)) = moves else { break };
        for (part, _) in parts.iter_mut().zip(&goes).filter(|(_, goes)| **goes) {
            part.lo += shift;
            part.hi += shift;
            for &u in &part.members {
                cross[u] += shift;
            }
        }
    }
}

/// Which parts to move one way so that the edges get the most shorter for each step: the
/// smallest cut of a network, where what is on the source's side moves.
struct Net {
    /// How many more edges pull each part this way than hold it back: what the source sends it,
    /// or if less than none, what it sends the sink.
    pull: Vec<i64>,
    arcs: Vec<Arc>,
    /// The arcs out of each part.
    out: Vec<Vec<usize>>,
}

/// What still fits from one part to another. The arc after an even one, and before an odd one,
/// is the way back.
struct Arc {
    to: usize,
    left: i64,
}

impl Net {
    fn new(parts: usize) -> Net {
        Net { pull: vec![0; parts], arcs: vec![], out: vec![vec![]; parts] }
    }

    fn add(&mut self, from: usize, to: usize, there: i64, back: i64) {
        for (a, b, left) in [(from, to, there), (to, from, back)] {
            self.out[a].push(self.arcs.len());
            self.arcs.push(Arc { to: b, left });
        }
    }

    /// An edge that gets shorter when `a` moves without `b`, and longer when `b` does without `a`.
    fn pulled(&mut self, a: usize, b: usize) {
        self.pull[a] += 1;
        self.pull[b] -= 1;
    }

    /// An edge that gets longer when only one of its ends moves.
    fn level(&mut self, a: usize, b: usize) {
        self.add(a, b, 1, 1);
    }

    /// `a` cannot move without `b`.
    fn pushes(&mut self, a: usize, b: usize) {
        self.add(a, b, i64::MAX / 4, 0);
    }

    /// The fewest parts that shorten the edges the most; None where no parts shorten them.
    fn best(mut self) -> Option<Vec<bool>> {
        loop {
            // Each round sends one edge more from each part the source still sends some, over
            // parts no other went by in this round. The last one finds no way for any.
            let mut goes = vec![false; self.pull.len()];
            let mut sent = false;
            for start in 0..goes.len() {
                if self.pull[start] > 0 && !goes[start] {
                    sent |= self.send(start, &mut goes);
                }
            }
            if !sent {
                // What the source still reaches is cut off from the sink.
                return goes.contains(&true).then_some(goes);
            }
        }
    }

    /// Sends one edge from `start` to a part that sends the sink some, by way of parts not `seen`,
    /// if there is a way.
    fn send(&mut self, start: usize, seen: &mut [bool]) -> bool {
        seen[start] = true;
        // The way so far: the arcs, and how many of the arcs out of each part on it were tried.
        let (mut way, mut tried): (Vec<usize>, Vec<usize>) = (vec![], vec![0]);
        let mut at = start;
        while let Some(arc) = tried.last_mut() {
            if self.pull[at] < 0 {
                self.pull[at] += 1;
                self.pull[start] -= 1;
                for arc in way {
                    self.arcs[arc].left -= 1;
                    self.arcs[arc ^ 1].left += 1;
                }
                return true;
            }
            if let Some(&over) = self.out[at].get(*arc) {
                *arc += 1;
                let Arc { to, left } = self.arcs[over];
                if left > 0 && !seen[to] {
                    seen[to] = true;
                    way.push(over);
                    tried.push(0);
                    at = to;
                }
            } else {
                tried.pop();
                if let Some(back) = way.pop() {
                    at = self.arcs[back ^ 1].to;
                }
            }
        }
        false
    }
}

/// An edge from its earlier node to its later one, by way of its points.
struct Way {
    from: usize,
    points: Vec<usize>,
    to: usize,
}

/// All edges, from the steps they take.
fn ways(v: &Verts) -> Vec<Way> {
    let mut ways = vec![];
    for from in 0..v.real {
        for &next in &v.outs[from] {
            let (mut points, mut to) = (vec![], next);
            while v.what[to] != Use::Node {
                points.push(to);
                to = v.outs[to][0];
            }
            ways.push(Way { from, points, to });
        }
    }
    ways
}

/// Closing up spreads a bend evenly over a chain of edges, where a person would bend one of
/// them. So what one edge comes into and one goes out of, both the same way across the arrows,
/// goes level with an end of theirs: the edges are as long in all, and one less is bent. A fan
/// keeps its balance, for more than one edge comes into it or goes out.
fn straighten(v: &Verts, bands: &[Band], title_room: f64, cross: &mut [f64]) {
    let ways = ways(v);
    let stiff = stiff_groups(bands);
    // Each time around at least one more edge is level, and what is level moves as one.
    for _ in 0..ways.len() {
        let mut moved = false;
        for u in 0..v.real {
            let link = level_with(v, &ways, &stiff, cross, u);
            let mut ins = ways.iter().filter(|w| link[w.to] && !link[w.from]);
            let mut outs = ways.iter().filter(|w| link[w.from] && !link[w.to]);
            let (Some(into), None, Some(out), None) = (ins.next(), ins.next(), outs.next(), outs.next()) else { continue };
            let rise = |w: &Way| cross[w.to] + v.size[w.to].1 / 2.0 - cross[w.from] - v.size[w.from].1 / 2.0;
            let (before, after) = (rise(into), rise(out));
            if before.abs() < LEVEL || after.abs() < LEVEL || (before < 0.0) != (after < 0.0) {
                continue;
            }
            // The points of the edge that goes level go with it. Those of the other are evenly between
            // its ends, or where that has no room stay where they are, which is between them too.
            let ways = [(after, vec![into, out]), (after, vec![out]), (-before, vec![into, out]), (-before, vec![into])];
            let level = ways.into_iter().find_map(|(shift, even)| {
                let mut next: Vec<f64> = cross.iter().zip(&link).map(|(c, &goes)| if goes { c + shift } else { *c }).collect();
                for w in even {
                    spread(v, w, &mut next);
                }
                fits(v, bands, title_room, cross, &next).then_some(next)
            });
            if let Some(next) = level {
                cross.copy_from_slice(&next);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

/// Where the points of an edge out of a group go when what it is joined to there moves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Outside {
    Even,
    Along,
}

/// What is in a group follows the edges out of that to one side, though they may bend all the
/// same. Then it goes back over the middle of what it is joined to inside, as a person would put
/// it, from the innermost bands out. What a level edge out of the group holds stays.
fn centre_inside(v: &Verts, all: &[Band], bands: &[Band], title_room: f64, cross: &mut [f64]) {
    for band in bands.iter().filter(|b| b.group.is_some()) {
        centre_inside(v, all, &band.inner, title_room, cross);
        let ways = ways(v);
        let nodes = |members: &[usize]| members.iter().copied().filter(|&u| u < v.real).collect::<Vec<usize>>();
        // Its groups, each as one, and its own nodes, one by one.
        let groups: Vec<&Band> = band.inner.iter().filter(|b| b.group.is_some()).collect();
        let alone = nodes(&band.members).into_iter().filter(|u| !groups.iter().any(|b| b.members.contains(u)));
        let parts = groups.iter().map(|b| nodes(&b.members)).chain(alone.map(|u| vec![u]));
        for part in parts {
            let centre = |cross: &[f64], u: usize| cross[u] + v.size[u].1 / 2.0;
            // Its edges, each from its end in the part to the other one.
            let own: Vec<(usize, usize)> = ways
                .iter()
                .filter_map(|w| match (part.contains(&w.from), part.contains(&w.to)) {
                    (true, false) => Some((w.from, w.to)),
                    (false, true) => Some((w.to, w.from)),
                    _ => None,
                })
                .collect();
            let rise = |&(u, o): &(usize, usize)| centre(cross, o) - centre(cross, u);
            let pulls: Vec<f64> = own.iter().filter(|(_, o)| band.members.contains(o)).map(rise).collect();
            // Near level is a step that is seen, but no reason to make a bend of it.
            let leaves_level = own.iter().any(|e| !band.members.contains(&e.1) && rise(e).abs() < GAP_CROSS / 2.0);
            if pulls.is_empty() || pulls.len() == own.len() || leaves_level {
                continue;
            }
            let shift = pulls.iter().sum::<f64>() / pulls.len() as f64;
            // An edge out bends all the same: evenly, or past the group where that has no room.
            let moved = [Outside::Even, Outside::Along].into_iter().find_map(|outside| {
                let mut next = cross.to_vec();
                for u in 0..v.len() {
                    let goes = match v.what[u] {
                        Use::Node => part.contains(&u),
                        Use::NoteOn(node) => part.contains(&node),
                        Use::Label | Use::Pass => false,
                    };
                    if goes {
                        next[u] += shift;
                    }
                }
                for w in &ways {
                    let own = [w.from, w.to].map(|u| part.contains(&u));
                    let inside = [w.from, w.to].iter().all(|u| band.members.contains(u));
                    if own == [true, true] || (own != [false, false] && !inside && outside == Outside::Along) {
                        for &p in &w.points {
                            next[p] += shift;
                        }
                    } else if own != [false, false] {
                        spread(v, w, &mut next);
                    }
                }
                fits(v, all, title_room, cross, &next).then_some(next)
            });
            if let Some(next) = moved {
                cross.copy_from_slice(&next);
            }
        }
    }
}

/// Puts the points of an edge evenly between its ends.
fn spread(v: &Verts, w: &Way, cross: &mut [f64]) {
    let centre = |u: usize| cross[u] + v.size[u].1 / 2.0;
    let (start, end) = (centre(w.from), centre(w.to));
    for (k, &p) in w.points.iter().enumerate() {
        cross[p] = start + (end - start) * (k + 1) as f64 / (w.points.len() + 1) as f64 - v.size[p].1 / 2.0;
    }
}

/// The groups with no groups in them: what is in one moves as one.
fn stiff_groups(bands: &[Band]) -> Vec<&[usize]> {
    let of = |b: &'_ Band| b.group.is_some() && b.inner.is_empty();
    let own = bands.iter().filter(|b| of(b)).map(|b| b.members.as_slice());
    own.chain(bands.iter().flat_map(|b| stiff_groups(&b.inner))).collect()
}

/// Whether each vertex moves with node `u`: with it go the nodes that level edges join to it,
/// those in one stiff group with any of them, the points between them, and their notes.
fn level_with(v: &Verts, ways: &[Way], stiff: &[&[usize]], cross: &[f64], u: usize) -> Vec<bool> {
    let centre = |u: usize| cross[u] + v.size[u].1 / 2.0;
    let mut goes = vec![false; v.len()];
    goes[u] = true;
    loop {
        let mut more: Vec<usize> = vec![];
        for w in ways.iter().filter(|w| goes[w.from] != goes[w.to] && (centre(w.from) - centre(w.to)).abs() < LEVEL) {
            more.extend([w.from, w.to]);
        }
        for group in stiff.iter().filter(|group| group.iter().any(|&u| goes[u]) && !group.iter().all(|&u| goes[u])) {
            more.extend(*group);
        }
        if more.is_empty() {
            break;
        }
        for u in more {
            goes[u] = true;
        }
    }
    for w in ways {
        let both = goes[w.from] && goes[w.to];
        for &p in &w.points {
            goes[p] = both;
        }
    }
    for (note, node) in v.notes() {
        goes[note] = goes[node];
    }
    goes
}

/// Something in a layer or more that nothing else may be in the way of, before and after a move.
struct Kept {
    was: (f64, f64),
    now: (f64, f64),
    layers: (usize, usize),
}

/// Whether all has its room after a move from `was` to `now`, on the side of all else that it was on.
fn fits(v: &Verts, bands: &[Band], title_room: f64, was: &[f64], now: &[f64]) -> bool {
    let across = |cross: &[f64], u: usize| (cross[u], cross[u] + v.size[u].1);
    let alone = |u: usize| Kept { was: across(was, u), now: across(now, u), layers: (v.layer[u], v.layer[u]) };
    let mut kept = vec![];
    for band in bands {
        if band.group.is_some() {
            let across = |cross: &[f64]| box_across(v, cross, band, title_room);
            kept.push(Kept { was: across(was), now: across(now), layers: layers_of(v, &band.members) });
        } else {
            kept.extend(band.members.iter().map(|&u| alone(u)));
        }
    }
    let apart = |a: &Kept, b: &Kept| {
        let (a, b) = if a.was.0 <= b.was.0 { (a, b) } else { (b, a) };
        let beside = a.layers.0 <= b.layers.1 && b.layers.0 <= a.layers.1;
        !beside || b.now.0 - a.now.1 >= (b.was.0 - a.was.1).min(GAP_CROSS) - LEVEL
    };
    let all_apart = |kept: &[Kept]| kept.iter().enumerate().all(|(i, a)| kept[i + 1..].iter().all(|b| apart(a, b)));
    let inside = |b: &Band| {
        if b.inner.is_empty() {
            b.group.is_none() || all_apart(&b.members.iter().map(|&u| alone(u)).collect::<Vec<Kept>>())
        } else {
            fits(v, &b.inner, title_room, was, now)
        }
    };
    all_apart(&kept) && bands.iter().all(inside)
}

/// The rows, with only what is in `within`.
fn rows_in(v: &Verts, rows: &[Vec<usize>], within: Option<usize>) -> Vec<Vec<usize>> {
    let is_here = |u: usize| within.is_none_or(|gr| v.nest.holds(gr, v.group[u]));
    rows.iter().map(|row| row.iter().copied().filter(|&u| is_here(u)).collect()).collect()
}

/// `place` for the bands of one level, after those inside them, as if there were nothing else.
fn place_level(v: &Verts, rows: &[Vec<usize>], within: Option<usize>, bands: &[Band], title_room: f64, cross: &mut [f64]) -> bool {
    let mut rests = true;
    for band in bands.iter().filter(|b| !b.inner.is_empty()) {
        rests &= place_level(v, rows, band.group, &band.inner, title_room, cross);
    }
    let level = v.level(within, Steps::Inside);
    let rows = rows_in(v, rows, within);
    first_fit(&level, &rows, bands, title_room, cross);
    slide(&level, &rows, bands, title_room, Slides::Free, cross) && rests
}

/// Slides that shorten the edges, those out of each group too, from the innermost bands
/// out: what is in a group stays within what it holds now, clear of all outside.
fn close_up(v: &Verts, rows: &[Vec<usize>], within: Option<usize>, bands: &[Band], title_room: f64, cross: &mut [f64]) -> bool {
    let mut rests = true;
    for band in bands.iter().filter(|b| !b.inner.is_empty()) {
        let was = box_across(v, cross, band, title_room);
        let before = cross.to_vec();
        rests &= close_up(v, rows, band.group, &band.inner, title_room, cross);
        // A wide title goes with the middle of what is under it, and may stick out now.
        let now = box_across(v, cross, band, title_room);
        if now.0 < was.0 - 0.01 || was.1 + 0.01 < now.1 {
            cross.copy_from_slice(&before);
        }
    }
    let (lo, hi) = if within.is_some() { held_across(v, cross, bands, title_room) } else { (f64::NEG_INFINITY, f64::INFINITY) };
    let level = v.level(within, Steps::OutToo);
    slide(&level, &rows_in(v, rows, within), bands, title_room, Slides::Shortening { lo, hi }, cross) && rests
}

/// Which slides there are.
#[derive(Clone, Copy)]
enum Slides {
    /// Toward what each is joined to, and where that finds no rest, only those that shorten the edges.
    Free,
    /// Only those that shorten the edges, and between these two.
    Shortening { lo: f64, hi: f64 },
}

/// First positions, band after band: each vertex at the mean of the neighbours
/// already placed, or as near as its row allows.
fn first_fit(v: &Verts, rows: &[Vec<usize>], bands: &[Band], title_room: f64, cross: &mut [f64]) {
    let mut band_of = vec![0usize; v.len()];
    for (k, b) in bands.iter().enumerate() {
        for &u in &b.members {
            band_of[u] = k;
        }
    }
    let mut placed = vec![false; v.len()];
    let mut cursor = 0.0f64;
    for (k, band) in bands.iter().enumerate() {
        let lo = cursor + if band.group.is_some() { GROUP_PAD + title_room } else { 0.0 };
        let stiff = !band.inner.is_empty();
        for &u in band.members.iter().filter(|_| stiff) {
            placed[u] = true;
        }
        for row in rows.iter().filter(|_| !stiff) {
            let mut end = f64::NEG_INFINITY;
            for &u in row.iter().filter(|&&u| band_of[u] == k) {
                let nb: Vec<f64> = v.nbrs[u].iter().filter(|&&o| placed[o]).map(|&o| cross[o] + v.size[o].1 / 2.0).collect();
                let want = (!nb.is_empty()).then(|| nb.iter().sum::<f64>() / nb.len() as f64 - v.size[u].1 / 2.0);
                let min = if end.is_finite() { end + GAP_CROSS } else { lo };
                cross[u] = want.map_or(min, |w| w.max(min));
                end = cross[u] + v.size[u].1;
                placed[u] = true;
            }
        }
        // A title wider than its nodes reaches out on both sides of them.
        let (left, right) = reach(v, cross, band, title_room);
        let shift = if stiff { lo - left } else { (lo - left).max(0.0) };
        for &u in &band.members {
            cross[u] += shift;
        }
        cursor = right + shift + if band.group.is_some() { GROUP_PAD } else { 0.0 } + GAP_CROSS;
    }
}

/// Where a node's centre wants to be, across the arrows: on each side, the
/// middle of what it is joined to there, and the two sides weighed by how many
/// edges each has. So a node with a fan of three sits over the middle one, as a
/// person would draw it, whatever the widths around it; with a fan of two, over
/// the mean of the two. None for a node joined to nothing.
fn toward(v: &Verts, cross: &[f64], u: usize) -> Option<f64> {
    let centres = |nb: &[usize]| -> Vec<f64> {
        let mut c: Vec<f64> = nb.iter().map(|&o| cross[o] + v.size[o].1 / 2.0).collect();
        c.sort_by(f64::total_cmp);
        c
    };
    let (sum, n) = [centres(&v.ins[u]), centres(&v.outs[u])].iter().filter(|c| !c.is_empty()).fold((0.0, 0), |(sum, n), c| {
        let k = c.len();
        let mid = if k.is_multiple_of(2) { f64::midpoint(c[k / 2 - 1], c[k / 2]) } else { c[k / 2] };
        (sum + mid * k as f64, n + k)
    });
    (n > 0).then(|| sum / n as f64)
}

/// A group's box across the arrows, and the layers it spans.
#[derive(Clone, Copy)]
struct Span {
    lo: f64,
    hi: f64,
    l0: usize,
    l1: usize,
}

impl Span {
    fn holds(&self, l: usize) -> bool {
        (self.l0..=self.l1).contains(&l)
    }
}

/// A group's band while it slides.
struct Held<'a> {
    band: &'a Band,
    l0: usize,
    l1: usize,
    /// Its edges to the outside, (inside, outside), in the order of `segs`.
    out: Vec<(usize, usize)>,
}

impl Held<'_> {
    fn span(&self, v: &Verts, cross: &[f64], title_room: f64) -> Span {
        let (lo, hi) = box_across(v, cross, self.band, title_room);
        Span { lo, hi, l0: self.l0, l1: self.l1 }
    }
}

/// How long some edges are, across the arrows.
#[derive(Clone, Copy)]
struct Length {
    sum: f64,
    /// The sum of the squares: of two placements with the same sum, the one with
    /// less spreads the length evenly.
    squares: f64,
}

impl Length {
    fn shorter_than(self, o: Length) -> bool {
        self.sum < o.sum - 1e-6 || (self.sum <= o.sum + 1e-6 && self.squares < o.squares - 1e-6)
    }
}

/// The length of the edges between `moved` and everything else, once `moved` has
/// slid by `shift`. A slide leaves every other edge as long as it was.
fn length_after(v: &Verts, cross: &[f64], moved: &[usize], shift: f64) -> Length {
    let mut length = Length { sum: 0.0, squares: 0.0 };
    for &u in moved {
        for &o in v.nbrs[u].iter().filter(|o| !moved.contains(o)) {
            let d = (cross[u] + v.size[u].1 / 2.0 + shift - cross[o] - v.size[o].1 / 2.0).abs();
            length.sum += d;
            length.squares += d * d;
        }
    }
    length
}

/// Whether sliding `moved` by `shift` shortens the edges.
fn shortens(v: &Verts, cross: &[f64], moved: &[usize], shift: f64) -> bool {
    length_after(v, cross, moved, shift).shorter_than(length_after(v, cross, moved, 0.0))
}

/// A placement `slide` passed, and how long all its edges are.
struct Shortest {
    length: f64,
    cross: Vec<f64>,
}

/// Then each node in no group slides toward the mean of its neighbours, kept
/// in its order within the layer and out of the boxes of the groups that
/// reach its layer: a group only blocks the layers it spans. And each group
/// slides whole toward what it is joined to, kept clear of what shares its
/// layers, so the layout closes up. Whether that came to rest before the rounds
/// ran out.
fn slide(v: &Verts, rows: &[Vec<usize>], bands: &[Band], title_room: f64, slides: Slides, cross: &mut [f64]) -> bool {
    // What is in no band here is outside, and stays.
    let mut band_of = vec![usize::MAX; v.len()];
    for (k, b) in bands.iter().enumerate() {
        for &u in &b.members {
            band_of[u] = k;
        }
    }
    let held: Vec<Held> = bands
        .iter()
        .enumerate()
        .filter(|(_, b)| b.group.is_some())
        .map(|(k, b)| {
            let out = v
                .segs
                .iter()
                .filter_map(|&(a, b)| match (band_of[a] == k, band_of[b] == k) {
                    (true, false) => Some((a, b)),
                    (false, true) => Some((b, a)),
                    _ => None,
                })
                .collect();
            let (l0, l1) = layers_of(v, &b.members);
            Held { band: b, l0, l1, out }
        })
        .collect();
    let size = &v.size;
    // Each pass halves the slack roughly; stop when nothing moves any more. Some
    // graphs have no such place: a node follows the middle of what it is joined
    // to, which need not follow it back, so nodes jammed in a row can push what
    // leads them on, at the same speed for good, and stretch the picture. Those go
    // back to the shortest placement they passed (the first, of nearly equal ones)
    // and on from there by slides that shorten the edges, which cannot go on for good.
    let total = |cross: &[f64]| v.segs.iter().map(|&(a, b)| (cross[a] + size[a].1 / 2.0 - cross[b] - size[b].1 / 2.0).abs()).sum::<f64>();
    let mut shortest = Shortest { length: total(cross), cross: cross.to_vec() };
    let (first, (floor, ceiling)) = match slides {
        Slides::Free => (0, (f64::NEG_INFINITY, f64::INFINITY)),
        Slides::Shortening { lo, hi } => (FREE_ROUNDS, (lo, hi)),
    };
    for round in first..MAX_ROUNDS {
        let free = round < FREE_ROUNDS;
        if free {
            let length = total(cross);
            if length < shortest.length - 0.5 {
                shortest = Shortest { length, cross: cross.to_vec() };
            }
        } else if round == FREE_ROUNDS {
            cross.copy_from_slice(&shortest.cross);
        }
        let spans: Vec<Span> = held.iter().map(|h| h.span(v, cross, title_room)).collect();
        let mut moved = 0.0f64;
        let order: Vec<usize> = if round % 2 == 0 { (0..v.count).collect() } else { (0..v.count).rev().collect() };
        for l in order {
            let mut row = rows[l].clone();
            row.sort_by(|a, b| cross[*a].total_cmp(&cross[*b]));
            for j in 0..row.len() {
                let u = row[j];
                if v.group[u].is_some() {
                    continue;
                }
                // A note keeps to its node, which is before it in the row.
                let want = if let Use::NoteOn(node) = v.what[u] {
                    cross[node] + size[node].1 + GAP_CROSS
                } else {
                    let Some(c) = toward(v, cross, u) else { continue };
                    c - size[u].1 / 2.0
                };
                let mut lower = if j > 0 { cross[row[j - 1]] + size[row[j - 1]].1 + GAP_CROSS } else { floor };
                let mut upper = if j + 1 < row.len() { cross[row[j + 1]] - GAP_CROSS - size[u].1 } else { ceiling - size[u].1 };
                for s in spans.iter().filter(|s| s.holds(l)) {
                    if cross[u] >= s.hi {
                        lower = lower.max(s.hi + GAP_CROSS);
                    } else {
                        upper = upper.min(s.lo - GAP_CROSS - size[u].1);
                    }
                }
                if lower <= upper {
                    let to = want.clamp(lower, upper);
                    // A note has no edges: it only follows its node, which itself comes to rest.
                    let follows = matches!(v.what[u], Use::NoteOn(_));
                    if !free && !follows && !shortens(v, cross, &[u], to - cross[u]) {
                        continue;
                    }
                    moved = moved.max((to - cross[u]).abs());
                    cross[u] = to;
                }
            }
            // Nodes jammed against each other move as one block, to the mean of
            // where each wants to be: one alone cannot move off the one it rests
            // on, so a fan of edges would stay lopsided.
            let mut j = 0;
            while j < row.len() {
                let mut k = j;
                while k + 1 < row.len()
                    && v.group[row[k]].is_none()
                    && v.group[row[k + 1]].is_none()
                    && cross[row[k + 1]] - cross[row[k]] - size[row[k]].1 <= GAP_CROSS + 0.01
                {
                    k += 1;
                }
                if k > j {
                    let block = &row[j..=k];
                    let pulls: Vec<f64> =
                        block.iter().filter_map(|&u| toward(v, cross, u).map(|c| c - size[u].1 / 2.0 - cross[u])).collect();
                    if !pulls.is_empty() {
                        let want = median(pulls);
                        let mut least =
                            if j > 0 { cross[row[j - 1]] + size[row[j - 1]].1 + GAP_CROSS - cross[row[j]] } else { floor - cross[row[j]] };
                        let mut most = if k + 1 < row.len() {
                            cross[row[k + 1]] - GAP_CROSS - size[row[k]].1 - cross[row[k]]
                        } else {
                            ceiling - size[row[k]].1 - cross[row[k]]
                        };
                        for s in spans.iter().filter(|s| s.holds(l)) {
                            for &u in block {
                                if cross[u] >= s.hi {
                                    least = least.max(s.hi + GAP_CROSS - cross[u]);
                                } else {
                                    most = most.min(s.lo - GAP_CROSS - size[u].1 - cross[u]);
                                }
                            }
                        }
                        if least <= most {
                            let shift = want.clamp(least, most);
                            if shift.abs() > 0.01 && (free || shortens(v, cross, block, shift)) {
                                moved = moved.max(shift.abs());
                                for &u in block {
                                    cross[u] += shift;
                                }
                            }
                        }
                    }
                }
                j = k + 1;
            }
        }
        for (k, h) in held.iter().enumerate() {
            // The shift that brings the group's edges to the outside straightest, on average.
            let Span { lo, hi, l0, l1 } = h.span(v, cross, title_room);
            // What rests against the box goes where the group goes: no slide brings it nearer.
            let rests = |o: usize| {
                let (a, b) = (cross[o], cross[o] + size[o].1);
                (l0..=l1).contains(&v.layer[o]) && a <= hi + GAP_CROSS + 0.01 && lo - GAP_CROSS - 0.01 <= b
            };
            let pulls: Vec<f64> = h
                .out
                .iter()
                .filter(|&&(_, other)| !rests(other))
                .map(|&(inside, other)| cross[other] + size[other].1 / 2.0 - cross[inside] - size[inside].1 / 2.0)
                .collect();
            if pulls.is_empty() {
                continue;
            }
            let want = pulls.iter().sum::<f64>() / pulls.len() as f64;
            let (mut least, mut most) = (floor - lo, ceiling - hi);
            // What shares its layers stays on its side: nodes in no group, and other groups' boxes.
            let mut keep_clear =
                |a: f64, b: f64| if b <= lo + 0.01 { least = least.max(b + GAP_CROSS - lo) } else { most = most.min(a - GAP_CROSS - hi) };
            for &u in rows[l0..=l1].iter().flatten().filter(|&&u| v.group[u].is_none()) {
                keep_clear(cross[u], cross[u] + size[u].1);
            }
            for (j, o) in held.iter().enumerate() {
                let s = o.span(v, cross, title_room);
                if j != k && s.l0 <= l1 && l0 <= s.l1 {
                    keep_clear(s.lo, s.hi);
                }
            }
            if least <= most {
                let shift = want.clamp(least, most);
                if shift.abs() > 0.01 && (free || shortens(v, cross, &h.band.members, shift)) {
                    moved = moved.max(shift.abs());
                    for &u in &h.band.members {
                        cross[u] += shift;
                    }
                }
            }
        }
        if moved < 0.001 {
            return true;
        }
    }
    false
}

/// To (x, y) boxes, waypoints included, and the groups' boxes around their
/// members, shifted so nothing is above or left of zero; and that shift along
/// the arrows.
fn boxes(g: &Graph, v: &Verts, depths: &Depths, cross: &[f64], room: &Room, axes: Axes) -> (Vec<Rect>, Vec<LaidGroup>, f64) {
    let mut rects: Vec<Rect> = (0..v.len()).map(|u| axes.rect(depths.lead(v, u), cross[u], v.size[u])).collect();
    let under = |gr: usize| v.nest.outward(v.nest.outer[gr]).map(|o| g.groups[o].tone).find(|&t| svg::paint(t).is_some());
    let all = group_boxes(g, v, depths, cross, room, axes);
    let laid = all.into_iter().enumerate().map(|(gr, rect)| LaidGroup {
        rect,
        title: title_of(&g.groups[gr]).to_string(),
        tone: g.groups[gr].tone,
        under: under(gr),
        side: sides_of(axes).0,
    });
    let mut groups: Vec<LaidGroup> = laid.collect();
    let min_x = rects.iter().map(|r| r.x).chain(groups.iter().map(|g| g.rect.x)).fold(f64::INFINITY, f64::min);
    let min_y = rects.iter().map(|r| r.y).chain(groups.iter().map(|g| g.rect.y)).fold(f64::INFINITY, f64::min);
    for r in rects.iter_mut().chain(groups.iter_mut().map(|g| &mut g.rect)) {
        r.x -= min_x;
        r.y -= min_y;
    }
    (rects, groups, if axes.down() { min_y } else { min_x })
}

/// Each layer's start and end along the arrows, where the boxes are drawn.
struct Gaps {
    lead: Vec<f64>,
    tail: Vec<f64>,
}

impl Gaps {
    fn new(d: &Depths, shift: f64) -> Gaps {
        Gaps {
            lead: d.start.iter().map(|s| s - shift).collect(),
            tail: d.start.iter().zip(&d.extent).map(|(s, e)| s + e - shift).collect(),
        }
    }
    /// The gap a main position is in: after the last layer that starts before it.
    fn of(&self, m: f64) -> usize {
        (0..self.lead.len()).rev().find(|l| self.lead[*l] <= m + 0.01).unwrap_or(0)
    }
}

/// One place on a side of a box, and the edges that meet it there: one, or
/// several that share an arrowhead.
struct Slot {
    at: f64,
    edges: Vec<usize>,
}

/// The edge ends on one side of a box: the stretch they may take, the least
/// distance between two, their slots in order, and whether those are centred
/// and stay put.
struct Side {
    lo: f64,
    hi: f64,
    gap: f64,
    slots: Vec<Slot>,
    pinned: bool,
}

/// Which of a node's sides along the arrows: the one edges arrive by, or leave by.
/// `Arriving` sorts first, which the order sides are worked in depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    Arriving,
    Leaving,
}

impl End {
    const BOTH: [End; 2] = [End::Leaving, End::Arriving];
    /// Where what is about this end is in a pair for both, as in `Ends::at`.
    fn index(self) -> usize {
        match self {
            End::Leaving => 0,
            End::Arriving => 1,
        }
    }
    fn other(self) -> End {
        match self {
            End::Leaving => End::Arriving,
            End::Arriving => End::Leaving,
        }
    }
}

/// One side of one node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SideKey {
    node: usize,
    end: End,
}

/// Where a slot is: its side, and its place on it.
#[derive(Clone, Copy)]
struct SlotAt {
    side: SideKey,
    place: usize,
}

/// Where each edge meets its boxes, and which edges share a marker.
struct Ends {
    sides: BTreeMap<SideKey, Side>,
    /// Each edge's cross position at its start and at its end, in layout order.
    at: Vec<[f64; 2]>,
    /// The edge that draws what is at each end of an edge, and the line up to it:
    /// itself, or the one it shares a marker with there. As `at`.
    drawn_by: Vec<[usize; 2]>,
}

impl Ends {
    fn get(&self, i: usize, end: End) -> f64 {
        self.at[i][end.index()]
    }
    fn drawer(&self, i: usize, end: End) -> usize {
        self.drawn_by[i][end.index()]
    }
    /// Whether an edge draws that end of its own; else it joins the one that does.
    fn draws(&self, i: usize, end: End) -> bool {
        self.drawer(i, end) == i
    }
    fn slot_of(&self, lays: &[Lay], i: usize, end: End) -> SlotAt {
        let side = SideKey { node: if end == End::Leaving { lays[i].a } else { lays[i].b }, end };
        let place = self.sides[&side].slots.iter().position(|s| s.edges.contains(&i)).expect("every end has a slot");
        SlotAt { side, place }
    }
    /// Whether an end may move to `c`, along its side.
    fn may_take(&self, at: SlotAt, c: f64) -> bool {
        let side = &self.sides[&at.side];
        (!side.pinned || (c - side.slots[at.place].at).abs() < JOG) && self.fits(at, c)
    }
    /// Physical clearance, independent of the preference for centred ends.
    fn fits(&self, SlotAt { side, place: j }: SlotAt, c: f64) -> bool {
        let Side { lo, hi, gap, slots, .. } = &self.sides[&side];
        slots[j].edges.len() == 1
            && *lo - 0.01 <= c
            && c <= *hi + 0.01
            && (j == 0 || c >= slots[j - 1].at + gap)
            && (j + 1 == slots.len() || c <= slots[j + 1].at - gap)
    }
    fn take(&mut self, at: SlotAt, i: usize, c: f64) {
        self.sides.get_mut(&at.side).expect("slot").slots[at.place].at = c;
        self.at[i][at.side.end.index()] = c;
    }
}

/// Whether two edges that meet one side share a marker there: both have their
/// heads there or both their tails, in one tone, style and marker. Ends with no
/// marker do not, nor do ends with a text, which is about one edge.
fn shares(g: &Graph, lays: &[Lay], side: SideKey, e: usize, f: usize) -> bool {
    let at = lays[e].drawn_end(side);
    let (a, b) = (&g.edges[e], &g.edges[f]);
    let alike = a.tone == b.tone && a.style == b.style && marker_of(a, at) == marker_of(b, at);
    at == lays[f].drawn_end(side) && alike && marker_of(a, at).is_some() && end_text(a, at).is_none() && end_text(b, at).is_none()
}

/// The slots the edges that meet one side take there: each edge its own, but
/// for those that share a marker.
fn slots_on(g: &Graph, lays: &[Lay], side: SideKey, edges: &[usize]) -> Vec<Vec<usize>> {
    let mut slots: Vec<Vec<usize>> = vec![];
    for &e in edges {
        match slots.iter_mut().find(|s| shares(g, lays, side, e, s[0])) {
            Some(s) => s.push(e),
            None => slots.push(vec![e]),
        }
    }
    slots
}

fn edges_by_side(lays: &[Lay]) -> BTreeMap<SideKey, Vec<usize>> {
    let mut on_side: BTreeMap<SideKey, Vec<usize>> = BTreeMap::new();
    for (i, lay) in lays.iter().enumerate() {
        for side in lay.sides() {
            on_side.entry(side).or_default().push(i);
        }
    }
    on_side
}

/// Which of two ways between the same boxes is to have the middle where they part and meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Main {
    /// The edge past the steps in between.
    Direct,
    /// The steps, with the edge past them, or back over them, beside it.
    Chain,
}

/// A way past some steps of a chain, or back over them: the edge that goes past them, with what leads to
/// it and on from it through boxes that nothing else joins.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct WayPast {
    edges: Vec<usize>,
    /// Where it leaves the chain, and where it comes back.
    sides: [SideKey; 2],
}

impl WayPast {
    /// The edge by itself.
    fn edge(lays: &[Lay], i: usize) -> WayPast {
        WayPast { edges: vec![i], sides: lays[i].sides() }
    }

    /// Whether it is an answer of a choice: then the steps are the way around, and not this.
    fn is_answer(&self, lays: &[Lay]) -> bool {
        let first = &lays[self.edges[0]];
        first.forward && first.answer
    }

    /// The way that the edge is part of. One that leads back is a way by itself.
    fn through(lays: &[Lay], sides: &BTreeMap<SideKey, Vec<usize>>, i: usize) -> WayPast {
        let mut way = WayPast::edge(lays, i);
        if !lays[i].forward {
            return way;
        }
        let only = |node: usize, end: End| match sides.get(&SideKey { node, end }).map(Vec::as_slice) {
            Some(&[e]) if lays[e].forward => Some(e),
            _ => None,
        };
        let beyond = |node: usize, end: End| only(node, end.other()).and(only(node, end));
        while let Some(before) = beyond(way.sides[0].node, End::Arriving) {
            way.edges.insert(0, before);
            way.sides[0] = lays[before].sides()[0];
        }
        while let Some(after) = beyond(way.sides[1].node, End::Leaving) {
            way.edges.push(after);
            way.sides[1] = lays[after].sides()[1];
        }
        way
    }
}

/// How the main route is held to the middle of the sides of its boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hold {
    /// Where one other edge is beside it, which keeps its place.
    Loose,
    /// Where others meet in one place beside it too, or share its arrowhead, and what is beside it gives way.
    Firm,
}

/// A direct edge and a longer route between the same boxes give the
/// fork and join a common axis. Keep the `main` one in the middle on
/// both sides, and the direct one also where it goes on beside a returning edge.
fn continuations(g: &Graph, lays: &[Lay], main: Main, hold: Hold) -> Middles {
    let sides = &edges_by_side(lays);
    let mut middle = Middles::new();
    let plain = |j: &usize| g.edges[*j].marks == Marks::default() && g.edges[*j].end_labels == EndLabels::default();
    // The other edges on a side where edges meet in two places. Those that share an arrowhead are in one.
    let beside = |side: SideKey, i: usize| {
        let fits = |edges: &&Vec<usize>| {
            (hold == Hold::Firm || edges.len() == 2) && edges.iter().all(plain) && slots_on(g, lays, side, edges).len() == 2
        };
        let edges = sides.get(&side).filter(fits);
        edges.into_iter().flatten().copied().filter(move |&j| j != i)
    };
    // Look for a longer route from the fork to the join, or in reverse.
    // Only follow forward edges, so a retry never establishes a shortcut.
    // The direct answer of a choice is no shortcut, so there the steps are the way around.
    let ways: Vec<WayPast> = (0..lays.len())
        .filter(|&i| lays[i].chain.len() > 1)
        .filter(|&i| main == Main::Chain || lays[i].forward)
        .map(|i| if main == Main::Chain { WayPast::through(lays, sides, i) } else { WayPast::edge(lays, i) })
        .filter(|way| main == Main::Direct || !way.is_answer(lays))
        .collect();
    // Where several edges lead on from a side, the chain is the one on no shorter way, whichever is written first.
    let shorter: BTreeSet<usize> =
        ways.iter().filter(|way| main == Main::Chain && lays[way.edges[0]].forward).flat_map(|way| &way.edges).copied().collect();
    for way in &ways {
        // Past more than one edge, what goes by each layer has more steps, and is the chain.
        let leads = |l: &Lay| l.forward && (way.edges.len() == 1 || l.chain.len() == 1);
        let [fork, join] = way.sides;
        for (side, far, own) in [(fork, join, way.edges[0]), (join, fork, way.edges[way.edges.len() - 1])] {
            let next = |e: &Lay| if side.end == End::Leaving { e.b } else { e.a };
            let reaches = |other: usize| {
                let mut seen = BTreeSet::new();
                let mut stack = vec![next(&lays[other])];
                while let Some(node) = stack.pop() {
                    if node == far.node {
                        return true;
                    }
                    if seen.insert(node) {
                        let onward = sides.get(&SideKey { node, end: side.end }).into_iter().flatten();
                        stack.extend(onward.map(|&j| &lays[j]).filter(|l| leads(l)).map(next));
                    }
                }
                false
            };
            let chain = beside(side, own)
                .filter(|&other| leads(&lays[other]) && next(&lays[other]) != far.node && reaches(other))
                .min_by_key(|other| shorter.contains(other));
            if let Some(chain) = chain {
                middle.insert(side, InMiddle { edge: if main == Main::Direct { own } else { chain }, hold });
            }
        }
    }
    if main == Main::Chain {
        return middle;
    }
    // Whether all that an edge has beside it on a side leads back.
    let by_returns = |side: SideKey, i: usize| {
        let mut others = beside(side, i).peekable();
        others.peek().is_some() && others.all(|j| !lays[j].forward)
    };
    let steps = || lays.iter().enumerate().filter(|(_, l)| l.forward && l.chain.len() == 1);
    for (i, lay) in steps() {
        let [start, end] = lay.sides();
        for (side, far) in [(start, end), (end, start)] {
            let other = SideKey { node: far.node, end: far.end.other() };
            if middle.get(&other).is_some_and(|held| lays[held.edge].chain.len() > 1) && by_returns(side, i) {
                middle.insert(side, InMiddle { edge: i, hold });
            }
        }
    }
    // Held firmly, the route goes on so from box to box, at both ends of each step. One that is alone on a side
    // is in the middle there as it is, and the route goes on past it too.
    let alone = |side: SideKey| sides[&side].len() == 1;
    let mut route: BTreeMap<SideKey, usize> = middle.iter().map(|(&side, held)| (side, held.edge)).collect();
    let mut before = None;
    while hold == Hold::Firm && before != Some(route.len()) {
        before = Some(route.len());
        for (i, lay) in steps() {
            let in_middle = |side: SideKey| alone(side) || by_returns(side, i);
            // Not past a box where it parts from another way on: that is a detour, or a branch.
            let goes_on = lay.sides().iter().any(|&side| {
                route.get(&side) == Some(&i) || in_middle(side) && route.contains_key(&SideKey { node: side.node, end: side.end.other() })
            });
            for side in lay.sides().into_iter().filter(|&side| goes_on && in_middle(side)) {
                if let Entry::Vacant(free) = route.entry(side) {
                    free.insert(i);
                    if !alone(side) {
                        middle.insert(side, InMiddle { edge: i, hold });
                    }
                }
            }
        }
    }
    middle
}

/// Step 5, edges: each side of a node spreads its edges by where their next point is.
/// Edges that share a marker meet just before it: they are one slot. The first of them
/// draws the shared run and the marker; the others end where they meet it.
fn attach(g: &Graph, lays: &[Lay], rects: &[Rect], axes: Axes, routing: Routing) -> Ends {
    let orth = routing == Routing::Orthogonal;
    // When trying a continuation, centre the other ports too. This lets
    // neighbouring curves line up on opposite sides of the same box.
    let align = orth || lays.iter().any(|l| l.through.contains(&true));
    let on_side = edges_by_side(lays);
    let n = lays.len();
    let mut ends = Ends { sides: BTreeMap::new(), at: vec![[0.0; 2]; n], drawn_by: (0..n).map(|i| [i; 2]).collect() };
    let far_of = |e: usize, side: SideKey| if side.end == End::Leaving { lays[e].b } else { lays[e].a };
    // A side with all its edges from one box, as the two of a loop, has them as far apart as they are there.
    let to_one = |side: SideKey, edges: &[usize]| {
        edges.len() > 1 && edges.iter().all(|&e| lays[e].chain.len() == 1 && far_of(e, side) == far_of(edges[0], side))
    };
    let (last, first): (Vec<_>, Vec<_>) = on_side.into_iter().partition(|(side, edges)| to_one(*side, edges));
    for (side, edges) in first.into_iter().chain(last) {
        let v = side.node;
        let slots = slots_on(g, lays, side, &edges);
        let crowd = Crowd::new(g, lays, side, &slots, axes);
        // Each slot first at the mean cross of its edges' other ends.
        let other = |e: usize| axes.centre(&rects[if side.end == End::Leaving { lays[e].next() } else { lays[e].prev() }]);
        let mean = |s: &[usize]| s.iter().map(|&e| other(e)).sum::<f64>() / s.len() as f64;
        // The box an edge to the next layer goes to, past the point that only follows its ends.
        let goal = |s: &[usize]| match *s {
            [e] if lays[e].chain.len() == 1 => axes.centre(&rects[far_of(e, side)]),
            _ => mean(s),
        };
        let mut slots: Vec<Slot> = slots.into_iter().map(|edges| Slot { at: mean(&edges), edges }).collect();
        slots.sort_by(|x, y| x.at.total_cmp(&y.at).then(x.edges[0].cmp(&y.edges[0])));
        let (lo, len) = room(g.nodes[v].face.shape, &rects[v], axes);
        let k = slots.len();
        let span = crowd.map_or(len * 0.76, |c| (len * 0.76).min(len - 2.0 * c.margin).max((k - 1) as f64 * c.gap));
        let through = edges.iter().find(|&&i| lays[i].through[side.end.index()] && len * 0.38 >= SLOT_GAP);
        let gap = match crowd {
            None if through.is_some() && !edges.iter().all(|&i| lays[i].arrives(side)) => SLOT_GAP,
            Some(c) => c.gap,
            None if orth || k == 1 => SLOT_GAP,
            None => CURVED_SLOT_GAP.min(span / (k - 1) as f64),
        };
        // Curved, each end sits level with the point it heads for where the side allows,
        // so a straight line stays straight; ends keep their order and `gap`
        // apart. Orthogonal routes and the trial with aligned continuations
        // centre the ports instead, with room beside the direct route.
        // Clear of the corners by a share of the side.
        let margin = crowd.map_or((len * 0.15).max(SLOT_GAP / 2.0), |c| c.margin);
        // To stay level with what it heads for, an end may come nearer a corner.
        let near = crowd.map_or(margin.min(CORNER_ROOM), |c| c.margin);
        // The same for a side with all its edges from one box, but no less than they need here.
        let most = |margin: f64| (len - 2.0 * margin) / (k - 1) as f64;
        let there = SideKey { node: far_of(edges[0], side), end: side.end.other() };
        let given = (k > 1 && to_one(side, &edges) && ends.sides.contains_key(&there))
            .then(|| {
                let at = |slot: &Slot| ends.at[slot.edges[0]][side.end.other().index()];
                (at(&slots[k - 1]) - at(&slots[0])) / (k - 1) as f64
            })
            .filter(|step| {
                // Two arrowheads need more room than one beside a line's start.
                let heads = |w: &[Slot]| w.iter().all(|s| lays[s.edges[0]].arrives(side));
                let least = if crowd.is_some() || slots.windows(2).any(heads) { gap } else { SLOT_GAP };
                (least..=most(near)).contains(step)
            });
        let centred = align || given.is_some();
        let (level, fits) = if let Some(&i) = through.filter(|_| len * 0.38 >= gap) {
            let mid = lo + len / 2.0;
            (if slots[0].edges.contains(&i) { vec![mid, mid + gap] } else { vec![mid - gap, mid] }, true)
        } else if centred {
            let step = if let Some(step) = given {
                step
            } else if k > 1 {
                // As far apart as what they head for, where the side is long enough for that.
                let level = (goal(&slots[k - 1].edges) - goal(&slots[0].edges)) / (k - 1) as f64;
                if (gap..=most(near)).contains(&level) { level } else { most(margin).min(2.0 * gap) }
            } else {
                0.0
            };
            let level: Vec<f64> = (0..k).map(|j| lo + len / 2.0 + (j as f64 - (k - 1) as f64 / 2.0) * step).collect();
            (level, k == 1 || given.is_some() || step >= gap - 0.01)
        } else {
            // A side just as long as its margins leaves one place, but for rounding.
            let first = lo + margin;
            let last = (lo + len - margin).max(first);
            let mut level: Vec<f64> = slots.iter().map(|s| s.at.clamp(first, last)).collect();
            for j in 1..k {
                level[j] = level[j].max(level[j - 1] + gap);
            }
            for j in (0..k).rev() {
                let cap = if j + 1 < k { level[j + 1] - gap } else { last };
                level[j] = level[j].min(cap);
            }
            let fits = level.first().is_none_or(|f| *f >= first - 0.01);
            (level, fits)
        };
        for (j, s) in slots.iter_mut().enumerate() {
            s.at = if (orth || k > 1) && fits {
                level[j]
            } else if k == 1 {
                lo + len / 2.0
            } else {
                lo + (len - span) / 2.0 + span * j as f64 / (k - 1) as f64
            };
            for &e in &s.edges {
                ends.at[e][side.end.index()] = s.at;
                ends.drawn_by[e][side.end.index()] = s.edges[0];
            }
        }
        // On a short side they are spread nearer to the corners than that, and each may stay where it is.
        let (from, to) = ((lo + near).min(slots[0].at), (lo + len - near).max(slots[k - 1].at));
        ends.sides.insert(side, Side { lo: from, hi: to, gap, slots, pinned: centred });
    }
    ends
}

/// How far off the middle of its two nodes each edge may end, in a placement: from the one to the
/// other. Routed orthogonally that is one place. A curve that has others beside it at a box ends level
/// with what it heads for, as far as they let it.
fn off_middle(g: &Graph, v: &Verts, lays: &[Lay], cross: &[f64], axes: Axes, routing: Routing) -> Vec<[balance::Off; 2]> {
    let rects: Vec<Rect> = cross.iter().zip(&v.size).map(|(&c, &size)| axes.rect(0.0, c, size)).collect();
    let ends = attach(g, lays, &rects, axes, routing);
    let off = |(i, lay): (usize, &Lay)| {
        // Two boxes that this edge alone joins there are in line, middle to middle.
        let both_alone = lay.sides().iter().all(|key| ends.sides[key].slots.len() == 1);
        lay.sides().map(|key| {
            let (side, centre) = (&ends.sides[&key], axes.centre(&rects[key.node]));
            let j = ends.slot_of(lays, i, key.end).place;
            let at = side.slots[j].at;
            // Nor does an arrowhead that others share move for one of them.
            if side.pinned || side.slots[j].edges.len() > 1 || both_alone {
                return balance::Off { from: at - centre, to: at - centre };
            }
            // Alone, it leaves the middle only as far as one of two ends on the other box is off its own.
            if side.slots.len() == 1 {
                let far = ALONE_OFF_MIDDLE.min((side.hi - side.lo).max(0.0) / 2.0);
                return balance::Off { from: at - centre - far, to: at - centre + far };
            }
            let before = j.checked_sub(1).map_or(side.lo, |j| side.slots[j].at + side.gap);
            let after = side.slots.get(j + 1).map_or(side.hi, |s| s.at - side.gap);
            balance::Off { from: before.min(at) - centre, to: after.max(at) - centre }
        })
    };
    lays.iter().enumerate().map(off).collect()
}

/// Two separate arrivals can continue straight if the box can span both lines.
/// Try only an isolated finish: from the join onwards each layer holds just
/// the continuation, so moving it sideways cannot displace or cross anything.
fn straighten_join(clear: &Clear, lays: &[Lay], ends: &mut Ends, rects: &mut [Rect]) {
    let (g, axes, rows) = (clear.g, clear.axes, clear.rows);
    if !g.groups.is_empty() || !g.notes.is_empty() {
        return;
    }
    let Some(layer) = rows.iter().rposition(|row| row.len() > 1) else { return };
    let Some([node]) = rows.get(layer + 1).map(Vec::as_slice) else { return };
    let node = *node;
    if node >= g.nodes.len() || g.nodes[node].face.shape != Shape::Box || rows[layer].len() != 2 {
        return;
    }
    let key = SideKey { node, end: End::Arriving };
    let Some(side) = ends.sides.get(&key) else { return };
    let [left, right] = side.slots.as_slice() else { return };
    let ([a], [b]) = (left.edges.as_slice(), right.edges.as_slice()) else { return };
    let plain = |i: usize| {
        let e = &g.edges[i];
        lays[i].forward && e.marks == Marks::default() && e.end_labels == EndLabels::default()
    };
    let inputs = [*a, *b];
    if inputs.iter().any(|&i| !plain(i)) || lays[*a].a == lays[*b].a {
        return;
    }
    // Leave labels and every earlier waypoint in place. Only the last,
    // unlabelled point in the gap may need to slide.
    let [lo, hi] = inputs.map(|i| ends.get(i, End::Leaving));
    if hi - lo < side.gap || inputs.iter().all(|&i| (ends.at[i][0] - ends.at[i][1]).abs() < JOG) {
        return;
    }
    for i in inputs {
        let lay = &lays[i];
        if lay.label == Some(lay.prev())
            || lay.chain.iter().any(|&u| u != lay.prev() && (axes.centre(&rects[u]) - ends.at[i][0]).abs() > LEVEL)
        {
            return;
        }
    }
    let tail = &rows[layer + 1..];
    if tail.iter().any(|r| r.len() != 1)
        || lays.iter().enumerate().any(|(i, l)| clear.v.layer[l.a] > layer && (!plain(i) || l.label.is_some() || l.chain.len() != 1))
    {
        return;
    }
    let width = |r: &Rect| axes.across(r).1 - axes.across(r).0;
    let old = width(&rects[node]);
    let span = (hi - lo + 2.0 * CORNER_ROOM).max(old);
    // Keep a short label from gaining undue emphasis.
    if span > 1.25 * old {
        return;
    }
    let mid = f64::midpoint(lo, hi);
    let limit = rects[..g.nodes.len()].iter().map(|r| axes.across(r).1).fold(0., f64::max);
    if tail.iter().any(|r| width(&rects[r[0]]).max(span) / 2.0 > mid.min(limit - mid)) {
        return;
    }
    let mut trial = rects.to_vec();
    if axes.down() {
        trial[node].w = span;
    } else {
        trial[node].h = span;
    }
    for row in tail {
        axes.set(&mut trial[row[0]], mid);
    }
    for i in inputs {
        axes.set(&mut trial[lays[i].prev()], ends.at[i][0]);
    }
    let next = attach(g, lays, &trial, axes, Routing::Orthogonal);
    if inputs.iter().all(|&i| (next.at[i][1] - ends.at[i][0]).abs() < LEVEL && (next.at[i][0] - ends.at[i][0]).abs() < LEVEL) {
        rects.copy_from_slice(&trial);
        *ends = next;
    }
}

/// Where a waypoint may go across the arrows.
struct Clear<'a> {
    g: &'a Graph,
    v: &'a Verts,
    rows: &'a [Vec<usize>],
    groups: &'a [LaidGroup],
    axes: Axes,
    title_room: f64,
    sides: Sides,
}

impl Clear<'_> {
    /// Whether waypoint `u` may be centred at `c`: clear of everything else in
    /// its layer; a point of an edge in no group out of every group's box, one
    /// in a group inside its own. Curved, it also stays between the same two
    /// neighbours: past one of them, its edge would cross what goes through there.
    fn free(&self, rects: &[Rect], u: usize, c: f64) -> bool {
        let axes = self.axes;
        let r = &rects[u];
        let (lo, hi) = if axes.down() { (c - r.w / 2.0, c + r.w / 2.0) } else { (c - r.h / 2.0, c + r.h / 2.0) };
        let (m0, m1) = (axes.lead(r), axes.tail(r));
        let may_pass = self.g.routing == Some(Routing::Orthogonal);
        let now = axes.centre(r);
        let clear = self.rows[self.v.layer[u]].iter().filter(|&&o| o != u).all(|&o| {
            let (a, b) = axes.across(&rects[o]);
            let same_side = (axes.centre(&rects[o]) < now) == (axes.centre(&rects[o]) < c);
            (may_pass || same_side) && (b + GAP_CROSS / 2.0 <= lo || hi + GAP_CROSS / 2.0 <= a)
        });
        clear
            && self.groups.iter().enumerate().all(|(gr, LaidGroup { rect: b, .. })| {
                let (a0, a1) = axes.across(b);
                let (n0, n1) = (axes.lead(b), axes.tail(b));
                if self.v.nest.holds(gr, self.v.group[u]) {
                    a0 + GROUP_PAD + self.title_room <= lo + 0.01 && hi <= a1 - GROUP_PAD + 0.01
                } else {
                    let same_side = self.sides == Sides::Pulled || (now < a0) == (c < a0);
                    n1 <= m0 || m1 <= n0 || (same_side && (a1 + GAP_CROSS / 2.0 <= lo || hi + GAP_CROSS / 2.0 <= a0))
                }
            })
    }
}

/// A long edge runs level where it can: each point where it passes a layer moves
/// level with the one before it, then with the one after, when nothing else in
/// that layer is in the way, a label's point and its label too.
fn level_waypoints(clear: &Clear, lays: &[Lay], ends: &Ends, rects: &mut [Rect]) {
    let axes = clear.axes;
    // Only one of several that come into one arrowhead has room level with it. Routed
    // orthogonally they all turn at the arrowhead instead, and not one of them early.
    let next_to = |i: usize, end: End| if end == End::Leaving { lays[i].chain.first() } else { lays[i].chain.last() };
    let one_of_many = |i: usize, end: End| {
        let SlotAt { side, place } = ends.slot_of(lays, i, end);
        let passing = ends.sides[&side].slots[place].edges.iter().filter(|&&e| next_to(e, end).is_some());
        clear.g.routing == Some(Routing::Orthogonal) && passing.count() > 1
    };
    // One almost level with the arrowhead still goes level: no small step is left there.
    let turns = |from: f64, to: f64| (from - to).abs() >= GAP_CROSS / 2.0;
    // Edges go one at a time, so one can be in the way of another only
    // until its own turn: the pass runs again while anything still moves.
    for _ in 0..4 {
        let before: Vec<f64> = rects.iter().map(|r| axes.centre(r)).collect();
        for (i, lay) in lays.iter().enumerate() {
            // Out from the start, then back from the end.
            for from in [End::Leaving, End::Arriving] {
                let backward = from == End::Arriving;
                let mut want = ends.get(i, from);
                let n = lay.chain.len();
                for k in 0..n {
                    let u = if backward { lay.chain[n - 1 - k] } else { lay.chain[k] };
                    if !(k == 0 && one_of_many(i, from) && turns(axes.centre(&rects[u]), want)) && clear.free(rects, u, want) {
                        axes.set(&mut rects[u], want);
                    }
                    want = axes.centre(&rects[u]);
                }
            }
        }
        if rects.iter().map(|r| axes.centre(r)).zip(&before).all(|(a, b)| (a - *b).abs() < 0.01) {
            break;
        }
    }
}

/// An edge whose two ends are nearly level is made level, ends and all, where
/// the sides and the layers allow: no step of a pixel or two.
fn level_ends(clear: &Clear, lays: &[Lay], ends: &mut Ends, rects: &mut [Rect]) {
    let axes = clear.axes;
    for (i, lay) in lays.iter().enumerate() {
        let (c0, c1) = (ends.get(i, End::Leaving), ends.get(i, End::Arriving));
        let (s0, s1) = (ends.slot_of(lays, i, End::Leaving), ends.slot_of(lays, i, End::Arriving));
        // An end off the point next to it, where that point cannot move: the
        // end moves level with it, where its side has room.
        for s in [s0, s1] {
            let end = s.side.end;
            let c = ends.get(i, end);
            let next = if end == End::Leaving { lay.chain.first() } else { lay.chain.last() };
            let Some(n) = next.map(|&u| axes.centre(&rects[u])) else { continue };
            if (c - n).abs() > 0.01 && ends.may_take(s, n) {
                ends.take(s, i, n);
            }
        }
        // Curved, one alone on its side goes further to one that others keep from its level.
        let alone = [s0, s1].map(|s| ends.sides[&s.side].slots.len() == 1);
        let (far, levels) = match alone {
            [true, false] if clear.g.routing != Some(Routing::Orthogonal) => (ALONE_OFF_MIDDLE, vec![c0, c1]),
            [false, true] if clear.g.routing != Some(Routing::Orthogonal) => (ALONE_OFF_MIDDLE, vec![c1, c0]),
            _ => (JOG, vec![c1, c0, f64::midpoint(c0, c1)]),
        };
        if (c0 - c1).abs() >= far + 0.01 || (c0 - c1).abs() < 0.01 {
            continue;
        }
        for c in levels {
            let along = lay.chain.iter().all(|&u| clear.free(rects, u, c));
            if along && ends.may_take(s0, c) && ends.may_take(s1, c) {
                ends.take(s0, i, c);
                ends.take(s1, i, c);
                for &u in &lay.chain {
                    axes.set(&mut rects[u], c);
                }
                break;
            }
        }
    }
}

/// If one branch already runs straight to the inner edge of its box,
/// mirror it on the other branch. Only a terminal box can give up its
/// centred arrival without breaking a continuation.
fn mirror_branch(clear: &Clear, lays: &[Lay], ends: &mut Ends, rects: &mut [Rect]) {
    let (g, axes) = (clear.g, clear.axes);
    for (i, lay) in lays.iter().enumerate() {
        let [source, target] = lay.sides();
        if lay.chain.len() != 1
            || ends.sides[&target].slots.len() != 1
            || ends.sides.contains_key(&SideKey { node: lay.b, end: End::Leaving })
        {
            continue;
        }
        let [first, second] = ends.sides[&source].slots.as_slice() else { continue };
        let ([a], [b]) = (first.edges.as_slice(), second.edges.as_slice()) else { continue };
        let j = if *a == i { *b } else { *a };
        let plain = |k: usize| {
            let e = &g.edges[k];
            let l = &lays[k];
            l.forward
                && l.chain.len() == 1
                && l.label.is_none()
                && g.nodes[l.b].face.shape == Shape::Box
                && e.marks == Marks::default()
                && e.end_labels == EndLabels::default()
        };
        if !plain(i) || !plain(j) || lay.b == lays[j].b || clear.v.group[lay.b] != clear.v.group[lays[j].b] {
            continue;
        }
        let mid = axes.centre(&rects[lay.a]);
        let other = ends.at[j][1];
        let c = 2.0 * mid - other;
        let centre = axes.centre(&rects[lay.b]);
        let from = ends.slot_of(lays, i, End::Leaving);
        let to = ends.slot_of(lays, i, End::Arriving);
        if (ends.at[j][0] - other).abs() > LEVEL
            || (axes.centre(&rects[lays[j].next()]) - other).abs() > LEVEL
            || (ends.at[i][0] - ends.at[i][1]).abs() < JOG
            || (centre + axes.centre(&rects[lays[j].b]) - 2.0 * mid).abs() > LEVEL
            || (c - centre).abs() > SLOT_GAP
            || !ends.fits(to, c)
            || !ends.may_take(from, c)
            || !clear.free(rects, lay.next(), c)
        {
            continue;
        }
        ends.take(from, i, c);
        ends.take(to, i, c);
        axes.set(&mut rects[lay.next()], c);
    }
}

/// Curved: in a layer with a label in it, each point goes back to where it was
/// `placed`, when that is still free and between the points before and after it.
/// So a curve bends on both sides of its label instead of all on one, never
/// swings out to it and back, and leaves the other labels there their places.
fn points_on_slopes(clear: &Clear, lays: &[Lay], ends: &Ends, placed: &[f64], rects: &mut [Rect]) {
    let axes = clear.axes;
    let labelled = labelled_layers(clear.v, lays);
    // One point can be in the way of another until it has gone back itself.
    for _ in 0..4 {
        let mut moved = false;
        for (i, lay) in lays.iter().enumerate() {
            for (k, &u) in lay.chain.iter().enumerate() {
                if !labelled[clear.v.layer[u]] || (axes.centre(&rects[u]) - placed[u]).abs() < 0.01 {
                    continue;
                }
                let before = if k == 0 { ends.get(i, End::Leaving) } else { axes.centre(&rects[lay.chain[k - 1]]) };
                let after = lay.chain.get(k + 1).map_or(ends.get(i, End::Arriving), |&w| axes.centre(&rects[w]));
                let between = before.min(after) <= placed[u] && placed[u] <= before.max(after);
                if between && clear.free(rects, u, placed[u]) {
                    axes.set(&mut rects[u], placed[u]);
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
}

/// Carry a curved return past the intervening boxes at one level when
/// there is room. Leave the approaches free to bend at either end.
fn level_returns(clear: &Clear, lays: &[Lay], ends: &Ends, rects: &mut [Rect]) {
    let axes = clear.axes;
    for (i, lay) in lays.iter().enumerate() {
        let Some(label) = lay.label else { continue };
        if !lay.long_return(clear.g) {
            continue;
        }
        // Include the label, even if it is in the first or last gap.
        let first = usize::from(label != lay.next());
        let last = lay.chain.len() - usize::from(label != lay.prev());
        let span = &lay.chain[first..last];
        let [a, b] = ends.at[i];
        let at = |&u: &usize| axes.centre(&rects[u]);
        let lo = span.iter().map(at).fold(f64::INFINITY, f64::min);
        let hi = span.iter().map(at).fold(f64::NEG_INFINITY, f64::max);
        // Keep the existing outermost level. A route going round both
        // sides, or simply sloping between its ends, stays as placed.
        let c = match (lo < a.min(b) - LEVEL, hi > a.max(b) + LEVEL) {
            (true, false) => lo,
            (false, true) => hi,
            _ => continue,
        };
        let r = &rects[label];
        if c < axes.centre(r) - axes.across(r).0 || !span.iter().all(|&u| clear.free(rects, u, c)) {
            continue;
        }
        for &u in span {
            axes.set(&mut rects[u], c);
        }
    }
}

/// Whether each layer holds an edge's label.
fn labelled_layers(v: &Verts, lays: &[Lay]) -> Vec<bool> {
    let mut labelled = vec![false; v.count];
    for u in lays.iter().filter_map(|lay| lay.label) {
        labelled[v.layer[u]] = true;
    }
    labelled
}

/// What holds one of an edge's lines: one of its ends, or a waypoint.
#[derive(Clone, Copy)]
enum Owner {
    End(End),
    Point(usize),
}

/// One of an edge's lines: the layer it is in, what holds it, and where across.
#[derive(Clone, Copy)]
struct Line {
    layer: usize,
    owner: Owner,
    c: f64,
}

/// Two edges that swap lines in one gap: one turns from line p to line q,
/// the other from q to p. Whichever turns first runs along the other's
/// line until the other turns, so no order of lanes keeps them apart.
/// One of the four lines moves a lane's width off its partner, where it
/// can: an end along its side, else a waypoint in its layer. The turns
/// then have one order that works, and the two lines that share the gap
/// run side by side, a lane apart.
fn untangle(clear: &Clear, lays: &[Lay], ends: &mut Ends, rects: &mut [Rect]) {
    let (axes, layer) = (clear.axes, &clear.v.layer);
    // Each edge's lines, one per layer it touches.
    let lines = |rects: &[Rect], ends: &Ends, i: usize| -> Vec<Line> {
        let lay = &lays[i];
        let line = |end: End, node: usize| Line { layer: layer[node], owner: Owner::End(end), c: ends.get(i, end) };
        // A branch still turns onto the shared line even when another
        // edge draws the marker. Include that turn when looking for swaps.
        let mut out = vec![line(End::Leaving, lay.a)];
        out.extend(lay.chain.iter().map(|&u| Line { layer: layer[u], owner: Owner::Point(u), c: axes.centre(&rects[u]) }));
        out.push(line(End::Arriving, lay.b));
        out
    };
    for _ in 0..4 {
        let mut moved = false;
        // Nothing moves until a pass ends, so the lines are read once a pass.
        let all: Vec<Vec<Line>> = (0..lays.len()).map(|i| lines(rects, ends, i)).collect();
        'pairs: for i in 0..lays.len() {
            for k in i + 1..lays.len() {
                let (li, lk) = (&all[i], &all[k]);
                for a in li.windows(2) {
                    let Some(b) = lk.windows(2).find(|b| b[0].layer == a[0].layer) else { continue };
                    let same = |x: f64, y: f64| (x - y).abs() < 0.5;
                    if (a[0].c - a[1].c).abs() <= 0.01 || !same(a[0].c, b[1].c) || !same(a[1].c, b[0].c) {
                        continue;
                    }
                    // Ends first, then waypoints; each a lane to either side of its partner.
                    let mut tries = [(i, a[0], b[1].c), (k, b[1], a[0].c), (i, a[1], b[0].c), (k, b[0], a[1].c)];
                    tries.sort_by_key(|t| matches!(t.1.owner, Owner::Point(_)));
                    for (e, line, partner) in tries {
                        for c in [partner - LANE, partner + LANE] {
                            match line.owner {
                                Owner::End(end) => {
                                    let s = ends.slot_of(lays, e, end);
                                    if ends.may_take(s, c) {
                                        ends.take(s, e, c);
                                        moved = true;
                                        break 'pairs;
                                    }
                                }
                                Owner::Point(u) => {
                                    if clear.free(rects, u, c) {
                                        axes.set(&mut rects[u], c);
                                        moved = true;
                                        break 'pairs;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if !moved {
            break;
        }
    }
}

/// A point an edge passes: along the arrows, across them, and whether the
/// edge runs flat (along the arrows) there.
#[derive(Clone, Copy)]
struct Pt {
    m: f64,
    c: f64,
    flat: bool,
}

/// Each edge as points along it. The arrowhead's tip is `TIP_GAP` short of its box.
/// Straight to the end of the source's layer, and from the start of the
/// target's: a neighbour there may be wider than either end. A waypoint in a
/// node layer is a straight run along the layer, clear of the nodes there; a
/// label layer's waypoint is a point the curve passes with a slope, left out where
/// that layer holds no label, or, routed orthogonally, a straight run under the label.
fn points(g: &Graph, v: &Verts, lays: &[Lay], ends: &Ends, rects: &[Rect], gaps: &Gaps, axes: Axes) -> Vec<Vec<Pt>> {
    let orth = g.routing == Some(Routing::Orthogonal);
    let pt = |m: f64, c: f64, flat: bool| Pt { m, c, flat };
    // A gap with no label in it has nothing to keep clear of: one curve crosses it.
    let labelled = labelled_layers(v, lays);
    lays.iter()
        .enumerate()
        .map(|(i, lay)| {
            let (ra, rb) = (&rects[lay.a], &rects[lay.b]);
            let (c0, c1) = (ends.get(i, End::Leaving), ends.get(i, End::Arriving));
            let (begin, end) =
                if lay.forward { (axes.tail(ra), axes.lead(rb) - TIP_GAP) } else { (axes.tail(ra) + TIP_GAP, axes.lead(rb)) };
            // Straight past a class diagram's marker, which a line would show through.
            let [sa, sb] = lay.sides();
            let stub = |side: SideKey| match (lay.drawn_end(side), g.edges[i].marks) {
                (DrawnEnd::Head, Marks { head: Some(m), .. }) | (DrawnEnd::Tail, Marks { tail: Some(m), .. }) if m != Marker::Arrow => {
                    svg::marker_size(m).0.max(STUB)
                }
                _ => STUB,
            };
            // Routed orthogonally the turns keep clear of the boxes themselves.
            let out = if orth { begin } else { axes.tail(ra) + stub(sa) };
            let mut pts = vec![pt(begin, c0, true), pt(out.max(gaps.tail[v.layer[lay.a]]), c0, true)];
            for &u in &lay.chain {
                let r = &rects[u];
                if v.layer[u] % 2 == 1 && !orth {
                    if !labelled[v.layer[u]] {
                        continue;
                    }
                    pts.push(pt(f64::midpoint(axes.lead(r), axes.tail(r)), axes.centre(r), false));
                } else {
                    pts.push(pt(axes.lead(r), axes.centre(r), true));
                    if axes.tail(r) > axes.lead(r) {
                        pts.push(pt(axes.tail(r), axes.centre(r), true));
                    }
                }
            }
            let into = if orth { end } else { end - stub(sb) };
            pts.push(pt(into.min(gaps.lead[v.layer[lay.b]]), c1, true));
            pts.push(pt(end, c1, true));
            if !ends.draws(i, End::Arriving) {
                pts.pop();
            }
            if !ends.draws(i, End::Leaving) {
                pts.remove(0);
            }
            pts
        })
        .collect()
}

/// An edge that goes over a group on its way from beside it, or over to beside it,
/// runs straight until it is past the group's box, not only past its nodes: it would
/// cut a corner of the box otherwise. Whether it does depends on where it is across
/// the arrows alone, so it is the same once the gaps are wider.
fn past_groups(nest: &Nest, lays: &[Lay], ends: &Ends, groups: &[LaidGroup], paths: &mut [Vec<Pt>], axes: Axes) {
    for (lay, pts) in lays.iter().zip(paths.iter_mut()) {
        let foreign = |gr: usize| [lay.a, lay.b].iter().all(|&u| !nest.holds(gr, nest.node[u]));
        for (_, LaidGroup { rect, .. }) in groups.iter().enumerate().filter(|&(gr, _)| foreign(gr)) {
            let ((m0, m1), (c0, c1)) = ((axes.lead(rect), axes.tail(rect)), axes.across(rect));
            for j in 1..pts.len() {
                let (p, q) = (pts[j - 1], pts[j]);
                if p.c.max(q.c) <= c0 || c1 <= p.c.min(q.c) {
                    continue;
                }
                if p.m < m1 && m1 < q.m {
                    pts[j - 1].m = m1;
                } else if p.m < m0 && m0 < q.m {
                    pts[j].m = m0;
                }
            }
        }
    }
    // Edges that share a marker run straight as far as each other there, so they still join.
    for end in End::BOTH {
        let straight = |paths: &[Vec<Pt>], i: usize| join(paths, ends, i, end) + usize::from(end == End::Arriving);
        let mut to: BTreeMap<usize, f64> = BTreeMap::new();
        for i in 0..paths.len() {
            let m = paths[i][straight(paths, i)].m;
            to.entry(ends.drawer(i, end)).and_modify(|o| *o = if end == End::Arriving { o.min(m) } else { o.max(m) }).or_insert(m);
        }
        for i in 0..paths.len() {
            let j = straight(paths, i);
            paths[i][j].m = to[&ends.drawer(i, end)];
        }
    }
}

/// The turn next to one end of an edge, which is onto the shared line where that
/// end's marker is shared: the point it leaves. An edge that does not draw the
/// end has one point fewer there.
fn join(paths: &[Vec<Pt>], ends: &Ends, i: usize, end: End) -> usize {
    match (end, ends.draws(i, end)) {
        (End::Arriving, true) => paths[i].len() - 3,
        (End::Arriving, false) => paths[i].len() - 2,
        (End::Leaving, true) => 1,
        (End::Leaving, false) => 0,
    }
}

/// A turn in one gap: edge `edge` leaving its point `at`; the cross positions
/// it runs from and to, with those of the edges that join it.
struct Turn {
    edge: usize,
    at: usize,
    froms: Vec<f64>,
    tos: Vec<f64>,
}

/// Orthogonal: every change of cross position is a turn in the gap between two
/// layers, and the turns in one gap each get a lane of their own, so parallel
/// lines never run on top of each other. An edge that shares a marker
/// turns onto the shared line in the lane of the edge that draws it, so the
/// two join like branches; it is not given a lane of its own.
/// (edge, point it leaves) -> main of its turn; and how much each gap falls short.
fn lanes(
    g: &Graph,
    lays: &[Lay],
    ends: &Ends,
    paths: &[Vec<Pt>],
    gaps: &Gaps,
    groups: &[LaidGroup],
) -> (BTreeMap<(usize, usize), f64>, Vec<f64>) {
    let join = |i: usize, end: End| join(paths, ends, i, end);
    let turns_at = |i: usize, j: usize| (paths[i][j].c - paths[i][j + 1].c).abs() > 0.01;
    let turns_next_to = |i: usize, end: End| turns_at(i, join(i, end));
    let follows = |i: usize, end: End| !ends.draws(i, end) && turns_next_to(i, end) && turns_next_to(ends.drawer(i, end), end);
    // The edges that join each marker's own, in edge order.
    let mut joiners: Vec<[Vec<usize>; 2]> = vec![[vec![], vec![]]; lays.len()];
    for end in End::BOTH {
        for o in (0..lays.len()).filter(|&o| follows(o, end)) {
            joiners[ends.drawer(o, end)][end.index()].push(o);
        }
    }
    // The turn next to a shared marker also stands for the turns of the edges that
    // join it, in its lane. In layout order an edge's own line comes before the
    // shared one where they arrive, and after it where they leave.
    let joining = |i: usize, j: usize, end: End| -> Vec<f64> {
        if j != join(i, end) {
            return vec![];
        }
        let own = |o: usize| if end == End::Arriving { join(o, end) } else { join(o, end) + 1 };
        joiners[i][end.index()].iter().map(|&o| paths[o][own(o)].c).collect()
    };
    let mut turns: BTreeMap<usize, Vec<Turn>> = BTreeMap::new();
    for (i, pts) in paths.iter().enumerate() {
        for j in 0..pts.len() - 1 {
            if turns_at(i, j) && !End::BOTH.iter().any(|&end| follows(i, end) && j == join(i, end)) {
                let froms = std::iter::once(pts[j].c).chain(joining(i, j, End::Arriving)).collect();
                let tos = std::iter::once(pts[j + 1].c).chain(joining(i, j, End::Leaving)).collect();
                turns.entry(gaps.of(pts[j].m)).or_default().push(Turn { edge: i, at: j, froms, tos });
            }
        }
    }
    let mut lane: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    let mut short = vec![0.0f64; gaps.lead.len()];
    for (l, mut list) in turns {
        // Nested turns that head the same way cross unless the outer one
        // turns first: of those heading toward smaller cross positions,
        // the one that starts nearest that side; of those heading the
        // other way, the one that starts nearest the other side. Turns
        // that head opposite ways and overlap cross once in any order.
        let key = |t: &Turn| {
            let (from, to) = (paths[t.edge][t.at].c, paths[t.edge][t.at + 1].c);
            if to < from { from } else { -from }
        };
        list.sort_by(|x, y| key(x).total_cmp(&key(y)).then(x.edge.cmp(&y.edge)));
        // A turn that leaves the line another turn arrives on goes first, so
        // the two never run along that line together: a stable order that
        // keeps to those constraints, by that sort otherwise. Each time, the
        // first turn nothing left must precede; the first of all if each has one.
        let before = |a: &Turn, b: &Turn| a.froms.iter().any(|f| b.tos.iter().any(|t| (f - t).abs() < 0.5));
        let n = list.len();
        let first: Vec<Vec<bool>> =
            (0..n).map(|a| (0..n).map(|b| a != b && before(&list[a], &list[b]) && !before(&list[b], &list[a])).collect()).collect();
        let mut waits: Vec<usize> = (0..n).map(|b| (0..n).filter(|&a| first[a][b]).count()).collect();
        let mut left: Vec<usize> = (0..n).collect();
        let mut order = Vec::with_capacity(n);
        while !left.is_empty() {
            let k = left.iter().position(|&b| waits[b] == 0).unwrap_or(0);
            let b = left.remove(k);
            for &o in &left {
                if first[b][o] {
                    waits[o] -= 1;
                }
            }
            order.push(b);
        }
        let mut list: Vec<Option<Turn>> = list.into_iter().map(Some).collect();
        let list: Vec<Turn> = order.into_iter().map(|k| list[k].take().expect("once")).collect();
        // Room for an arrowhead or a marked tail before the first lane where one
        // leaves the layer, and after the last where one arrives.
        let marked = |t: &Turn, end: End| {
            let lay = &lays[t.edge];
            let head = lay.forward == (end == End::Arriving);
            ends.draws(t.edge, end) && t.at == join(t.edge, end) && (head || g.edges[t.edge].marks.tail.is_some())
        };
        let into = list.iter().any(|t| marked(t, End::Arriving));
        let out_of = list.iter().any(|t| marked(t, End::Leaving));
        let lo = gaps.tail[l] + if out_of { LANE_HEAD } else { LANE_END };
        let hi = gaps.lead[l + 1] - if into { LANE_HEAD } else { LANE_END };
        // And clear of the box of a group that an edge turns beside.
        let mut lo = list.iter().map(|t| paths[t.edge][t.at].m).filter(|m| *m > gaps.tail[l] + 0.01).fold(lo, |lo, m| lo.max(m + LANE_END));
        let mut hi =
            list.iter().map(|t| paths[t.edge][t.at + 1].m).filter(|m| *m < gaps.lead[l + 1] - 2.01).fold(hi, |hi, m| hi.min(m - LANE_END));
        // How far each goes across the arrows, the lines of the edges that join it included.
        let spans: Vec<(f64, f64)> = list
            .iter()
            .map(|t| {
                let all = || t.froms.iter().chain(&t.tos).copied();
                (all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max))
            })
            .collect();
        // And clear of the border of a group that starts or ends in this gap, where one would run along it, or right beside it.
        let axes = Axes(g.direction);
        for LaidGroup { rect, .. } in groups {
            let (c0, c1) = axes.across(rect);
            if spans.iter().any(|&(a0, a1)| a0 < c1 + LANE_END && c0 - LANE_END < a1) {
                let here = |border: f64| gaps.tail[l] < border && border < gaps.lead[l + 1];
                let (starts, ends) = (axes.lead(rect), axes.tail(rect));
                if here(ends) {
                    lo = lo.max(ends + LANE_END);
                }
                if here(starts) {
                    hi = hi.min(starts - LANE_END);
                }
            }
        }
        // Turns that can never touch share a lane: one whose stretch across
        // the arrows, the lines of the edges that join it included, keeps a
        // lane's width clear of another's, as far as two lanes are apart. Each takes the lane after the last of
        // those it could touch that came before it, so the order holds
        // wherever it matters, and a fan's two outer turns sit level.
        let mut at_lane: Vec<usize> = vec![];
        for k in 0..list.len() {
            let (a0, a1) = spans[k];
            let after = (0..k)
                .filter(|&m| {
                    let (b0, b1) = spans[m];
                    a0 < b1 + LANE - 0.01 && b0 < a1 + LANE - 0.01
                })
                .map(|m| at_lane[m] + 1)
                .max()
                .unwrap_or(0);
            at_lane.push(after);
        }
        let n = at_lane.iter().max().map_or(0, |m| m + 1);
        let want = (n - 1) as f64 * LANE;
        short[l] = want - (hi - lo);
        for (t, k) in list.into_iter().zip(at_lane) {
            let at = if n == 1 || hi - lo < want {
                f64::midpoint(lo, hi) - want / 2.0 + LANE * k as f64
            } else {
                lo + (hi - lo) * k as f64 / (n - 1) as f64
            };
            lane.insert((t.edge, t.at), at);
        }
    }
    for end in End::BOTH {
        for i in (0..lays.len()).filter(|&i| follows(i, end)) {
            let h = ends.drawer(i, end);
            lane.insert((i, join(i, end)), lane[&(h, join(h, end))]);
        }
    }
    (lane, short)
}

/// Curved: a gap is widened until no piece of curve across it is steeper
/// than STEEP, so edges that converge on one arrowhead, or fan out of one
/// box, spread out gently instead of bunching where they meet.
fn steepness(paths: &[Vec<Pt>], gaps: &Gaps) -> Vec<f64> {
    let mut short = vec![0.0f64; gaps.lead.len()];
    for pts in paths {
        for w in pts.windows(2) {
            let (dm, dc) = (w[1].m - w[0].m, (w[1].c - w[0].c).abs());
            if dm > 0.01 && dc > 0.01 {
                let l = gaps.of(w[0].m);
                short[l] = short[l].max(dc / STEEP - dm);
            }
        }
    }
    short
}

/// Whether a point on a polyline is off its rounded corners.
fn on_straight(poly: &[(f64, f64)], p: (f64, f64)) -> bool {
    let len = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() + (a.1 - b.1).abs();
    let radius = |k: usize| {
        if k == 0 || k + 1 == poly.len() {
            0.0
        } else {
            TURN_CORNER.min(len(poly[k - 1], poly[k]) / 2.0).min(len(poly[k], poly[k + 1]) / 2.0)
        }
    };
    (1..poly.len()).any(|k| {
        let (a, b) = (poly[k - 1], poly[k]);
        let l = len(a, b);
        let on = (a.0.min(b.0) - 0.01..=a.0.max(b.0) + 0.01).contains(&p.0) && (a.1.min(b.1) - 0.01..=a.1.max(b.1) + 0.01).contains(&p.1);
        let from_a = len(a, p);
        on && from_a >= radius(k - 1) - 0.01 && l - from_a >= radius(k) - 0.01
    })
}

/// Routed orthogonally, each edge as a polyline: (main, cross) corners.
fn polylines(g: &Graph, lays: &[Lay], ends: &Ends, paths: &[Vec<Pt>], lane: &BTreeMap<(usize, usize), f64>) -> Vec<Vec<(f64, f64)>> {
    let mut polys: Vec<Vec<(f64, f64)>> = paths
        .iter()
        .enumerate()
        .map(|(i, pts)| {
            let mut verts: Vec<(f64, f64)> = vec![(pts[0].m, pts[0].c)];
            for j in 0..pts.len() - 1 {
                let (p, q) = (pts[j], pts[j + 1]);
                if let Some(&x) = lane.get(&(i, j)) {
                    verts.push((x, p.c));
                    verts.push((x, q.c));
                }
                verts.push((q.m, q.c));
            }
            verts.dedup_by(|a, b| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01);
            verts
        })
        .collect();
    // An edge that joins another at a shared marker stops one corner past the
    // first point where it meets the stretch next to it of the edge that draws it:
    // from the turn onto the shared line on. Lines that share one marker join; they
    // do not run on top of each other, where dashes would not line up.
    for (i, end) in (0..paths.len()).flat_map(|i| End::BOTH.map(|end| (i, end))) {
        if ends.draws(i, end) {
            continue;
        }
        let arriving = end == End::Arriving;
        let h = ends.drawer(i, end);
        let jh = join(paths, ends, h, end);
        // The stretch near the box: past its last turn where it arrives, before its first where it leaves.
        let from = paths[h][jh].m;
        let theirs: Vec<((f64, f64), (f64, f64))> = polys[h]
            .windows(2)
            .map(|w| (w[0], w[1]))
            .filter(|(a, b)| if arriving { a.0.min(b.0) >= from - 0.01 } else { a.0.max(b.0) <= paths[h][jh + 1].m + 0.01 })
            .collect();
        // Walk the edge from its far end toward the shared one.
        let mut mine = polys[i].clone();
        if !arriving {
            mine.reverse();
        }
        let meet = |a: (f64, f64), b: (f64, f64)| -> Option<f64> {
            // The least share of a -> b at which it touches one of theirs.
            let len = (b.0 - a.0).abs() + (b.1 - a.1).abs();
            if len < 0.01 {
                return None;
            }
            let at = |t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            let on = |p: (f64, f64), r: &((f64, f64), (f64, f64))| {
                r.0.0.min(r.1.0) - 0.01 <= p.0
                    && p.0 <= r.0.0.max(r.1.0) + 0.01
                    && r.0.1.min(r.1.1) - 0.01 <= p.1
                    && p.1 <= r.0.1.max(r.1.1) + 0.01
            };
            let mut best: Option<f64> = None;
            for r in &theirs {
                // Candidates: the start of a -> b, the ends of theirs, and a crossing.
                let mut ts = vec![0.0, 1.0];
                for q in [r.0, r.1] {
                    ts.push(if (b.0 - a.0).abs() > 0.01 { (q.0 - a.0) / (b.0 - a.0) } else { (q.1 - a.1) / (b.1 - a.1) });
                }
                ts.push(if (b.0 - a.0).abs() > 0.01 { (r.0.0 - a.0) / (b.0 - a.0) } else { (r.0.1 - a.1) / (b.1 - a.1) });
                for t in ts {
                    if (-0.0001..=1.0001).contains(&t) && on(at(t), r) && best.is_none_or(|x| t < x) {
                        best = Some(t.clamp(0.0, 1.0));
                    }
                }
            }
            best
        };
        let Some((k, t)) = (1..mine.len()).find_map(|k| meet(mine[k - 1], mine[k]).map(|t| (k, t))) else { continue };
        let (a, b) = (mine[k - 1], mine[k]);
        let touch = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        // Up to one corner further along its own way, ending on a straight
        // stretch of the head's line, not in its rounded corner.
        let along = |ext: f64| -> Vec<(f64, f64)> {
            let mut out: Vec<(f64, f64)> = mine[..k].to_vec();
            let mut p = touch;
            out.push(p);
            let mut left = ext;
            for &q in &mine[k..] {
                let d = (q.0 - p.0).abs() + (q.1 - p.1).abs();
                if d >= left {
                    let f = left / d.max(1e-9);
                    out.push((p.0 + (q.0 - p.0) * f, p.1 + (q.1 - p.1) * f));
                    break;
                }
                out.push(q);
                left -= d;
                p = q;
            }
            out
        };
        // Nor so near a shared arrowhead's tip that the line's square end would show beside it.
        let (tip, at) = if arriving {
            (polys[h][polys[h].len() - 1], lays[i].drawn_end(SideKey { node: lays[i].b, end }))
        } else {
            (polys[h][0], lays[i].drawn_end(SideKey { node: lays[i].a, end }))
        };
        let clear = if marker_of(&g.edges[i], at) == Some(Marker::Arrow) { stop_behind(at) } else { 0.0 };
        let ends_well = |p: (f64, f64)| on_straight(&polys[h], p) && (p.0 - tip.0).abs() >= clear - 0.01;
        // One corner, or less; else past the head's corner, up to three.
        let tries = (0..=12).rev().chain(13..=36).map(|step| TURN_CORNER * f64::from(step) / 12.0);
        let mut out = tries.map(along).find(|tried| ends_well(tried[tried.len() - 1])).unwrap_or_else(|| along(TURN_CORNER));
        out.dedup_by(|a, b| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01);
        if !arriving {
            out.reverse();
        }
        if out.len() >= 2 {
            polys[i] = out;
        }
    }
    // Level to the last bit, so a run is a run.
    for verts in &mut polys {
        for k in 1..verts.len() {
            let p = verts[k - 1];
            if (verts[k].0 - p.0).abs() < 0.01 {
                verts[k].0 = p.0;
            }
            if (verts[k].1 - p.1).abs() < 0.01 {
                verts[k].1 = p.1;
            }
        }
    }
    polys
}

/// A polyline's corners, each rounded with a quarter circle; in (x, y).
fn rounded(verts: &[(f64, f64)], axes: Axes) -> Vec<Curve> {
    let mut curves = vec![];
    let len = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() + (a.1 - b.1).abs();
    let unit = |a: (f64, f64), b: (f64, f64)| {
        let d = len(a, b).max(1e-9);
        ((b.0 - a.0) / d, (b.1 - a.1) / d)
    };
    let mut at = verts[0];
    for k in 1..verts.len() {
        let (v, next) = (verts[k], verts.get(k + 1).copied());
        let d1 = unit(verts[k - 1], v);
        let turn = next.map(|nx| (unit(v, nx), nx)).filter(|(d2, _)| (d2.0 - d1.0).abs() + (d2.1 - d1.1).abs() > 0.01);
        if let Some((d2, nx)) = turn {
            let r = TURN_CORNER.min(len(verts[k - 1], v) / 2.0).min(len(v, nx) / 2.0);
            let s0 = (v.0 - d1.0 * r, v.1 - d1.1 * r);
            let e0 = (v.0 + d2.0 * r, v.1 + d2.1 * r);
            if len(at, s0) > 0.01 {
                curves.push([at, at, s0, s0]);
            }
            let k4 = 0.5523 * r;
            curves.push([s0, (s0.0 + d1.0 * k4, s0.1 + d1.1 * k4), (e0.0 - d2.0 * k4, e0.1 - d2.1 * k4), e0]);
            at = e0;
        } else {
            if len(at, v) > 0.01 {
                curves.push([at, at, v, v]);
            }
            at = v;
        }
    }
    for c in &mut curves {
        for q in c.iter_mut() {
            *q = axes.pt(q.0, q.1);
        }
    }
    curves
}

/// One smooth curve through the points, in (x, y). Monotone slopes: none where
/// the path turns back, else the harmonic mean of the two sides, so the curve
/// never overshoots its points.
fn smooth(pts: &[Pt], axes: Axes) -> Vec<Curve> {
    let slope = |j: usize| -> f64 {
        if pts[j].flat {
            return 0.0;
        }
        let (p, m, q) = (pts[j - 1], pts[j], pts[j + 1]);
        let (d1, d2) = ((m.c - p.c) / (m.m - p.m).max(0.01), (q.c - m.c) / (q.m - m.m).max(0.01));
        if d1 * d2 <= 0.0 { 0.0 } else { 2.0 / (1.0 / d1 + 1.0 / d2) }
    };
    let mut curves = vec![];
    for j in 0..pts.len() - 1 {
        let (p, q) = (pts[j], pts[j + 1]);
        if q.m - p.m < 0.01 {
            continue;
        }
        // Each control point a third of the way along the main axis, so
        // the curve never doubles back.
        let k = (q.m - p.m) / 3.0;
        let (sp, sq) = (slope(j), slope(j + 1));
        curves.push([axes.pt(p.m, p.c), axes.pt(p.m + k, p.c + sp * k), axes.pt(q.m - k, q.c - sq * k), axes.pt(q.m, q.c)]);
    }
    curves
}

/// The text beside an edge's end, where that is at `c` across the arrows on one
/// side of a node: past the marker, and past the outline where that bulges
/// further out beside the text than at the line.
fn end_label(g: &Graph, e: &Edge, at: DrawnEnd, side: SideKey, c: f64, r: &Rect, axes: Axes) -> Option<Text> {
    let mut text = end_text(e, at)?;
    let size = text.rect();
    let (x, y) = if axes.down() { (c + END_OFF, 0.0) } else { (0.0, c - END_OFF - size.h) };
    let (lo, hi) = if axes.down() { (x, x + size.w) } else { (y, y + size.h) };
    let shape = g.nodes[side.node].face.shape;
    // An outline is furthest out in the middle, so beside the text at the point nearest it.
    let (line, bulge) = (inset(shape, r, axes, c), inset(shape, r, axes, axes.centre(r).clamp(lo, hi)));
    let past = (marker_at(e, at).0 - line).max(-bulge) + END_OFF;
    let deep = if axes.down() { size.h } else { size.w };
    let main = match side.end {
        End::Arriving => axes.lead(r) - past - if axes.down() { deep } else { 0.0 },
        End::Leaving => axes.tail(r) + past,
    };
    (text.x, text.y) = if axes.down() { (x, main) } else { (main, y) };
    // Against its marker, however much narrower than measured it is drawn.
    if !axes.down() && side.end == End::Arriving {
        text.anchor = Anchor::End;
    }
    Some(text)
}

/// The edges as drawn: the right way round, their ends on the outlines, their
/// labels placed.
/// `polys`: routed orthogonally, the polylines; else the curves go through `paths`.
fn laid_edges(
    g: &Graph,
    lays: &[Lay],
    ends: &Ends,
    rects: &[Rect],
    paths: &[Vec<Pt>],
    polys: Option<&[Vec<(f64, f64)>]>,
    axes: Axes,
) -> Vec<LaidEdge> {
    // The ends meet the outline, not the box around it: the straight run at
    // each goes on along the arrows, to the outline.
    let to_outline = |v: usize, p: (f64, f64)| {
        let r = &rects[v];
        let d = inset(g.nodes[v].face.shape, r, axes, axes.cross_of(p));
        let d = if axes.main_of(p) < axes.mid(r) { d } else { -d };
        if axes.down() { (p.0, p.1 + d) } else { (p.0 + d, p.1) }
    };
    // A pixel or more is a run of its own; less moves the end of the run
    // there, which is straight along the arrows (a piece too short to see
    // would turn the arrowhead any way).
    let far = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() + (p.1 - q.1).abs() >= 1.0;
    g.edges
        .iter()
        .zip(lays)
        .enumerate()
        .map(|(i, (e, lay))| {
            let mut curves = match polys {
                Some(polys) => rounded(&polys[i], axes),
                None => smooth(&paths[i], axes),
            };
            let mid = if let Some(v) = lay.label {
                let r = &rects[v];
                (r.x + r.w / 2.0, r.y + r.h / 2.0)
            } else {
                let p = curves[curves.len() / 2];
                ((p[0].0 + 3.0 * p[1].0 + 3.0 * p[2].0 + p[3].0) / 8.0, (p[0].1 + 3.0 * p[1].1 + 3.0 * p[2].1 + p[3].1) / 8.0)
            };
            if !lay.forward {
                shaft::turn(&mut curves);
            }
            let (from, to) = lay.ends();
            let (first, last) = if lay.forward { (End::Leaving, End::Arriving) } else { (End::Arriving, End::Leaving) };
            let (tail, head) = (ends.draws(i, first), ends.draws(i, last));
            if tail {
                let p = curves[0][0];
                let q = to_outline(from, p);
                if far(p, q) {
                    curves.insert(0, [q, q, p, p]);
                } else {
                    let c = &mut curves[0];
                    if c[1] == c[0] {
                        c[1] = q;
                    }
                    c[0] = q;
                }
            }
            if head {
                let n = curves.len() - 1;
                let p = curves[n][3];
                let mut q = to_outline(to, p);
                // An end with no marker goes on to the outline.
                if e.marks.head.is_none() {
                    let d = if axes.main_of(q) < axes.mid(&rects[to]) { TIP_GAP } else { -TIP_GAP };
                    q = axes.pt(axes.main_of(q) + d, axes.cross_of(q));
                }
                if far(p, q) {
                    curves.push([p, p, q, q]);
                } else {
                    let c = &mut curves[n];
                    if c[2] == c[3] {
                        c[2] = q;
                    }
                    c[3] = q;
                }
            }
            let end_labels = lay
                .sides()
                .into_iter()
                .filter_map(|side| end_label(g, e, lay.drawn_end(side), side, ends.get(i, side.end), &rects[side.node], axes))
                .collect();
            LaidEdge {
                curves,
                label: e.label.clone().map(|l| (mid.0, mid.1, l)),
                tone: e.tone,
                style: e.style,
                marks: Marks { head: e.marks.head.filter(|_| head), tail: e.marks.tail.filter(|_| tail) },
                joins: Marks { head: e.marks.head.filter(|_| !head), tail: e.marks.tail.filter(|_| !tail) },
                end_labels,
            }
        })
        .collect()
}

/// The boxes of the markers an edge draws: at its head, then at its tail.
fn marker_rects(e: &LaidEdge, axes: Axes) -> Vec<Rect> {
    let (first, last) = (e.curves[0], e.curves[e.curves.len() - 1]);
    let head = e.marks.head.map(|m| (m, last[3], last[0]));
    let tail = e.marks.tail.map(|m| (m, first[0], first[3]));
    let boxed = |(m, tip, from): (Marker, (f64, f64), (f64, f64))| {
        let (long, wide) = svg::marker_size(m);
        let (tip_m, tip_c) = (axes.main_of(tip), axes.cross_of(tip));
        let lead = if axes.main_of(from) < tip_m { tip_m - long } else { tip_m };
        axes.rect(lead, tip_c - wide / 2.0, (long, wide))
    };
    head.into_iter().chain(tail).map(boxed).collect()
}

/// The middle of the straight run between the bends of a return.
/// Leave enough visible line on both sides of the label.
fn return_middle(curves: &[Curve], label: &Rect, axes: Axes) -> Option<(f64, f64)> {
    let level = axes.centre(label);
    let offset = |p| axes.cross_of(p) - level;
    if offset(curves.first()?[0]) * offset(curves.last()?[3]) <= 0.0 {
        return None;
    }
    let flat = |c: &&Curve| c.iter().all(|&p| offset(p).abs() < LEVEL);
    let mut run = curves.iter().skip_while(|c| !flat(c)).take_while(flat);
    let first = run.next()?;
    let start = axes.main_of(first[0]);
    let end = axes.main_of(run.last().unwrap_or(first)[3]);
    let need = axes.tail(label) - axes.lead(label) + 2.0 * LABEL_AIR;
    (start - end >= need).then(|| axes.pt(start.midpoint(end), level))
}

/// Curved, another edge may cross the place a label was given, and the label would hide
/// it, or sit so close that it seems to be that edge's. Such a label slides along its own
/// edge, to the nearest place well clear of the other edges, or else just clear of them,
/// and clear of all else; where there is none, it stays.
fn clear_labels(g: &Graph, lays: &[Lay], edges: &mut [LaidEdge], boxes: &[Rect], groups: &[LaidGroup], axes: Axes) {
    let markers: Vec<Rect> = edges.iter().flat_map(|e| marker_rects(e, axes)).collect();
    let nest = Nest::new(g);
    let group_of: BTreeMap<&str, Option<usize>> = g.nodes.iter().zip(&nest.node).map(|(n, gr)| (n.id.as_str(), *gr)).collect();
    for i in 0..edges.len() {
        let Some((x, y, text)) = &edges[i].label else { continue };
        let others = || edges.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, e)| e);
        let crossed = |r: &Rect, air: f64| others().flat_map(|e| &e.curves).any(|c| meets(c, &r.grown(air)));
        let curves = &edges[i].curves;
        let ends = [curves[0][0], curves[curves.len() - 1][3]];
        let both = nest.common(group_of[g.edges[i].from.as_str()], group_of[g.edges[i].to.as_str()]);
        let free = |r: &Rect| {
            let around = r.grown(LABEL_AIR);
            let in_groups = groups.iter().enumerate().all(|(gr, l)| {
                if nest.holds(gr, both) {
                    l.rect.contains(&around) && !l.title_patch().intersects(&around)
                } else {
                    !l.rect.intersects(&around)
                }
            });
            // Line to see between the label and each end.
            let with_line = r.grown(LABEL_FROM_END);
            in_groups
                && !ends.iter().any(|&(x, y)| with_line.contains(&Rect { x, y, w: 0.0, h: 0.0 }))
                && !boxes.iter().chain(&markers).any(|b| b.intersects(&around))
                && !edges.iter().flat_map(|e| &e.end_labels).any(|t| t.rect().intersects(&around))
                && !others()
                    .filter_map(|e| Some((e.label.as_ref()?, e.tone)))
                    .any(|((x, y, t), tone)| label_rect(*x, *y, t, tone).intersects(&around))
        };
        let current = label_rect(*x, *y, text, edges[i].tone);
        if lays[i].long_return(g)
            && let Some(p) = return_middle(curves, &current, axes)
        {
            let r = label_rect(p.0, p.1, text, edges[i].tone);
            if !crossed(&r, GAP_CROSS) && free(&r) {
                if let Some(label) = &mut edges[i].label {
                    (label.0, label.1) = p;
                }
                continue;
            }
        }
        if !crossed(&current, LABEL_AIR) {
            continue;
        }
        let mut places: Vec<(f64, f64)> = vec![];
        for c in curves {
            let long = (c[3].0 - c[0].0).hypot(c[3].1 - c[0].1);
            let n = (long / LABEL_STEP).ceil().max(1.0) as usize;
            places.extend((0..=n).map(|k| on_curve(c, k as f64 / n as f64)));
        }
        let far = |p: &(f64, f64)| (p.0 - x).hypot(p.1 - y);
        places.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let mut place = None;
        for p in places {
            let r = label_rect(p.0, p.1, text, edges[i].tone);
            if (place.is_some() && crossed(&r, GAP_CROSS)) || crossed(&r, LABEL_AIR) || !free(&r) {
                continue;
            }
            if !crossed(&r, GAP_CROSS) {
                place = Some(p);
                break;
            }
            place = place.or(Some(p));
        }
        if let (Some(p), Some(label)) = (place, &mut edges[i].label) {
            (label.0, label.1) = p;
        }
    }
}

/// The extent of the boxes, which are the nodes and the notes, and of all the rest.
fn extent<'a>(boxes: impl Iterator<Item = &'a Rect> + Clone, groups: &[LaidGroup], edges: &[LaidEdge]) -> (f64, f64) {
    let mut w = boxes.clone().map(|r| r.x + r.w).chain(groups.iter().map(|g| g.rect.x + g.rect.w)).fold(0.0, f64::max);
    let mut h = boxes.map(|r| r.y + r.h).chain(groups.iter().map(|g| g.rect.y + g.rect.h)).fold(0.0, f64::max);
    for e in edges {
        for c in &e.curves {
            for p in c {
                w = w.max(p.0);
                h = h.max(p.1);
            }
        }
        if let Some((x, y, l)) = &e.label {
            let (lw, lh) = svg::knockout_size(l, e.tone);
            w = w.max(x + lw / 2.0);
            h = h.max(y + lh / 2.0);
        }
        for r in e.end_labels.iter().map(Text::rect) {
            w = w.max(r.x + r.w);
            h = h.max(r.y + r.h);
        }
    }
    (w, h)
}

/// All of a picture, where it is drawn.
#[derive(Clone)]
struct Parts {
    rects: Vec<Rect>,
    edges: Vec<LaidEdge>,
    notes: Vec<LaidNote>,
    groups: Vec<LaidGroup>,
    #[cfg(test)]
    shared: Shared,
}

/// Whether what is in one layer is in line, whatever group it is in.
#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shared {
    AcrossGroups,
    InEachGroup,
}

impl Parts {
    fn size(&self) -> (f64, f64) {
        extent(self.rects.iter().chain(self.notes.iter().map(|n| &n.sheet.rect)), &self.groups, &self.edges)
    }

    /// Whether all nodes that are in line across the arrows here are so in `other` too.
    fn in_line_in(&self, other: &Parts, axes: Axes) -> bool {
        let mids = |p: &Parts| p.rects.iter().map(|r| axes.mid(r)).collect::<Vec<f64>>();
        let (here, there) = (mids(self), mids(other));
        let near = |at: &[f64], a: usize, b: usize| (at[a] - at[b]).abs() < 0.05;
        (0..here.len()).all(|a| (0..a).all(|b| !near(&here, a, b) || near(&there, a, b)))
    }

    /// With each group's rows moved by themselves, where that leaves what is in line across the
    /// groups in line, or makes the picture much shorter. If it does neither, as it is: what is
    /// in line is easier to read.
    fn or_tighter(self, g: &Graph, axes: Axes) -> Parts {
        let mut own = self.clone();
        tighten::tighten(g, &mut own.rects, &mut own.edges, &mut own.notes, &mut own.groups, axes);
        let long = |p: &Parts| axes.main_of(p.size());
        // A group beside what is in none puts that out of line by its title and padding alone, which
        // is much of a small picture. That is no reason to leave the line.
        let nest = Nest::new(g);
        let frame = |gr: usize| {
            let lead = if axes.down() { title_height(&self.groups[gr].title) + GROUP_PAD } else { GROUP_PAD_ALONG };
            lead + GROUP_PAD_ALONG
        };
        let frames = (0..self.groups.len()).map(|gr| nest.outward(Some(gr)).map(frame).sum()).fold(0.0, f64::max);
        let saved = long(&self) - long(&own);
        let much_shorter = saved >= WORTH_OWN_ROWS * long(&self) && saved > frames;
        even_out(g, &mut own.rects, &mut own.edges, &own.notes, &own.groups, axes);
        if !much_shorter && !self.in_line_in(&own, axes) {
            return self;
        }
        #[cfg(test)]
        if much_shorter {
            own.shared = Shared::InEachGroup;
        }
        own
    }
}

/// A node between two others of its group, on straight edges from the one and to the other.
struct Between {
    before: usize,
    after: usize,
    /// The edge from the one before, and the one to the one after.
    edges: [usize; 2],
}

/// The layers are as far apart as all in them needs, so of a chain in a group two nodes can be
/// far apart, for what is beside the group, and the next two close. There the nodes between the
/// first and the last go as far apart as each other, where nothing is in the way.
fn even_out(g: &Graph, rects: &mut [Rect], edges: &mut [LaidEdge], notes: &[LaidNote], groups: &[LaidGroup], axes: Axes) {
    let nest = Nest::new(g);
    let group = |u: usize| nest.node[u];
    let index: BTreeMap<&str, usize> = g.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    let ends: Vec<[usize; 2]> = g.edges.iter().map(|e| [&e.from, &e.to].map(|id| index[id.as_str()])).collect();
    let straight = |i: usize| {
        let e = &edges[i];
        let c = axes.cross_of(e.curves[0][0]);
        // The answer to a decision stays beside it.
        let answer = e.label.is_some() && g.nodes[ends[i][0]].face.shape == Shape::Diamond;
        !answer && e.end_labels.is_empty() && e.curves.iter().flatten().all(|&p| (axes.cross_of(p) - c).abs() < LEVEL)
    };
    let between = |u: usize| {
        let mut own = (0..ends.len()).filter(|&e| ends[e].contains(&u));
        let (Some(e), Some(f), None) = (own.next(), own.next(), own.next()) else { return None };
        let other = |e: usize| if ends[e][0] == u { ends[e][1] } else { ends[e][0] };
        let (e, f) = if axes.lead(&rects[other(e)]) < axes.lead(&rects[other(f)]) { (e, f) } else { (f, e) };
        let (before, after) = (other(e), other(f));
        let in_line = axes.tail(&rects[before]) < axes.lead(&rects[u]) && axes.tail(&rects[u]) < axes.lead(&rects[after]);
        // One beside it is in line with it, and stays so.
        let beside = |o: usize| o != u && group(o) == group(u) && (axes.mid(&rects[o]) - axes.mid(&rects[u])).abs() < LEVEL;
        let alone = !(0..rects.len()).any(beside) && !g.notes.iter().any(|n| n.on == u);
        let own_group = group(u).is_some() && [before, after].iter().all(|&o| group(o) == group(u));
        (own_group && in_line && alone && straight(e) && straight(f)).then_some(Between { before, after, edges: [e, f] })
    };
    let within = |e: &LaidEdge, m: f64| {
        let (a, b) = (axes.main_of(e.curves[0][0]), axes.main_of(e.curves[e.curves.len() - 1][3]));
        a.min(b) < m && m < a.max(b)
    };
    let all: Vec<Option<Between>> = (0..rects.len()).map(between).collect();
    for first in 0..all.len() {
        let Some(start) = all[first].as_ref().filter(|b| all[b.before].is_none()) else { continue };
        let (mut chain, mut links) = (vec![first], vec![start.edges[0], start.edges[1]]);
        let mut end = start.after;
        while let Some(next) = &all[end] {
            chain.push(end);
            links.push(next.edges[1]);
            end = next.after;
        }
        let (from, to) = (axes.tail(&rects[start.before]), axes.lead(&rects[end]));
        let long = |r: &Rect| axes.tail(r) - axes.lead(r);
        let gap = (to - from - chain.iter().map(|&u| long(&rects[u])).sum::<f64>()) / links.len() as f64;
        // Each label keeps some of its line on both sides.
        let tight = links.iter().any(|&e| {
            let label = edges[e].label.as_ref().map(|(x, y, t)| label_rect(*x, *y, t, edges[e].tone));
            label.is_some_and(|r| gap < long(&r) + GAP_MAIN)
        });
        let mut lead = from;
        let moved: Vec<Rect> = chain
            .iter()
            .map(|&u| {
                lead += gap;
                let (lo, hi) = axes.across(&rects[u]);
                let r = axes.rect(lead, lo, (long(&rects[u]), hi - lo));
                lead += long(&r);
                r
            })
            .collect();
        // All that the nodes pass on their way has to be free, with room beside them.
        let in_way = chain.iter().zip(&moved).any(|(&u, now)| {
            let (lo, hi) = axes.across(now);
            let (a, b) = (axes.lead(now).min(axes.lead(&rects[u])), axes.tail(now).max(axes.tail(&rects[u])));
            let swept = axes.rect(a, lo - GAP_CROSS / 2.0, (b - a, hi - lo + GAP_CROSS));
            let boxes = (0..rects.len()).filter(|o| !chain.contains(o)).map(|o| rects[o]).chain(notes.iter().map(|n| n.sheet.rect));
            let others = || (0..edges.len()).filter(|e| !links.contains(e)).map(|e| &edges[e]);
            let texts = others().flat_map(|e| {
                let label = e.label.as_ref().map(|(x, y, t)| label_rect(*x, *y, t, e.tone));
                label.into_iter().chain(e.end_labels.iter().map(Text::rect))
            });
            let held = |gr: usize| nest.holds(gr, nest.node[u]);
            let framed = groups.iter().enumerate().map(|(gr, l)| if held(gr) { l.title_patch() } else { l.rect });
            boxes.chain(texts).chain(framed).any(|r| r.intersects(&swept)) || others().flat_map(|e| &e.curves).any(|c| meets(c, &swept))
        });
        if tight || in_way {
            continue;
        }
        // Each end goes where its node does.
        let mut shifts: Vec<f64> = chain.iter().zip(&moved).map(|(&u, r)| axes.lead(r) - axes.lead(&rects[u])).collect();
        shifts.insert(0, 0.0);
        shifts.push(0.0);
        let stretch = |(&i, by): (&usize, &[f64])| {
            let e = &edges[i];
            let on_line = |p: (f64, f64)| (axes.cross_of(p) - axes.cross_of(e.curves[0][0])).abs() < LEVEL;
            let ends =
                edges.iter().enumerate().filter(|&(o, _)| o != i).flat_map(|(_, o)| [o.curves[0][0], o.curves[o.curves.len() - 1][3]]);
            let joints: Vec<f64> = ends.filter(|&p| on_line(p)).map(|p| axes.main_of(p)).filter(|m| within(e, *m)).collect();
            stretched(e, [by[0], by[1]], &joints, axes)
        };
        let stretched: Option<Vec<LaidLine>> = links.iter().zip(shifts.windows(2)).map(stretch).collect();
        let Some(stretched) = stretched else { continue };
        // A text that moves with its edge stays off all else.
        let label_of = |e: &LaidEdge| e.label.as_ref().map(|(x, y, t)| label_rect(*x, *y, t, e.tone));
        let around = nest.node[first];
        let covers = |(&own, line): (&usize, &LaidLine)| {
            let Some(r) = line.label.as_ref().map(|(x, y, t)| label_rect(*x, *y, t, edges[own].tone)) else { return false };
            let others = || (0..edges.len()).filter(|&e| e != own && !links.contains(&e)).map(|e| &edges[e]);
            let texts = others().flat_map(|e| label_of(e).into_iter().chain(e.end_labels.iter().map(Text::rect)));
            let nodes = (0..rects.len()).filter(|u| !chain.contains(u)).map(|u| rects[u]);
            let boxes = nodes.chain(notes.iter().map(|n| n.sheet.rect)).chain(texts).chain(groups.iter().map(LaidGroup::title_patch));
            let on_border =
                groups.iter().enumerate().any(|(gr, l)| if nest.holds(gr, around) { !l.rect.contains(&r) } else { l.rect.intersects(&r) });
            on_border || boxes.into_iter().any(|o| o.intersects(&r)) || others().flat_map(|e| &e.curves).any(|c| meets(c, &r))
        };
        if links.iter().zip(&stretched).any(covers) {
            continue;
        }
        for (&u, r) in chain.iter().zip(moved) {
            rects[u] = r;
        }
        for (&e, LaidLine { curves, label }) in links.iter().zip(stretched) {
            edges[e].curves = curves;
            edges[e].label = label;
        }
    }
}

/// The part of an edge that moves with its nodes.
struct LaidLine {
    curves: Vec<Curve>,
    label: Option<(f64, f64, String)>,
}

/// A straight edge with its earlier end and its later one moved along it, and its label in the
/// middle. What is past the `joints`, where other edges join it, keeps its length. None where
/// the rest is too short.
fn stretched(e: &LaidEdge, [first, last]: [f64; 2], joints: &[f64], axes: Axes) -> Option<LaidLine> {
    let (a, b) = (axes.main_of(e.curves[0][0]), axes.main_of(e.curves[e.curves.len() - 1][3]));
    let (mut lo, mut hi) = (a.min(b), a.max(b));
    let middle = f64::midpoint(lo, hi);
    for &m in joints {
        if m < middle {
            lo = lo.max(m);
        } else {
            hi = hi.min(m);
        }
    }
    let grows = (hi + last - lo - first) / (hi - lo);
    let to = |m: f64| {
        if m <= lo {
            m + first
        } else if m >= hi {
            m + last
        } else {
            lo + first + (m - lo) * grows
        }
    };
    let moved = |p: (f64, f64)| axes.pt(to(axes.main_of(p)), axes.cross_of(p));
    let curves: Vec<Curve> = e.curves.iter().map(|c| c.map(moved)).collect();
    let middle = f64::midpoint(axes.main_of(curves[0][0]), axes.main_of(curves[curves.len() - 1][3]));
    let label = e.label.clone().map(|(x, y, text)| {
        let (x, y) = axes.pt(middle, axes.cross_of((x, y)));
        (x, y, text)
    });
    (grows > 0.0).then_some(LaidLine { curves, label })
}

/// Direction reversals across the flow, ignoring straight runs.
fn swings_back(e: &LaidEdge, down: bool) -> usize {
    let across: Vec<f64> =
        e.curves.iter().map(|c| if down { c[3].0 - c[0].0 } else { c[3].1 - c[0].1 }).filter(|d| d.abs() > 0.01).collect();
    across.windows(2).filter(|w| w[0] * w[1] < 0.0).count()
}

/// The curves of an edge that go across the flow as well as along it.
fn bends(e: &LaidEdge) -> usize {
    e.curves.iter().filter(|c| (c[0].0 - c[3].0).abs() > LEVEL && (c[0].1 - c[3].1).abs() > LEVEL).count()
}

/// Short lateral steps can look like rounding errors even on a route with few turns.
fn small_steps(e: &LaidEdge, axes: Axes) -> usize {
    let mut across = 0.0_f64;
    let mut count = 0;
    for c in &e.curves {
        let d = axes.cross_of(c[3]) - axes.cross_of(c[0]);
        if c[1] == c[0] && c[2] == c[3] && d == 0.0 {
            if across.abs() > LEVEL && across.abs() < JOG {
                count += 1;
            }
            across = 0.0;
        } else {
            across += d;
        }
    }
    count
}

pub fn layout(g: &Graph) -> Laid {
    let mut orders = Orders::default();
    let ordinary = arranged(g, &mut orders);
    // Each more layout takes its time.
    if g.nodes.len() >= 40 {
        return ordinary;
    }
    let mut better: Option<Laid> = None;
    let lays = vertices(g, Axes(g.direction)).1;
    let mut tried = vec![];
    for (main, hold) in [Main::Direct, Main::Chain].into_iter().flat_map(|main| [(main, Hold::Loose), (main, Hold::Firm)]) {
        let mut middle = continuations(g, &lays, main, hold);
        if middle.is_empty() {
            continue;
        }
        // What was worth it stays, and is held no less.
        let kept = orders.middle.clone();
        middle.extend(kept.iter().map(|(&side, was)| (side, InMiddle { edge: was.edge, hold: was.hold.max(hold) })));
        if middle == kept || tried.contains(&(main, middle.clone())) {
            continue;
        }
        if hold == Hold::Firm
            && (in_line(g, &middle, better.as_ref().unwrap_or(&ordinary))
                || tried.iter().any(|(m, was)| *m == main && pushes_nothing(g, &lays, &middle, was)))
        {
            continue;
        }
        tried.push((main, middle.clone()));
        // Try the same ordering with the main route centred. A straight
        // continuation is worth keeping only if it survives routing.
        orders.middle = middle;
        let trial = arranged(g, &mut orders);
        let original = better.as_ref().unwrap_or(&ordinary);
        if is_better(g, main, &lays, &orders.middle, &ordinary, original, &trial) {
            better = Some(trial);
        } else {
            orders.middle = kept;
        }
    }
    better.unwrap_or(ordinary)
}

/// Whether all that has the `middle` runs from box to box through it already, so that holding it firmly wins nothing.
/// Routed orthogonally, that may still straighten something else, so there it does not say.
fn in_line(g: &Graph, middle: &Middles, best: &Laid) -> bool {
    let centred = centred(g, best, Axes(g.direction));
    g.routing != Some(Routing::Orthogonal) && middle.values().all(|held| centred.contains(&held.edge))
}

/// Whether a layout that holds the `middle` is the one that held it as it `was` over again: the same edges
/// have it, and none of them may push others aside.
fn pushes_nothing(g: &Graph, lays: &[Lay], middle: &Middles, was: &Middles) -> bool {
    let edges = |m: &Middles| m.iter().map(|(&side, held)| (side, held.edge)).collect::<Vec<_>>();
    if g.routing != Some(Routing::Orthogonal) || edges(middle) != edges(was) {
        return false;
    }
    let mut lays = lays.to_vec();
    for (side, held) in middle {
        lays[held.edge].through[side.end.index()] = true;
    }
    !middle.values().any(|held| balance::may_push(&lays, &lays[held.edge]))
}

/// Whether a layout with the `middle` of some sides held for the `main` route is worth more than the one without.
fn is_better(g: &Graph, main: Main, lays: &[Lay], middle: &Middles, ordinary: &Laid, original: &Laid, trial: &Laid) -> bool {
    let turns = |l: &Laid| l.edges.iter().map(bends).sum::<usize>();
    let before = straight_through(g, original);
    let after = straight_through(g, trial);
    // Two newly aligned boxes can justify slightly wider gaps for gentle
    // curves. Keep the existing size bound for orthogonal routes.
    let curved = g.routing != Some(Routing::Orthogonal);
    let axes = Axes(g.direction);
    let disruptions =
        |l: &Laid| l.edges.iter().map(|e| if curved { swings_back(e, axes.down()) } else { small_steps(e, axes) }).sum::<usize>();
    let [was, now] = [original, trial].map(|l| centred(g, l, axes));
    // A curve that leads back beside a direct route has to swing out and back once the route is all in line, and may turn
    // once more for it. Each does so only once, and only for a route that is held.
    let around_line: Vec<usize> = match main {
        Main::Direct if curved => {
            let swings = |l: &Laid, i: usize| swings_back(&l.edges[i], axes.down());
            let held: BTreeSet<usize> = middle.values().map(|held| held.edge).collect();
            let not_held: BTreeSet<usize> = now.difference(&held).copied().collect();
            let other_way: BTreeSet<usize> = returns_along(lays, &not_held).chain(returns_along(lays, &was)).collect();
            returns_along(lays, &now)
                .filter(|i| !other_way.contains(i))
                .filter(|&i| swings(trial, i) > swings(original, i) && swings(original, i) <= swings(ordinary, i))
                .collect()
        }
        _ => vec![],
    };
    let turned = around_line.iter().filter(|&&i| bends(&trial.edges[i]) > bends(&original.edges[i])).count();
    let limit = if curved && after >= before + 2 { 1.02 } else { 1.0 };
    let lines_up = after > before
        && trial.w <= original.w * limit + LEVEL
        && trial.h <= original.h * limit + LEVEL
        && turns(trial) <= turns(original) + turned;
    // What the direct answer takes and then the chain is no more than a box together. What `lines_up` allows is apart from that.
    let fits = |now: f64, was: f64, ordinary: f64| now <= was.max(ordinary + node::one_line()) + LEVEL;
    let grows_by_a_box = || fits(trial.w, original.w, ordinary.w) && fits(trial.h, original.h, ordinary.h);
    // In a small picture there is seldom room left over for the direct answer of a choice to run
    // straight, so the detour may take a row of its own, wider gaps for the curves out to it, and
    // two turns more: one off the line and one back.
    let direct: BTreeSet<usize> = middle.values().map(|held| held.edge).filter(|&i| is_answer(g, &g.edges[i])).collect();
    let answers = || {
        let straightened = newly_straight(&direct, original, trial, axes);
        !straightened.is_empty()
            && grows_by_a_box()
            && turns(trial) <= turns(original) + 2 * straightened.len() + turned
            && bends_only_detours(lays, &straightened, original, trial, axes)
    };
    // One that is straight already, but off the middle of its boxes, is worth the room only where nothing bends for it.
    // If an earlier trial made it straight, it still has what is left of its two turns.
    let centres = || {
        was.is_subset(&now)
            && now.difference(&was).any(|i| middle.values().any(|held| held.edge == *i) && is_answer(g, &g.edges[*i]))
            && grows_by_a_box()
            && turns(trial) <= turns(original).max(turns(ordinary) + 2 * newly_straight(&direct, ordinary, trial, axes).len()) + turned
            && bends_only_detours(lays, &[], original, trial, axes)
    };
    // What goes around a chain that is all in line now.
    let around = match main {
        Main::Direct => BTreeSet::new(),
        Main::Chain => {
            let chain_in_line = |way: &WayPast| {
                let steps = ways_beside(lays, way);
                !steps.is_empty() && steps.is_subset(&now)
            };
            past_chain(lays, middle).into_iter().filter(chain_in_line).collect()
        }
    };
    let worth_it = match main {
        Main::Direct => lines_up || answers() || centres(),
        // An arrow can run straight into a box that is off the line, so here the boxes are asked. What
        // goes around may take two turns for it, and the gaps the room of a box. A straight shortcut,
        // or a straight arrow on the shorter route, bends for the chain, but no other does, nor one that leads back.
        Main::Chain => {
            let gives_way = |i: usize| lays[i].forward && around.iter().any(|way| way.edges.contains(&i));
            now.len() > was.len()
                && was.is_subset(&now)
                && grows_by_a_box()
                && turns(trial) <= turns(original) + 2 * around.len()
                && (0..g.edges.len()).all(|i| !runs_level(&original.edges[i], axes) || runs_level(&trial.edges[i], axes) || gives_way(i))
        }
    };
    worth_it
        // A curve around the chain swings out and back once too.
        && disruptions(trial) <= disruptions(original) + if curved { around.len() + around_line.len() } else { 0 }
        && trial.labels_on_lines() <= original.labels_on_lines()
        && trial.crossings() <= original.crossings()
}

/// The edges that lead back past other boxes, from one end to the other of a route that is all `in_line`.
fn returns_along<'a>(lays: &'a [Lay], in_line: &'a BTreeSet<usize>) -> impl Iterator<Item = usize> + 'a {
    let joined = |from: usize, to: usize| {
        let (mut seen, mut next) = (BTreeSet::new(), vec![from]);
        while let Some(at) = next.pop() {
            if at == to {
                return true;
            }
            if seen.insert(at) {
                next.extend(in_line.iter().map(|&i| &lays[i]).filter(|lay| lay.a == at).map(|lay| lay.b));
            }
        }
        false
    };
    (0..lays.len()).filter(move |&i| !lays[i].forward && lays[i].chain.len() > 1 && joined(lays[i].a, lays[i].b))
}

/// The ways past some steps of a chain, or back over them, that has the `middle` beside them.
fn past_chain(lays: &[Lay], middle: &Middles) -> BTreeSet<WayPast> {
    let sides = edges_by_side(lays);
    let long = (0..lays.len()).filter(|&i| lays[i].chain.len() > 1);
    long.map(|i| WayPast::through(lays, &sides, i))
        .filter(|way| !way.is_answer(lays) && way.sides.iter().any(|side| middle.contains_key(side)))
        .collect()
}

/// The edges on the ways along the arrows between the two boxes where a way past them starts and ends, but for its own.
fn ways_beside(lays: &[Lay], way: &WayPast) -> BTreeSet<usize> {
    let [first, last] = way.sides.map(|side| side.node);
    let forward = || (0..lays.len()).filter(|&i| lays[i].forward);
    let reached = |start: usize, end: End| {
        let (mut seen, mut next) = (BTreeSet::from([start]), vec![start]);
        while let Some(at) = next.pop() {
            for lay in forward().map(|i| &lays[i]) {
                let (near, far) = if end == End::Leaving { (lay.a, lay.b) } else { (lay.b, lay.a) };
                if near == at && seen.insert(far) {
                    next.push(far);
                }
            }
        }
        seen
    };
    let (after, before) = (reached(first, End::Leaving), reached(last, End::Arriving));
    forward().filter(|i| !way.edges.contains(i)).filter(|&i| after.contains(&lays[i].a) && before.contains(&lays[i].b)).collect()
}

/// The edges that run straight from the middle of one box to the middle of the other.
fn centred(g: &Graph, l: &Laid, axes: Axes) -> BTreeSet<usize> {
    let middle = |id: &str| axes.centre(&l.nodes.iter().find(|n| n.node.id == id).expect("an edge joins two nodes").rect);
    let on = |e: &Edge, at: f64| [&e.from, &e.to].iter().all(|id| (middle(id) - at).abs() < LEVEL);
    let through = |i: &usize| runs_straight(&l.edges[*i], axes) && on(&g.edges[*i], axes.cross_of(l.edges[*i].curves[0][0]));
    (0..g.edges.len()).filter(through).collect()
}

/// Those of the edges that bend in the one layout and run straight in the other.
fn newly_straight(edges: &BTreeSet<usize>, original: &Laid, trial: &Laid, axes: Axes) -> Vec<usize> {
    edges.iter().copied().filter(|&i| !runs_straight(&original.edges[i], axes) && runs_straight(&trial.edges[i], axes)).collect()
}

/// Whether every edge that runs along one line in the original does so in the trial too, one that
/// leads back as well, but for those on a way around one of the `direct` edges, which has to turn
/// off its line and back.
fn bends_only_detours(lays: &[Lay], direct: &[usize], original: &Laid, trial: &Laid, axes: Axes) -> bool {
    let around: BTreeSet<usize> = direct.iter().flat_map(|&i| ways_beside(lays, &WayPast::edge(lays, i))).collect();
    let level = |l: &Laid, i: usize| runs_level(&l.edges[i], axes);
    (0..lays.len()).all(|i| !level(original, i) || level(trial, i) || around.contains(&i))
}

/// Whether an edge ends further along the arrows than it starts.
fn runs_forward(e: &LaidEdge, axes: Axes) -> bool {
    axes.main_of(e.curves[e.curves.len() - 1][3]) > axes.main_of(e.curves[0][0])
}

/// Whether an edge runs forward along one line all the way.
fn runs_straight(e: &LaidEdge, axes: Axes) -> bool {
    runs_forward(e, axes) && runs_level(e, axes)
}

/// Whether an edge runs along one line all the way, forward or back.
fn runs_level(e: &LaidEdge, axes: Axes) -> bool {
    let start = axes.cross_of(e.curves[0][0]);
    e.curves.iter().flatten().all(|&p| (axes.cross_of(p) - start).abs() < LEVEL)
}

/// Whether an edge is one answer of a choice: it leaves a diamond. One that only skips a step of a
/// chain is not, and the chain keeps the line. Labels do not tell the two apart: data has them too.
fn is_answer(g: &Graph, edge: &Edge) -> bool {
    g.nodes.iter().any(|n| n.id == edge.from && n.face.shape == Shape::Diamond)
}

/// Count boxes where the incoming and outgoing arrows share one straight line.
fn straight_through(g: &Graph, l: &Laid) -> usize {
    let axes = Axes(g.direction);
    let mut entering = BTreeMap::new();
    let mut leaving = BTreeMap::new();
    for (edge, line) in g.edges.iter().zip(&l.edges) {
        if runs_straight(line, axes) {
            let at = axes.cross_of(line.curves[0][0]);
            entering.entry(&edge.to).or_insert_with(Vec::new).push(at);
            leaving.entry(&edge.from).or_insert_with(Vec::new).push(at);
        }
    }
    entering
        .into_iter()
        .filter(|(u, ins)| leaving.get(u).is_some_and(|outs| ins.iter().any(|a| outs.iter().any(|b| (a - b).abs() < LEVEL))))
        .count()
}

fn arranged(g: &Graph, orders: &mut Orders) -> Laid {
    let mut counted = |ordering: Ordering, placing: Placing| Counted::new(laid_with(g, ordering, placing, orders));
    let best = counted(Ordering::Moved, Placing::Balanced);
    if best.tangles == 0 {
        return best.laid;
    }
    // A line that goes straight, or a box in the middle, is not worth one more place to follow a line through.
    let best = best.or_less_tangled(counted(Ordering::Moved, Placing::ClosedUp));
    if g.groups.is_empty() {
        return best.laid;
    }
    // Nor does an order with few crossings stay so where lines have to go around the groups.
    let swept = counted(Ordering::Swept, Placing::ClosedUp);
    if swept.tangles >= best.tangles {
        return best.laid;
    }
    counted(Ordering::Swept, Placing::Balanced).or_less_tangled(swept).laid
}

/// A layout that may be the one drawn, with its `Laid::tangles`: to count them takes a while in a large picture.
struct Counted {
    laid: Laid,
    tangles: usize,
}

impl Counted {
    fn new(laid: Laid) -> Counted {
        Counted { tangles: laid.tangles(), laid }
    }
    /// The other one, where that has fewer tangles.
    fn or_less_tangled(self, other: Counted) -> Counted {
        if other.tangles < self.tangles { other } else { self }
    }
}

/// The layout with its boxes placed so.
fn laid_with(g: &Graph, ordering: Ordering, placing: Placing, orders: &mut Orders) -> Laid {
    // Where an edge goes through a group it has nothing to do with, the layout runs again
    // with each edge kept on one side of the groups it runs beside. Only there: most edges
    // find their own way around, and a picture without the trouble is better left alone.
    // Where the arrows run down, one may be drawn through a group's title, and gets room
    // under it. The layout runs again until no more are.
    let mut room = Room { ordering, placing, ..Room::default() };
    loop {
        let laid = widened_layout(g, &mut room, orders);
        if room.sides == Sides::Pulled && laid.enters_a_group(g) {
            // Another picture altogether: what was found about this one is not so there.
            room = Room { sides: Sides::Kept, ordering, placing, ..Room::default() };
            continue;
        }
        let mut found = false;
        if Axes(g.direction).down() {
            for (gr, _) in g.groups.iter().zip(&laid.groups).filter(|(_, l)| laid.passes(l)) {
                found |= room.passed.insert(&gr.id);
            }
        }
        if !found {
            return laid;
        }
    }
}

/// The layout with the `room` found needed at the titles, and its gaps as wide as they need.
fn widened_layout<'g>(g: &'g Graph, room: &mut Room<'g>, orders: &mut Orders) -> Laid {
    // Routed orthogonally, a gap between layers needs room for its lanes; cross
    // positions do not depend on how far apart the layers are, so a second pass
    // with the gaps widened routes the same turns.
    room.gaps.clear();
    let (laid, short) = layout_with(g, room, orders);
    if short.iter().all(|s| *s <= 0.0) {
        return laid;
    }
    room.gaps = short;
    layout_with(g, room, orders).0
}

impl LaidGroup {
    /// The tone whose tint its title stands on: its own, or where that has none the one under it.
    fn behind_title(&self) -> Tone {
        self.under.filter(|_| svg::paint(self.tone).is_none()).unwrap_or(self.tone)
    }

    /// Where the title goes: its top left corner.
    fn title_at(&self) -> (f64, f64) {
        (self.rect.x + self.side, self.rect.y + 8.0)
    }
    /// The patch behind the title, which hides what is under it.
    fn title_patch(&self) -> Rect {
        let (x, y) = self.title_at();
        let (w, h) = svg::block_size(&self.title, Role::Group);
        let [x, y, w, h] = svg::patch_of([x, y, w, h]);
        Rect { x, y, w, h }
    }
}

impl Laid {
    /// Whether an edge is drawn through a group's title, which hides it there.
    fn passes(&self, group: &LaidGroup) -> bool {
        self.edges.iter().flat_map(|e| &e.curves).any(|c| meets(c, &group.title_patch()))
    }
    /// How many labels have another edge's line behind them.
    fn labels_on_lines(&self) -> usize {
        let covers = |(i, e): (usize, &LaidEdge)| {
            let r = e.label.as_ref().map(|(x, y, t)| label_rect(*x, *y, t, e.tone));
            r.is_some_and(|r| self.edges.iter().enumerate().any(|(k, o)| k != i && o.curves.iter().any(|c| meets(c, &r))))
        };
        self.edges.iter().enumerate().filter(|&e| covers(e)).count()
    }
    /// How often an edge is hard to follow: where another crosses it, or goes behind its label.
    fn tangles(&self) -> usize {
        self.crossings() + self.labels_on_lines()
    }
    /// How often two edges cross, each curve taken as eight straight pieces. Two that share a
    /// marker meet in front of it, which is no crossing.
    fn crossings(&self) -> usize {
        // Which side of the line from a to b the point p is on.
        let side = |a: (f64, f64), b: (f64, f64), p: (f64, f64)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        // Where two pieces cross. A point right on the other line counts as on the one side of it, so that lines
        // that cross where two pieces meet do so once. Two that lie on each other, but for rounding, do not.
        let cross = |&[a, b]: &[(f64, f64); 2], &[c, d]: &[(f64, f64); 2]| {
            let (from_c, from_d) = (side(a, b, c), side(a, b, d));
            let across = (b.0 - a.0) * (d.1 - c.1) - (b.1 - a.1) * (d.0 - c.0);
            let long = (b.0 - a.0).hypot(b.1 - a.1) * (d.0 - c.0).hypot(d.1 - c.1);
            let parted = |p: f64, q: f64| (p < 0.0) != (q < 0.0);
            let crosses = across.abs() > 1e-6 * long && parted(from_c, from_d) && parted(side(c, d, a), side(c, d, b));
            let part = from_c / (from_c - from_d);
            crosses.then_some((c.0 + (d.0 - c.0) * part, c.1 + (d.1 - c.1) * part))
        };
        // What is of no length crosses nothing.
        let pieces = |c: &Curve| -> Vec<[(f64, f64); 2]> {
            let points: Vec<(f64, f64)> = (0..=8).map(|k| on_curve(c, f64::from(k) / 8.0)).collect();
            points.windows(2).map(|w| [w[0], w[1]]).filter(|[a, b]| a != b).collect()
        };
        let cut = |e: &LaidEdge| {
            let curves: Vec<_> = e.curves.iter().map(|c| Cut::new(pieces(c), c.iter().copied())).collect();
            Cut::new(curves, e.curves.iter().flatten().copied())
        };
        let near = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).hypot(p.1 - q.1) < STUB;
        // Where an edge joins the one that draws its marker. What else crosses the two there crosses that one too.
        let joints = |e: &LaidEdge| {
            let ends = [e.joins.tail.map(|_| e.curves[0][0]), e.joins.head.map(|_| e.curves[e.curves.len() - 1][3])];
            ends.into_iter().flatten()
        };
        let edges: Vec<_> = self.edges.iter().map(|e| (e, cut(e))).collect();
        let mut count = 0;
        for (i, (a, of_a)) in edges.iter().enumerate() {
            for (b, of_b) in edges[i + 1..].iter().filter(|(_, of_b)| !of_a.apart(of_b)) {
                let met: Vec<(f64, f64)> = joints(a).chain(joints(b)).collect();
                let free = |at: &(f64, f64)| !met.iter().any(|&m| near(m, *at));
                for p in &of_a.parts {
                    for q in of_b.parts.iter().filter(|q| !p.apart(q)) {
                        count += p.parts.iter().map(|p| q.parts.iter().filter_map(|q| cross(p, q)).filter(free).count()).sum::<usize>();
                    }
                }
            }
        }
        count
    }
    /// Whether an edge goes through the box of a group that holds neither of its ends.
    fn enters_a_group(&self, g: &Graph) -> bool {
        let nest = Nest::new(g);
        self.groups.iter().enumerate().any(|(gr, l)| {
            let members: BTreeSet<&str> =
                g.nodes.iter().zip(&nest.node).filter(|&(_, &inner)| nest.holds(gr, inner)).map(|(n, _)| n.id.as_str()).collect();
            let passing = g.edges.iter().zip(&self.edges).filter(|(e, _)| ![&e.from, &e.to].iter().any(|id| members.contains(id.as_str())));
            passing.flat_map(|(_, e)| &e.curves).any(|c| meets(c, &l.rect))
        })
    }
}

/// A curve or an edge, cut up once for all it is held against, with the box around it.
struct Cut<T> {
    parts: T,
    min: (f64, f64),
    max: (f64, f64),
}

impl<T> Cut<T> {
    fn new(parts: T, points: impl Iterator<Item = (f64, f64)>) -> Cut<T> {
        let none = ((f64::INFINITY, f64::INFINITY), (f64::NEG_INFINITY, f64::NEG_INFINITY));
        let (min, max) = points.fold(none, |(lo, hi), p| ((lo.0.min(p.0), lo.1.min(p.1)), (hi.0.max(p.0), hi.1.max(p.1))));
        Cut { parts, min, max }
    }
    /// Whether the boxes around the two do not meet.
    fn apart(&self, o: &Cut<T>) -> bool {
        self.max.0 < o.min.0 || o.max.0 < self.min.0 || self.max.1 < o.min.1 || o.max.1 < self.min.1
    }
}

/// Whether a curve goes through a box: it does not where its four points are all to
/// one side; else each half of it is asked, down to a tenth of a pixel.
fn meets(c: &Curve, r: &Rect) -> bool {
    let (x0, x1) = c.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
    let (y0, y1) = c.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    if x1 <= r.x || r.x + r.w <= x0 || y1 <= r.y || r.y + r.h <= y0 {
        return false;
    }
    if (x1 - x0).max(y1 - y0) < 0.1 {
        return true;
    }
    let mid = |a: (f64, f64), b: (f64, f64)| (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1));
    let (a, b, d) = (mid(c[0], c[1]), mid(c[1], c[2]), mid(c[2], c[3]));
    let (e, f) = (mid(a, b), mid(b, d));
    let m = mid(e, f);
    meets(&[c[0], a, e, m], r) || meets(&[m, f, d, c[3]], r)
}

/// The layout, with the `room` found needed so far; and how much each gap falls
/// short of the room its lanes need.
fn layout_with(g: &Graph, room: &mut Room, orders: &mut Orders) -> (Laid, Vec<f64>) {
    let axes = Axes(g.direction);
    let routing = g.routing.unwrap_or(Routing::Curved);
    let orth = routing == Routing::Orthogonal;
    // A group's title sits before its nodes on the cross axis when the arrows run
    // right (above them); when they run down, the band must be as wide as it.
    let title_room = if axes.down() { 0.0 } else { title_room(g) };

    let (mut v, mut lays) = vertices(g, axes);
    for (side, held) in &orders.middle {
        lays[held.edge].through[side.end.index()] = true;
        lays[held.edge].firm |= held.hold == Hold::Firm;
    }
    if room.placed.is_none() {
        // It may take half of what is left, so that there is some for each that comes after it.
        let given = orders.work / 2;
        let mut work = given;
        let Ordered { rows, bands, cross } = orders.of(g, &v, room, axes, title_room);
        let mut cross = cross.clone();
        // Where an edge leaves its box depends on what is beside it there, so a second time is for the first's changes.
        let mut was = vec![];
        let rounds = if room.placing == Placing::Balanced { BALANCING_ROUNDS } else { 0 };
        for _ in 0..rounds {
            let off = off_middle(g, &v, &lays, &cross, axes, routing);
            let same = |a: &[balance::Off; 2], b: &[balance::Off; 2]| {
                a.iter().zip(b).all(|(a, b)| (a.from - b.from).abs().max((a.to - b.to).abs()) < LEVEL)
            };
            if was.len() == off.len() && was.iter().zip(&off).all(|(a, b)| same(a, b)) {
                break;
            }
            balance::balance(&v, &lays, &off, bands, title_room, routing, balance::Arranging { cross: &mut cross, work: &mut work });
            was = off;
        }
        room.placed = Some(Placed { rows: rows.clone(), cross });
        orders.work -= given - work;
    }
    let room = &*room;
    let Placed { rows, cross } = room.placed.as_ref().expect("placed above, if not before");
    let depths = main_positions(g, &mut v, room, axes);
    let (mut rects, groups, shift) = boxes(g, &v, &depths, cross, room, axes);
    let gaps = Gaps::new(&depths, shift);

    let mut ends = attach(g, &lays, &rects, axes, routing);
    let clear = Clear { g, v: &v, rows, groups: &groups, axes, title_room, sides: room.sides };
    let placed: Vec<f64> = rects.iter().map(|r| axes.centre(r)).collect();
    level_waypoints(&clear, &lays, &ends, &mut rects);
    if orth {
        straighten_join(&clear, &lays, &mut ends, &mut rects);
    }
    level_ends(&clear, &lays, &mut ends, &mut rects);
    mirror_branch(&clear, &lays, &mut ends, &mut rects);
    if orth {
        untangle(&clear, &lays, &mut ends, &mut rects);
    } else {
        points_on_slopes(&clear, &lays, &ends, &placed, &mut rects);
        level_returns(&clear, &lays, &ends, &mut rects);
    }
    let mut paths = points(g, &v, &lays, &ends, &rects, &gaps, axes);
    past_groups(&v.nest, &lays, &ends, &groups, &mut paths, axes);
    let (polys, short) = if orth {
        let (lane, short) = lanes(g, &lays, &ends, &paths, &gaps, &groups);
        (Some(polylines(g, &lays, &ends, &paths, &lane)), short)
    } else {
        (None, steepness(&paths, &gaps))
    };
    let mut edges = laid_edges(g, &lays, &ends, &rects, &paths, polys.as_deref(), axes);

    let notes: Vec<LaidNote> = v
        .notes()
        .zip(&g.notes)
        .map(|((u, node), n)| {
            let (from, to) = (axes.across(&rects[node]).1, axes.across(&rects[u]).0);
            let mid = axes.mid(&rects[u]);
            LaidNote { sheet: Sheet::new(&n.text, n.tone, rects[u]), tie: [axes.pt(mid, from), axes.pt(mid, to)] }
        })
        .collect();
    rects.truncate(v.real);
    let boxes: Vec<Rect> = rects.iter().chain(notes.iter().map(|n| &n.sheet.rect)).copied().collect();
    if !orth {
        clear_labels(g, &lays, &mut edges, &boxes, &groups, axes);
    }
    let lined = Parts {
        rects,
        edges,
        notes,
        groups,
        #[cfg(test)]
        shared: Shared::AcrossGroups,
    };
    let parts = lined.or_tighter(g, axes);
    let (w, h) = parts.size();
    #[cfg(test)]
    let shared = parts.shared;
    let Parts { rects, edges, notes, groups, .. } = parts;
    let nodes = g.nodes.iter().cloned().zip(rects).map(|(node, rect)| LaidNode { rect, node }).collect();
    let laid = Laid {
        w,
        h,
        nodes,
        groups,
        edges,
        notes,
        #[cfg(test)]
        shared,
        #[cfg(test)]
        placed_by: (room.ordering, room.placing, room.sides, orders.middle.clone()),
    };
    (laid, short)
}

impl Picture for Laid {
    fn size(&self) -> (f64, f64) {
        (self.w, self.h)
    }

    fn draw(&self, s: &mut Svg, dx: f64, dy: f64) {
        let l = self;
        for LaidGroup { rect: r, tone, under, .. } in &l.groups {
            let at = [r.x + dx, r.y + dy, r.w, r.h];
            // Its tint is not laid over another group's, where the two would be too dark for the texts.
            if under.is_some() && svg::paint(*tone).is_some() {
                s.ground(at, GROUP_CORNER);
            }
            s.border(at, GROUP_CORNER, *tone);
        }
        for e in &l.edges {
            let p = |(x, y): (f64, f64)| format!("{} {}", svg::n(x + dx), svg::n(y + dy));
            let curves = e.line();
            let mut d = format!("M{}", p(curves[0][0]));
            for c in &curves {
                // Writing to a `String` cannot fail.
                let _ = write!(d, " C{} {} {}", p(c[1]), p(c[2]), p(c[3]));
            }
            let length = curves.iter().map(shaft::curve_length).sum();
            s.arrow(&Shaft { d, length, joins: e.joins }, e.tone, e.style, e.marks);
        }
        for LaidNode { rect: r, node: n } in &l.nodes {
            node::draw(&n.face, r, s, dx, dy);
        }
        for n in &l.notes {
            let [from, to] = n.tie.map(|(x, y)| format!("{} {}", svg::n(x + dx), svg::n(y + dy)));
            // As a style, which a muted outline's dashes do not override as they would an attribute.
            s.raw(&format!(
                r#"<path class="box t-{}" d="M{from}L{to}" style="stroke-dasharray:{TIE_DASH}"/>"#,
                svg::tone_class(n.sheet.tone)
            ));
            n.sheet.draw(s, dx, dy);
        }
        for g in &l.groups {
            let (x, y) = g.title_at();
            s.group_title(x + dx, y + dy, &g.title, g.behind_title());
        }
        for e in &l.edges {
            if let Some((x, y, t)) = &e.label {
                s.knockout_text(x + dx, y + dy, t, e.tone);
            }
            for t in &e.end_labels {
                t.draw(s, dx, dy);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::testing::{Rng, line};
    use crate::source::parse;

    fn laid(src: &str) -> Laid {
        layout(&parse(&format!("flow\ntitle: t\n{src}")).unwrap().into_graph())
    }

    /// The graph with its nodes in the order of `ids`. In a source a group's nodes come
    /// together, and the layout must not lean on that.
    fn in_order(mut g: Graph, ids: &[&str]) -> Graph {
        let place = |id: &str| ids.iter().position(|i| *i == id).expect("`ids` names every node");
        for n in &mut g.notes {
            n.on = place(&g.nodes[n.on].id);
        }
        g.nodes.sort_by_key(|n| place(&n.id));
        g
    }

    /// As `laid`, with the nodes in the order of `ids`.
    fn laid_in_order(ids: &[&str], src: &str) -> Laid {
        layout(&in_order(parse(&format!("flow\ntitle: t\n{src}")).unwrap().into_graph(), ids))
    }

    fn at<'a>(l: &'a Laid, id: &str) -> &'a Rect {
        &l.nodes.iter().find(|n| n.node.id == id).unwrap().rect
    }

    #[test]
    fn checkout_continues_straight_beside_the_review_and_settlement() {
        for routing in ["curved", "orthogonal"] {
            let src = include_str!("../examples/checkout.diagram").replace("flow\n", &format!("flow\nrouting: {routing}\n"));
            let g = parse(&src).unwrap().into_graph();
            let l = layout(&g);
            let y = Axes(g.direction).centre(at(&l, "api"));
            for (from, to) in [("web", "api"), ("api", "pay"), ("pay", "risk"), ("risk", "bank")] {
                let i = g.edges.iter().position(|e| e.from == from && e.to == to).unwrap();
                assert!(l.edges[i].curves.iter().flatten().all(|p| (p.1 - y).abs() < LEVEL), "{from} -> {to}");
            }
            assert!(l.crossings() <= 1);
        }
    }

    #[test]
    fn checkout_return_labels_sit_between_the_bends() {
        let g = parse(include_str!("../examples/checkout.diagram")).unwrap().into_graph();
        let l = layout(&g);
        for name in ["refused", "tracking", "settled"] {
            let i = g.edges.iter().position(|e| e.label.as_deref() == Some(name)).unwrap();
            let e = &l.edges[i];
            let (x, y, _) = e.label.as_ref().unwrap();
            let mut flat = e.curves.iter().filter(|c| c.iter().all(|p| (p.1 - y).abs() < LEVEL));
            let start = flat.next().expect(name)[0].0;
            let end = flat.next_back().expect(name)[3].0;
            assert!((x - start.midpoint(end)).abs() < LEVEL, "{name}");
            assert!(start - end > at(&l, "queue").w, "{name}");
            assert_eq!(swings_back(e, false), 1, "{name}");
        }
        assert_eq!(l.labels_on_lines(), 0);
    }

    #[test]
    fn checkout_mirrors_the_two_queue_branches_beside_the_tracking_return() {
        for routing in ["curved", "orthogonal"] {
            let src = include_str!("../examples/checkout.diagram").replace("flow\n", &format!("flow\nrouting: {routing}\n"));
            let g = parse(&src).unwrap().into_graph();
            let l = layout(&g);
            let centre = |id| Axes(g.direction).centre(at(&l, id));
            let [mail, ship] = ["mail", "ship"].map(|id| {
                let i = g.edges.iter().position(|e| e.from == "queue" && e.to == id).unwrap();
                let curves = &l.edges[i].curves;
                let y = curves[0][0].1;
                assert!(curves.iter().flatten().all(|p| (p.1 - y).abs() < LEVEL));
                assert!((centre(id) - y).abs() <= at(&l, id).h / 2.0 - 6.0 + LEVEL);
                y
            });
            assert!((mail.midpoint(ship) - centre("queue")).abs() < LEVEL);
        }
    }

    #[test]
    fn a_route_through_two_review_boxes_can_leave_the_direct_line_clear() {
        let src = include_str!("../examples/checkout.diagram")
            .replace("flow\n", "flow\nrouting: orthogonal\n")
            .replace("\nreview [warn]:", "\nfraud: Fraud check\nreview [warn]:")
            .replace("risk -> review", "risk -> fraud")
            .replace("review -> bank", "fraud -> review\nreview -> bank");
        let g = parse(&src).unwrap().into_graph();
        let normal = arranged(&g, &mut Orders::default());
        let trial = layout(&g);
        assert!(straight_through(&g, &trial) > straight_through(&g, &normal));
        assert!(trial.crossings() <= normal.crossings());
    }

    /// Whether the edge between the two runs along one line in the layout of `src`.
    fn is_straight(src: &str, from: &str, to: &str) -> bool {
        let g = parse(&format!("flow\ntitle: t\n{src}")).unwrap().into_graph();
        let i = g.edges.iter().position(|e| e.from == from && e.to == to).unwrap();
        runs_straight(&layout(&g).edges[i], Axes(g.direction))
    }

    const CHOICE: &str = "shop\nlarge [diamond]\nreview\npack\nhome\nshop -> large\nlarge -> pack: no\nlarge -> review: yes\n\
        review -> pack\npack -> home\n";

    #[test]
    fn the_direct_answer_runs_straight_in_a_small_picture() {
        let longer = CHOICE.replace("review -> pack", "sign\nreview -> sign\nsign -> pack");
        // It is the diamond that makes it a choice, not what is on its arrows.
        let unlabelled = CHOICE.replace("pack: no", "pack");
        // Going down, the gaps get wider too, for the curves out to a wide box.
        let wide = format!("direction: down\n{}", CHOICE.replace("\nreview\n", "\nreview: Manual review by the finance team\n"));
        // On a tall diamond both arrows start level, so the detour gets both its turns anew.
        let tall = CHOICE.replace("[diamond]", "[diamond]: Is the order larger than the ones that we pack without a review?");
        for src in [CHOICE, &longer, &unlabelled, &format!("direction: down\n{CHOICE}"), &wide, &tall] {
            for (from, to) in [("shop", "large"), ("large", "pack"), ("pack", "home")] {
                assert!(is_straight(src, from, to), "{from} -> {to} in\n{src}");
            }
        }
        let two = "a\nb [diamond]\nc\nd [diamond]\ne\nf\na -> b\nb -> d: no\nb -> c: yes\nc -> d\nd -> f: yes\nd -> e: no\ne -> f\n";
        for (from, to) in [("a", "b"), ("b", "d"), ("d", "f")] {
            assert!(is_straight(two, from, to), "{from} -> {to}");
        }
    }

    /// The sides that a layout for the `main` route holds the middle of.
    fn middles(g: &Graph, main: Main) -> Middles {
        continuations(g, &vertices(g, Axes(g.direction)).1, main, Hold::Firm)
    }

    /// Whether the layout of `src` is the ordinary one, with no direct route centred, though it could have been.
    fn stays_ordinary(src: &str) -> bool {
        let g = parse(&format!("flow\ntitle: t\n{src}")).unwrap().into_graph();
        assert!(!middles(&g, Main::Direct).is_empty(), "nothing to try in\n{src}");
        layout(&g).placed_by.3.is_empty()
    }

    #[test]
    fn a_direct_answer_gets_a_box_of_room_and_two_turns() {
        // Three boxes side by side with the answer, going down, would take 45 px across.
        let across = "direction: down\na: Request\nv [diamond]: Valid?\nb: Charge card\nc: Send receipt\nd: Ship\ne: Done\n\
            a -> v\nv -> b: yes\nb -> c\nc -> d\nd -> e\nv -> e: no\n";
        assert!(stays_ordinary(across), "{across}");
        // Room for it, but the detour would need a bend more than its two.
        let turns = "routing: orthogonal\ndirection: down\nn0: Order\nn1: Order\nn2: Pack\nn3 [diamond]: Order\nn4: Pack\nn5: Notify customer\n\
            n6: Order\nx: Config\ny: Side log\nn0 -> n1\nn1 -> n2\nn2 -> n3\nn3 -> n4\nn4 -> n5\nn5 -> n6\nn3 -> n5: no\nn1 -> n3\n\
            x -> n2\nn0 -> y\n";
        assert!(!is_straight(turns, "n3", "n5"), "{turns}");
    }

    #[test]
    fn a_direct_answer_leaves_the_rest_in_line() {
        // With `n0 -> n3` straight, all after `n3` would go up a row, and `n3 -> n4` bend.
        let src = "group g\n  n0 [diamond]: Manual review\n  n1: Queue\n  n2 [diamond]: Order\n  n3: Notify customer\nn4: Fraud check\n\
            n5: Pack\nn6: Sign off\ny: Config\nn0 -> n1: yes\nn1 -> n2\nn2 -> n3: yes\nn3 -> n4\nn4 -> n5\nn5 -> n6\nn0 -> n3: no\n\
            n2 -> n5: no\ny -> n3\n";
        for (from, to) in [("n3", "n4"), ("n4", "n5"), ("n5", "n6")] {
            assert!(is_straight(src, from, to), "{from} -> {to}");
        }
    }

    #[test]
    fn a_direct_answer_leaves_a_straight_return_straight() {
        let upstream = "edit: Edit\n  note: a draft\nsave: Save\nok [diamond]: Valid?\nfix: Fix\ndone: Done\nedit -> save\nsave -> edit\n\
            save -> ok\nok -> fix: no\nfix -> done\nok -> done: yes\n";
        // Beside the detour too: the way there may bend, and the way back not.
        let beside = "ask [diamond]: Large?\nsign: Sign\npack: Pack\nship: Ship\nask -> sign: yes\nsign -> pack\npack -> sign\n\
            ask -> pack: no\npack -> ship\n";
        assert!(stays_ordinary(beside), "{beside}");
        let g = parse(&format!("flow\ntitle: t\n{upstream}")).unwrap().into_graph();
        let l = layout(&g);
        assert!(on_one_line(&g, &l, &["edit", "save", "ok", "done"].map(String::from)));
        let back = g.edges.iter().position(|e| e.from == "save" && e.to == "edit").unwrap();
        assert!(runs_level(&l.edges[back], Axes(g.direction)));
    }

    #[test]
    fn a_direct_answer_puts_no_line_behind_a_label_and_swings_none_back() {
        let behind = "n0 [cylinder]: Fraud check 0\nn1 [diamond]: Pack 1\nn2: Log 2\nn3: Archive 3\nn4 [diamond]: Close 4\nn5: Notify customer 5\n\
            n6: Manual review 6\n  tag: service\nn7 [round]: Bank 7\nn8: Update the stock levels 8\nn0 -- '1..*' n1\n\
            n1 -> n2: too large to handle\nn2 -> n3\nn3 -> n4\nn4 -> n5: too large to handle\nn5 -> n6: retry\nn6 -> n7\n\
            n7 ..> n8\nn1 -> n4 [bad]: other\nn1 -> n5: no\nn4 -> n8: other\n";
        let swings = "direction: down\nn0: Refund 0\nn1 [diamond]: Update the stock levels 1\nn2 [diamond]: Order 2\n  tag: service\n\
            n3: Valid? 3\nn0 -> n1\nn1 -> n2\nn2 -> n3: yes\nn1 -> n3: other\nn2 ..> n0\n";
        for src in [behind, swings] {
            assert!(stays_ordinary(src), "{src}");
        }
    }

    #[test]
    fn each_direct_answer_gets_two_turns_of_its_own() {
        // On a tall diamond both arrows start level, so each detour gets both its turns anew.
        let tall = "Is the order larger than the ones that we pack without a review?";
        let two = format!(
            "a\nb [diamond]: {tall}\nc\nd [diamond]: {tall}\ne\nf\na -> b\nb -> d: no\nb -> c: yes\nc -> d\nd -> f: yes\nd -> e: no\ne -> f\n"
        );
        for (from, to) in [("b", "d"), ("d", "f")] {
            assert!(is_straight(&two, from, to), "{from} -> {to}");
        }
    }

    #[test]
    fn an_orthogonal_answer_that_shares_an_arrowhead_runs_straight() {
        let src = format!("routing: orthogonal\n{CHOICE}");
        for (from, to) in [("shop", "large"), ("large", "pack"), ("pack", "home")] {
            assert!(is_straight(&src, from, to), "{from} -> {to}");
        }
    }

    #[test]
    fn a_direct_answer_that_is_straight_already_goes_to_the_middle() {
        let src = "flow\ntitle: t\na [diamond]: Order\nb: Order\nc [diamond]: Order\nd [diamond]: Order\nx: Config\ny: Side log\n\
            a -> b\nb -> c\nc -> d\na -> c: no\nx -> b\nb -> y\n";
        let graph = parse(src).unwrap().into_graph();
        let laid = layout(&graph);
        assert!(Golden { graph, laid }.in_line(&["a", "c", "d"]));
    }

    #[test]
    fn an_edge_past_no_chain_does_not_bend_for_one() {
        // `config -> order` skips layers, but there are no steps beside it.
        let src = "routing: orthogonal\nvalid [diamond]: Pack\nlarge [diamond]: Notify customer\npack: Pack\norder: Order\nmail: Notify customer\n\
            done: Order\nconfig: Config\nlog: Side log\nvalid -> large\nlarge -> pack\npack -> order\norder -> mail\nmail -> done\n\
            valid -> pack: no\npack -> done\nconfig -> order\nlarge -> log\norder -> large\n";
        assert!(is_straight(src, "config", "order"));
    }

    #[test]
    fn a_chain_keeps_the_line_wherever_the_edge_back_is_written() {
        let edges = ["e -> f", "f -> s", "s -> j", "f -> b", "b -> c", "c -> d", "d -> j", "j -> k"];
        for (direction, routing) in [("right", "curved"), ("down", "curved"), ("right", "orthogonal"), ("down", "orthogonal")] {
            // A limit, not a promise: going down, a curved chain beside a shorter route is often off the line, and is
            // so here with the edge back written first.
            let first = usize::from((direction, routing) == ("down", "curved"));
            for at in first..=edges.len() {
                let mut written = edges.to_vec();
                written.insert(at, "j -> e");
                let boxes = "e\nf\ns\nb\nc\nd\nj\nk";
                let src = format!("flow\ntitle: t\ndirection: {direction}\nrouting: {routing}\n{boxes}\n{}\n", written.join("\n"));
                let graph = parse(&src).unwrap().into_graph();
                let laid = layout(&graph);
                assert!(Golden { graph, laid }.in_line(&["e", "f", "b", "c", "d", "j", "k"]), "{src}");
            }
        }
    }

    #[test]
    fn a_route_out_of_a_diamond_does_not_give_way_to_a_chain() {
        let src = "flow\ntitle: t\na\nq [diamond]\nb\nc\nd\ns\nj\na -> q\nq -> b\nb -> c\nc -> d\nd -> j\nq -> s\ns -> j\nj -> a\n";
        let g = parse(src).unwrap().into_graph();
        let lays = vertices(&g, Axes(g.direction)).1;
        let past = past_chain(&lays, &middles(&g, Main::Chain));
        let back = g.edges.iter().position(|e| e.to == "a").unwrap();
        assert!(past.iter().map(|way| &way.edges).eq([&vec![back]]), "{past:?}");
    }

    #[test]
    fn a_picture_that_is_left_out_is_one_drawn_before() {
        let mut left_out = 0;
        for g in (0..300).map(random_chain).chain((0..300).map(random_choices)).filter(|g| g.routing == Some(Routing::Orthogonal)) {
            let lays = vertices(&g, Axes(g.direction)).1;
            for main in [Main::Direct, Main::Chain] {
                let [loose, firm] = [Hold::Loose, Hold::Firm].map(|hold| continuations(&g, &lays, main, hold));
                if loose.is_empty() || !pushes_nothing(&g, &lays, &firm, &loose) {
                    continue;
                }
                left_out += 1;
                let drawn = |middle: Middles| {
                    let l = arranged(&g, &mut Orders { middle, ..Orders::default() });
                    (l.nodes.iter().map(|n| n.rect).collect::<Vec<_>>(), l.edges.into_iter().map(|e| e.curves).collect::<Vec<_>>())
                };
                assert!(drawn(loose) == drawn(firm), "{main:?}: {:?}", g.edges.iter().map(|e| (&e.from, &e.to)).collect::<Vec<_>>());
            }
        }
        assert!(left_out >= 20, "only {left_out} pictures were left out");
    }

    #[test]
    fn a_direct_answer_is_not_tried_again_as_a_chain() {
        // There is no chain to hold here, and the trial for the direct answer that is turned down stays so.
        let src = "flow\ntitle: t\nrouting: orthogonal\na: Order\nb [diamond]: Order\nc: Pack\nd: Order\ne: Notify customer\nf: Order\n\
            g: Notify customer\nh: Pack\nx: Config\ny: Side log\na -> b\nb -> c\nc -> d\nd -> e\ne -> f\nf -> g\ng -> h\nb -> g: no\n\
            x -> h\ng -> y\n";
        let g = parse(src).unwrap().into_graph();
        assert!(middles(&g, Main::Chain).is_empty());
        assert!(layout(&g).placed_by.3.values().all(|held| held.hold == Hold::Loose));
    }

    #[test]
    fn a_chain_keeps_the_line_beside_an_edge_that_skips_a_step() {
        let plain = "parse\ncache\ndraw\nparse -> draw\nparse -> cache\ncache -> draw\n";
        // Labels do not make it a choice: they may be what is sent.
        let labelled = "parse\ncache\ndraw\nparse -> draw: spans\nparse -> cache: tree\ncache -> draw: typed\n";
        for src in [plain, labelled] {
            assert!(is_straight(src, "cache", "draw"), "{src}");
            assert!(!is_straight(src, "parse", "draw"), "{src}");
        }
    }

    /// A chain of boxes, some of them choices, with arrows past some of the steps and boxes beside it.
    fn random_choices(seed: u64) -> Graph {
        let mut r = Rng::new(seed);
        let n = 4 + r.below(5);
        let mut src = format!("flow\ntitle: t\nrouting: {}\n", ["curved", "orthogonal"][r.below(2)]);
        src += ["direction: right\n", "direction: down\n"][r.below(2)];
        let grouped = if r.below(3) == 0 { 2 + r.below(n - 2) } else { 0 };
        let choice = r.below(n - 2);
        src += if grouped > 0 { "group g\n" } else { "" };
        for i in 0..n {
            let indent = if i < grouped { "  " } else { "" };
            let shape = if i == choice || r.below(4) == 0 { " [diamond]" } else { "" };
            src += &format!("{indent}n{i}{shape}: {}\n", ["Pack", "Notify customer", "Order"][r.below(3)]);
        }
        src += "x: Config\ny: Side log\n";
        for i in 1..n {
            src += &format!("n{} -> n{i}\n", i - 1);
        }
        src += &format!("n{choice} -> n{}: no\n", choice + 2 + r.below(n - choice - 2));
        if r.below(3) == 0 {
            let from = r.below(n - 2);
            src += &format!("n{from} -> n{}\n", from + 2 + r.below(n - from - 2));
        }
        src += &format!("x -> n{}\nn{} -> y\n", 1 + r.below(n - 1), r.below(n - 1));
        if r.below(2) == 0 {
            let to = r.below(n - 1);
            src += &format!("n{} -> n{to}\n", to + 1 + r.below(2.min(n - to - 1)));
        }
        parse(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).into_graph()
    }

    #[test]
    fn random_choices_bend_nothing_but_detours() {
        let (mut answered, mut returns) = (0, 0);
        for seed in 0..1000 {
            let g = random_choices(seed);
            let drawn = layout(&g);
            if drawn.placed_by.3.is_empty() {
                continue;
            }
            // Where more boxes line up, the whole is better, whatever bends for it.
            let ordinary = arranged(&g, &mut Orders::default());
            if straight_through(&g, &drawn) > straight_through(&g, &ordinary) {
                continue;
            }
            answered += 1;
            // The boxes are numbered along the chain, and the two beside it are on no way between them.
            let ends = |i: usize| Some((g.edges[i].from.strip_prefix('n')?, g.edges[i].to.strip_prefix('n')?));
            // Measured here, not with what the layout itself asks, and the same for an arrow back.
            let level = |l: &Laid, i: usize| {
                let across: Vec<f64> =
                    l.edges[i].curves.iter().flatten().map(|p| if g.direction == Direction::Down { p.0 } else { p.1 }).collect();
                across.iter().all(|at| (at - across[0]).abs() < LEVEL)
            };
            returns += (0..g.edges.len()).filter(|&i| level(&ordinary, i) && ends(i).is_some_and(|(a, b)| a > b)).count();
            let gained: Vec<_> = (0..g.edges.len()).filter(|&i| level(&drawn, i) && !level(&ordinary, i)).filter_map(ends).collect();
            for i in (0..g.edges.len()).filter(|&i| level(&ordinary, i) && !level(&drawn, i)) {
                let around = ends(i).is_some_and(|(a, b)| a < b && gained.iter().any(|&(from, to)| from <= a && b <= to));
                assert!(around, "seed {seed}: {} -> {} bends", g.edges[i].from, g.edges[i].to);
            }
            let room = node::one_line() + LEVEL;
            assert!(drawn.w <= ordinary.w + room && drawn.h <= ordinary.h + room, "seed {seed}: the picture grows by more than a box");
            assert!(drawn.crossings() <= ordinary.crossings(), "seed {seed}: more lines cross");
            assert!(drawn.labels_on_lines() <= ordinary.labels_on_lines(), "seed {seed}: a line runs behind a label");
        }
        assert!(answered >= 25, "only {answered} pictures got the room");
        assert!(returns >= 5, "only {returns} straight arrows back in them");
    }

    #[test]
    fn a_detour_keeps_the_ordinary_placement_when_centring_would_grow_it() {
        let src = "flow\ntitle: Review\ndirection: down\nrouting: orthogonal\nstart: Request\ncheck [diamond]: Verify\n\
            review: Manual review\napproved: Approved\nend: Complete\nstart -> check\ncheck -> approved [good]: yes\n\
            check -> review [warn]: no\nreview -> approved\napproved -> end\n";
        let g = parse(src).unwrap().into_graph();
        let mut orders = Orders::default();
        let normal = arranged(&g, &mut orders);
        orders.middle = middles(&g, Main::Direct);
        assert_eq!(orders.middle.len(), 2);
        let trial = arranged(&g, &mut orders);
        assert!(trial.w > normal.w);
        assert!(layout(&g).placed_by.3.is_empty());
    }

    const CHAIN: &str = "a\nb\nc\na -> b\nb -> c\n";

    #[test]
    fn a_join_with_room_keeps_both_arrivals_and_its_continuation_straight() {
        let src = include_str!("../examples/decision.diagram");
        for text in [
            src.to_owned(),
            src.replace("cached -> hit [good]: yes\ncached -> db [accent]: no", "cached -> db [accent]: no\ncached -> hit [good]: yes"),
        ] {
            let g = parse(&text).unwrap().into_graph();
            let l = layout(&g);
            let centre = |id| Axes(g.direction).centre(at(&l, id));
            let hit = at(&l, "hit");
            assert!((centre("hit") - centre("done")).abs() < LEVEL);
            for (edge, line) in g.edges.iter().zip(&l.edges).filter(|(e, _)| e.to == "hit") {
                let x = line.curves[0][0].0;
                assert!(line.curves.iter().flatten().all(|p| (p.0 - x).abs() < LEVEL), "{edge:?}");
                assert!(hit.w / 2.0 - (x - centre("hit")).abs() >= CORNER_ROOM - LEVEL);
            }
            assert_eq!(l.crossings(), 0);
        }
    }

    #[test]
    fn a_chain_runs_left_to_right_one_layer_each() {
        let l = laid(CHAIN);
        let (a, b, c) = (at(&l, "a"), at(&l, "b"), at(&l, "c"));
        assert!(a.x + a.w < b.x && b.x + b.w < c.x, "{a:?} {b:?} {c:?}");
        assert_eq!((a.y, b.y, c.y), (0.0, 0.0, 0.0));
    }

    #[test]
    fn down_swaps_the_axes() {
        let l = laid(&format!("direction: down\n{CHAIN}"));
        let (a, b, c) = (at(&l, "a"), at(&l, "b"), at(&l, "c"));
        assert!(a.y + a.h < b.y && b.y + b.h < c.y, "{a:?} {b:?} {c:?}");
    }

    #[test]
    fn a_node_takes_the_layer_after_its_longest_path() {
        // a -> b -> c and a -> c: c is after b, not beside it.
        let l = laid(&format!("{CHAIN}a -> c\n"));
        assert!(at(&l, "b").x + at(&l, "b").w < at(&l, "c").x);
    }

    #[test]
    fn the_longest_path_wins_whichever_predecessor_is_reached_last() {
        // x is laid out after c (input order), and its edge to t is shorter; t must still follow c.
        let l = laid(&format!("{CHAIN}t\nx\nc -> t\nx -> t\n"));
        assert!(at(&l, "c").x + at(&l, "c").w < at(&l, "t").x, "{:?} {:?}", at(&l, "c"), at(&l, "t"));
    }

    #[test]
    fn a_fan_of_three_keeps_its_middle_branch_straight() {
        // Labels of different lengths and boxes of different sizes; the fan
        // still balances about its source, which stays level with what leads in.
        for (routing, direction) in [("curved", "right"), ("orthogonal", "right"), ("orthogonal", "down")] {
            let l = laid(&format!(
                "routing: {routing}\ndirection: {direction}\nmd: Markdown\nk: Renderer\nt: Terminal\n  tag: which one?\na: Kitty graphics\nb: Inline images\nc: Unicode blocks\nmd -> k\nk -> t\nt -> a: Kitty / Ghostty\nt -> b: iTerm2 / WezTerm\nt -> c: Anything else\n"
            ));
            let mid = |id: &str| {
                let r = at(&l, id);
                if direction == "down" { r.x + r.w / 2.0 } else { r.y + r.h / 2.0 }
            };
            let what = format!("{routing} {direction}");
            // Running down too, where the labels sit side by side and differ in width.
            let near = 0.1;
            assert!((mid("t") - mid("b")).abs() < near, "{what}: Terminal {} and Inline images {}", mid("t"), mid("b"));
            // The outer branches head away from each other, so they turn level.
            if routing == "orthogonal" {
                let turn = |k: usize| {
                    let e = &l.edges[k];
                    let c = e.curves.iter().find(|c| if direction == "down" { c[0].0 != c[3].0 } else { c[0].1 != c[3].1 }).expect("turns");
                    if direction == "down" { c[3].1 } else { c[3].0 }
                };
                assert!((turn(2) - turn(4)).abs() < 0.01, "{what}: the outer branches turn at {} and {}", turn(2), turn(4));
            }
            // Running right the labels are one line high, so the outer branches are even about the middle.
            if direction == "right" {
                assert!((mid("a") + mid("c") - 2.0 * mid("b")).abs() < 0.5, "{what}: the outer branches are not even about the middle");
            }
            assert!(
                (mid("md") - mid("t")).abs() < near && (mid("k") - mid("t")).abs() < near,
                "{what}: the chain into the fan is not level"
            );
        }
    }

    #[test]
    fn a_group_never_covers_a_node_outside_it() {
        // a and c are in g, two layers apart; b sits between them and is not.
        let l = laid_in_order(&["a", "b", "c"], "group g\n  a\n  c\nb\na -> b\nb -> c\n");
        let g = &l.groups[0].rect;
        assert!(g.contains(at(&l, "a")) && g.contains(at(&l, "c")), "{g:?}");
        assert!(!g.intersects(at(&l, "b")), "{g:?} covers b at {:?}", at(&l, "b"));
    }

    const COMPONENTS: &str = include_str!("../examples/components.diagram");

    /// The components example, laid out both ways: groups across shared layers,
    /// long edges, labels between groups.
    fn both_ways() -> Vec<(Laid, Graph)> {
        ["right", "down"]
            .iter()
            .map(|d| {
                let src = COMPONENTS.replacen("\nflow\n", &format!("\nflow\ndirection: {d}\n"), 1);
                let g = parse(&src).unwrap().into_graph();
                (layout(&g), g)
            })
            .collect()
    }

    fn inside(r: &Rect, (x, y): (f64, f64)) -> bool {
        x > r.x + 1.0 && x < r.x + r.w - 1.0 && y > r.y + 1.0 && y < r.y + r.h - 1.0
    }

    #[test]
    fn groups_hold_only_their_own_nodes_when_they_share_layers_with_others() {
        for (l, graph) in both_ways() {
            for (j, LaidGroup { rect: g, title, .. }) in l.groups.iter().enumerate() {
                for LaidNode { rect: r, node: n } in &l.nodes {
                    let member = n.group.as_deref() == Some(graph.groups[j].id.as_str());
                    assert_eq!(g.contains(r), member, "{title}: {} at {r:?}", n.id);
                    if !member {
                        assert!(!g.intersects(r), "{title} covers {}", n.id);
                    }
                }
            }
            let (a, b) = (&l.groups[0].rect, &l.groups[1].rect);
            assert!(!a.intersects(b), "the two groups overlap: {a:?} {b:?}");
        }
    }

    #[test]
    fn an_edge_passes_no_node_but_its_own_two() {
        for (l, graph) in both_ways() {
            for (e, ge) in l.edges.iter().zip(&graph.edges) {
                for LaidNode { rect: r, node: n } in &l.nodes {
                    if n.id == ge.from || n.id == ge.to {
                        continue;
                    }
                    for c in &e.curves {
                        for k in 0..=20 {
                            let p = on_curve(c, f64::from(k) / 20.0);
                            assert!(!inside(r, p), "edge {}->{} runs through {} at {p:?}", ge.from, ge.to, n.id);
                        }
                    }
                }
            }
        }
        // And the plainest case: a -> c skips b's layer and goes around b, which
        // is much wider than the nodes either side, so the edge must keep clear
        // along all of b's layer, not only at its middle.
        let wide = CHAIN.replace("\nb\n", "\nb: a node in the middle that is much wider than the others\n");
        let l = laid(&format!("{wide}a -> c\n"));
        let b = at(&l, "b");
        for c in &l.edges[2].curves {
            for k in 0..=20 {
                let p = on_curve(c, f64::from(k) / 20.0);
                assert!(!inside(b, p), "a->c runs through b at {p:?}");
            }
        }
    }

    #[test]
    fn a_label_sits_on_its_edge_and_on_nothing_else() {
        for (l, _) in both_ways() {
            let labels: Vec<(Rect, &LaidEdge)> =
                l.edges.iter().filter_map(|e| e.label.as_ref().map(|(x, y, t)| (label_rect(*x, *y, t, e.tone), e))).collect();
            assert!(labels.len() >= 8);
            for (i, (lr, e)) in labels.iter().enumerate() {
                let c = (lr.x + lr.w / 2.0, lr.y + lr.h / 2.0);
                assert!(near_curves(e, c), "the label at {c:?} is off its edge");
                for LaidNode { rect: r, node: n } in &l.nodes {
                    assert!(!lr.intersects(r), "a label at {lr:?} is on node {}", n.id);
                }
                for LaidGroup { rect: g, title, .. } in &l.groups {
                    assert!(g.contains(lr) || !g.intersects(lr), "a label at {lr:?} is on the border of {title}");
                }
                for (o, _) in &labels[i + 1..] {
                    assert!(!lr.intersects(o), "two labels overlap: {lr:?} {o:?}");
                }
            }
        }
    }

    #[test]
    fn arrows_leave_and_meet_their_boxes_square() {
        for (k, (l, graph)) in both_ways().iter().enumerate() {
            let down = k == 1;
            let cross = |p: (f64, f64)| if down { p.0 } else { p.1 };
            let main = |p: (f64, f64)| if down { p.1 } else { p.0 };
            for (i, e) in l.edges.iter().enumerate().filter(|(_, e)| e.marks.head.is_some()) {
                let (first, last) = (e.curves[0], e.curves[e.curves.len() - 1]);
                let to = &l.nodes.iter().find(|n| n.node.id == graph.edges[i].to).unwrap().rect;
                assert!((main(last[3]) - (if down { to.y } else { to.x }) + 2.0).abs() < 0.01, "edge {i} ends at its box");
                for c in [first, last] {
                    assert!(c.iter().all(|p| cross(*p) == cross(c[0])), "edge {i} meets its box at an angle: {c:?}");
                    assert!(main(c[3]) - main(c[0]) >= STUB - 0.01, "edge {i}: the straight run at its box is too short: {c:?}");
                }
            }
        }
    }

    #[test]
    fn a_group_only_blocks_the_layers_it_spans() {
        // Three nodes in g feed t, one layer on and outside g: t sits beside g's
        // middle node, not below the whole group.
        let l = laid("group g\n  a\n  b\n  c\nt\na -> t\nb -> t\nc -> t\n");
        let (b, t) = (at(&l, "b"), at(&l, "t"));
        assert!(((b.y + b.h / 2.0) - (t.y + t.h / 2.0)).abs() < 1.0, "{b:?} {t:?}");
    }

    #[test]
    fn a_title_wider_than_its_group_moves_what_is_beside_it() {
        // One small node under a long title: b, joined to it, is after the box or beside it.
        for direction in ["right", "down"] {
            let l = laid(&format!("direction: {direction}\ngroup g: The upload service for everyone\n  a\nb\nc\na -> b\nc -> a\nc -> b\n"));
            let (g, a) = (&l.groups[0].rect, at(&l, "a"));
            assert!(!g.intersects(at(&l, "b")) && !g.intersects(at(&l, "c")), "{direction}: {:?}", l.nodes);
            assert!(((g.x + g.w / 2.0) - (a.x + a.w / 2.0)).abs() < 0.01, "{direction}: a is in the middle, under the title");
        }
    }

    #[test]
    fn a_wide_title_makes_room_past_the_text_at_an_edges_end() {
        // The long text beside a is in the group's box too, so the box reaches further back. What
        // is left of the gap is the half of it before the group, less what the box takes of it.
        let l = laid(
            "x\ngroup g: A title that is a good deal wider than the one node and the text\n  a\nx -- 'at least one of them' a: owns\n",
        );
        let (x, y, text) = l.edges[0].label.as_ref().expect("the edge has a label");
        let (label, g) = (label_rect(*x, *y, text, l.edges[0].tone), &l.groups[0].rect);
        let left = GAP_MAIN / 2.0 - GROUP_PAD_ALONG;
        assert!(label.x + label.w + left <= g.x + 0.01, "{label:?} is clear of {g:?}");
    }

    #[test]
    fn a_title_has_room_under_it_only_where_an_edge_goes_through() {
        // The arrow goes down to the middle of a, past a short title or through a long one.
        let lay = |title: &str| laid(&format!("direction: down\nx\ngroup g: {title}\n  a: Something a good deal wider\nx -> a\n"));
        let (past, through) = (lay("Shop"), lay("The whole of the shop"));
        let under = |l: &Laid| at(l, "a").y - l.groups[0].rect.y;
        assert_eq!(under(&past), GROUP_PAD + title_height("Shop"));
        assert_eq!(under(&through), under(&past) + TITLE_AIR);
        assert_eq!(through.groups[0].rect.y, past.groups[0].rect.y, "the box grows down, not into the gap above it");
    }

    #[test]
    fn a_wide_title_makes_room_past_a_wide_note() {
        // The note reaches further back than a, so the title is centred further back too.
        let title = "A title that is clearly wider than its nodes and its note are, ".repeat(2);
        let l = laid(&format!(
            "x\ngroup g: {title}\n  a\n  b\nnote on a: a rather long note on one line, wider than a by a good deal\nx -> a\na -> b\n"
        ));
        let (x, g) = (at(&l, "x"), &l.groups[0].rect);
        assert!(x.x + x.w + GROUP_PAD <= g.x, "{x:?} is clear of {g:?}");
    }

    #[test]
    fn edges_that_meet_before_a_group_do_it_clear_of_its_border() {
        for down in ["", "direction: down\n"] {
            let l = laid(&format!("{down}routing: orthogonal\na\nb\nc\ngroup g\n  d\na -> d\nb -> d\nc -> d\n"));
            let axes = Axes(if down.is_empty() { Direction::Right } else { Direction::Down });
            let border = axes.lead(&l.groups[0].rect);
            let turns: Vec<f64> =
                l.edges.iter().flat_map(runs).filter(|(a, b)| axes.main_of(*a) == axes.main_of(*b)).map(|(a, _)| axes.main_of(a)).collect();
            assert!(!turns.is_empty() && turns.iter().all(|t| *t <= border - LANE_END + 0.01), "{turns:?} before {border}");
        }
    }

    #[test]
    fn an_answer_stands_by_its_decision_whichever_end_is_written_first() {
        // Both edges go past the layer of x, y and z, and are drawn out of q.
        let long = "q -> x\nx -> y\ny -> z\nz -> end\n";
        let ahead = laid(&format!("q [diamond]: Q?\nx\ny\nz\nend\n{long}q -> end: no\n"));
        let back = laid("x\ny\nz\nend\nq [diamond]: Q?\nx -> y\ny -> z\nz -> end\nend -> q\nx <-- q: no\n");
        for (l, next) in [(&ahead, "x"), (&back, "end")] {
            let (label, _, _) = l.edges.last().and_then(|e| e.label.as_ref()).expect("the answer");
            let (q, next) = (at(l, "q"), at(l, next));
            let (lo, hi) = if q.x < next.x { (q.x, next.x + next.w) } else { (next.x, q.x + q.w) };
            assert!((lo..=hi).contains(label), "{label} is not between {q:?} and {next:?}");
        }
    }

    #[test]
    fn edges_that_meet_do_it_above_a_title_not_behind_it() {
        let l = laid(
            "direction: down\nrouting: orthogonal\nweb\napp\ngroup g: The upload service for everyone\n  api\nweb -> api: upload\napp -> api: a rather long label\n",
        );
        let g = &l.groups[0];
        let turns: Vec<_> = l.edges.iter().flat_map(|e| &e.curves).filter(|c| c[0].0 != c[3].0).collect();
        assert!(!turns.is_empty() && turns.iter().all(|c| c[3].1 < g.rect.y), "{turns:?} above {:?}", g.rect);
    }

    #[test]
    fn a_node_outside_a_group_stays_out_of_its_box_on_either_side() {
        // x is joined to a, in g, and wants to sit level with it, in a layer g spans.
        // Listed first it goes before g's band, listed last after it.
        let g = "group g\n  a\n  b\n  c\n";
        let x = "x\n";
        let e = "a -> b\nb -> c\na -> x\nx -> c\n";
        for src in [format!("{x}{g}{e}"), format!("{g}{x}{e}")] {
            let l = laid(&src);
            assert!(!l.groups[0].rect.intersects(at(&l, "x")), "{:?} covers x at {:?}", l.groups[0].rect, at(&l, "x"));
        }
    }

    #[test]
    fn groups_side_by_side_leave_room_between_their_boxes() {
        let l = laid("group g\n  a\ngroup h\n  b\nc\na -> c\nb -> c\n");
        let (g, h) = (&l.groups[0].rect, &l.groups[1].rect);
        assert!(g.y + g.h + GAP_CROSS <= h.y + 0.01 || h.y + h.h + GAP_CROSS <= g.y + 0.01, "{g:?} {h:?}");
    }

    #[test]
    fn an_edge_within_a_group_stays_inside_its_box() {
        // The order service to fulfilment, both on the platform, passes a
        // layer: it must not leave the platform's box and come back.
        for (l, graph) in both_ways() {
            let host = &l.groups[graph.groups.iter().position(|g| g.id == "platform").unwrap()].rect;
            let e = &l.edges[graph.edges.iter().position(|e| e.from == "orders" && e.to == "fulfil").unwrap()];
            for c in &e.curves {
                for k in 0..=20 {
                    let p = on_curve(c, f64::from(k) / 20.0);
                    assert!(inside(host, p), "orders->fulfil leaves the platform box at {p:?}");
                }
            }
        }
    }

    #[test]
    fn a_node_joined_to_one_group_sits_beside_it() {
        // The payment provider is joined only to the API gateway, on the
        // platform: the checkout box must not come between it and the platform.
        for (l, graph) in both_ways() {
            let down = graph.direction == Direction::Down;
            let mid = |r: &Rect| if down { r.x + r.w / 2.0 } else { r.y + r.h / 2.0 };
            let group = |id: &str| mid(&l.groups[graph.groups.iter().position(|g| g.id == id).unwrap()].rect);
            let (host, boxed, model) = (group("platform"), group("checkout"), mid(at(&l, "payments")));
            assert!(
                !((host < boxed && boxed < model) || (model < boxed && boxed < host)),
                "down: {down}: platform {host}, checkout {boxed}, provider {model}"
            );
            // And the label of the cart's partner calls, from checkout to the
            // platform, sits between the two boxes, so the edge crosses neither.
            let (x, y, _) = l.edges[graph.edges.iter().position(|e| e.from == "cart" && e.to == "gateway").unwrap()].label.clone().unwrap();
            let label = if down { x } else { y };
            assert!(
                (host.min(boxed)..host.max(boxed)).contains(&label),
                "down: {down}: the label at {label} is not between {host} and {boxed}"
            );
        }
    }

    /// A random graph before it is written: nodes and edges with labels, tags and tones,
    /// edges mostly forward, up to two groups, either direction.
    struct RandomGraph {
        direction: &'static str,
        /// Each group's title, or none for its id.
        groups: Vec<Option<&'static str>>,
        /// The group each group is in, one before it.
        within: Vec<Option<usize>>,
        nodes: Vec<RandomNode>,
        edges: Vec<RandomEdge>,
    }

    struct RandomEdge {
        /// By number.
        from: u64,
        to: u64,
        dashed: bool,
        bad: bool,
        label: Option<&'static str>,
        /// What is at each end, as an arrow has it there.
        tail: &'static str,
        head: &'static str,
        /// The texts at the ends; empty for none.
        tail_text: &'static str,
        head_text: &'static str,
    }

    impl RandomEdge {
        fn source(&self) -> String {
            let RandomEdge { from, to, tail, head, .. } = self;
            let arrow = match (*tail, self.dashed, *head) {
                ("", false, ">") => "->".to_string(),
                (_, false, _) => format!("{tail}--{head}"),
                (_, true, _) => format!("{tail}..{head}"),
            };
            let quoted = |t: &str| if t.is_empty() { String::new() } else { format!("'{t}' ") };
            let tone = if self.bad { " [bad]" } else { "" };
            let label = self.label.map_or(String::new(), |l| format!(": {l}"));
            format!("n{from} {}{arrow} {}n{to}{tone}{label}", quoted(self.tail_text), quoted(self.head_text))
        }
    }

    struct RandomNode {
        id: String,
        label: Option<&'static str>,
        tagged: bool,
        /// By index.
        group: Option<usize>,
        shape: Option<&'static str>,
        note: Option<&'static str>,
    }

    /// The nodes and edges are drawn in one order from one stream: a change to it makes
    /// other graphs, and the counts of small steps are for these.
    fn random_graph(seed: u64) -> RandomGraph {
        let mut r = Rng::new(seed);
        let mut rnd = move |n: u64| r.below(n as usize) as u64;
        let n = 3 + rnd(7) as usize;
        let words = ["db", "cache", "a rather long service name", "queue", "the gateway in front", "x"];
        let direction = if rnd(2) == 0 { "right" } else { "down" };
        let groups = rnd(3) as usize;
        let mut nodes = vec![];
        for v in 0..n {
            let label = Some(words[rnd(words.len() as u64) as usize]);
            let tagged = rnd(3) == 0;
            let group = if groups > 0 && rnd(2) == 0 { Some(rnd(groups as u64) as usize) } else { None };
            nodes.push(RandomNode { id: format!("n{v}"), label, tagged, group, shape: None, note: None });
        }
        for g in 0..groups {
            if !nodes.iter().any(|n| n.group == Some(g)) {
                nodes.push(RandomNode { id: format!("filler{g}"), label: None, tagged: false, group: Some(g), shape: None, note: None });
            }
        }
        let mut edges = vec![];
        for _ in 0..n + rnd(n as u64) as usize {
            let (a, b) = (rnd(n as u64), rnd(n as u64));
            if a == b {
                continue;
            }
            let (a, b) = if rnd(5) == 0 { (a.max(b), a.min(b)) } else { (a.min(b), a.max(b)) };
            let look = rnd(6);
            let label = if rnd(2) == 0 { Some(words[rnd(words.len() as u64) as usize]) } else { None };
            let (dashed, bad) = (look == 1, look == 0);
            edges.push(RandomEdge { from: a, to: b, dashed, bad, label, tail: "", head: ">", tail_text: "", head_text: "" });
        }
        RandomGraph { direction, groups: vec![None; groups], within: vec![None; groups], nodes, edges }
    }

    /// A random graph with three or four groups that hold most of its nodes.
    fn many_groups(seed: u64) -> RandomGraph {
        let mut r = Rng::new(seed ^ 0xABCD_EF01);
        let mut rnd = move |n: usize| r.below(n);
        let words = ["db", "cache", "a rather long service name", "queue", "the gateway in front", "x"];
        let (n, groups) = (7 + rnd(8), 3 + rnd(2));
        let direction = if rnd(2) == 0 { "right" } else { "down" };
        let nodes = (0..n).map(|v| {
            let label = Some(words[rnd(words.len())]);
            let group = if v < groups {
                Some(v)
            } else if rnd(3) < 2 {
                Some(rnd(groups))
            } else {
                None
            };
            RandomNode { id: format!("n{v}"), label, tagged: false, group, shape: None, note: None }
        });
        let nodes = nodes.collect();
        let mut edges = vec![];
        for _ in 0..n + rnd(n / 2) {
            let (a, b) = (rnd(n) as u64, rnd(n) as u64);
            if a == b {
                continue;
            }
            let (from, to) = if rnd(6) == 0 { (a.max(b), a.min(b)) } else { (a.min(b), a.max(b)) };
            let label = if rnd(3) == 0 { Some(words[rnd(words.len())]) } else { None };
            edges.push(RandomEdge { from, to, dashed: false, bad: rnd(6) == 0, label, tail: "", head: ">", tail_text: "", head_text: "" });
        }
        RandomGraph { direction, groups: vec![None; groups], within: vec![None; groups], nodes, edges }
    }

    impl RandomGraph {
        /// With a shape on every node but the fillers, drawn from a stream of its own, so
        /// the graph is the same one.
        fn shaped(mut self, seed: u64) -> RandomGraph {
            let shapes = ["box", "round", "diamond", "cylinder"];
            for (v, n) in self.nodes.iter_mut().filter(|n| n.label.is_some()).enumerate() {
                let h = (seed * 31 + v as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 59;
                n.shape = Some(shapes[h as usize % 4]);
            }
            self
        }

        /// With a note on about every third node, the fillers left out.
        fn noted(mut self, seed: u64) -> RandomGraph {
            let words = ["slow", "a note that runs on for longer than its node", "two\nlines", "three\nshort\nlines"];
            let mut r = Rng::new(seed);
            for n in self.nodes.iter_mut().filter(|n| n.label.is_some()) {
                if r.below(3) == 0 {
                    n.note = Some(r.pick(&words));
                }
            }
            self
        }

        /// With titles wider than most of what is in a group, each its own.
        fn wide(mut self) -> RandomGraph {
            let titles = ["a title that is a good deal wider than any one node", "a title of a fair length"];
            for (title, wide) in self.groups.iter_mut().zip(titles) {
                *title = Some(wide);
            }
            self
        }

        /// With markers on its edges: mostly arrowheads at the head and nothing at the tail,
        /// sometimes a class diagram's triangle or diamond, sometimes nothing at either end.
        fn marked(mut self, seed: u64) -> RandomGraph {
            let heads = [">", ">", "", "|>", "*"];
            let tails = ["", "", "<|", "o", "*", "<"];
            for (k, e) in self.edges.iter_mut().enumerate() {
                let h = (seed * 131 + k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                (e.head, e.tail) = (heads[(h >> 59) as usize % 5], tails[(h >> 40) as usize % 6]);
            }
            self
        }

        /// With texts beside its edges' ends: mostly a multiplicity, sometimes words much
        /// wider than a box's share of its side, or nothing.
        fn texted(mut self, seed: u64) -> RandomGraph {
            let texts = ["", "", "1", "1", "0..1", "1..*", "two lines", "at least one of them"];
            for (k, e) in self.edges.iter_mut().enumerate() {
                let h = (seed * 173 + k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                (e.head_text, e.tail_text) = (texts[(h >> 61) as usize], texts[(h >> 45) as usize % 8]);
            }
            self
        }

        /// With three lines of title on its first group only, so that a tall one meets a low one.
        fn titled(mut self) -> RandomGraph {
            if let Some(title) = self.groups.first_mut() {
                *title = Some("g\nof\n3");
            }
            self
        }

        /// With most groups in one before them, and so some in one that is in another.
        fn nested(mut self, seed: u64) -> RandomGraph {
            let mut r = Rng::new(seed ^ 0x5E57);
            for (g, within) in self.within.iter_mut().enumerate().skip(1) {
                *within = (r.below(4) > 0).then(|| r.below(g));
            }
            self
        }

        /// The lines of a group and of those in it, `at` so far in.
        fn group_source(&self, g: usize, at: usize, node: &dyn Fn(usize, &RandomNode) -> String) -> String {
            let mut src = line(at, &format!("group g{g}"));
            src += &self.groups[g]
                .map_or(String::new(), |t| line(at + 2, &format!("label: {}", t.replace('\n', &format!("\n{}", " ".repeat(at + 4))))));
            src.extend(self.nodes.iter().filter(|n| n.group == Some(g)).map(|n| node(at + 2, n)));
            src.extend((0..self.groups.len()).filter(|&i| self.within[i] == Some(g)).map(|i| self.group_source(i, at + 2, node)));
            src
        }

        fn source(&self, routing: &str) -> String {
            let mut src = format!("flow\ntitle: t\nrouting: {routing}\ndirection: {}\n", self.direction);
            let node = |at: usize, n: &RandomNode| {
                let shape = n.shape.map_or(String::new(), |s| format!(" [{s}]"));
                let label = n.label.map_or(String::new(), |l| format!(": {l}"));
                let tag = if n.tagged { line(at + 2, "tag: service") } else { String::new() };
                format!("{}{tag}", line(at, &format!("{}{shape}{label}", n.id)))
            };
            src.extend((0..self.groups.len()).filter(|&g| self.within[g].is_none()).map(|g| self.group_source(g, 0, &node)));
            src.extend(self.nodes.iter().filter(|n| n.group.is_none()).map(|n| node(0, n)));
            src.extend(self.edges.iter().map(|e| line(0, &e.source())));
            src.extend(self.nodes.iter().filter_map(|n| n.note.map(|note| line(0, &format!("note on {}: {note}", n.id)))));
            src
        }

        /// What its source reads as, with the nodes in the order they were drawn in.
        fn graph(&self, routing: &str) -> Graph {
            let ids: Vec<&str> = self.nodes.iter().map(|n| n.id.as_str()).collect();
            in_order(parse(&self.source(routing)).unwrap().into_graph(), &ids)
        }
    }

    /// An edge's straight runs, longer than a point.
    fn runs(e: &LaidEdge) -> Vec<((f64, f64), (f64, f64))> {
        e.curves.iter().filter(|c| c[1] == c[0] && c[2] == c[3] && c[0] != c[3]).map(|c| (c[0], c[3])).collect()
    }

    /// A point within a pixel of an edge as drawn.
    fn near_curves(e: &LaidEdge, p: (f64, f64)) -> bool {
        // The distance to a straight piece.
        let off = |a: (f64, f64), b: (f64, f64)| {
            let (d, l2) = ((b.0 - a.0, b.1 - a.1), (b.0 - a.0).powi(2) + (b.1 - a.1).powi(2));
            let t = if l2 > 0.0 { (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / l2).clamp(0.0, 1.0) } else { 0.0 };
            (a.0 + d.0 * t - p.0).hypot(a.1 + d.1 * t - p.1)
        };
        e.curves.iter().any(|c| (0..40).any(|k| off(on_curve(c, f64::from(k) / 40.0), on_curve(c, f64::from(k + 1) / 40.0)) <= 1.0))
    }

    /// How much of one line two runs share.
    fn shared_length(a: &((f64, f64), (f64, f64)), b: &((f64, f64), (f64, f64))) -> f64 {
        let span = |p: f64, q: f64| (p.min(q), p.max(q));
        let len = |(a0, a1): (f64, f64), (b0, b1): (f64, f64)| (a1.min(b1) - a0.max(b0)).max(0.0);
        let flat = |r: &((f64, f64), (f64, f64))| r.0.1 == r.1.1;
        let upright = |r: &((f64, f64), (f64, f64))| r.0.0 == r.1.0;
        if flat(a) && flat(b) && (a.0.1 - b.0.1).abs() < 0.5 {
            len(span(a.0.0, a.1.0), span(b.0.0, b.1.0))
        } else if upright(a) && upright(b) && (a.0.0 - b.0.0).abs() < 0.5 {
            len(span(a.0.1, a.1.1), span(b.0.1, b.1.1))
        } else {
            0.0
        }
    }

    /// Two runs on one line that share more than a pixel of it.
    fn overlap(a: &((f64, f64), (f64, f64)), b: &((f64, f64), (f64, f64))) -> bool {
        let span = |p: f64, q: f64| (p.min(q), p.max(q));
        let shared = |(a0, a1): (f64, f64), (b0, b1): (f64, f64)| a1.min(b1) - a0.max(b0) > 1.0;
        let flat = |r: &((f64, f64), (f64, f64))| r.0.1 == r.1.1;
        if flat(a) && flat(b) && (a.0.1 - b.0.1).abs() < 0.5 {
            return shared(span(a.0.0, a.1.0), span(b.0.0, b.1.0));
        }
        let upright = |r: &((f64, f64), (f64, f64))| r.0.0 == r.1.0;
        upright(a) && upright(b) && (a.0.0 - b.0.0).abs() < 0.5 && shared(span(a.0.1, a.1.1), span(b.0.1, b.1.1))
    }

    /// What a random graph's edges show at their ends.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Ends {
        Plain,
        Marked,
        /// Markers, and texts beside most of them.
        Texted,
    }

    /// Whether an edge's line, taken in short stretches, passes through `r`.
    fn line_meets(e: &LaidEdge, r: &Rect) -> bool {
        let around = |ps: &[(f64, f64)]| {
            let (x0, y0) = ps.iter().fold((f64::MAX, f64::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)));
            let (x1, y1) = ps.iter().fold((f64::MIN, f64::MIN), |m, p| (m.0.max(p.0), m.1.max(p.1)));
            Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
        };
        let at = |c: &Curve, k: i32| on_curve(c, f64::from(k) / 20.0);
        // A bend may start right where the text ends, but for rounding.
        let r = &Rect { x: r.x + 0.01, y: r.y + 0.01, w: r.w - 0.02, h: r.h - 0.02 };
        e.curves.iter().any(|c| around(c).intersects(r) && (0..20).any(|k| around(&[at(c, k), at(c, k + 1)]).intersects(r)))
    }

    /// Whether the cross positions of a graph come to rest: the stages of
    /// `layout_with` up to `slide`, which its other stages do not change.
    fn settles(g: &Graph, sides: Sides) -> bool {
        let axes = Axes(g.direction);
        let title_room = if axes.down() { 0.0 } else { title_room(g) };
        let (mut v, _) = vertices(g, axes);
        let (rows, bands) = rows_and_bands(g, &v, Ordering::Moved, sides, axes);
        main_positions(g, &mut v, &Room::default(), axes);
        place(&v, &rows, &bands, title_room, &mut vec![0.0; v.len()])
    }

    /// How far `p` is outside a node's outline (negative inside), worked out
    /// from the shape, not from the layout's own `inset`.
    fn off_outline(shape: Shape, r: &Rect, (x, y): (f64, f64)) -> f64 {
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        match shape {
            Shape::Box => (r.x - x).max(x - r.x - r.w).max(r.y - y).max(y - r.y - r.h),
            Shape::Diamond => {
                let (a, b) = (r.w / 2.0, r.h / 2.0);
                ((x - cx).abs() / a + (y - cy).abs() / b - 1.0) / (1.0 / (a * a) + 1.0 / (b * b)).sqrt()
            }
            Shape::Round => {
                let rad = r.w.min(r.h) / 2.0;
                let (hx, hy) = (r.w / 2.0 - rad, r.h / 2.0 - rad);
                let (dx, dy) = (((x - cx).abs() - hx).max(0.0), ((y - cy).abs() - hy).max(0.0));
                (dx * dx + dy * dy).sqrt() - rad
            }
            Shape::Cylinder => {
                let c = cap(r.w);
                let side = ((x - r.x).abs().min((x - r.x - r.w).abs()), (r.y + c..=r.y + r.h - c).contains(&y));
                if side.1 {
                    return (r.x - x).max(x - r.x - r.w);
                }
                // The ellipse on the end nearer `p`, and only its outer half.
                let ey = if y < cy { r.y + c } else { r.y + r.h - c };
                let (u, v) = ((x - cx) / (r.w / 2.0), (y - ey) / c);
                let e = u * u + v * v - 1.0;
                let grad = ((2.0 * u / (r.w / 2.0)).powi(2) + (2.0 * v / c).powi(2)).sqrt();
                if (y - ey) * (y - cy) < 0.0 { f64::NAN } else { e / grad.max(1e-9) }
            }
        }
    }

    #[test]
    fn the_outline_is_what_the_test_takes_it_to_be() {
        let r = Rect { x: 0.0, y: 0.0, w: 100.0, h: 40.0 };
        for shape in [Shape::Box, Shape::Round, Shape::Diamond, Shape::Cylinder] {
            for axes in [Axes(Direction::Right), Axes(Direction::Down)] {
                let down = axes.down();
                let (lo, len) = room(shape, &r, axes);
                for k in 0..=10 {
                    let c = lo + len * f64::from(k) / 10.0;
                    let d = inset(shape, &r, axes, c);
                    for p in if down { [(c, d), (c, r.h - d)] } else { [(d, c), (r.w - d, c)] } {
                        assert!(off_outline(shape, &r, p).abs() < 0.01, "{shape:?} down {down} at {p:?}: {}", off_outline(shape, &r, p));
                    }
                }
            }
        }
    }

    #[test]
    fn edges_that_swap_lines_in_one_gap_never_share_one() {
        // Each of these, before, had two edges trade two lines less than a pixel
        // apart in one gap, and run together on one of them.
        for (seed, with_shapes) in [(4282, true), (7275, false), (11726, false), (14879, false), (17915, false)] {
            let graph = random_graph(seed);
            let g = if with_shapes { graph.shaped(seed) } else { graph }.graph("orthogonal");
            let l = layout(&g);
            let pairs: Vec<_> = l.edges.iter().zip(&g.edges).collect();
            for (i, (e, ge)) in pairs.iter().enumerate() {
                for (o, oe) in &pairs[i + 1..] {
                    let joined = oe.to == ge.to && oe.tone == ge.tone && oe.style == ge.style;
                    let shared = runs(e).iter().any(|a| runs(o).iter().any(|b| overlap(a, b)));
                    assert!(joined || !shared, "seed {seed}: {}->{} and {}->{} run along one line", ge.from, ge.to, oe.from, oe.to);
                }
            }
        }
    }

    /// What a random graph is given besides its nodes, edges and groups.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum With {
        Nothing,
        /// A group's title of three lines.
        TallTitles,
        /// Titles wider than what is under them.
        WideTitles,
        WideTitlesAndNotes,
        Shapes,
        ShapesAndNotes,
        /// Three or four groups, most of them in another.
        Nested,
        NestedWide,
    }

    /// Each note is beside its node, tied to it, in its group's box and no other,
    /// and touches nothing else.
    fn wrong_notes(l: &Laid, g: &Graph, labels: &[Rect]) -> Vec<String> {
        let axes = Axes(g.direction);
        let nest = Nest::new(g);
        let picture = Rect { x: -0.01, y: -0.01, w: l.w + 0.02, h: l.h + 0.02 };
        let mut wrong = vec![];
        if l.notes.len() != g.notes.len() {
            wrong.push("a note is missing".to_string());
        }
        for (i, (n, aside)) in l.notes.iter().zip(&g.notes).enumerate() {
            let LaidNode { rect: host, node } = &l.nodes[aside.on];
            let (r, id) = (n.sheet.rect, &node.id);
            if (axes.across(&r).0 - axes.across(host).1 - GAP_CROSS).abs() > 0.02 || (axes.mid(&r) - axes.mid(host)).abs() > 0.01 {
                wrong.push(format!("the note on {id} is at {r:?}, not right beside {host:?}"));
            }
            let [from, to] = n.tie;
            if off_outline(node.face.shape, host, from).abs() > 0.01 || off_outline(Shape::Box, &r, to).abs() > 0.01 {
                wrong.push(format!("the note on {id} is tied from {from:?} to {to:?}"));
            }
            // Across the gap between them, not over the node.
            if axes.main_of(from) != axes.main_of(to) || (axes.cross_of(to) - axes.cross_of(from) - GAP_CROSS).abs() > 0.02 {
                wrong.push(format!("the tie of the note on {id} is not the gap between them: {from:?} to {to:?}"));
            }
            if (r.w, r.h) != sheet::size(&aside.text) {
                wrong.push(format!("the note on {id} is not the size of its text: {r:?}"));
            }
            if !r.contains(&n.sheet.text.rect()) || !picture.contains(&r) {
                wrong.push(format!("the note on {id} does not hold its text, or is outside the picture"));
            }
            let others = l.nodes.iter().map(|n| &n.rect).chain(labels).chain(l.notes[..i].iter().map(|n| &n.sheet.rect));
            if others.into_iter().any(|o| r.intersects(o)) {
                wrong.push(format!("the note on {id} is on a node, a label or another note"));
            }
            for ((j, gr), laid) in g.groups.iter().enumerate().zip(&l.groups) {
                let member = nest.holds(j, nest.node[aside.on]);
                if member != laid.rect.contains(&r) || (!member && laid.rect.intersects(&r)) {
                    wrong.push(format!("the note on {id} and group {}", gr.id));
                }
            }
            // The note and its tie: no edge passes between it and its node.
            let (a, b) = (axes.main_of(from) - 1.0, axes.cross_of(from) + 1.0);
            let tie = axes.rect(a, b, (2.0, axes.cross_of(to) - b));
            for (e, ge) in l.edges.iter().zip(&g.edges) {
                if e.curves.iter().any(|c| (0..=20).any(|k| [&r, &tie].iter().any(|r| inside(r, on_curve(c, f64::from(k) / 20.0))))) {
                    wrong.push(format!("{}->{} runs through the note on {id}", ge.from, ge.to));
                }
            }
        }
        wrong
    }

    #[test]
    fn a_note_does_not_move_its_group_past_another() {
        let l = laid("group one: One\n  a\ngroup two: Two\n  b\ngroup three: Three\n  c\nnote on c: x\n");
        assert!(at(&l, "a").y < at(&l, "b").y && at(&l, "b").y < at(&l, "c").y);
        // Groups of several nodes, tied but for a note on one of them.
        let src = "group one: One\n  a\n  d\ngroup two: Two\n  b\n  c\n";
        for on in ["a", "b", "c", "d"] {
            let l = laid_in_order(&["a", "b", "c", "d"], &format!("{src}note on {on}: x\n"));
            assert!(at(&l, "d").y < at(&l, "b").y, "a note on {on} moved group one below group two");
        }
    }

    #[test]
    fn a_placement_with_no_rest_does_not_stretch_the_picture() {
        // The labels beside each other push the boxes they join on, round after
        // round, away from the box joined to nothing: 1140 tall, if the finish
        // starts from where that leaves them.
        let l = laid("a: db\n  tag: service\nb: db\nc: db\nd: cache\nb -> c: db\na -> c: a rather long service name\na -> c: cache\n");
        assert!(l.h < 200.0, "{} tall", l.h);
    }

    /// The innermost group a node is in.
    fn group_of(g: &Graph, id: &str) -> Option<usize> {
        Nest::new(g).node[g.nodes.iter().position(|n| n.id == id).unwrap()]
    }

    /// The groups that an edge with neither end in them goes into the box of.
    fn entered(l: &Laid, g: &Graph) -> Vec<String> {
        let mut found = vec![];
        let nest = Nest::new(g);
        for (e, ge) in l.edges.iter().zip(&g.edges) {
            for ((j, gr), LaidGroup { rect, .. }) in g.groups.iter().enumerate().zip(&l.groups) {
                let own = [&ge.from, &ge.to].iter().any(|id| nest.holds(j, group_of(g, id)));
                if !own && line_meets(e, rect) {
                    found.push(format!("{}->{} goes through group {}", ge.from, ge.to, gr.id));
                }
            }
        }
        found
    }

    #[test]
    fn an_edge_goes_around_a_group_it_has_nothing_to_do_with() {
        // The checkout of the examples: the review is above the queue, and the way back
        // from it to the shop was pulled below, by what is there.
        let src = include_str!("../examples/checkout.diagram");
        for routing in ["curved", "orthogonal"] {
            let g = parse(&src.replace("routing: orthogonal", &format!("routing: {routing}"))).unwrap().into_graph();
            assert_eq!(entered(&layout(&g), &g), Vec::<String>::new(), "{routing}");
        }
    }

    /// A marker an edge draws, and the box it is drawn in.
    struct Drawn {
        marker: Marker,
        rect: Rect,
    }

    fn drawn_markers(e: &LaidEdge, axes: Axes) -> Vec<Drawn> {
        let markers = e.marks.head.into_iter().chain(e.marks.tail);
        markers.zip(marker_rects(e, axes)).map(|(marker, rect)| Drawn { marker, rect }).collect()
    }

    /// The labels on a marker, or with less than 24 of line between them and an end of their edge at a box.
    fn labels_by_markers(l: &Laid, g: &Graph) -> Vec<String> {
        let mut found = vec![];
        for (e, ge) in l.edges.iter().zip(&g.edges) {
            let Some((x, y, t)) = &e.label else { continue };
            let r = label_rect(*x, *y, t, e.tone);
            if l.edges.iter().flat_map(|o| drawn_markers(o, Axes(g.direction))).any(|m| m.rect.intersects(&r)) {
                found.push(format!("{}->{}'s label is on a marker", ge.from, ge.to));
            }
            let near = r.grown(24.0 - 0.01);
            // An end with a marker it does not draw is on the edge that does.
            let tail = (e.marks.tail == ge.marks.tail).then_some(e.curves[0][0]);
            let head = (e.marks.head == ge.marks.head).then_some(e.curves[e.curves.len() - 1][3]);
            if tail.into_iter().chain(head).any(|(x, y)| near.contains(&Rect { x, y, w: 0.0, h: 0.0 })) {
                found.push(format!("{}->{}'s label is close to its end", ge.from, ge.to));
            }
        }
        found
    }

    #[test]
    fn a_label_that_moves_stays_off_every_marker() {
        // The label of n1 -> n9 has a line behind it. The nearest place clear of the lines
        // is on the arrowhead of n1 -> n6, which is wider than its line.
        let src = concat!(
            "group g0\n  n0: the gateway in front\n  n1: db\n  n2: the gateway in front\n  n4: queue\n",
            "  n5: cache\n  n6: queue\n  n8: cache\n  n9: cache\n  n10: a rather long service name\n  n11: db\n",
            "  n12: x\nn3: db\nn7: a rather long service name\nn8 -> n12: x\nn0 -> n12\nn5 -> n8\nn8 -> n2\n",
            "n11 -> n3\nn8 -> n6\nn8 -> n3 [bad]: db\nn1 -> n4\nn8 -> n12\nn8 -> n3\nn1 -> n6\nn6 -> n3 [bad]\n",
            "n1 -> n9 [bad]: a rather long service name\nn3 -> n5\nn8 -> n11: queue\n",
        );
        let g = parse(&format!("flow\ntitle: t\n{src}")).unwrap().into_graph();
        assert_eq!(labels_by_markers(&layout(&g), &g), Vec::<String>::new());
    }

    #[test]
    fn pairs_out_of_order_are_counted_as_one_by_one() {
        let mut r = Rng::new(7);
        for n in 0..60 {
            // Few numbers, so that many are equal: those are in order.
            let mut all: Vec<usize> = (0..n).map(|_| r.below(20)).collect();
            let one_by_one = (0..n).map(|i| all[..i].iter().filter(|a| **a > all[i]).count()).sum::<usize>();
            assert_eq!(out_of_order(&mut all), one_by_one, "of {n}");
        }
    }

    #[test]
    fn a_label_moves_off_the_line_of_another_edge() {
        // "save" crossed "refused" at the place its label has among the layers.
        let src = include_str!("../examples/checkout.diagram").replace("routing: orthogonal\n", "");
        let l = layout(&parse(&src).unwrap().into_graph());
        assert_eq!(l.labels_on_lines(), 0);
        let label = |text: &str| l.edges.iter().position(|e| e.label.as_ref().is_some_and(|(_, _, t)| t == text)).unwrap();
        let refused = &l.edges[label("refused")];
        let (x, y, t) = refused.label.as_ref().unwrap();
        assert!(
            !line_meets(&l.edges[label("save")], &label_rect(*x, *y, t, refused.tone).grown(GAP_CROSS - 1.0)),
            "\"save\" runs close to \"refused\""
        );
        assert!(near_curves(&l.edges[label("refused")], (*x, *y)), "the label is off its edge");
    }

    #[test]
    fn a_line_along_a_groups_box_does_not_push_it_away() {
        // "tracking" runs along the lower side of the queue's box, and goes where the box goes:
        // as a pull on it, it left 128 between the two groups.
        let src = include_str!("../examples/checkout.diagram").replace("routing: orthogonal\n", "");
        let l = layout(&parse(&src).unwrap().into_graph());
        let (core, queue) = (&l.groups[0].rect, &l.groups[1].rect);
        let between = queue.y - core.y - core.h;
        assert!(between < 50.0, "{between} between the groups");
    }

    #[test]
    fn an_edge_past_a_group_of_three_goes_around_it_where_there_is_a_way() {
        // Three or four groups, where it can take a group in the middle: of three all joined
        // to each other in the same layers, one is between the other two. Of these 300
        // graphs, an edge went through a group in 193 curved and 198 routed orthogonally; the 26
        // left have no order of the groups and the rest without one.
        let through = ["curved", "orthogonal"].map(|routing| {
            let goes_through = |seed: &u64| {
                let g = many_groups(*seed).graph(routing);
                !entered(&layout(&g), &g).is_empty()
            };
            (0..300).filter(goes_through).count()
        });
        assert!(through.iter().all(|n| *n <= 26), "an edge goes through a group in {through:?} graphs");
    }

    #[test]
    fn an_edge_goes_around_a_group_in_another() {
        // With one group in another there is always a way.
        for seed in 0..400 {
            for routing in ["curved", "orthogonal"] {
                let mut graph = random_graph(seed);
                for (g, within) in graph.within.iter_mut().enumerate().skip(1) {
                    *within = Some(g - 1);
                }
                let g = graph.graph(routing);
                assert_eq!(entered(&layout(&g), &g), Vec::<String>::new(), "seed {seed} {routing}");
            }
        }
        // With three or four, most in another, not always. Of the first 1000 such graphs, 85
        // have no order without an edge through a group, by a search of them all, and the
        // layout has one in 91: where two outside have to be on opposite sides of a group
        // for what is in it, it does not know. Of these 300: a ratchet.
        let through = (0..300).filter(|&seed| {
            let g = many_groups(seed).nested(seed).graph("curved");
            !entered(&layout(&g), &g).is_empty()
        });
        let through = through.count();
        assert!(through <= 23, "an edge goes through a group in {through} graphs");
    }

    /// Three groups deep, and an edge back that pulls the user down.
    const WAY_BACK: &str = "user\ngroup cloud\n  cdn\n  group net\n    lb\n    group app\n      api\n    group data\n      db\n\
        user -> cdn\ncdn -> lb\nlb -> api\napi -> db\ndb -> user\n";

    #[test]
    fn closing_up_leaves_a_chain_level() {
        // Only the first arrow bends for the way back, whatever else is in the picture: here a
        // chain that finds its way level by slides that spread a bend.
        let beside = "group outer\n  group front\n    lexer\n    checker\n  ir\n  group back\n    gen\n  bad\nterm\n\
            lexer -> checker\nchecker -> ir\nir -> gen\nlexer -> bad: errors\nchecker -> bad\nbad -> term\n";
        for direction in [Direction::Right, Direction::Down] {
            let word = if direction == Direction::Down { "down" } else { "right" };
            for more in ["", beside] {
                let l = laid(&format!("direction: {word}\n{more}{WAY_BACK}"));
                let centre = |id: &str| Axes(direction).centre(at(&l, id));
                for id in ["cdn", "lb", "api"] {
                    assert!((centre(id) - centre("db")).abs() < 0.05, "{word}: {id} at {}, not {}", centre(id), centre("db"));
                }
            }
        }
    }

    /// Two groups in groups, and a node between them that both are joined to. Of the
    /// first two nodes, the one written first leads out of their group.
    const BETWEEN: &str = "group left\n  a\n  b\n  group steps\n    c\n    d\nf\ne\n\
        group right\n  group parts\n    g\n    h\nc -> d\nb -> c\na -> c\n\
        g -> h: one\na -> f: two\nf -> g: three\nd -> e: four\n\
        h -> e: five\ne ..> h: a rather long label\n";

    #[test]
    fn groups_and_what_is_between_them_close_up_together() {
        for word in ["right", "down"] {
            for routing in ["curved", "orthogonal"] {
                let l = laid(&format!("direction: {word}\nrouting: {routing}\n{BETWEEN}"));
                let axes = Axes(if word == "down" { Direction::Down } else { Direction::Right });
                let centre = |id: &str| axes.centre(at(&l, id));
                // Running right, the last pixels are taken by the label under the arrow back.
                assert!((centre("e") - centre("d")).abs() < 4.0, "{word}: e is not level with d");
                assert!((centre("f") - centre("g")).abs() < 0.05, "{word}: f is not level with g");
                // Their nodes change places above, but these two edges stay as written.
                let along = |i: usize| l.edges[i].label.as_ref().map(|&(x, y, _)| axes.cross_of((x, y))).expect("it has a label");
                assert!(along(7) < along(8), "{word}: the labels to and from e change places");
                let (left, right) = (axes.across(&l.groups[0].rect), axes.across(&l.groups[2].rect));
                assert!(right.0 - left.1 < 3.0 * GAP_CROSS, "{word}: {} between the groups", right.0 - left.1);
            }
        }
    }

    #[test]
    fn no_parts_together_can_shorten_the_edges() {
        for seed in 0..100 {
            let g = many_groups(seed).nested(seed).graph("curved");
            let axes = Axes(g.direction);
            let title_room = if axes.down() { 0.0 } else { title_room(&g) };
            let (v, _) = vertices(&g, axes);
            let (rows, bands) = rows_and_bands(&g, &v, Ordering::Moved, Sides::Pulled, axes);
            if bands.iter().all(|b| b.inner.is_empty()) {
                continue;
            }
            let mut cross = vec![0.0; v.len()];
            place(&v, &rows, &bands, title_room, &mut cross);
            let was = cross.clone();
            pull_together(&v, &bands, title_room, &mut MOST_PULLED.clone(), &mut cross);
            assert!(cross.iter().zip(&was).all(|(a, b)| (a - b).abs() < 0.1), "seed {seed}");
        }
    }

    #[test]
    fn two_nodes_change_places_where_their_order_makes_edges_cross() {
        for (first, second) in [("a", "b"), ("b", "a")] {
            for group in ["", "group g\n"] {
                let pad = if group.is_empty() { "" } else { "  " };
                let l = laid(&format!("{group}{pad}{first}\n{pad}{second}\n{pad}c\nd\nb -> c\na -> c\na -> d: out\n"));
                assert_eq!(l.crossings(), 0, "{first} first, {group:?}");
            }
        }
        // With nothing to gain, they stay in the order they are written in.
        let l = laid("b\na\nc\nb -> c\na -> c\n");
        assert!(at(&l, "b").y < at(&l, "a").y);
    }

    #[test]
    fn two_joined_both_ways_keep_near_what_leads_to_them() {
        // d is reached first by way of a, b and c. After d, e would be far from f, which leads to it.
        let chain = "a\nb\nc\nd\nf\ne\na -> b\nb -> c\nc -> d\nf -> e\n";
        for back in ["e -> d\nd ..> e\n", "d ..> e\ne -> d\n"] {
            let l = laid(&format!("{chain}{back}"));
            assert!((at(&l, "e").x + at(&l, "e").w) < at(&l, "d").x, "{back}");
            assert_eq!(at(&l, "e").x, at(&l, "b").x);
        }
        // Nothing else leads to e here, so it is not made a start.
        let l = laid(&format!("{}d -> e\ne -> d\nc -> x\ne -> x\n", chain.replace("f\n", "x\n").replace("f -> e\n", "")));
        assert!(at(&l, "d").x < at(&l, "e").x);
    }

    #[test]
    fn what_is_in_a_group_is_over_the_middle_of_what_leads_to_it() {
        // The edges out would pull it, and the chain in it, to one side.
        let src = "group g\n  a\n  b\n  group h\n    c\n    d: A wide box\nx\ny\na -> c\nb -> c\nc -> d\nb -> x\nx -> y\nd -> y\n";
        // Long labels on them leave a label no room but past the group.
        let labels = src.replace("x -> y", "x -> y: a rather long label").replace("d -> y", "d -> y: a rather long label");
        for (word, src) in [("right", src), ("down", src), ("down", labels.as_str())] {
            for routing in ["curved", "orthogonal"] {
                let l = laid(&format!("direction: {word}\nrouting: {routing}\n{src}"));
                let axes = Axes(if word == "down" { Direction::Down } else { Direction::Right });
                let centre = |id: &str| axes.centre(at(&l, id));
                let middle = f64::midpoint(centre("a"), centre("b"));
                assert!((centre("c") - middle).abs() < 0.05, "{word} {routing}: c at {}, not {middle}", centre("c"));
                assert!((centre("d") - centre("c")).abs() < 0.05, "{word} {routing}: d is not level with c");
            }
        }
    }

    #[test]
    fn edges_into_one_arrowhead_turn_there_together() {
        for direction in [Direction::Right, Direction::Down] {
            let word = if direction == Direction::Down { "down" } else { "right" };
            let l = laid(&format!("direction: {word}\nrouting: orthogonal\na: One wide box\nb: One wide box\nc\na -> c\nb -> c\n"));
            let axes = Axes(direction);
            // How far along the arrows each is when it leaves the line it started on.
            let turn = |i: usize| {
                let start = axes.cross_of(l.edges[i].curves[0][0]);
                let points = l.edges[i].curves.iter().flatten();
                let off = points.filter(|&&p| (axes.cross_of(p) - start).abs() > 0.05).map(|&p| axes.main_of(p));
                off.fold(f64::INFINITY, f64::min)
            };
            assert!(turn(0).is_finite() && (turn(0) - turn(1)).abs() < 0.05, "{word}: they turn at {} and {}", turn(0), turn(1));
        }
    }

    #[test]
    fn a_label_has_room_from_a_group_border_above_it() {
        let l = laid("direction: down\ngroup g\n  a\nb\na -> b: a label\n");
        let (x, y, text) = l.edges[0].label.as_ref().expect("it has a label");
        let label = label_rect(*x, *y, text, l.edges[0].tone);
        let border = l.groups[0].rect.y + l.groups[0].rect.h;
        assert!(label.y - border >= 20.0, "{} under the border", label.y - border);
        assert!(at(&l, "b").y - label.y - label.h >= 32.0 - 0.01);
    }

    #[test]
    fn a_group_is_no_longer_for_what_is_beside_it() {
        // Beside the chain in `g`, a tall text holds two layers far apart.
        let alone = "group o\n  group g\n    a\n    b\n    c\n    d\n    e\na -> b\nb -> c\nc -> d\nd -> e\n";
        let beside = format!("x\ngroup h\n  y\n  z\nx -> y\ny -> z: one{}\n", "\n  and one more".repeat(9));
        for routing in ["curved", "orthogonal"] {
            let head = format!("direction: down\nrouting: {routing}\n");
            let high = |l: &Laid| l.groups[0].rect.h;
            let (alone, both) = (laid(&format!("{head}{alone}")), laid(&format!("{head}{alone}{beside}")));
            assert!((high(&alone) - high(&both)).abs() < 1.0, "{routing}: {} high, and {} alone", high(&both), high(&alone));
        }
    }

    #[test]
    fn groups_beside_each_other_stay_in_line_unless_that_makes_the_picture_much_longer() {
        // The tall text is first in one group and last in the other.
        let gap = |text: &str| {
            let l = laid(&format!(
                "direction: down\ngroup g\n  a\n  b\n  c\ngroup h\n  x\n  y\n  z\na -> b{text}\nb -> c\nx -> y\ny -> z{text}\n"
            ));
            (at(&l, "b").y - at(&l, "a").y, at(&l, "y").y - at(&l, "x").y)
        };
        let (near, far) = (gap(": one\n  two"), gap(": one\n  two\n  three\n  four\n  five\n  six\n  seven\n  eight"));
        assert!((near.0 - near.1).abs() < 0.05, "{near:?} is in line");
        assert!(far.1 < far.0 - 20.0, "{far:?} is not");
    }

    #[test]
    fn a_group_is_no_reason_by_its_title_alone_to_leave_the_line() {
        let l = laid("direction: down\ngroup g: Service\n  a\n  b\nx\ny\nz\na -> b\nx -> y\ny -> z\n");
        for (one, other) in [("a", "x"), ("b", "y")] {
            assert!((at(&l, one).y - at(&l, other).y).abs() < 0.05, "{one} and {other}");
        }
    }

    #[test]
    fn a_label_of_an_evenly_spaced_chain_stays_off_the_group_beside_it() {
        let l = laid(
            "direction: down\n\
             routing: orthogonal\n\
             group o: O\n\
             \x20 n0\n\
             \x20 n1\n\
             \x20 n2\n\
             \x20 n3\n\
             \x20 group i0: I0\n\
             \x20   n4\n\
             n5\n\
             n6\n\
             n0 -> n1\n\
             n1 -> n2: a very wide label that is wider than any box here\n\
             n2 -> n3\n\
             n0 -> n4\n\
             n5 -> n6: one\n\
             \x20 more\n\
             \x20 more\n\
             \x20 more\n\
             \x20 more\n\
             \x20 more\n",
        );
        let labels = l.edges.iter().filter_map(|e| e.label.as_ref().map(|(x, y, t)| label_rect(*x, *y, t, e.tone)));
        for r in labels {
            assert!(l.nodes.iter().all(|n| !n.rect.intersects(&r)), "{r:?} is on a node");
            assert!(l.groups.iter().all(|g| !g.rect.intersects(&r) || g.rect.contains(&r)), "{r:?} is on a border");
        }
    }

    #[test]
    fn a_curve_out_of_a_group_does_not_hold_its_border_back() {
        // Both groups end by their last nodes, however far the curves to r are from those.
        let tall = ": one\n  two\n  three\n  four\n  five\n  six\n  seven\n  eight\n  nine\n  ten";
        let l = laid(&format!(
            "direction: down\ngroup g\n  a\n  b\n  c\n  d\ngroup h\n  x\n  y\n  z\nr\na -> b\nb -> c\nc -> d\nx -> y{tall}\ny -> z\nd -> r\nz -> r\n"
        ));
        for (group, last) in l.groups.iter().zip(["d", "z"]) {
            let (group, last) = (group.rect, at(&l, last));
            assert!((group.y + group.h - last.y - last.h - GROUP_PAD_ALONG).abs() < 0.05, "{group:?} is longer than to {last:?}");
        }
    }

    #[test]
    fn an_answer_that_leads_back_stays_beside_its_decision() {
        // The group holds the decision far down, and what it leads back to is at the top.
        let l = laid(
            "direction: down\nrouting: orthogonal\na\nb\ngroup o\n  group g\n    c\n    d [diamond]\ne\na -> b\nb -> c: one\n  two\n  three\n  four\nc -> d\nd -> a: no\nd -> e: yes\n",
        );
        let (_, y, _) = l.edges[3].label.as_ref().expect("it has a label");
        assert!(at(&l, "d").y - y < 70.0, "{} before the decision", at(&l, "d").y - y);
    }

    #[test]
    fn a_chain_in_a_group_is_evenly_spaced() {
        // A long text on an edge beside the chain, to its last node, pushes that away.
        let long = format!("one{}", "\n  and one more".repeat(24));
        for (word, text) in
            [("right", "a text on one line that is a good deal longer than all of the chain is, ".repeat(2)), ("down", long)]
        {
            for routing in ["curved", "orthogonal"] {
                for own in ["", ": own"] {
                    let l = laid(&format!(
                        "direction: {word}\nrouting: {routing}\ngroup g\n  a\n  b\n  c\n  d\nx\na -> b\nb -> c{own}\nc -> d\nx -> d: {text}\n"
                    ));
                    let axes = Axes(if word == "down" { Direction::Down } else { Direction::Right });
                    let gap = |a: &str, b: &str| axes.lead(at(&l, b)) - axes.tail(at(&l, a));
                    let gaps = [gap("a", "b"), gap("b", "c"), gap("c", "d")];
                    assert!(gaps.iter().all(|g| (g - gaps[0]).abs() < 0.05), "{word} {routing} {own}: {gaps:?}");
                    assert!(gaps[0] > GAP_MAIN + 1.0, "{word} {routing} {own}: nothing pushed them apart");
                }
            }
        }
        // One in line with another of its group stays so, also where the groups are not in line.
        let tall = format!(": one{}", "\n  and one more".repeat(8));
        let l = laid(&format!(
            "direction: down\ngroup g\n  a\n  b\n  c\n  d\n  e\n  f\ngroup h\n  x\n  y\n  z\n\
             a -> b{tall}\nb -> c\nd -> e\ne -> f\nx -> y\ny -> z{tall}\n"
        ));
        assert_eq!(l.shared, Shared::InEachGroup);
        assert!((Axes(Direction::Down).mid(at(&l, "b")) - Axes(Direction::Down).mid(at(&l, "e"))).abs() < 0.05);
    }

    #[test]
    fn the_answer_to_a_decision_stays_beside_it_in_an_evenly_spaced_chain() {
        let l = laid(
            "direction: down\ngroup o\n  group g\n    a [diamond]\n    b\n    c\nx\ny\nz\na -> b: yes\nb -> c\nx -> y\ny -> z: one\n  two\n  three\n  four\n",
        );
        let (_, y, _) = l.edges[0].label.as_ref().unwrap();
        let after = y - at(&l, "a").y - at(&l, "a").h;
        assert!(after < 40.0, "{after} after the decision");
    }

    #[test]
    fn a_fan_out_of_nested_groups_stays_balanced() {
        let l = laid("group g\n  group h\n    a\n  b\n  c\nx\nx -> a\na -> b\na -> c\n");
        let centre = |id: &str| at(&l, id).y + at(&l, id).h / 2.0;
        assert!((centre("a") - f64::midpoint(centre("b"), centre("c"))).abs() < 0.05);
    }

    #[test]
    fn closing_up_shortens_the_edges_out_of_groups() {
        // Each level is placed on its own first. The slides after that, which look at the
        // edges out of the groups too, only shorten the edges, in most graphs.
        let mut shorter = 0;
        for seed in 0..100 {
            let g = many_groups(seed).nested(seed).graph("curved");
            let axes = Axes(g.direction);
            let title_room = if axes.down() { 0.0 } else { title_room(&g) };
            let (v, _) = vertices(&g, axes);
            let (rows, bands) = rows_and_bands(&g, &v, Ordering::Moved, Sides::Pulled, axes);
            let long =
                |cross: &[f64]| v.segs.iter().map(|&(a, b)| (cross[a] + v.size[a].1 / 2.0 - cross[b] - v.size[b].1 / 2.0).abs()).sum();
            let (mut apart, mut closed) = (vec![0.0; v.len()], vec![0.0; v.len()]);
            place_level(&v, &rows, None, &bands, title_room, &mut apart);
            place(&v, &rows, &bands, title_room, &mut closed);
            let (apart, closed): (f64, f64) = (long(&apart), long(&closed));
            assert!(closed <= apart + 0.01, "seed {seed}: {closed} across, not {apart}");
            shorter += usize::from(closed < apart - 1.0);
        }
        assert!(shorter >= 44, "shorter in {shorter}");
    }

    #[test]
    fn random_graphs_keep_every_invariant() {
        // On all cores: there are thousands of them.
        let cases = random_cases();
        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        let part = |k: usize| cases.iter().copied().skip(k).step_by(workers);
        let found = std::thread::scope(|on| {
            let running: Vec<_> = (0..workers).map(|k| on.spawn(move || look_at(part(k)))).collect();
            running.into_iter().map(|part| part.join().expect("a part panicked")).fold(Found::default(), Found::with)
        });
        let Found { mut broken, steps, titled_steps, wide_steps, shaped_steps, noted_steps, swings, crossings, on_lines, left_behind } =
            found;
        broken.sort();
        assert!(broken.is_empty(), "{} problems:\n{}", broken.len(), broken.join("\n"));
        // Curved, plain and with shapes. Swings: 1830 without levelling, 3281 with
        // points put back anywhere. Crossings: 1317 before curves were levelled,
        // 1238 before neighbours in a row could change places. Two nodes joined both ways can go the other
        // way around since: that took crossings from 1157 to 1169, but over seeds 0..2000 from 5087 to 5009.
        // Swings: 1106 before long lines in a box were broken, which makes these other graphs, with narrower
        // boxes: with the lines whole it is 1106 still.
        // Whether a point may pass another in its layer does not show in so few
        // graphs, but over seeds 0..5000 it adds 4% to the crossings; the test of
        // a curve beside a group guards it. Ratchets, as the steps below.
        // All of these came down when a placement was balanced after it is closed up: swings
        // from 1139, crossings from 1169, labels from 136, and the steps from 34, 8, 8, 39 and 39.
        // Crossings were 1113 while one right where two pieces of a curve meet was not counted.
        // Swings were 942 before chains were held in line: what goes around one swings out and back. Crossings
        // stayed as they were, and labels came down from 113 to 111.
        assert!(swings <= 947, "{swings} times a curve goes one way across the arrows and then back");
        assert!(crossings <= 1121, "{crossings} crossings of two curves");
        // Labels that found no clear place on their edge, mostly short ones: 215 before labels moved. A ratchet too.
        // It was 136 while a label in a tone was measured narrower than it is drawn; as drawn, that was 138.
        // It was 137 before groups were padded further along the arrows: in seed 55 a line that goes level
        // past the wider box now touches the corner of a label.
        assert!(on_lines <= 115, "{on_lines} labels with another edge's line behind them");
        // Boxes no edge leads to that lie much further from all else than where nothing is balanced. In the one
        // there is, what was beside the box moved to where its own edges lead.
        assert!(left_behind <= 1, "{left_behind} boxes left behind");
        // Routed orthogonally, a step of a pixel or two is left only where both
        // ends and everything between are pinned: 40 of some 3,000 edges (26
        // before jammed nodes moved as blocks, which leaves layouts more even);
        // 42 without moving single ends, 57 without levelling the ends. Placing
        // by medians (a fan sits over its middle branch) took it from 31 to 40
        // here, but over seeds 0..5000 it is level: 433 and 470 with shapes,
        // against 452 and 454 before. Placements that always come to rest took it
        // to 37, and measuring labels as they are drawn to 36. A ratchet: lower it when a change
        // brings the count down.
        assert!(steps <= 17, "{steps} small steps across");
        // The first 100 with a tall title.
        assert!(titled_steps <= 4, "{titled_steps} small steps across, with tall titles");
        // And with wide ones.
        // It was 7 before neighbours in a row could change places; over seeds 0..1000 that took it from 90 to 89.
        assert!(wide_steps <= 8, "{wide_steps} small steps across, with wide titles");
        // The same graphs with shapes. It went from 37 to 38 when a group stopped following what
        // rests against its box, and is 36 now; over seeds 0..5000 that took it from 452 to 455, and from
        // 422 to 426 without shapes, for smaller pictures and shorter edges.
        // Neighbours in a row that can change places took it to 38: over seeds 0..2000 from 189 to 193, and with
        // notes from 176 to 177, for a tenth fewer crossings.
        // Breaking long lines in a box took it from 37 to 39: the same graphs, with narrower boxes.
        assert!(shaped_steps <= 27, "{shaped_steps} small steps across, with shapes");
        // And with notes on them: 41. It was 39 before edges kept to one side of a group,
        // but over seeds 0..5000 that took it from 414 to 405.
        assert!(noted_steps <= 23, "{noted_steps} small steps across, with notes");
    }

    /// The boxes that a person would still move: one joined to all else by edges on one side alone, that is
    /// off the middle of what is at their other ends, though nothing is in the way there.
    fn unbalanced(l: &Laid, g: &Graph) -> Vec<String> {
        // Where lines would cross for it, a picture is not balanced.
        if l.placed_by.1 == Placing::ClosedUp {
            return vec![];
        }
        let (axes, nest) = (Axes(g.direction), Nest::new(g));
        let (v, lays) = vertices(g, axes);
        let centre = |u: usize| axes.centre(&l.nodes[u].rect);
        let mut wrong = vec![];
        for u in 0..v.real {
            let own: Vec<&Lay> = lays.iter().filter(|lay| [lay.a, lay.b].contains(&u)).collect();
            let one_side = own.iter().all(|lay| lay.a == u) || own.iter().all(|lay| lay.b == u);
            let others: Vec<usize> = own.iter().map(|lay| if lay.a == u { lay.b } else { lay.a }).collect();
            let alike = |&o: &usize| nest.node[o] == nest.node[others[0]];
            // An edge past other boxes, or a label, may need the room.
            let near = own.iter().all(|lay| lay.chain.len() == 1 && lay.label.is_none() && lay.forward);
            if own.is_empty() || !one_side || !near || !others.iter().all(alike) {
                continue;
            }
            // One edge is straight: alone on both its sides it goes from middle to middle.
            let alone = lays.iter().filter(|lay| if own[0].a == u { lay.b == others[0] } else { lay.a == others[0] }).count() == 1;
            if own.len() == 1 && !alone {
                continue;
            }
            let want = median(others.iter().map(|&o| centre(o)).collect());
            if (want - centre(u)).abs() < JOG {
                continue;
            }
            // All it would pass on its way there, with the room beside it.
            let r = &l.nodes[u].rect;
            let ((lo, hi), shift) = (axes.across(r), want - centre(u));
            let (from, to) = (lo + shift.min(0.0) - 2.0 * GAP_CROSS, hi + shift.max(0.0) + 2.0 * GAP_CROSS);
            let swept = axes.rect(axes.lead(r) - GAP_MAIN / 2.0, from, (axes.tail(r) - axes.lead(r) + GAP_MAIN, to - from));
            let nodes = l.nodes.iter().enumerate().filter(|&(o, _)| o != u).map(|(_, n)| n.rect);
            let boxes = nodes.chain(l.notes.iter().map(|n| n.sheet.rect));
            // A group that has a node in its layer is in the way along all of that, also where its rows have closed up since.
            let foreign = l.groups.iter().enumerate().filter(|&(gr, _)| !nest.holds(gr, nest.node[u])).map(|(gr, laid)| {
                let (first, last) = layers_of(&v, &members_of(&v, gr));
                let ((a0, a1), along) = (axes.across(&laid.rect), axes.lead(&swept));
                if (first..=last).contains(&v.layer[u]) { axes.rect(along, a0, (1.0, a1 - a0)) } else { laid.rect }
            });
            let held = nest.node[u].is_none_or(|gr| l.groups[gr].rect.contains(&swept));
            let lines = || l.edges.iter().zip(&lays).filter(|(_, lay)| ![lay.a, lay.b].contains(&u)).flat_map(|(e, _)| &e.curves);
            if held && !boxes.chain(foreign).any(|o| o.intersects(&swept)) && !lines().any(|c| meets(c, &swept)) {
                wrong.push(format!("{} is at {}, not over the middle of its edges at {want}", l.nodes[u].node.id, centre(u)));
            }
        }
        wrong
    }

    /// The boxes no edge leads to that were pushed out of the way and left there: much further from what
    /// is beside them than where all is closed up.
    fn stranded(l: &Laid, g: &Graph) -> usize {
        let axes = Axes(g.direction);
        let (v, lays) = vertices(g, axes);
        let loose: Vec<usize> = (0..v.real).filter(|&u| !lays.iter().any(|lay| [lay.a, lay.b].contains(&u))).collect();
        if loose.is_empty() || l.placed_by.1 == Placing::ClosedUp {
            return 0;
        }
        let closed_up = laid_with(g, l.placed_by.0, Placing::ClosedUp, &mut Orders::default());
        // How far the nearest thing is beside it, a box, another group or a line. None where it is alone there.
        let nest = Nest::new(g);
        let near = |l: &Laid, u: usize| {
            let r = l.nodes[u].rect;
            let ((lo, hi), (from, to)) = (axes.across(&r), (axes.lead(&r), axes.tail(&r)));
            let beside = |o: &Rect| axes.lead(o) < to && from < axes.tail(o);
            let nodes = l.nodes.iter().enumerate().filter(|&(o, _)| o != u).map(|(_, n)| n.rect);
            let foreign = l.groups.iter().enumerate().filter(|&(gr, _)| !nest.holds(gr, nest.node[u])).map(|(_, gr)| gr.rect);
            let boxes = nodes.chain(foreign).filter(beside).map(|o| axes.across(&o));
            let points = l.edges.iter().flat_map(|e| &e.curves).flat_map(|c| (0..=20).map(|k| on_curve(c, f64::from(k) / 20.0)));
            let lines = points.filter(|&p| from <= axes.main_of(p) && axes.main_of(p) <= to).map(|p| (axes.cross_of(p), axes.cross_of(p)));
            boxes.chain(lines).map(|(a, b)| (a - hi).max(lo - b)).reduce(f64::min)
        };
        let far = |u: &usize| near(l, *u).zip(near(&closed_up, *u)).is_some_and(|(now, then)| now > then + 60.0);
        loose.into_iter().filter(far).count()
    }

    /// What is wrong with some graphs, and the counts that may not grow.
    #[derive(Default)]
    struct Found {
        broken: Vec<String>,
        steps: usize,
        titled_steps: usize,
        wide_steps: usize,
        shaped_steps: usize,
        noted_steps: usize,
        swings: usize,
        crossings: usize,
        on_lines: usize,
        left_behind: usize,
    }

    impl Found {
        fn with(mut self, o: Found) -> Found {
            self.broken.extend(o.broken);
            Found {
                broken: self.broken,
                steps: self.steps + o.steps,
                titled_steps: self.titled_steps + o.titled_steps,
                wide_steps: self.wide_steps + o.wide_steps,
                shaped_steps: self.shaped_steps + o.shaped_steps,
                noted_steps: self.noted_steps + o.noted_steps,
                swings: self.swings + o.swings,
                crossings: self.crossings + o.crossings,
                on_lines: self.on_lines + o.on_lines,
                left_behind: self.left_behind + o.left_behind,
            }
        }
    }

    fn look_at(cases: impl Iterator<Item = Case>) -> Found {
        let mut broken = vec![];
        let (mut steps, mut titled_steps, mut wide_steps, mut shaped_steps, mut noted_steps) = (0, 0, 0, 0, 0);
        let (mut swings, mut crossings, mut on_lines, mut left_behind) = (0, 0, 0, 0);
        let mut uncounted = 0;
        for Case { seed, show, routing, with } in cases {
            let graph = random_graph(seed);
            let graph = match with {
                With::Nested => many_groups(seed).nested(seed).shaped(seed).noted(seed),
                With::NestedWide => many_groups(seed).nested(seed).wide(),
                With::Nothing => graph,
                With::TallTitles => graph.titled(),
                With::WideTitles => graph.wide(),
                With::WideTitlesAndNotes => graph.wide().noted(seed),
                With::Shapes => graph.shaped(seed),
                With::ShapesAndNotes => graph.shaped(seed).noted(seed),
            };
            let g = match show {
                Ends::Plain => graph,
                Ends::Marked => graph.marked(seed),
                Ends::Texted => graph.marked(seed).texted(seed),
            }
            .graph(routing);
            let l = layout(&g);
            // The ratchet below counts graphs without markers.
            let steps = match (show, with) {
                (Ends::Marked | Ends::Texted, _) | (_, With::WideTitlesAndNotes | With::Nested | With::NestedWide) => &mut uncounted,
                (Ends::Plain, With::Nothing) => &mut steps,
                (Ends::Plain, With::TallTitles) => &mut titled_steps,
                (Ends::Plain, With::WideTitles) => &mut wide_steps,
                (Ends::Plain, With::Shapes) => &mut shaped_steps,
                (Ends::Plain, With::ShapesAndNotes) => &mut noted_steps,
            };
            let mut fail = |what: String| broken.push(format!("seed {seed} {routing} {with:?} {show:?}: {what}"));
            let (ordering, placing, sides, ref middle) = l.placed_by;
            if !settles(&g, sides) {
                fail("the placement does not settle".into());
            }
            // With three groups or more there may be no way around: counted in a test of its own.
            if !matches!(with, With::Nested | With::NestedWide) {
                for what in entered(&l, &g) {
                    fail(what);
                }
            }
            // What is in one layer is in line, whatever group it is in.
            if l.shared == Shared::AcrossGroups {
                let layer = vertices(&g, Axes(g.direction)).0.layer;
                let mid = |u: usize| Axes(g.direction).mid(&l.nodes[u].rect);
                for u in 0..l.nodes.len() {
                    if let Some(o) = (0..u).find(|&o| layer[o] == layer[u] && (mid(o) - mid(u)).abs() > 0.05) {
                        fail(format!("{} and {} are in one layer and not in line", l.nodes[o].node.id, l.nodes[u].node.id));
                    }
                }
            }
            let nest = Nest::new(&g);
            for (i, LaidNode { rect: r, node: n }) in l.nodes.iter().enumerate() {
                for LaidNode { rect: o, node: m } in &l.nodes[i + 1..] {
                    if r.intersects(o) {
                        fail(format!("{} overlaps {}", n.id, m.id));
                    }
                }
                for (j, LaidGroup { rect: gr, title, .. }) in l.groups.iter().enumerate() {
                    if (Rect { h: title_height(title), ..*gr }).intersects(r) {
                        fail(format!("the title of group {j} is on {}", n.id));
                    }
                    let member = nest.holds(j, nest.node[i]);
                    // Half a gap of clear space around a box that is not the node's.
                    let m = GAP_CROSS / 2.0;
                    let around = Rect { x: gr.x - m, y: gr.y - m, w: gr.w + 2.0 * m, h: gr.h + 2.0 * m };
                    if member != gr.contains(r) || (!member && around.intersects(r)) {
                        fail(format!("group {j} and node {}", n.id));
                    }
                }
            }
            for (j, LaidGroup { rect: r, title, side, .. }) in l.groups.iter().enumerate() {
                if r.w < title_width(title) + 2.0 * side - 0.01 {
                    fail(format!("group {j} is narrower than its title"));
                }
                for (k, LaidGroup { rect: o, .. }) in l.groups.iter().enumerate().skip(j + 1) {
                    if !nest.holds(j, Some(k)) && r.grown(GAP_CROSS / 2.0).intersects(o) {
                        fail(format!("group {j} overlaps group {k}, or nearly"));
                    }
                    // One in another is under its title, and as far inside its border as a node.
                    let top = title_height(title) + GROUP_PAD;
                    let under = Rect {
                        x: r.x + GROUP_PAD - 0.01,
                        y: r.y + top - 0.01,
                        w: r.w - 2.0 * GROUP_PAD + 0.02,
                        h: r.h - top - GROUP_PAD + 0.02,
                    };
                    if nest.holds(j, Some(k)) && !under.contains(o) {
                        fail(format!("group {k} is not inside group {j}"));
                    }
                }
            }
            let mut orders = Orders { middle: middle.clone(), ..Orders::default() };
            let without = widened_layout(&g, &mut Room { sides, ordering, placing, ..Room::default() }, &mut orders);
            // Down through a group's title, there is line to see between it and the marker.
            for (j, gr) in l.groups.iter().enumerate() {
                let boxes = l.nodes.iter().map(|n| &n.rect).chain(l.notes.iter().map(|n| &n.sheet.rect));
                let boxes = boxes.chain(nest.inside(j).map(|k| &l.groups[k].rect));
                // Where the arrows run right, a line or a label can be the first thing under it: a line with its room.
                let own = l.edges.iter().zip(&g.edges).filter(|(_, e)| {
                    g.direction == Direction::Right && nest.holds(j, nest.common(group_of(&g, &e.from), group_of(&g, &e.to)))
                });
                let lines = own.flat_map(|(e, _)| {
                    let label = e.label.as_ref().map(|(x, y, t)| label_rect(*x, *y, t, e.tone).y);
                    label.into_iter().chain(e.curves.iter().flatten().map(|p| p.1 - WAYPOINT / 2.0))
                });
                let first = boxes.filter(|r| gr.rect.contains(r)).map(|r| r.y).chain(lines).fold(f64::INFINITY, f64::min);
                let room = first - gr.rect.y - title_height(&gr.title) - GROUP_PAD;
                let passed = g.direction == Direction::Down && l.passes(gr);
                if passed && room < 12.0 - 0.01 {
                    fail(format!("an edge goes through the title of group {j}, with {room} under it"));
                }
                // Room only where one would go through without it: a curve
                // that grazed the title may miss it now.
                // A line can have gone level with something since the box was drawn around the room it had.
                // An outer one moves with the room in those inside it, so only one with none in it is asked.
                let innermost = nest.inside(j).next().is_none();
                if !passed && innermost && show == Ends::Plain && room > WAYPOINT && !without.passes(&without.groups[j]) {
                    fail(format!("no edge would go through the title of group {j}, with {room} under it"));
                }
            }
            // Routed orthogonally, an edge goes straight through a title: no turn is behind it.
            if g.direction == Direction::Down && routing == "orthogonal" {
                for (j, gr) in l.groups.iter().enumerate() {
                    let turned = l.edges.iter().flat_map(|e| &e.curves).any(|c| c[0].0 != c[3].0 && meets(c, &gr.title_patch()));
                    if turned {
                        fail(format!("an edge turns behind the title of group {j}"));
                    }
                }
            }
            // No line runs along a group's border: beside one it stands clear of it.
            for (j, LaidGroup { rect: gr, .. }) in l.groups.iter().enumerate() {
                for (e, ge) in l.edges.iter().zip(&g.edges) {
                    for (a, b) in runs(e) {
                        let along = |lo: f64, hi: f64, p: f64, q: f64| p.max(q).min(hi) - p.min(q).max(lo) > TURN_CORNER;
                        let off = |at: f64, lo: f64, hi: f64| (at - lo).abs().min((at - hi).abs());
                        let near = if a.0 == b.0 {
                            along(gr.y, gr.y + gr.h, a.1, b.1).then(|| off(a.0, gr.x, gr.x + gr.w))
                        } else {
                            along(gr.x, gr.x + gr.w, a.0, b.0).then(|| off(a.1, gr.y, gr.y + gr.h))
                        };
                        if let Some(d) = near.filter(|d| *d < 6.0) {
                            fail(format!("{}->{} runs along the border of group {j}, {d} from it", ge.from, ge.to));
                        }
                    }
                }
            }
            // Boxes drawn together, in one layer (one centre along the arrows) and
            // one group, are one size along the arrows; a diamond keeps its own.
            let along = |r: &Rect| if g.direction == Direction::Down { (r.y + r.h / 2.0, r.h) } else { (r.x + r.w / 2.0, r.w) };
            for (i, LaidNode { rect: r, node: n }) in l.nodes.iter().enumerate() {
                for LaidNode { rect: o, node: m } in &l.nodes[i + 1..] {
                    let (same_layer, same_group) = ((along(r).0 - along(o).0).abs() < 0.01, n.group == m.group);
                    let boxes = n.face.shape != Shape::Diamond && m.face.shape != Shape::Diamond;
                    if same_layer && same_group && boxes && (along(r).1 - along(o).1).abs() > 0.01 {
                        fail(format!("{} and {} share a layer and a group but not a size", n.id, m.id));
                    }
                }
            }
            let labels: Vec<Rect> =
                l.edges.iter().filter_map(|e| e.label.as_ref().map(|(x, y, t)| label_rect(*x, *y, t, e.tone))).collect();
            for what in wrong_notes(&l, &g, &labels) {
                fail(what);
            }
            if routing == "orthogonal" && l.labels_on_lines() > 0 {
                fail("a label has another edge's line behind it".into());
            }
            for what in labels_by_markers(&l, &g) {
                fail(what);
            }
            // A marker is in a group or out of it, and not on its border, which is 2 wide.
            for m in l.edges.iter().flat_map(|e| drawn_markers(e, Axes(g.direction))) {
                for (j, LaidGroup { rect: gr, .. }) in l.groups.iter().enumerate() {
                    if gr.grown(1.0).intersects(&m.rect) && !gr.grown(-1.0).contains(&m.rect) {
                        fail(format!("a {:?} is on the border of group {j}", m.marker));
                    }
                }
            }
            for (i, lr) in labels.iter().enumerate() {
                for LaidNode { rect: r, node: n } in &l.nodes {
                    if lr.intersects(r) {
                        fail(format!("a label is on {}", n.id));
                    }
                }
                for o in &labels[i + 1..] {
                    if lr.intersects(o) {
                        fail("two labels overlap".into());
                    }
                }
            }
            let down = g.direction == Direction::Down;
            let cross = |p: (f64, f64)| if down { p.0 } else { p.1 };
            let main = |p: (f64, f64)| if down { p.1 } else { p.0 };
            let pairs: Vec<(&LaidEdge, &crate::model::Edge)> = l.edges.iter().zip(&g.edges).collect();
            // The label of an edge that leaves a diamond stands before the next layer of
            // nodes, or where groups keep rows of their own, the next node of its group in line with it.
            // Curved, one that another edge crosses there may slide further.
            for (e, ge) in pairs.iter().filter(|_| routing == "orthogonal") {
                let middle = |n: &LaidNode| main((n.rect.x + n.rect.w / 2.0, n.rect.y + n.rect.h / 2.0));
                let from = l.nodes.iter().find(|n| n.node.id == ge.from).expect("parse checked that every edge's ends name nodes");
                let Some((x, y, t)) = e.label.as_ref().filter(|_| from.node.face.shape == Shape::Diamond) else { continue };
                let (a, b) = (middle(from), main((*x, *y)));
                let text = label_rect(*x, *y, t, e.tone);
                let in_line = |n: &LaidNode| {
                    let ((a, b), (lo, hi)) = (Axes(g.direction).across(&n.rect), Axes(g.direction).across(&text));
                    a < hi && lo < b
                };
                let beside = l.nodes.iter().filter(|n| l.shared == Shared::AcrossGroups || (n.node.group == from.node.group && in_line(n)));
                if beside.map(middle).any(|m| (m - a).abs() > 1.0 && (m - a) * (b - a) > 0.0 && (m - a).abs() < (b - a).abs()) {
                    fail(format!("{t:?} is past the layer next to diamond {}", ge.from));
                }
            }
            // An end with a marker it does not draw joins the edge that does.
            let draws_head = |(e, ge): &(&LaidEdge, &crate::model::Edge)| e.marks.head == ge.marks.head;
            if routing == "curved" && show == Ends::Plain && matches!(with, With::Nothing | With::Shapes) {
                swings += l.edges.iter().map(|e| swings_back(e, down)).sum::<usize>();
                crossings += l.crossings();
                on_lines += l.labels_on_lines();
                left_behind += stranded(&l, &g);
            }
            let draws_tail = |(e, ge): &(&LaidEdge, &crate::model::Edge)| e.marks.tail == ge.marks.tail;
            for (i, &(e, ge)) in pairs.iter().enumerate() {
                let (from_box, to) = (at(&l, &ge.from), at(&l, &ge.to));
                let (first, last) = (e.curves[0], e.curves[e.curves.len() - 1]);
                let straight = |c: &Curve| c.iter().all(|p| cross(*p) == cross(c[0]));
                if (draws_tail(&(e, ge)) && !straight(&first))
                    || (draws_head(&(e, ge)) && !straight(&last))
                    || cross(last[2]) != cross(last[3])
                {
                    fail(format!("{}->{} meets a box or an edge at an angle", ge.from, ge.to));
                }
                let same = |o: &(&LaidEdge, &crate::model::Edge)| {
                    let bare = o.1.end_labels.head.is_none() && ge.end_labels.head.is_none();
                    bare && o.1.to == ge.to && o.1.tone == ge.tone && o.1.style == ge.style && o.1.marks.head == ge.marks.head
                };
                // The same at the tail.
                let same_tail = |o: &(&LaidEdge, &crate::model::Edge)| {
                    let bare = o.1.end_labels.tail.is_none() && ge.end_labels.tail.is_none();
                    let marked = ge.marks.tail.is_some() && o.1.marks.tail == ge.marks.tail;
                    bare && marked && o.1.from == ge.from && o.1.tone == ge.tone && o.1.style == ge.style
                };
                if !draws_tail(&(e, ge)) {
                    let on_run = pairs.iter().any(|o| {
                        draws_tail(o)
                            && same_tail(o)
                            && o.0.curves.iter().any(|c| c[3] == first[0] || (routing == "orthogonal" && near_curves(o.0, first[0])))
                    });
                    if !on_run {
                        fail(format!("{}->{} has no marker at its tail and meets none", ge.from, ge.to));
                    }
                }
                if !draws_head(&(e, ge)) {
                    // It ends on the run of a head edge into the same node, in its tone, style and marker.
                    let on_run = pairs.iter().any(|o| {
                        draws_head(o)
                            && same(o)
                            && o.0.curves.iter().any(|c| c[0] == last[3] || (routing == "orthogonal" && near_curves(o.0, last[3])))
                    });
                    if !on_run {
                        fail(format!("{}->{} has no arrowhead and meets none", ge.from, ge.to));
                    }
                }
                // An edge that joins another at an arrowhead stops 4 behind its tip or more, as the
                // line that draws it does: nearer, its square end would show beside the tip.
                let at_tip = |p: (f64, f64), tip: (f64, f64)| (cross(p) - cross(tip)).abs() < 1.0 && (main(p) - main(tip)).abs() < 3.99;
                for o in &pairs {
                    let (tail, head) = (o.0.curves[0][0], o.0.curves[o.0.curves.len() - 1][3]);
                    let tail_tip =
                        if main(tail) > main((from_box.x + from_box.w / 2.0, from_box.y + from_box.h / 2.0)) { 2.0 } else { -2.0 };
                    let tail = if down { (tail.0, tail.1 + tail_tip) } else { (tail.0 + tail_tip, tail.1) };
                    let arrow = Some(Marker::Arrow);
                    let on_head = !draws_head(&(e, ge)) && o.0.marks.head == arrow && same(o) && at_tip(last[3], head);
                    let on_tail = !draws_tail(&(e, ge)) && o.0.marks.tail == arrow && same_tail(o) && at_tip(first[0], tail);
                    if on_head || on_tail {
                        fail(format!("{}->{} runs to the tip that {}->{} draws", ge.from, ge.to, o.1.from, o.1.to));
                    }
                }
                for o in &pairs[i + 1..] {
                    let end = |x: &LaidEdge| x.curves[x.curves.len() - 1][3];
                    let start = |x: &LaidEdge| x.curves[0][0];
                    let side = |p: (f64, f64)| main(p) > main((from_box.x + from_box.w / 2.0, from_box.y + from_box.h / 2.0));
                    if draws_tail(&(e, ge)) && draws_tail(o) && same_tail(o) && side(start(e)) == side(start(o.0)) {
                        fail(format!("{}->{} and {}->{} have two markers on one side of {}", ge.from, ge.to, o.1.from, o.1.to, ge.from));
                    }
                    if draws_head(&(e, ge)) && draws_head(o) && same(o) && ge.marks.head.is_some() && main(end(e)) == main(end(o.0)) {
                        fail(format!("{}->{} and {}->{} have two arrowheads on one side of {}", ge.from, ge.to, o.1.from, o.1.to, ge.to));
                    }
                }
                // No piece doubles back on the one before it.
                let way = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0, b.1 - a.1);
                for w in e.curves.windows(2) {
                    let out = if w[0][3] == w[0][2] { way(w[0][0], w[0][3]) } else { way(w[0][2], w[0][3]) };
                    let on = if w[1][1] == w[1][0] { way(w[1][0], w[1][3]) } else { way(w[1][0], w[1][1]) };
                    if out.0 * on.0 + out.1 * on.1 < -0.01 {
                        fail(format!("{}->{} doubles back: {:?} then {:?}", ge.from, ge.to, w[0], w[1]));
                    }
                }
                // Curved, no piece runs steeper than STEEP between its two ends:
                // its gap was widened for it.
                if routing == "curved" {
                    for c in &e.curves {
                        let (dm, dc) = ((main(c[3]) - main(c[0])).abs(), (cross(c[3]) - cross(c[0])).abs());
                        if dc > STEEP * dm + 0.01 {
                            fail(format!("{}->{} runs {:.2} across for {:.2} along: {c:?}", ge.from, ge.to, dc, dm));
                        }
                    }
                }
                // No curve overshoots its two ends across the arrows.
                for c in &e.curves {
                    let (lo, hi) = (cross(c[0]).min(cross(c[3])) - 0.01, cross(c[0]).max(cross(c[3])) + 0.01);
                    if [c[1], c[2]].iter().any(|p| cross(*p) < lo || cross(*p) > hi) {
                        fail(format!("{}->{} overshoots: {c:?}", ge.from, ge.to));
                    }
                }
                if routing == "orthogonal" {
                    // Each piece is a straight run along one axis, or a corner that turns by one.
                    for c in &e.curves {
                        let run = c.iter().all(|p| p.0 == c[0].0) || c.iter().all(|p| p.1 == c[0].1);
                        let d = (c[3].0 - c[0].0).abs();
                        let corner = d <= TURN_CORNER + 0.01 && ((c[3].1 - c[0].1).abs() - d).abs() < 0.01;
                        if !run && !corner {
                            fail(format!("{}->{} has a piece that is neither a run nor a corner: {c:?}", ge.from, ge.to));
                        }
                    }
                    // A step across shorter than JOG, between two runs along the arrows: counted.
                    *steps += small_steps(e, Axes(g.direction));
                    // An edge without a head joins the one that draws it: they share no
                    // more than a corner's length of line.
                    if !draws_head(&(e, ge)) {
                        let shared: f64 = pairs
                            .iter()
                            .filter(|o| draws_head(o) && same(o))
                            .map(|o| runs(e).iter().map(|a| runs(o.0).iter().map(|b| shared_length(a, b)).sum::<f64>()).sum::<f64>())
                            .sum();
                        if shared > TURN_CORNER + 0.01 {
                            fail(format!("{}->{} runs {shared} along the shared line", ge.from, ge.to));
                        }
                    }
                    if !draws_tail(&(e, ge)) {
                        let shared: f64 = pairs
                            .iter()
                            .filter(|o| draws_tail(o) && same_tail(o))
                            .map(|o| runs(e).iter().map(|a| runs(o.0).iter().map(|b| shared_length(a, b)).sum::<f64>()).sum::<f64>())
                            .sum();
                        if shared > TURN_CORNER + 0.01 {
                            fail(format!("{}->{} runs {shared} along the shared line at its tail", ge.from, ge.to));
                        }
                    }
                    // An arrowhead has a straight run before it, longer than the head from its tip to its notch.
                    if draws_head(&(e, ge)) {
                        let mut run = 0.0;
                        for c in e.curves.iter().rev() {
                            if !(c[1] == c[0] && c[2] == c[3]) || (cross(c[0]) - cross(last[3])).abs() > 0.01 {
                                break;
                            }
                            run += (main(c[3]) - main(c[0])).abs();
                        }
                        if run < LANE_HEAD - TURN_CORNER - 2.0 - 0.01 {
                            fail(format!("{}->{} has {run} of straight line before its arrowhead", ge.from, ge.to));
                        }
                    }
                    // And a marked tail as much after it.
                    if e.marks.tail.is_some() {
                        let mut run = 0.0;
                        for c in &e.curves {
                            if !(c[1] == c[0] && c[2] == c[3]) || (cross(c[0]) - cross(first[0])).abs() > 0.01 {
                                break;
                            }
                            run += (main(c[3]) - main(c[0])).abs();
                        }
                        if run < LANE_HEAD - TURN_CORNER - 0.01 {
                            fail(format!("{}->{} has {run} of straight line after its tail's marker", ge.from, ge.to));
                        }
                    }
                    // No two edges share a stretch of one line: each turn has its own lane.
                    // Edges that share an arrowhead join onto one line on purpose.
                    for o in &pairs[i + 1..] {
                        if !same(o) && !same_tail(o) && runs(e).iter().any(|a| runs(o.0).iter().any(|b| overlap(a, b))) {
                            fail(format!("{}->{} and {}->{} run along the same line", ge.from, ge.to, o.1.from, o.1.to));
                        }
                    }
                }
                // A label sits in a group's box when both its edge's ends are in the
                // group, and clear of the box when not.
                if let Some((x, y, t)) = &e.label {
                    let lr = label_rect(*x, *y, t, e.tone);
                    let both = nest.common(group_of(&g, &ge.from), group_of(&g, &ge.to));
                    for (j, LaidGroup { rect: gr, .. }) in l.groups.iter().enumerate() {
                        let own = nest.holds(j, both);
                        // Along the arrows as clear of the box, however many are around each other, as of a single one.
                        // A label on a curve may have moved.
                        let clear = GAP_MAIN / 2.0 - GROUP_PAD_ALONG - 0.01;
                        let along = if down {
                            Rect { y: gr.y - clear, h: gr.h + 2.0 * clear, ..*gr }
                        } else {
                            Rect { x: gr.x - clear, w: gr.w + 2.0 * clear, ..*gr }
                        };
                        if !own && routing == "orthogonal" && along.intersects(&lr) {
                            fail(format!("{}->{}'s label is close to group {}", ge.from, ge.to, g.groups[j].id));
                        }

                        if own != gr.contains(&lr) || (!own && gr.intersects(&lr)) {
                            fail(format!("{}->{}'s label and group {}", ge.from, ge.to, g.groups[j].id));
                        }
                    }
                }
                // Its line stops inside its arrowheads, on the straight run the edge ends
                // in, so the tip is where the layout has the edge end.
                let line = e.line();
                let mut stops = vec![];
                if e.marks.head == Some(Marker::Arrow) {
                    stops.push(("head", line[line.len() - 1][3], last[3], style::HEAD_PAST));
                }
                if e.marks.tail == Some(Marker::Arrow) {
                    stops.push(("tail", line[0][0], first[0], TIP_GAP + style::HEAD_PAST));
                }
                for (what, stop, end, by) in stops {
                    if (cross(stop) - cross(end)).abs() > 0.01 || ((main(stop) - main(end)).abs() - by).abs() > 0.01 {
                        fail(format!("{}->{}'s line stops at {stop:?}, not {by} short of {end:?} at its {what}", ge.from, ge.to));
                    }
                }
                // Every edge starts on its own node's outline, and an arrowhead
                // ends 2 short of it, along the arrows; an end with no marker on it.
                let node = |id: &str| l.nodes.iter().find(|n| n.node.id == id).unwrap();
                let LaidNode { rect: from, node: fnode } = node(&ge.from);
                let off = off_outline(fnode.face.shape, from, first[0]);
                if draws_tail(&(e, ge)) && !(-0.01..=0.01).contains(&off) {
                    fail(format!("{}->{} starts {off} from its node", ge.from, ge.to));
                }
                let (x, y) = last[3];
                let inward = |r: &Rect, m: f64| if m < main((r.x + r.w / 2.0, r.y + r.h / 2.0)) { 2.0 } else { -2.0 };
                let tip = match (ge.marks.head, down) {
                    (None, _) => (x, y),
                    (Some(_), true) => (x, y + inward(to, y)),
                    (Some(_), false) => (x + inward(to, x), y),
                };
                let gap = off_outline(node(&ge.to).node.face.shape, to, tip);
                if draws_head(&(e, ge)) && !(-0.01..=0.01).contains(&gap) {
                    fail(format!("{}->{} ends {} from its node", ge.from, ge.to, gap + 2.0));
                }
                for LaidNode { rect: r, node: n } in &l.nodes {
                    if n.id == ge.from || n.id == ge.to {
                        continue;
                    }
                    if e.curves.iter().any(|c| (0..=20).any(|k| inside(r, on_curve(c, f64::from(k) / 20.0)))) {
                        fail(format!("{}->{} runs through {}", ge.from, ge.to, n.id));
                    }
                }
            }
            // No marker is on another, or past a corner of the side it is on, but
            // for arrowheads alone: a full side has them closer than the room kept for them.
            let drawn: Vec<(Drawn, &str)> = pairs
                .iter()
                .flat_map(|(e, ge)| {
                    let mut ids = vec![];
                    ids.extend(e.marks.head.map(|_| ge.to.as_str()));
                    ids.extend(e.marks.tail.map(|_| ge.from.as_str()));
                    drawn_markers(e, Axes(g.direction)).into_iter().zip(ids)
                })
                .collect();
            for (i, (m, id)) in drawn.iter().enumerate() {
                for (o, oid) in &drawn[i + 1..] {
                    if m.rect.intersects(&o.rect) && (m.marker, o.marker) != (Marker::Arrow, Marker::Arrow) {
                        fail(format!("a {:?} at {id} is on a {:?} at {oid}", m.marker, o.marker));
                    }
                }
                let (r, n) = (&m.rect, at(&l, id));
                let within = if down { r.x >= n.x && r.x + r.w <= n.x + n.w } else { r.y >= n.y && r.y + r.h <= n.y + n.h };
                if !within && m.marker != Marker::Arrow {
                    fail(format!("a {:?} at {id} is past its corner", m.marker));
                }
            }
            // Every text at an end is drawn, right by its own node and beside its
            // side, clear of every box, line, marker and other text, and in the
            // node's group or in none.
            let mut texts: Vec<(Rect, String)> = vec![];
            for (e, ge) in &pairs {
                let given =
                    [(&ge.end_labels.tail, &ge.from, e.curves[0][0]), (&ge.end_labels.head, &ge.to, e.curves[e.curves.len() - 1][3])];
                let given: Vec<_> = given.into_iter().filter_map(|(t, id, p)| t.as_ref().map(|t| (t, id, p))).collect();
                if given.len() != e.end_labels.len() {
                    fail(format!("{}->{} draws {} of its {} texts", ge.from, ge.to, e.end_labels.len(), given.len()));
                }
                for (t, id, p) in given {
                    let near = |x: &&Text| {
                        let (r, n) = (x.rect(), at(&l, id));
                        let (before, after) = if down { (n.y - r.y - r.h, r.y - n.y - n.h) } else { (n.x - r.x - r.w, r.x - n.x - n.w) };
                        let (lo, hi) = if down { (r.x, r.x + r.w) } else { (r.y, r.y + r.h) };
                        let (nlo, nhi) = if down { (n.x, n.x + n.w) } else { (n.y, n.y + n.h) };
                        // Past the longest marker by 4, beside its line by 4, within the side.
                        let off = if down { lo - p.0 } else { p.1 - hi };
                        x.content == *t && before.max(after) <= 19.01 && (off - 4.0).abs() < 0.01 && lo >= nlo - 0.01 && hi <= nhi + 0.01
                    };
                    match e.end_labels.iter().find(near) {
                        Some(x) => texts.push((x.rect(), id.clone())),
                        None => fail(format!("{}->{}'s {t:?} is not beside {id}: {:?}", ge.from, ge.to, e.end_labels)),
                    }
                }
            }
            for (i, (r, id)) in texts.iter().enumerate() {
                if let Some(n) = l.nodes.iter().find(|n| n.rect.intersects(r) && (n.node.face.shape == Shape::Box || n.node.id != *id)) {
                    fail(format!("a text at {id} is on {}", n.node.id));
                }
                let LaidNode { rect: own, node } = l.nodes.iter().find(|n| n.node.id == *id).unwrap();
                let points = (0..=8).flat_map(|k| {
                    let t = f64::from(k) / 8.0;
                    let (x, y) = (r.x + t * r.w, r.y + t * r.h);
                    [(x, r.y), (x, r.y + r.h), (r.x, y), (r.x + r.w, y)]
                });
                if points.into_iter().any(|p| off_outline(node.face.shape, own, p) < 0.0) {
                    fail(format!("a text at {id} is over its outline"));
                }
                if r.x < 0.0 || r.y < 0.0 || r.x + r.w > l.w + 0.01 || r.y + r.h > l.h + 0.01 {
                    fail(format!("a text at {id} is outside the picture"));
                }
                if l.notes.iter().any(|n| n.sheet.rect.intersects(r)) {
                    fail(format!("a text at {id} is on a note"));
                }
                if texts[i + 1..].iter().any(|(o, _)| o.intersects(r)) || labels.iter().any(|o| o.intersects(r)) {
                    fail(format!("a text at {id} is on another"));
                }
                for (e, ge) in &pairs {
                    if line_meets(e, r) || drawn_markers(e, Axes(g.direction)).iter().any(|m| m.rect.intersects(r)) {
                        fail(format!("a text at {id} is on {}->{}", ge.from, ge.to));
                    }
                }
                let inner = group_of(&g, id);
                for (j, (LaidGroup { rect: gr, .. }, gg)) in l.groups.iter().zip(&g.groups).enumerate() {
                    let own = nest.holds(j, inner);
                    if own != gr.contains(r) || (!own && gr.intersects(r)) {
                        fail(format!("a text at {id} and group {}", gg.id));
                    }
                }
            }
            for what in unbalanced(&l, &g) {
                fail(what);
            }
            // The ends on one side of a box keep apart, and clear of its corners:
            // SLOT_GAP and CORNER_ROOM where the side has room, an even spread where not.
            let mut sides: BTreeMap<(usize, bool), Vec<f64>> = BTreeMap::new();
            let mut heads: BTreeMap<(usize, bool), Vec<f64>> = BTreeMap::new();
            for (e, ge) in &pairs {
                let k = |id: &str| l.nodes.iter().position(|n| n.node.id == id).unwrap();
                let side = |p: (f64, f64), k: usize| {
                    let r = &l.nodes[k].rect;
                    (k, main(p) > main((r.x + r.w / 2.0, r.y + r.h / 2.0)))
                };
                if draws_tail(&(e, ge)) {
                    let tail = e.curves[0][0];
                    sides.entry(side(tail, k(&ge.from))).or_default().push(cross(tail));
                }
                if draws_head(&(e, ge)) {
                    let head = e.curves[e.curves.len() - 1][3];
                    sides.entry(side(head, k(&ge.to))).or_default().push(cross(head));
                    heads.entry(side(head, k(&ge.to))).or_default().push(cross(head));
                }
            }
            for ((k, leaving), mut ends) in sides {
                // The stretch of the side that ends may use: all of a box's.
                let (lo, len) = room(l.nodes[k].node.face.shape, &l.nodes[k].rect, Axes(g.direction));
                ends.sort_by(f64::total_cmp);
                ends.dedup_by(|a, b| (*a - *b).abs() < 0.01);
                let n = ends.len();
                // Stated here, not read from SLOT_GAP and CORNER_ROOM, so a change to them shows.
                // Curved, no arrowhead is in the room kept for another: that is 14 wide.
                let is_head = |at: f64| heads.get(&(k, leaving)).is_some_and(|on| on.iter().any(|c| (c - at).abs() < 0.01));
                let two_heads = ends.windows(2).any(|w| is_head(w[0]) && is_head(w[1]));
                let least = if routing == "curved" && show == Ends::Plain && two_heads { 14.0f64 } else { 12.0 };
                let apart = if n > 1 { least.min(len * 0.76 / (n - 1) as f64) } else { 0.0 };
                let room = 10.0f64.min(len * 0.12);
                if ends.windows(2).any(|w| w[1] - w[0] < apart - 0.01) {
                    fail(format!("ends on a side of {} closer than {apart}: {ends:?}", l.nodes[k].node.id));
                }
                if ends.iter().any(|c| *c < lo + room - 0.01 || *c > lo + len - room + 0.01) {
                    fail(format!("an end within {room} of a corner of {}: {ends:?}", l.nodes[k].node.id));
                }
                // On a diamond, the middle three fifths of the side, clear of the far corners.
                let r = &l.nodes[k].rect;
                let (mid, half) = if down { (r.x + r.w / 2.0, r.w / 2.0) } else { (r.y + r.h / 2.0, r.h / 2.0) };
                if l.nodes[k].node.face.shape == Shape::Diamond && ends.iter().any(|c| (c - mid).abs() > 0.6 * half + 0.01) {
                    fail(format!("an end near a far corner of diamond {}: {ends:?}", l.nodes[k].node.id));
                }
                // Routed orthogonally, the ends on a side are evenly about its middle, one alone
                // in it, to within the step each may take to keep a line straight.
                let mean = ends.iter().sum::<f64>() / n as f64;
                if routing == "orthogonal" && (mean - (lo + len / 2.0)).abs() >= 4.0 {
                    // The main route may take the middle with others beside it in one place.
                    let lays = vertices(&g, Axes(g.direction)).1;
                    let side = SideKey { node: k, end: if leaving { End::Leaving } else { End::Arriving } };
                    // One that shares its arrowhead may end where it meets the line of another.
                    let aligned = middle.get(&side).is_some_and(|&held| {
                        lays.iter().enumerate().filter(|(_, e)| e.sides().contains(&side)).any(|(i, _)| {
                            let curves = &l.edges[i].curves;
                            let p = if leaving { curves[0][0] } else { curves.last().unwrap()[3] };
                            (i == held.edge || shares(&g, &lays, side, i, held.edge)) && (cross(p) - mid).abs() < 4.0
                        })
                    });
                    // An isolated terminal may mirror its sibling. Check both rendered
                    // lines and the position of both destinations independently.
                    let mirrored = !leaving
                        && n == 1
                        && (ends[0] - mid).abs() <= 12.01
                        && lays.iter().any(|e| {
                            if !e.forward || e.b != k || lays.iter().filter(|l| l.a == k || l.b == k).count() != 1 {
                                return false;
                            }
                            let branches: Vec<_> = lays.iter().enumerate().filter(|(_, l)| l.a == e.a).collect();
                            let centre = |v: usize| Axes(g.direction).centre(&l.nodes[v].rect);
                            let reflected = 2.0 * centre(e.a);
                            branches.len() == 2
                                && branches.iter().all(|&(i, b)| {
                                    let here = b.b == k;
                                    let y = if here { ends[0] } else { reflected - ends[0] };
                                    b.forward
                                        && b.label.is_none()
                                        && (here || (centre(b.b) + mid - reflected).abs() < 0.02)
                                        && l.edges[i].curves.iter().flatten().all(|&p| (cross(p) - y).abs() < 0.02)
                                })
                        });
                    if !mirrored && (n != 2 || !aligned) {
                        fail(format!("the ends on a side of {} are off centre: {ends:?}, centre {}", l.nodes[k].node.id, lo + len / 2.0));
                    }
                }
                let gaps = || ends.windows(2).map(|w| w[1] - w[0]);
                if routing == "orthogonal" && gaps().fold(0.0, f64::max) - gaps().fold(f64::INFINITY, f64::min) >= 16.0 {
                    fail(format!("the ends on a side of {} are not evenly apart: {ends:?}", l.nodes[k].node.id));
                }
            }
        }
        Found { broken, steps, titled_steps, wide_steps, shaped_steps, noted_steps, swings, crossings, on_lines, left_behind }
    }

    /// A random graph that the promises are held to.
    #[derive(Clone, Copy)]
    struct Case {
        seed: u64,
        /// What is at the edges' ends.
        show: Ends,
        routing: &'static str,
        /// What else is in the picture.
        with: With,
    }

    /// The graphs that the promises are held to.
    fn random_cases() -> Vec<Case> {
        let cases = |seeds: &[u64], withs: &[With]| -> Vec<Case> {
            let mut cases = vec![];
            for &seed in seeds {
                for show in [Ends::Plain, Ends::Marked, Ends::Texted] {
                    for &with in withs {
                        cases.extend(["curved", "orthogonal"].map(|routing| Case { seed, show, routing, with }));
                    }
                }
            }
            cases
        };
        let first = |n: u64| (0..n).collect::<Vec<u64>>();
        // In the last four, a chain in a group cannot be spaced evenly for what is in the way, or
        // has an edge that another one joins.
        let nested = [first(100), vec![115, 212, 415, 816]].concat();
        [
            cases(&first(400), &[With::Nothing, With::Shapes, With::ShapesAndNotes]),
            // Here a line runs beside the border of a group.
            cases(&[1003], &[With::ShapesAndNotes]),
            cases(&first(100), &[With::TallTitles, With::WideTitles, With::WideTitlesAndNotes]),
            cases(&nested, &[With::Nested, With::NestedWide]),
        ]
        .concat()
    }

    #[test]
    fn what_was_pushed_out_of_the_way_comes_back() {
        // Nothing leads to `legacy`, so no edge would have it back beside the others.
        let src = "routing: orthogonal\ndirection: down\ngroup shop\n  api: Order service\n  legacy: Legacy\n  queue: Queue\n  store: Store\nweb: Web\n\
            web -> queue\napi -> store\napi -> web\nweb -> store\nweb -> queue\napi -> store\n";
        let l = laid(src);
        let (api, legacy) = (at(&l, "api"), at(&l, "legacy"));
        assert!(legacy.x - api.x - api.w < 60.0, "{api:?} {legacy:?}");
    }

    #[test]
    fn the_order_with_the_fewest_crossings_drawn_is_kept() {
        // What `move_along` makes of this has few crossings in the rows and many once the lines have gone around the group.
        let src = "direction: down\ngroup g0\n  n0: x\n  n1: the gateway in front\n    tag: service\n  n2: a rather long service name\n    tag: service\n  \
            n6: a rather long service name\n    tag: service\n  n7: x\n    tag: service\nn3: the gateway in front\nn4: a rather long service name\n\
            n5: x\n  tag: service\nn8: db\nn3 -> n4 [bad]\nn6 -> n2: x\nn3 -> n4 [bad]: cache\nn2 -> n4\nn4 ..> n3\nn1 -> n4\nn0 -> n6\n\
            n6 -> n1\nn3 -> n6\nn6 -> n3: cache\nn7 -> n2 [bad]\nn3 ..> n8\nn7 -> n8\n";
        let crossings = laid(src).crossings();
        assert!(crossings <= 2, "{crossings} crossings");
    }

    #[test]
    fn lines_that_lie_on_each_other_do_not_cross() {
        let mut l = laid("direction: down\na\nb\nc\nd\na -> b\nc -> d\n");
        let straight = |x0: f64, x1: f64| vec![[(x0, 0.0), (x0, 30.0), (x1, 60.0), (x1, 90.0)]];
        // Apart by no more than rounding, and one on each side of the other at its ends.
        l.edges[0].curves = straight(50.0, 50.0);
        l.edges[1].curves = straight(50.0 - 1e-9, 50.0 + 3e-9);
        assert_eq!(l.crossings(), 0);
        l.edges[1].curves = straight(41.0, 65.0);
        assert_eq!(l.crossings(), 1);
    }

    #[test]
    fn lines_that_cross_where_two_pieces_meet_cross_once() {
        // The line on its way to n8 would cross the one between n2 and n4 right in the middle of that.
        let src = "direction: down\nrouting: orthogonal\nn0\nn1\nn2\nn3\nn4\nn5\nn6\nn7\nn8\n\
            n0 -- n3\nn2 -- n4\nn3 -- n6\nn3 -- n7\nn3 -- n8\nn5 -- n8\n";
        let mut l = laid(src);
        assert_eq!(l.crossings(), 0);
        assert_eq!(l.placed_by.1, Placing::ClosedUp, "the balanced picture has a crossing");
        // Every way two straight lines can meet at the middle of both.
        let straight = |(x0, y0): (f64, f64), (x1, y1): (f64, f64)| vec![[(x0, y0), (x0, y0), (x1, y1), (x1, y1)]];
        l.edges.truncate(2);
        for (from, to) in [((0.0, 0.0), (80.0, 80.0)), ((80.0, 80.0), (0.0, 0.0)), ((0.0, 40.0), (80.0, 40.0)), ((80.0, 40.0), (0.0, 40.0))]
        {
            l.edges[0].curves = straight((40.0, 0.0), (40.0, 80.0));
            l.edges[1].curves = straight(from, to);
            assert_eq!(l.crossings(), 1, "{from:?} to {to:?}");
        }
    }

    #[test]
    fn an_edge_that_leaves_a_short_side_beside_another_runs_straight() {
        // The two ends on the pill are nearer to its corners than ends on a longer side may come.
        let l = layout(&parse(include_str!("../examples/checkout.diagram")).unwrap().into_graph());
        let checkout = &l.edges[0].curves;
        let (from, to) = (checkout[0][0].1, checkout[checkout.len() - 1][3].1);
        assert!((from - to).abs() < 0.01, "from {from} to {to}");
    }

    #[test]
    fn a_loop_goes_straight_both_ways() {
        // The two edges of a loop are side by side and straight, and so is what the reader follows into it.
        for direction in ["down", "right"] {
            for routing in ["curved", "orthogonal"] {
                let src = format!(
                    "direction: {direction}\nrouting: {routing}\nstart [round]: Start\nvalid [diamond]: Valid?\nfix: Fix the form\n\
                     auth [diamond]: Signed in?\nlogin: Sign in\nsave: Save\nstart -> valid\nvalid -> fix: no\nfix -> valid\n\
                     valid -> auth: yes\nauth -> login: no\nlogin -> auth\nauth -> save: yes\n"
                );
                let l = laid(&src);
                for i in [0, 1, 2, 4, 5] {
                    let e = &l.edges[i];
                    let cross = |p: (f64, f64)| if direction == "down" { p.0 } else { p.1 };
                    let off = e.curves.iter().flatten().map(|&p| (cross(p) - cross(e.curves[0][0])).abs()).fold(0.0, f64::max);
                    assert!(off < 0.01, "{direction} {routing}: edge {i} is {off} off straight");
                }
            }
        }
    }

    #[test]
    fn an_edge_back_to_the_start_bends_and_not_the_way_there() {
        for direction in ["down", "right"] {
            for routing in ["curved", "orthogonal"] {
                let src = format!("direction: {direction}\nrouting: {routing}\na\nb\nc\nd\na -> b\nb -> c\nc -> d\nd -> a: again\n");
                let l = laid(&src);
                let cross = |p: (f64, f64)| if direction == "down" { p.0 } else { p.1 };
                let straight = |e: &&LaidEdge| (cross(e.curves[0][0]) - cross(e.curves[e.curves.len() - 1][3])).abs() < 0.01;
                let forth = l.edges[..3].iter().filter(straight).count();
                // Square ends sit evenly about the middle of a side, so beside the edge back there is not always room to be level.
                assert!(forth >= if routing == "curved" { 3 } else { 2 }, "{direction} {routing}: {forth} of 3 straight");
            }
        }
    }

    #[test]
    fn boxes_on_the_branches_of_one_keep_even_gaps() {
        // Boxes further on would pull some of them out of their row's rhythm.
        let sources = [
            (
                "direction: down\nrouting: curved\nroot\na\nb\nc: c a longer name\nx: x wide enough to matter here\ny\nz\nroot -> a\nroot -> b\nroot -> c\na -> x\nb -> y\nb -> z\nc -> y\nc -> z\n",
                &["a", "b", "c"][..],
            ),
            (
                "direction: down\nrouting: curved\nroot\na: a a longer name\nb\nc\nx: x wide enough to matter here\ny\nz: z wide enough to matter here\nroot -> a\nroot -> b\nroot -> c\na -> y\nb -> z\nc -> x\n",
                &["a", "b", "c"][..],
            ),
        ];
        for (src, ids) in sources {
            let l = laid(src);
            let axes = Axes(if src.contains("down") { Direction::Down } else { Direction::Right });
            let mut boxes: Vec<(f64, f64)> = ids.iter().map(|id| axes.across(at(&l, id))).collect();
            boxes.sort_by(|a, b| a.0.total_cmp(&b.0));
            let gaps: Vec<f64> = boxes.windows(2).map(|w| w[1].0 - w[0].1).collect();
            assert!(gaps.iter().all(|gap| (gap - gaps[0]).abs() < 0.5), "{src}: {gaps:?}");
        }
    }

    /// The source that a client calls three services in, which all use one store.
    const THREE: &str = "client\norders\nbilling\ninventory\ndb\n\
        client -> orders\nclient -> billing\nclient -> inventory\norders -> db\nbilling -> db\ninventory -> db\n";

    /// Where the ends of all edges are across the arrows, each from the middle of its box: where it leaves, and where it arrives.
    fn off_centre(l: &Laid, g: &Graph) -> Vec<[f64; 2]> {
        let axes = Axes(g.direction);
        let ends = l.edges.iter().zip(&g.edges).map(|(e, ge)| {
            [(e.curves[0][0], &ge.from), (e.curves[e.curves.len() - 1][3], &ge.to)].map(|(p, id)| axes.cross_of(p) - axes.centre(at(l, id)))
        });
        ends.collect()
    }

    #[test]
    fn an_orthogonal_edge_alone_on_its_side_leaves_from_the_middle() {
        for direction in ["right", "down"] {
            let g = parse(&format!("flow\ntitle: t\ndirection: {direction}\n{ORTH}{THREE}")).unwrap().into_graph();
            let l = layout(&g);
            let off = off_centre(&l, &g);
            for (e, ends) in g.edges.iter().zip(&off).skip(3) {
                assert!(ends[0].abs() < 0.05, "{direction}: {} is left {} off its middle", e.from, ends[0]);
            }
            // The three out of the client are evenly about its middle.
            assert!(off[1][0].abs() < 0.05 && (off[0][0] + off[2][0]).abs() < 0.05, "{direction}: {:?}", &off[..3]);
            let centre = |id: &str| Axes(g.direction).centre(at(&l, id));
            assert!((centre("db") - centre("client")).abs() < 0.05 && (centre("db") - centre("billing")).abs() < 0.05, "{direction}");
        }
    }

    #[test]
    fn a_branch_beside_a_fan_does_not_take_its_balance() {
        let src = THREE.replace("inventory\ndb", "inventory\n  note: stock levels and reservations\nmail\ndb") + "billing -> mail\n";
        for direction in ["right", "down"] {
            for routing in ["curved", "orthogonal"] {
                let l = laid(&format!("direction: {direction}\nrouting: {routing}\n{src}"));
                let axes = Axes(if direction == "down" { Direction::Down } else { Direction::Right });
                assert_eq!(l.crossings(), 0, "{direction} {routing}");
                let centre = |id: &str| axes.centre(at(&l, id));
                let middle = median(["orders", "billing", "inventory"].map(centre).to_vec());
                for id in ["client", "db"] {
                    assert!((centre(id) - middle).abs() < 0.05, "{direction} {routing}: {id} at {}, not {middle}", centre(id));
                }
                // No jog: what does not run straight goes further than one.
                for (i, e) in l.edges.iter().enumerate() {
                    let far = (axes.cross_of(e.curves[0][0]) - axes.cross_of(e.curves[e.curves.len() - 1][3])).abs();
                    assert!(far < 0.05 || far > 2.0 * GAP_CROSS, "{direction} {routing}: edge {i} has a step of {far}");
                }
            }
        }
    }

    #[test]
    fn each_box_of_a_tree_is_over_the_middle_of_its_branches() {
        let src = "root\na\nb\na1\na2\nb1\nb2\nb3\nroot -> a\nroot -> b\na -> a1\na -> a2\nb -> b1\nb -> b2\nb -> b3\n";
        for direction in ["right", "down"] {
            for routing in ["curved", "orthogonal"] {
                let l = laid(&format!("direction: {direction}\nrouting: {routing}\n{src}"));
                let axes = Axes(if direction == "down" { Direction::Down } else { Direction::Right });
                let centre = |id: &str| axes.centre(at(&l, id));
                for (id, first, last) in [("root", "a", "b"), ("a", "a1", "a2"), ("b", "b1", "b3")] {
                    let middle = f64::midpoint(centre(first), centre(last));
                    assert!((centre(id) - middle).abs() < 0.05, "{direction} {routing}: {id} at {}, not {middle}", centre(id));
                }
            }
        }
    }

    #[test]
    fn edges_into_one_node_share_an_arrowhead_by_tone_and_style() {
        // a, b, c and d all feed t; a and b alike, c dashed, d red: three arrowheads, not four.
        let l = laid("a\nb\nc\nd\nt\na -> t\nb -> t\nc ..> t\nd -> t [bad]\n");
        assert_eq!(l.edges.iter().map(|e| e.marks.head.is_some()).collect::<Vec<_>>(), [true, false, true, true]);
        let end = |e: &LaidEdge| e.curves[e.curves.len() - 1][3];
        assert!(l.edges[0].curves.iter().any(|c| c[0] == end(&l.edges[1])), "b meets a's run");
        assert_ne!(end(&l.edges[0]), end(&l.edges[2]), "the dashed edge has its own place on t");
    }

    #[test]
    fn a_box_grown_to_just_fit_a_text_draws() {
        let src = "a [diamond]\nb [cylinder]\nc [diamond]\nd [round]\na '1..*' -- 'at least one' b\nc 'two words' -> 'n' d\nd -- c\n";
        for routing in ["curved", "orthogonal"] {
            let l = laid(&format!("routing: {routing}\n{src}"));
            assert_eq!(l.edges.iter().map(|e| e.end_labels.len()).sum::<usize>(), 4, "{routing}");
        }
    }

    #[test]
    fn only_a_lone_left_arrowhead_reverses_the_endpoints() {
        for arrow in ["<-", "<--", "<..", "--", "..", "<|--", "o--", "*--", "<-->", "<..>", "<--o", "<--|>"] {
            let g = parse(&format!("flow\ntitle: t\na\nb\na {arrow} b\n")).unwrap().into_graph();
            let e = &g.edges[0];
            let expected = if matches!(arrow, "<-" | "<--" | "<..") { ("b", "a") } else { ("a", "b") };
            assert_eq!((e.from.as_str(), e.to.as_str()), expected, "{arrow}");
        }
    }

    #[test]
    fn a_base_class_shows_one_triangle_and_makes_room_for_what_differs() {
        let fan = |arrows: [&str; 5]| {
            let edges: Vec<String> = arrows.iter().enumerate().map(|(i, a)| format!("base {a} s{i}\n")).collect();
            format!("base: Base\ns0: A\ns1: B\ns2: C\ns3: D\ns4: E\n{}", edges.concat())
        };
        for routing in ["curved", "orthogonal"] {
            for direction in ["right", "down"] {
                let top = format!("routing: {routing}\ndirection: {direction}\n");
                let laid = |arrows| laid(&format!("{top}{}", fan(arrows)));
                let plain = laid(["--"; 5]);
                let alike = laid(["<|--"; 5]);
                assert_eq!(alike.edges.iter().filter(|e| e.marks.tail.is_some()).count(), 1, "{routing} {direction}");
                assert_eq!((at(&alike, "base").w, at(&alike, "base").h), (at(&plain, "base").w, at(&plain, "base").h));
                // Five that differ: none shared, and a longer side.
                let differ = laid(["<|--", "<|..", "o--", "*--", "o.."]);
                assert_eq!(differ.edges.iter().filter(|e| e.marks.tail.is_some()).count(), 5, "{routing} {direction}");
                let side = |l: &Laid| if direction == "down" { at(l, "base").w } else { at(l, "base").h };
                assert!(side(&differ) > 5.0 * 9.0, "{routing} {direction}: {}", side(&differ));
            }
        }
    }

    #[test]
    fn a_tag_makes_room_for_itself() {
        let plain = node::size(&parse("flow\ntitle: t\na\n").unwrap().into_graph().nodes[0].face);
        let tagged = node::size(&parse("flow\ntitle: t\na\n  tag: a rather long tag\n").unwrap().into_graph().nodes[0].face);
        assert!(tagged.1 > plain.1 + style::TAG && tagged.0 > plain.0 + 60.0, "{plain:?} {tagged:?}");
    }

    #[test]
    fn a_cycle_is_laid_out_and_its_closing_edge_drawn() {
        let l = laid(&format!("{CHAIN}c -> a\n"));
        assert!(at(&l, "a").x < at(&l, "c").x, "the edge back to a does not move a");
        assert_eq!(l.edges.len(), 3);
        assert!(l.h > at(&l, "a").h + 10.0, "the bowed edge has room below the nodes");
    }

    #[test]
    fn a_fan_in_target_is_centred_on_its_sources() {
        let l = laid("a\nb\nc\nt\na -> t\nb -> t\nc -> t\n");
        let (b, t) = (at(&l, "b"), at(&l, "t"));
        assert!(((b.y + b.h / 2.0) - (t.y + t.h / 2.0)).abs() < 0.5, "{b:?} {t:?}");
    }

    #[test]
    fn nodes_in_a_layer_never_overlap_and_groups_hold_their_nodes() {
        let l = laid_in_order(&["a", "x", "b"], "group g\n  a\n  b\nx\n");
        for (i, LaidNode { rect: r, .. }) in l.nodes.iter().enumerate() {
            for LaidNode { rect: o, .. } in &l.nodes[i + 1..] {
                assert!(!r.intersects(o), "{r:?} {o:?}");
            }
        }
        let g = &l.groups[0].rect;
        assert!(
            g.contains(at(&l, "a")) && g.contains(at(&l, "b")) && !g.intersects(at(&l, "x")),
            "the group's nodes were kept together: {:?}",
            l.nodes
        );
    }

    #[test]
    fn a_wide_edge_label_widens_the_gap_it_sits_in() {
        let short = laid(&CHAIN.replace("a -> b", "a -> b: x"));
        let long = laid(&CHAIN.replace("a -> b", "a -> b: a label much wider than the gap"));
        let gap = |l: &Laid| at(l, "b").x - (at(l, "a").x + at(l, "a").w);
        assert!(gap(&long) > gap(&short) + 60.0, "{} {}", gap(&long), gap(&short));
    }

    const ORTH: &str = "routing: orthogonal\n";

    #[test]
    fn turns_that_cannot_touch_share_a_lane() {
        // a fans out to four nodes. The two outer turns head away from each
        // other, so they share the first lane, as a person would draw them; the
        // inner two share the next, so neither crosses the outer one beside it.
        let mut src = String::from(ORTH);
        src += "a\n";
        for t in ["b", "c", "d", "e"] {
            src += &format!("{t}\na -> {t}\n");
        }
        let l = laid(&src);
        // An edge's lane: where its first turn comes out of its first corner.
        let lane: Vec<f64> =
            l.edges.iter().map(|e| e.curves.iter().find(|c| c[0].1 != c[3].1).map(|c| c[3].0).expect("each edge turns")).collect();
        assert_eq!(lane[0], lane[3], "the outer turns, {lane:?}");
        assert!(lane[1] >= lane[0] + LANE - 0.01, "the inner turn after the outer one, {lane:?}");
        // And the inner two level with each other: neither waits on the other's way.
        assert_eq!(lane[1], lane[2], "the inner turns, {lane:?}");
        let a = at(&l, "a");
        assert!(lane[0] >= a.x + a.w + LANE_END - 0.01, "{lane:?} {a:?}");
    }

    #[test]
    fn a_fan_never_crosses_itself() {
        // Nested turns heading the same way: the outer one turns first, on
        // either side of the source, so no branch cuts across another.
        for direction in ["right", "down"] {
            let l = laid(&format!(
                "{ORTH}direction: {direction}\na: Source\nb: One\nc: Two\nd: Three\ne: Four\na -> b\na -> c\na -> d\na -> e\n"
            ));
            let cross = |a: &((f64, f64), (f64, f64)), b: &((f64, f64), (f64, f64))| {
                let (h, v) = if a.0.1 == a.1.1 && b.0.0 == b.1.0 {
                    (a, b)
                } else if b.0.1 == b.1.1 && a.0.0 == a.1.0 {
                    (b, a)
                } else {
                    return false;
                };
                let within = |x: f64, p: f64, q: f64| p.min(q) + 0.01 < x && x < p.max(q) - 0.01;
                within(v.0.0, h.0.0, h.1.0) && within(h.0.1, v.0.1, v.1.1)
            };
            for i in 0..4 {
                for k in i + 1..4 {
                    let hit = runs(&l.edges[i]).iter().any(|a| runs(&l.edges[k]).iter().any(|b| cross(a, b)));
                    assert!(!hit, "{direction}: edges {i} and {k} cross");
                }
            }
        }
    }

    #[test]
    fn a_long_edge_runs_level_when_nothing_is_in_the_way() {
        // a -> d passes two layers; with nothing beside it there, it runs level.
        let l = laid(&format!("{ORTH}{CHAIN}d\nc -> d\na -> d\n"));
        let e = &l.edges[3];
        let flats: Vec<f64> = e.curves.iter().filter(|c| c[0].1 == c[3].1 && c[0].0 != c[3].0).map(|c| c[0].1).collect();
        let mut levels = flats.clone();
        levels.dedup();
        // Out beside b and c, along there, and back: no step between b's layer and c's.
        assert!(levels.len() <= 3, "a -> d steps more than out and back: {flats:?}");
    }

    #[test]
    fn curved_is_the_default_and_draws_no_corners() {
        let curved = laid(CHAIN);
        assert_eq!(curved.edges.len(), laid(&format!("routing: curved\n{CHAIN}")).edges.len());
        let fan = "a\nb\nc\na -> b\na -> c\n";
        let axis = |c: &Curve| c.iter().all(|p| p.0 == c[0].0) || c.iter().all(|p| p.1 == c[0].1);
        assert!(laid(fan).edges.iter().any(|e| e.curves.iter().any(|c| !axis(c))), "curved bends");
        let orth = laid(&format!("{ORTH}{fan}"));
        let corner =
            |c: &Curve| (c[3].0 - c[0].0).abs() <= TURN_CORNER + 0.01 && ((c[3].0 - c[0].0).abs() - (c[3].1 - c[0].1).abs()).abs() < 0.01;
        assert!(orth.edges.iter().all(|e| e.curves.iter().all(|c| axis(c) || corner(c))), "orthogonal only runs and turns");
    }

    #[test]
    fn an_end_sits_level_with_what_it_heads_for() {
        // a is tall; b and c beside it fit within its side: two straight lines.
        let src = format!("{ORTH}a\n  label: a\n    b\n    c\n    d\nb\nc\na -> b\na -> c\n");
        let l = laid(&src);
        let (a, b, c) = (at(&l, "a"), at(&l, "b"), at(&l, "c"));
        assert!(b.y > a.y && c.y + c.h < a.y + a.h, "the test needs b and c beside a: {a:?} {b:?} {c:?}");
        for e in &l.edges {
            assert!(e.curves.iter().all(|c| c[0].1 == c[3].1 && c[1].1 == c[0].1), "not straight: {:?}", e.curves);
        }
    }

    #[test]
    fn curves_run_straight_where_they_can_and_bend_once_where_not() {
        let l = laid(
            "direction: down\nstart [round]: Start\nstill: Still\nmoving: Moving\ncrash: Crash\nend [round]: End\n\
             start -> still\nstill -> end\nstill -> moving\nmoving -> still\nmoving -> crash\ncrash -> end\n",
        );
        // Each piece of the edge that moves across the arrows, and by how much.
        let steps = |e: usize| -> Vec<f64> { l.edges[e].curves.iter().map(|c| c[3].0 - c[0].0).filter(|d| d.abs() > 0.01).collect() };
        for e in [0, 2, 3, 4, 5] {
            assert!(steps(e).is_empty(), "edge {e} is not straight: {:?}", steps(e));
        }
        assert_eq!(steps(1).len(), 2, "still -> end: one curve out to its line, one back");
        for c in l.edges[1].curves.iter().filter(|c| (c[3].0 - c[0].0).abs() > 0.01) {
            assert!(c[3].1 - c[0].1 > GAP_MAIN / 2.0, "a bend takes the whole gap, not half of it: {c:?}");
        }
    }

    #[test]
    fn a_levelled_curve_keeps_its_place_among_the_others() {
        let l = laid(
            "direction: down\ngroup g0\n  n0 [diamond]: a rather long service name\n  n2 [round]: x\n\
             n1 [diamond]: the gateway in front\n  tag: service\nn0 ..> n1\nn1 -> n0: db\nn0 -> n1\nn0 -> n2\n",
        );
        assert_eq!(l.crossings(), 0);
    }

    #[test]
    fn a_levelled_curve_stays_on_its_side_of_a_group() {
        let l = laid(
            "direction: down\ngroup g0\n  n3: the gateway in front\ngroup g1\n  n0: x\n  n2: db\nn1: db\n\
             n4: a rather long service name\nn5: a rather long service name\n\
             n2 -> 'two lines' n4\nn4 '0..1' *--|> '1' n5: queue\nn2 'at least one of them' <-- n3: the gateway in front\n\
             n1 '1' o--> '1..*' n4 [bad]: the gateway in front\nn1 'at least one of them' <--> '1' n2: queue\n\
             n2 '1' o--|> 'two lines' n3\n",
        );
        assert_eq!(l.crossings(), 0);
    }

    #[test]
    fn a_curve_never_swings_out_to_its_label_and_back() {
        let l = laid(
            "direction: down\ngroup g0\n  n3: db\n    tag: service\nn0: queue\n  tag: service\nn1: cache\nn2: x\n\
             n3 -> n1: queue\nn2 -> n1: db\nn0 -> n2\n",
        );
        assert_eq!(l.edges.iter().map(|e| swings_back(e, true)).sum::<usize>(), 0);
    }

    #[test]
    fn a_levelled_curve_leaves_a_label_its_place_on_the_slope() {
        let l = laid(
            "direction: down\na: a rather long service name\nb: a rather long service name\nc: down\n\
             b -> c: the gateway in front\na -> c\n",
        );
        let c = &l.edges[0].curves;
        let (from, label, to) = (c[0][0].0, l.edges[0].label.as_ref().expect("labelled").0, c[c.len() - 1][3].0);
        assert!(to + 10.0 < label && label < from - 10.0, "from {from} by {label} to {to}");
        assert!(l.h < 240.0, "{} high: the gap is widened for a bend on one side of the label", l.h);
    }

    #[test]
    fn arrowheads_on_one_side_of_a_box_keep_a_heads_width_apart() {
        let l = laid("group g\n  a: up\n  c: x\nb: up\nb ..> c\na -> c\n");
        let y = |e: usize| l.edges[e].curves[l.edges[e].curves.len() - 1][3].1;
        assert!((y(0) - y(1)).abs() >= svg::marker_size(Marker::Arrow).1, "{} and {}", y(0), y(1));
    }

    #[test]
    fn a_label_on_a_bending_curve_sits_on_the_slope() {
        let l = laid("a\nb\nc\na -> b: up\na -> c: down\n");
        for e in &l.edges {
            let (_, _, label) = e.label.as_ref().expect("labelled");
            let (from, to) = (e.curves[0][0].1, e.curves[e.curves.len() - 1][3].1);
            let (lo, hi) = (from.min(to), from.max(to));
            assert!(e.curves.iter().any(|c| lo + 1.0 < c[3].1 && c[3].1 < hi - 1.0), "{label}: all of the bend is on one side");
        }
    }

    #[test]
    fn a_joining_edge_ends_on_the_head_line_not_in_its_corner() {
        // Found among 5,000 random graphs: an edge that meets the head's line just
        // before the head turns stops short of the turn.
        let g = random_graph(748).graph("orthogonal");
        let l = layout(&g);
        let pairs: Vec<_> = l.edges.iter().zip(&g.edges).collect();
        for (e, ge) in &pairs {
            if e.marks.head.is_some() {
                continue;
            }
            let end = e.curves[e.curves.len() - 1][3];
            let joins = pairs.iter().any(|(o, og)| {
                o.marks.head.is_some() && og.to == ge.to && og.tone == ge.tone && og.style == ge.style && near_curves(o, end)
            });
            assert!(joins, "{}->{} ends off its head's line", ge.from, ge.to);
        }
    }

    #[test]
    fn groups_close_up_on_what_they_are_joined_to() {
        // The checkout box is joined only to the platform: it slides up to it,
        // leaving room only for the labels between them.
        for routing in ["curved", "orthogonal"] {
            for direction in ["right", "down"] {
                let src = COMPONENTS.replacen("\nflow\n", &format!("\nflow\nrouting: {routing}\ndirection: {direction}\n"), 1);
                let g = parse(&src).unwrap().into_graph();
                let l = layout(&g);
                let down = direction == "down";
                let box_of = |id: &str| l.groups[g.groups.iter().position(|x| x.id == id).unwrap()].rect;
                let (host, boxed) = (box_of("platform"), box_of("checkout"));
                let gap = if down { boxed.x - (host.x + host.w) } else { boxed.y - (host.y + host.h) };
                // The widest label of an edge between the two, across the gap.
                let widest = l
                    .edges
                    .iter()
                    .zip(g.edges)
                    .filter(|(_, e)| ["checks out", "all partner calls", "message queue"].contains(&e.label.as_deref().unwrap_or("")))
                    .map(|(e, _)| {
                        let (x, y, t) = e.label.clone().unwrap();
                        let r = label_rect(x, y, &t, e.tone);
                        if down { r.w } else { r.h }
                    })
                    .fold(0.0, f64::max);
                assert!(
                    gap <= widest + 2.0 * GAP_CROSS + 0.5,
                    "{routing} {direction}: {gap} between the platform and checkout, for labels {widest} across"
                );
            }
        }
    }

    #[test]
    fn groups_in_different_layers_line_up() {
        // a, in g, feeds b, which feeds c, in h: h shares no layer with g, so it
        // slides level with it and the chain runs straight.
        let l = laid("group g\n  a\nb\ngroup h\n  c\na -> b\nb -> c\n");
        let mid = |r: &Rect| r.y + r.h / 2.0;
        assert!((mid(at(&l, "a")) - mid(at(&l, "c"))).abs() < 1.0, "{:?} {:?}", at(&l, "a"), at(&l, "c"));
    }

    #[test]
    fn a_joining_edge_counts_in_the_order_of_lanes() {
        // Found among 5,000 random graphs: an edge that joins another's arrowhead
        // turns in that edge's lane, and the lanes are ordered as if it were there;
        // also when it is drawn back, so its own line is where its turn ends (3890).
        // 765 and 6573 catch a forward joining edge left out of the order.
        for seed in [765, 3890, 6573] {
            let g = random_graph(seed).graph("orthogonal");
            let l = layout(&g);
            let pairs: Vec<_> = l.edges.iter().zip(&g.edges).collect();
            for (k, (e, ge)) in pairs.iter().enumerate() {
                for (o, og) in &pairs[k + 1..] {
                    let same = og.to == ge.to && og.tone == ge.tone && og.style == ge.style;
                    let shared = runs(e).iter().any(|a| runs(o).iter().any(|b| overlap(a, b)));
                    assert!(same || !shared, "seed {seed}: {}->{} and {}->{} run along one line", ge.from, ge.to, og.from, og.to);
                }
            }
        }
    }

    /// A chain of boxes with one arrow past some of the steps, or back over them.
    fn random_chain(seed: u64) -> Graph {
        let mut r = Rng::new(seed);
        let n = 4 + r.below(4);
        let routing = ["curved", "orthogonal"][r.below(2)];
        let direction = ["right", "down"][r.below(2)];
        let mut src = format!("flow\ntitle: t\nrouting: {routing}\ndirection: {direction}\n");
        for i in 0..n {
            src += &format!("n{i}: {}\n", ["Pack", "Notify customer", "Order"][r.below(3)]);
        }
        let label = |r: &mut Rng| ["", "", ": sent"][r.below(3)];
        for i in 1..n {
            src += &format!("n{} -> n{i}{}\n", i - 1, label(&mut r));
        }
        let from = r.below(n - 2);
        let to = from + 2 + r.below(n - from - 2);
        let label = label(&mut r);
        src += &if r.below(2) == 0 { format!("n{from} -> n{to}{label}\n") } else { format!("n{to} -> n{from}{label}\n") };
        parse(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).into_graph()
    }

    #[test]
    fn random_chains_keep_the_line_beside_a_shortcut_or_a_return() {
        let (mut returns, mut in_line) = (0, 0);
        for seed in 0..400 {
            let g = random_chain(seed);
            let l = layout(&g);
            let axes = Axes(g.direction);
            let middle = axes.centre(&l.nodes[0].rect);
            // Each step may be off by the rounding of a box.
            let level = l.nodes.iter().all(|n| (axes.centre(&n.rect) - middle).abs() < 0.05);
            let kept = level && (0..g.nodes.len() - 1).all(|i| runs_straight(&l.edges[i], axes));
            // A limit, not a promise: a curved return that is straight, or nearly, may hold a box off the line.
            let last = g.edges.last().expect("a chain has edges");
            if g.routing == Some(Routing::Curved) && last.from > last.to {
                returns += 1;
                in_line += usize::from(kept);
            } else {
                assert!(kept, "seed {seed}: the chain is off its line beside {} -> {}", last.from, last.to);
            }
        }
        assert!(3 * in_line >= 2 * returns, "only {in_line} of {returns} chains are in line beside a curved return");
    }

    #[test]
    fn a_straight_shortcut_bends_only_for_a_chain_all_in_line() {
        let export = include_str!("../examples/export.diagram").replace("flow\n", "flow\nrouting: orthogonal\n");
        let g = parse(&export).unwrap().into_graph();
        assert!(!middles(&g, Main::Chain).is_empty());
        let l = layout(&g);
        let i = g.edges.iter().position(|e| e.label.as_deref() == Some("export")).unwrap();
        assert!(runs_straight(&l.edges[i], Axes(g.direction)));
    }

    /// A chain of boxes with a second way between two of them, some of it in a group: a way past the steps through
    /// boxes of its own, or else the direct answer of a choice, with an arrow that leads back from where the two meet.
    fn random_route(seed: u64) -> Graph {
        let mut r = Rng::new(seed);
        let n = 5 + r.below(4);
        let routing = ["curved", "orthogonal"][r.below(2)];
        let direction = ["right", "down"][r.below(2)];
        let mut src = format!("flow\ntitle: t\nrouting: {routing}\ndirection: {direction}\n");
        let answers = r.below(2) == 0;
        let from = r.below(n - 3);
        let to = from + 3 + r.below(n - from - 3);
        let grouped = r.below(2) == 0;
        let name = |r: &mut Rng| ["Pack", "Notify customer", "Order"][r.below(3)];
        for i in 0..n {
            let inside = grouped && from < i && i < to;
            src += if inside && i == from + 1 { "group g\n" } else { "" };
            let shape = if answers && i == from { " [diamond]" } else { "" };
            src += &format!("{}n{i}{shape}: {}\n", if inside { "  " } else { "" }, name(&mut r));
        }
        for i in 1..n {
            src += &format!("n{} -> n{i}\n", i - 1);
        }
        if answers {
            src += &format!("n{from} -> n{to}: no\nn{to} -> n{}\n", from.saturating_sub(1));
        } else {
            // Fewer boxes than the chain has there.
            let past = 1 + r.below(to - from - 2);
            for i in 0..past {
                src += &format!("s{i}: {}\n", name(&mut r));
            }
            src += &format!("n{from} -> s0\ns{} -> n{to}\n", past - 1);
            for i in 1..past {
                src += &format!("s{} -> s{i}\n", i - 1);
            }
        }
        parse(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).into_graph()
    }

    #[test]
    fn random_routes_keep_the_line() {
        // By which of the two it is, and the routing: in how many pictures, and of how many, the main route is in line.
        let mut kept: BTreeMap<(&str, &str), (usize, usize)> = BTreeMap::new();
        for seed in 0..400 {
            let g = random_route(seed);
            let l = layout(&g);
            let direct = g.edges.iter().position(|e| e.label.is_some());
            let boxes: Vec<usize> = (0..g.nodes.len())
                .filter(|&u| g.nodes[u].id.starts_with('n'))
                .filter(|&u| direct.is_none_or(|i| g.nodes[u].id <= g.edges[i].from || g.nodes[u].id >= g.edges[i].to))
                .collect();
            let axes = Axes(g.direction);
            let centre = |u: usize| axes.centre(&l.nodes[u].rect);
            let in_line = boxes.iter().all(|&u| (centre(u) - centre(boxes[0])).abs() < 0.05);
            let straight = boxes.windows(2).all(|w| {
                let joins = |e: &Edge| e.from == g.nodes[w[0]].id && e.to == g.nodes[w[1]].id;
                runs_straight(&l.edges[g.edges.iter().position(joins).expect("the route goes on")], axes)
            });
            let routing = if g.routing == Some(Routing::Orthogonal) { "orthogonal" } else { "curved" };
            let count = kept.entry((if direct.is_some() { "answer" } else { "chain" }, routing)).or_default();
            *count = (count.0 + usize::from(in_line && straight), count.1 + 1);
        }
        // A limit, not a promise: with `direction: down` there is often no room for it.
        let least = [(("answer", "curved"), 65), (("answer", "orthogonal"), 60), (("chain", "curved"), 65), (("chain", "orthogonal"), 95)];
        for (which, percent) in least {
            let (in_line, all) = kept[&which];
            assert!(100 * in_line >= percent * all, "{which:?}: only {in_line} of {all} main routes are in line");
        }
    }

    /// A route with a direct answer, a detour and an edge that leads back from where they meet to a box before the
    /// choice, with its edges written in any order. The boxes are numbered along the detour.
    fn random_order(seed: u64) -> (Graph, Vec<String>) {
        let mut r = Rng::new(seed);
        let n = 5 + r.below(4);
        let routing = ["curved", "orthogonal"][r.below(2)];
        let labelled = r.below(2) == 0;
        let from = 1 + r.below(n - 4);
        let to = from + 2 + r.below(n - from - 2);
        let mut src = format!("flow\ntitle: t\nrouting: {routing}\n");
        for i in 0..n {
            let shape = if i == from { " [diamond]" } else { "" };
            src += &format!("n{i}{shape}: {}\n", ["Pack", "Notify customer", "Order"][r.below(3)]);
        }
        for i in 1..n {
            src += &format!("n{} -> n{i}{}\n", i - 1, if labelled && i == from + 1 { ": yes" } else { "" });
        }
        src += &format!("n{from} -> n{to}: no\nn{to} -> n{}{}\n", r.below(from), if labelled { ": again" } else { "" });
        let mut g = parse(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).into_graph();
        for i in (1..g.edges.len()).rev() {
            g.edges.swap(i, r.below(i + 1));
        }
        (g, (0..n).filter(|&i| i <= from || i >= to).map(|i| format!("n{i}")).collect())
    }

    /// Whether the boxes are in line, each as near as its size is rounded, with a straight edge from each to the next.
    fn on_one_line(g: &Graph, l: &Laid, ids: &[String]) -> bool {
        let axes = Axes(g.direction);
        let middle = |id: &String| axes.centre(at(l, id));
        let joined = |from: &String, to: &String| g.edges.iter().position(|e| e.from == *from && e.to == *to).expect("the route goes on");
        ids.iter().all(|id| (middle(id) - middle(&ids[0])).abs() < 0.05)
            && ids.windows(2).all(|w| runs_straight(&l.edges[joined(&w[0], &w[1])], axes))
    }

    #[test]
    fn a_direct_answer_gets_the_line_wherever_it_is_written() {
        let boxes = "a: Pack\nq [diamond]: Order\nr: Pack\ns: Pack\np: Pack\ne: Order\na -> q\n";
        for routing in ["curved", "orthogonal"] {
            for edges in ["q -> p: no\nq -> r\nr -> s\ns -> p\np -> e\np -> a\n", "q -> r\nr -> s\ns -> p\nq -> p: no\np -> e\np -> a\n"] {
                let g = parse(&format!("flow\nrouting: {routing}\ntitle: t\n{boxes}{edges}")).unwrap().into_graph();
                assert!(on_one_line(&g, &layout(&g), &["a", "q", "p", "e"].map(String::from)), "{routing}:\n{edges}");
            }
        }
    }

    #[test]
    fn the_main_route_goes_on_past_a_box_with_nothing_beside_it() {
        // `n1` is held for the edge back beside it, though `n1 -> n2` is alone where it arrives.
        let src = "n0: Archive | a second line of some length\nn1: Manual review\nn2 [diamond]: Queue\n\
            n3: Order | a second line of some length\nn4: Notify customer\nn5: Fraud check\n\
            n6: Pack | a second line of some length\nn7: Sign off\nn8: Large?\nn1 -> n0: retry\nn5 -> n6\nn0 -> n1\nn7 -> n8\n\
            n1 -> n2\nn2 -> n5: no\nn6 -> n7\nn4 -> n5\nn3 -> n4\nn2 -> n3: yes\n";
        let g = parse(&format!("flow\ntitle: t\n{src}")).unwrap().into_graph();
        assert!(on_one_line(&g, &layout(&g), &["n1", "n2", "n5", "n6", "n7", "n8"].map(String::from)));
    }

    #[test]
    fn the_main_route_does_not_go_on_into_a_detour() {
        // `r -> s` has only an edge back beside it, but it is on the way around `q -> p`.
        let src = "flow\ntitle: t\na\nq [diamond]\nr\ns\np\ne\na -> q\nq -> p: no\nq -> r\nr -> s\ns -> r: retry\ns -> p\np -> e\n";
        let g = parse(src).unwrap().into_graph();
        let held = middles(&g, Main::Direct);
        assert!(!held.is_empty());
        assert!(held.values().all(|held| g.edges[held.edge].label.as_deref() == Some("no")), "{held:?}");
    }

    #[test]
    fn a_direct_answer_has_what_is_left_of_its_bends() {
        // The first picture with it straight takes no more bends, and the one with it in the middle takes one.
        let src = "flow\nrouting: curved\ntitle: t\nn0: Order\nn1 [diamond]: Order\nn2: Order\nn3: Order\nn4: Pack\nn5: Notify customer\n\
            n4 -> n5\nn2 -> n3\nn0 -> n1\nn5 -> n0\nn1 -> n5: no\nn3 -> n4\nn1 -> n2\n";
        let g = parse(src).unwrap().into_graph();
        assert!(on_one_line(&g, &layout(&g), &["n0", "n1", "n5"].map(String::from)));
    }

    #[test]
    fn random_orders_keep_a_direct_answer_in_line() {
        // By the routing, and whether the other edges have labels: in how many pictures the main route is off the line, and of how many.
        let mut off: BTreeMap<(&str, bool), (usize, usize)> = BTreeMap::new();
        for seed in 0..1000 {
            let (g, route) = random_order(seed);
            let routing = if g.routing == Some(Routing::Orthogonal) { "orthogonal" } else { "curved" };
            let labelled = g.edges.iter().filter(|e| e.label.is_some()).count() > 1;
            let kept = on_one_line(&g, &layout(&g), &route);
            let count = off.entry((routing, labelled)).or_default();
            *count = (count.0 + usize::from(!kept), count.1 + 1);
        }
        // A limit, not a promise: a few placements still come to rest before the route is in line.
        for (which, (off, all)) in off {
            assert!(50 * off <= all, "{which:?}: {off} of {all} main routes are off the line");
        }
    }

    /// A golden picture, laid out. Its source and what to see in it are in `golden/`.
    struct Golden {
        graph: Graph,
        laid: Laid,
    }

    impl Golden {
        fn edge(&self, from: &str, to: &str) -> &LaidEdge {
            let i = self.graph.edges.iter().position(|e| e.from == from && e.to == to).expect("the source has the edge");
            &self.laid.edges[i]
        }

        fn centre(&self, id: &str) -> f64 {
            Axes(self.graph.direction).centre(at(&self.laid, id))
        }

        /// Whether the boxes share one middle line, and each edge to the next runs along it.
        fn in_line(&self, ids: &[&str]) -> bool {
            let (axes, line) = (Axes(self.graph.direction), self.centre(ids[0]));
            let on_line = |at: f64| (at - line).abs() < LEVEL;
            let along = |e: &LaidEdge| runs_straight(e, axes) && on_line(axes.cross_of(e.curves[0][0]));
            ids.iter().all(|id| on_line(self.centre(id))) && ids.windows(2).all(|w| along(self.edge(w[0], w[1])))
        }

        /// Whether the two edges are each other's mirror image about the middle of the box. Where they
        /// share an arrowhead, one of them stops at the join, and the rest of the other is on the middle.
        fn mirrored(&self, about: &str, one: (&str, &str), other: (&str, &str)) -> bool {
            let [one, other] = [one, other].map(|(from, to)| self.edge(from, to).curves.concat());
            let middle = self.centre(about);
            let both = one.len().min(other.len());
            let mirrored = one.iter().zip(&other).all(|(p, q)| (p.0 - q.0).abs() < LEVEL && (p.1.midpoint(q.1) - middle).abs() < LEVEL);
            mirrored && one[both..].iter().chain(&other[both..]).all(|p| (p.1 - middle).abs() < LEVEL)
        }

        /// Whether the edge's label is halfway along the level stretch of the edge that it sits on.
        fn labelled_halfway(&self, from: &str, to: &str) -> bool {
            let e = self.edge(from, to);
            let (x, y, _) = e.label.as_ref().expect("the edge has a label");
            let level: Vec<f64> = e.curves.iter().filter(|c| c.iter().all(|p| (p.1 - y).abs() < LEVEL)).flatten().map(|p| p.0).collect();
            let (least, most) = level.iter().fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
            (x - least.midpoint(most)).abs() < LEVEL
        }

        /// Whether the edge has no point inside the box of the only group.
        fn clear_of_the_group(&self, from: &str, to: &str) -> bool {
            let group = &self.laid.groups[0].rect;
            self.edge(from, to).curves.iter().all(|c| (0..=20).all(|k| !inside(group, on_curve(c, f64::from(k) / 20.0))))
        }
    }

    /// Each picture in `golden/` with its rules, one a line so that a known failure hides no other, and
    /// the routings that do not keep it yet. A failure
    /// here is known, not wanted: when a change mends one, take it off the list and change its
    /// verdict in `golden/README.md`.
    #[test]
    fn golden_pictures_keep_their_rules() {
        type Rule = fn(&Golden) -> bool;
        let pictures: [(&str, Rule, &[&str]); 16] = [
            ("main-route-keeps-the-line", |p| p.in_line(&["shop", "large", "pack", "home"]), &[]),
            ("chain-before-shortcut", |p| p.in_line(&["parse", "check", "layout", "draw"]), &[]),
            (
                "routes-join-as-a-pair",
                |p| {
                    p.in_line(&["receipt", "done"])
                        && p.mirrored("order", ("order", "card"), ("order", "invoice"))
                        && p.mirrored("receipt", ("card", "receipt"), ("invoice", "receipt"))
                },
                &["orthogonal"],
            ),
            ("fan-of-three", |p| p.in_line(&["app", "event", "search"]) && p.mirrored("event", ("event", "mail"), ("event", "audit")), &[]),
            ("return-goes-around", |p| p.in_line(&["draft", "check", "review", "publish"]), &[]),
            ("return-goes-around", |p| p.labelled_halfway("review", "draft"), &["orthogonal"]),
            ("group-out-of-the-way", |p| p.in_line(&["app", "scan", "resize", "store"]), &[]),
            ("group-out-of-the-way", |p| p.clear_of_the_group("app", "store"), &[]),
            (
                "large-rules-compete",
                |p| p.in_line(&["claim", "intake", "papers", "large", "approve", "pay", "event", "ledger", "closed"]),
                &[],
            ),
            ("large-rules-compete", |p| p.mirrored("event", ("event", "letter"), ("event", "stats")), &[]),
            ("large-rules-compete", |p| p.laid.crossings() == 0, &[]),
            ("large-boxes-change-places", |p| p.laid.crossings() == 0, &["orthogonal"]),
            (
                "large-around-groups",
                |p| p.in_line(&["creator", "upload", "check", "split", "encode", "join", "store", "cdn", "viewer"]),
                &[],
            ),
            ("large-around-groups", |p| !p.laid.enters_a_group(&p.graph) && p.laid.crossings() == 0, &[]),
            ("large-39-boxes", |p| p.in_line(&["receive", "weigh", "sort"]), &[]),
            ("large-40-boxes", |p| p.in_line(&["receive", "weigh", "sort"]), &["curved", "orthogonal"]),
        ];
        for (name, keeps, not_yet) in pictures {
            for (routing, file) in [("curved", name.to_owned()), ("orthogonal", format!("{name}-orthogonal"))] {
                let path = format!("{}/golden/{file}.diagram", env!("CARGO_MANIFEST_DIR"));
                let graph = parse(&std::fs::read_to_string(&path).expect(&path)).expect(&path).into_graph();
                let laid = layout(&graph);
                let kept = keeps(&Golden { graph, laid });
                assert_eq!(
                    kept,
                    !not_yet.contains(&routing),
                    "{file}: whether it keeps its rule, against the list of those that do not yet"
                );
            }
        }
    }
}
