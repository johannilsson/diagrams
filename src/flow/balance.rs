//! The end of step 4: a placement that is in order and closed up is arranged. A line that
//! can run straight does, a box is over the middle of what it is joined to, and where the
//! two do not go together, the picture as a whole decides.
//!
//! Boxes, with what hangs from them, are tried where one of their edges would be straight
//! or their branches balanced. What is in the way is pushed on, so the order in every layer
//! stays, and all the room between things. The move stays if the picture has less to put
//! right then, as `Balance::cost` counts it, so this comes to rest.

use super::{Band, GAP_CROSS, LEVEL, Lay, Use, Verts, box_across, layers_of};
use crate::flow::End;
use crate::model::Routing;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// What a bend costs, in pixels of line across the arrows: a shorter detour is worth it to
/// keep a line straight.
const BEND: f64 = 30.0;
/// What a step costs beside that where it is so small that it looks like a mistake, and how small that is.
const STEP: f64 = 30.0;
const SMALL_STEP: f64 = 2.0 * GAP_CROSS;
/// What branches cost that are not balanced over their box: two bends and a small step, so
/// that a line does not go straight at the cost of the others beside it. And what each pixel does that the box is off:
/// more than one of line, so it goes to the middle though its other edges get longer.
const UNBALANCED: f64 = 2.0 * BEND + STEP;
const OFF_MIDDLE: f64 = 2.0;
/// What two boxes cost that an edge joins and that are nearly in line, but not quite: less than
/// a bend, for the edge can go straight between them off the middle of one.
const NEARLY: f64 = 20.0;
/// What each pixel costs that the gaps between boxes on the branches of one box differ.
const UNEVEN: f64 = 1.0;
/// What an edge that leads back counts for, and one that goes past other boxes, to one that does neither.
const BACK: f64 = 0.5;
const PAST: f64 = 0.9;
/// How many times as much an edge counts for that has the middle of a side.
const HELD: f64 = 2.0;
/// What each pixel costs that two things side by side are further apart than they have to be:
/// little, so that what was pushed out of the way comes back, and nothing else gives way to it.
const APART: f64 = 0.05;
/// What each pixel costs that a group takes across the arrows: more than that of a line, so that a
/// group does not grow only for one to get shorter.
const WIDE: f64 = 2.0;
/// Curved, what each pixel costs that the point between two nodes is off the middle of its slope.
const OFF_SLOPE: f64 = 0.5;
/// The least a move has to gain.
const GAIN: f64 = 0.5;
/// The most rounds over all boxes.
const ROUNDS: usize = 24;
/// The most work for one picture, in boxes and points looked at, over all the placements that are
/// tried for it. Some of 40 boxes and more would take more, and stop where they are then: in order
/// and clear of each other, but less balanced.
pub(super) const MOST_WORK: usize = 12_000_000;

/// What a line that goes so far across the arrows in one go costs beside its length.
fn bend(far: f64) -> f64 {
    if far.abs() > LEVEL { BEND + STEP * (1.0 - far.abs() / SMALL_STEP).max(0.0) } else { 0.0 }
}

/// What an edge counts for beside others: most between two layers next to each other, forward, for
/// the picture is read along those.
fn weight(lay: &Lay) -> f64 {
    match (lay.forward, lay.chain.len()) {
        (false, _) => BACK,
        (true, 1) => 1.0,
        (true, _) => PAST,
    }
}

/// Something that keeps its place in its layers: one vertex, or a group with all in it.
enum Item<'a> {
    One(usize),
    Group(&'a Band),
}

/// Two items, side by side in some layer, and the least room between them.
struct Pair {
    left: usize,
    right: usize,
    room: f64,
}

impl Pair {
    /// The room between them that they do not need, by where each item is.
    fn spare(&self, spans: &[(f64, f64)]) -> f64 {
        spans[self.right].0 - spans[self.left].1 - self.room
    }
}

/// Where an edge may end on a side of a box, from the middle of that.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Off {
    pub from: f64,
    pub to: f64,
}

/// An item, with where it is across the arrows and its first and last layer.
struct Placed {
    item: usize,
    across: (f64, f64),
    layers: (usize, usize),
}

/// An edge: what it goes by, from its earlier node to its later one, and how far off the
/// middle of each of the two it may end.
struct Way {
    by: Vec<usize>,
    off: [Off; 2],
    /// What it counts for.
    weight: f64,
    /// Whether it has the middle of a side, and what is beside it gives way.
    held: bool,
    /// Whether it does not lead back.
    forward: bool,
}

impl Way {
    fn ends(&self) -> [usize; 2] {
        [self.by[0], self.by[self.by.len() - 1]]
    }
}

/// Two edges or more on one side of a node, by the next node, or point beside nodes, on each.
struct Branches {
    node: usize,
    to: Vec<usize>,
}

/// Three boxes in a row, on branches of one box.
struct Three([usize; 3]);

/// What may be done with a vertex in the way of a move.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Push {
    Free,
    Left,
    Right,
    /// It is what moves.
    Held,
}

/// Where the points go of an edge that has one end moved.
#[derive(Clone, Copy)]
enum Points {
    /// From the one end to the other, by even steps.
    Even,
    WithMoved,
    WithOther,
    /// Where they are, unless the edge is straight now.
    Stay,
    /// Where they are, though the ends are level: what the edge goes around is still there.
    Around,
    /// Those of an edge that is held go with the end that moved, and the others stay as with `Around`.
    OnlyHeld,
}

/// What there is to put right in a placement: by each edge, each box with branches, and each
/// three boxes that keep gaps as wide as each other.
struct Bill {
    ways: Vec<f64>,
    branches: Vec<f64>,
    even: Vec<f64>,
    /// What the room costs that groups take and that is to spare between things, and where each of them is.
    apart: f64,
    spans: Vec<(f64, f64)>,
    total: f64,
}

/// What may move, each vertex with the way it goes: 1 or -1.
type Goes = Vec<(usize, f64)>;

/// What a move is worked out in, kept from one to the next.
struct Scratch {
    next: Vec<f64>,
    push: Vec<Push>,
    /// Where each item is after it.
    spans: Vec<(f64, f64)>,
    /// How far each vertex goes that moves by itself, not because it is in the way.
    shift: Vec<Option<f64>>,
    /// All that is not where it was, each once.
    moved: Vec<usize>,
    is_moved: Vec<bool>,
    /// What was looked at in the whole of `settle`.
    work: usize,
}

impl Scratch {
    fn put(&mut self, u: usize, to: f64, push: Push) {
        self.next[u] = to;
        self.push[u] = push;
        if !self.is_moved[u] {
            self.is_moved[u] = true;
            self.moved.push(u);
        }
    }
}

/// What a vertex is part of, by its place in the lists of `Balance`.
#[derive(Clone, Default)]
struct PartOf {
    ways: Vec<usize>,
    branches: Vec<usize>,
    even: Vec<usize>,
    /// It by itself, or the groups that hold it, or both.
    items: Vec<usize>,
    /// Its note, or the node it is the note of.
    tied: Option<usize>,
}

struct Balance<'a> {
    v: &'a Verts,
    title_room: f64,
    routing: Routing,
    items: Vec<Item<'a>>,
    pairs: Vec<Pair>,
    ways: Vec<Way>,
    branches: Vec<Branches>,
    /// Those that keep gaps as wide as each other.
    even: Vec<Three>,
    /// For each vertex.
    at: Vec<PartOf>,
}

/// Counts one more move where what was at `was` is not all there now, for all that went. Whether anything did.
fn note_moves(was: &[f64], cross: &[f64], went: &mut [usize], moves_made: &mut usize) -> bool {
    let moved: Vec<usize> = (0..cross.len()).filter(|&u| was[u].to_bits() != cross[u].to_bits()).collect();
    if moved.is_empty() {
        return false;
    }
    *moves_made += 1;
    for u in moved {
        went[u] = *moves_made;
    }
    true
}

/// What is arranged, and what of `MOST_WORK` it may take, less what it took after.
pub(super) struct Arranging<'a> {
    pub(super) cross: &'a mut [f64],
    pub(super) work: &'a mut usize,
}

/// Whether others may give way for an edge routed orthogonally, once it is on the middle of both its boxes: it is a
/// direct answer, or a step that has the middle of a side with another way on beside it.
pub(super) fn may_push(lays: &[Lay], lay: &Lay) -> bool {
    let on = |end: End| lays.iter().filter(|o| o.forward && o.sides()[end.index()] == lay.sides()[end.index()]).count();
    lay.answer || lay.chain.len() == 1 && End::BOTH.into_iter().any(|end| lay.through[end.index()] && on(end) > 1)
}

/// Arranges a placement that is in order. `off` is how far off the middle of its two nodes each edge may end.
pub(super) fn balance(
    v: &Verts,
    lays: &[Lay],
    off: &[[Off; 2]],
    bands: &[Band],
    title_room: f64,
    routing: Routing,
    Arranging { cross, work }: Arranging,
) {
    // Routed orthogonally, an edge held off the middle of its other box is not straight from box to box whatever
    // gives way. And what gives way is a way around: that of a direct answer, or the other way on from a step.
    let on_both = |off: [Off; 2]| off.iter().all(|off| off.from.abs().max(off.to.abs()) < LEVEL);
    let held = |lay: &Lay, off: [Off; 2]| lay.firm && (routing == Routing::Curved || on_both(off) && may_push(lays, lay));
    // A curve that has the middle counts for more even where nothing gives way.
    let heavy = |lay: &Lay, off: [Off; 2]| held(lay, off) || routing == Routing::Curved && lay.through.contains(&true);
    let ways: Vec<Way> = lays
        .iter()
        .zip(off)
        .map(|(lay, &off)| Way {
            by: [lay.a].into_iter().chain(lay.chain.iter().copied()).chain([lay.b]).collect(),
            off,
            weight: weight(lay) * if heavy(lay, off) { HELD } else { 1.0 },
            held: held(lay, off),
            forward: lay.forward,
        })
        .collect();
    let mut branches = vec![];
    for node in 0..v.real {
        // One that leads back is no branch: it goes around what is.
        // Nor does one with another the other way: the two are a loop, and go side by side.
        let back = |lay: &Lay| lays.iter().any(|o| o.forward != lay.forward && (o.a, o.b) == (lay.a, lay.b));
        let on = || ways.iter().zip(lays).filter(|(_, lay)| lay.forward && !back(lay)).map(|(w, _)| w);
        let after = on().filter(|w| w.by[0] == node).map(|w| w.by[2]);
        let before = on().filter(|w| w.ends()[1] == node).map(|w| w.by[w.by.len() - 3]);
        // Nor are those beside an edge that has the middle: they go to one side of it.
        let one_held = |end: End| {
            lays.iter().zip(off).any(|(lay, &off)| held(lay, off) && lay.through[end.index()] && lay.sides()[end.index()].node == node)
        };
        for (to, end) in [(before.collect::<Vec<usize>>(), End::Arriving), (after.collect(), End::Leaving)] {
            if one_held(end) {
                continue;
            }
            // Nor are two in different groups alike, or one in a group and one outside it, or a box and a line on its way past it.
            let kind = |u: usize| (v.group[u], v.what[u] == Use::Node);
            if to.iter().any(|&u| kind(u) != kind(to[0])) {
                continue;
            }
            if to.len() > 1 {
                branches.push(Branches { node, to });
            }
        }
    }
    let mut even: Vec<Three> = vec![];
    for b in &branches {
        let mut to = b.to.clone();
        to.sort_by(|a, b| cross[*a].total_cmp(&cross[*b]).then(a.cmp(b)));
        to.dedup();
        for w in to.windows(3).filter(|w| w.iter().all(|&u| u < v.real && v.group[u] == v.group[w[0]])) {
            let three = [w[0], w[1], w[2]];
            if !even.iter().any(|e| e.0 == three) {
                even.push(Three(three));
            }
        }
    }
    let mut at = vec![PartOf::default(); v.len()];
    for (i, w) in ways.iter().enumerate() {
        w.by.iter().for_each(|&u| at[u].ways.push(i));
    }
    for (i, b) in branches.iter().enumerate() {
        // Two edges to one box are one part of it.
        let on: BTreeSet<usize> = b.to.iter().copied().chain([b.node]).collect();
        for u in on {
            at[u].branches.push(i);
        }
    }
    for (i, e) in even.iter().enumerate() {
        e.0.iter().for_each(|&u| at[u].even.push(i));
    }
    for (note, node) in v.notes() {
        at[note].tied = Some(node);
        at[node].tied = Some(note);
    }
    let mut all = Balance { v, title_room, routing, items: vec![], pairs: vec![], ways, branches, even, at };
    all.keep_apart(bands, cross);
    for item in 0..all.items.len() {
        for u in all.members(item).to_vec() {
            all.at[u].items.push(item);
        }
    }
    all.settle(cross, work);
}

impl<'a> Balance<'a> {
    /// What is in `bands`, and in those inside them, and what each has beside it.
    fn keep_apart(&mut self, bands: &'a [Band], cross: &[f64]) {
        let first = self.items.len();
        let mut inside: Vec<&'a [Band]> = vec![];
        let mut alone: Vec<&'a [usize]> = vec![];
        for band in bands {
            if band.group.is_none() {
                self.items.extend(band.members.iter().map(|&u| Item::One(u)));
                continue;
            }
            self.items.push(Item::Group(band));
            if band.inner.is_empty() {
                alone.push(&band.members);
            } else {
                inside.push(&band.inner);
            }
        }
        self.pair_up(first, cross);
        for members in alone {
            let first = self.items.len();
            self.items.extend(members.iter().map(|&u| Item::One(u)));
            self.pair_up(first, cross);
        }
        for inner in inside {
            self.keep_apart(inner, cross);
        }
    }

    /// The pairs among the items from `first` on, which are all in one group, or in none.
    fn pair_up(&mut self, first: usize, cross: &[f64]) {
        let v = self.v;
        let layers = |k: usize| match &self.items[k] {
            Item::One(u) => (v.layer[*u], v.layer[*u]),
            Item::Group(band) => layers_of(v, &band.members),
        };
        let mut at: Vec<Placed> =
            (first..self.items.len()).map(|item| Placed { item, across: self.across(item, cross), layers: layers(item) }).collect();
        at.sort_by(|a, b| a.across.0.total_cmp(&b.across.0).then(a.item.cmp(&b.item)));
        let passes = |k: usize| matches!(&self.items[k], Item::One(u) if v.what[*u] == Use::Pass);
        let mut pairs = vec![];
        for (i, &Placed { item: left, across: (_, hi), layers: (l0, l1) }) in at.iter().enumerate() {
            // Behind the next one in a layer there is nothing it could meet first.
            let mut open: Vec<usize> = (l0..=l1).collect();
            for &Placed { item: right, across: (lo, _), layers: (r0, r1) } in &at[i + 1..] {
                if !open.iter().any(|l| (r0..=r1).contains(l)) {
                    continue;
                }
                open.retain(|l| !(r0..=r1).contains(l));
                // Two lines may be nearer than two boxes, as far as `Clear::free` lets them.
                // So may the two of a loop, or one of them and the label of the other: that has air of its own.
                let room = if self.loops(left, right) {
                    0.0
                } else if passes(left) && passes(right) {
                    GAP_CROSS / 2.0
                } else {
                    GAP_CROSS
                };
                pairs.push(Pair { left, right, room: room.min(lo - hi) });
            }
        }
        self.pairs.extend(pairs);
    }

    /// Whether two items are where two edges pass that join the same two boxes, in layers next to each other.
    fn loops(&self, left: usize, right: usize) -> bool {
        let ends = |item: usize| match self.items[item] {
            Item::One(u) if u >= self.v.real => self.at[u].ways.first().map(|&w| &self.ways[w]).filter(|w| w.by.len() == 3).map(Way::ends),
            _ => None,
        };
        let label = |item: usize| matches!(self.items[item], Item::One(u) if self.v.what[u] == Use::Label);
        ends(left).is_some() && ends(left) == ends(right) && !(label(left) && label(right))
    }

    fn across(&self, item: usize, cross: &[f64]) -> (f64, f64) {
        match &self.items[item] {
            Item::One(u) => (cross[*u], cross[*u] + self.v.size[*u].1),
            Item::Group(band) => box_across(self.v, cross, band, self.title_room),
        }
    }

    fn members(&self, item: usize) -> &[usize] {
        match &self.items[item] {
            Item::One(u) => std::slice::from_ref(u),
            Item::Group(band) => &band.members,
        }
    }

    fn centre(&self, cross: &[f64], u: usize) -> f64 {
        cross[u] + self.v.size[u].1 / 2.0
    }

    /// Where an edge is at the `k`th thing it goes by.
    fn line(&self, w: &Way, k: usize, cross: &[f64]) -> f64 {
        let centre = self.centre(cross, w.by[k]);
        let (off, next) = if k == 0 {
            (w.off[0], 1)
        } else if k + 1 == w.by.len() {
            (w.off[1], k - 1)
        } else {
            return centre;
        };
        // Level with the next point, as far as it may.
        if off.from == off.to { centre + off.from } else { self.centre(cross, w.by[next]).clamp(centre + off.from, centre + off.to) }
    }

    /// How far the node is from the middle one of its branches, or of an even number, from
    /// the middle between the two in the middle.
    fn off_middle(&self, b: &Branches, cross: &[f64]) -> f64 {
        let middle = match *b.to {
            [x, y] => f64::midpoint(self.centre(cross, x), self.centre(cross, y)),
            _ => super::median(b.to.iter().map(|&u| self.centre(cross, u)).collect()),
        };
        middle - self.centre(cross, b.node)
    }

    /// What there is to put right in a placement, in pixels.
    fn bill(&self, cross: &[f64]) -> Bill {
        let ways: Vec<f64> = self.ways.iter().map(|w| self.way_cost(w, cross)).collect();
        let branches: Vec<f64> = self.branches.iter().map(|b| self.branch_cost(b, cross)).collect();
        let even: Vec<f64> = self.even.iter().map(|e| self.uneven(e, cross).abs() * UNEVEN).collect();
        let spans: Vec<(f64, f64)> = (0..self.items.len()).map(|item| self.across(item, cross)).collect();
        let apart = self.pairs.iter().map(|p| p.spare(&spans)).sum::<f64>() * APART + self.wide(&spans);
        let total = ways.iter().chain(&branches).chain(&even).sum::<f64>() + apart;
        Bill { ways, branches, even, apart, spans, total }
    }

    /// What the room costs that the groups take.
    fn wide(&self, spans: &[(f64, f64)]) -> f64 {
        let groups = self.items.iter().zip(spans).filter(|(item, _)| matches!(item, Item::Group(_)));
        groups.map(|(_, (lo, hi))| hi - lo).sum::<f64>() * WIDE
    }

    /// What some vertices are part of, by one of the lists of `PartOf`, in order and each once.
    fn parts(&self, us: &[usize], list: impl Fn(&PartOf) -> &Vec<usize>) -> Vec<usize> {
        let mut all: Vec<usize> = us.iter().flat_map(|&u| list(&self.at[u])).copied().collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// What there is to put right after a move, from a placement that has the bill `was`, but for the
    /// room to spare: only what the move changed is worked out anew.
    fn cost(&self, was: &Bill, scratch: &mut Scratch) -> f64 {
        let (next, moved) = (&scratch.next, &scratch.moved);
        let mut cost = was.total - was.apart;
        for b in self.parts(moved, |at| &at.branches) {
            cost += self.branch_cost(&self.branches[b], next) - was.branches[b];
        }
        for e in self.parts(moved, |at| &at.even) {
            cost += self.uneven(&self.even[e], next).abs() * UNEVEN - was.even[e];
        }
        let ways = self.parts(moved, |at| &at.ways);
        for &w in &ways {
            cost += self.way_cost(&self.ways[w], next) - was.ways[w];
        }
        scratch.work += moved.len() + ways.iter().map(|&w| self.ways[w].by.len()).sum::<usize>();
        cost
    }

    fn branch_cost(&self, b: &Branches, cross: &[f64]) -> f64 {
        let off = self.off_middle(b, cross).abs();
        if off > LEVEL { UNBALANCED + off * OFF_MIDDLE } else { 0.0 }
    }

    /// What an edge costs by itself: its bends and its length across the arrows.
    fn way_cost(&self, w: &Way, cross: &[f64]) -> f64 {
        let mut cost = 0.0;
        let first = self.line(w, 0, cross);
        let mut before = first;
        // Which way it last went across the arrows, and how far that way by now.
        let mut run = 0.0f64;
        for k in 1..w.by.len() {
            let at = self.line(w, k, cross);
            let far = at - before;
            cost += far.abs();
            if far.abs() > LEVEL {
                // One curve goes by all that is to one side of the last, a turn only as far as the next.
                if self.routing == Routing::Curved && run * far > 0.0 {
                    run += far;
                } else {
                    cost += bend(run);
                    run = far;
                }
            }
            before = at;
        }
        cost += bend(run);
        if let [a, point, b] = w.by[..] {
            // Its label, or where it passes, is halfway up a slope.
            if self.routing == Routing::Curved {
                cost += (self.centre(cross, point) - f64::midpoint(first, before)).abs() * OFF_SLOPE;
            }
            let apart = (self.centre(cross, a) - self.centre(cross, b)).abs();
            let straight = (first - before).abs() < LEVEL;
            if apart > LEVEL {
                cost += NEARLY * (1.0 - apart / SMALL_STEP).max(if straight { 0.5 } else { 0.0 });
            }
        }
        cost * w.weight
    }

    /// How much wider the second gap between three boxes is than the first.
    fn uneven(&self, &Three([a, b, c]): &Three, cross: &[f64]) -> f64 {
        let end = |u: usize| cross[u] + self.v.size[u].1;
        (cross[c] - end(b)) - (cross[b] - end(a))
    }

    /// The nodes that go with `u` when it moves: those that only it leads to, on one side, and so on.
    /// Only the edges that `count` says so for lead anywhere.
    fn hanging(&self, u: usize, side: End, count: fn(&Way) -> bool) -> Vec<usize> {
        let (near, far) = if side == End::Leaving { (0, 1) } else { (1, 0) };
        let mut goes = vec![false; self.v.len()];
        goes[u] = true;
        // How many edges to each come from what goes.
        let mut led = vec![0; self.v.real];
        let mut next = vec![u];
        while let Some(from) = next.pop() {
            for w in self.at[from].ways.iter().map(|&w| &self.ways[w]).filter(|w| count(w) && w.ends()[near] == from) {
                let to = w.ends()[far];
                led[to] += 1;
                if !goes[to]
                    && led[to] == self.at[to].ways.iter().map(|&w| &self.ways[w]).filter(|w| count(w) && w.ends()[far] == to).count()
                {
                    goes[to] = true;
                    next.push(to);
                }
            }
        }
        (0..self.v.real).filter(|&u| goes[u]).collect()
    }

    /// The nodes that straight edges join to `u`.
    fn in_line(&self, u: usize, cross: &[f64]) -> Vec<usize> {
        let straight = |w: &Way| (1..w.by.len()).all(|k| (self.line(w, k, cross) - self.line(w, 0, cross)).abs() < LEVEL);
        let (mut goes, mut next) = (BTreeSet::from([u]), vec![u]);
        while let Some(from) = next.pop() {
            for w in self.at[from].ways.iter().map(|&w| &self.ways[w]) {
                let to = w.ends()[usize::from(w.ends()[0] == from)];
                if !goes.contains(&to) && straight(w) {
                    goes.insert(to);
                    next.push(to);
                }
            }
        }
        goes.into_iter().collect()
    }

    /// What else an edge to a later layer than the next goes straight by from its point `u`, its nodes too.
    fn along(&self, u: usize, cross: &[f64]) -> Vec<usize> {
        let Some(w) = self.ways.iter().find(|w| w.by.len() > 3 && w.by[1..w.by.len() - 1].contains(&u)) else { return vec![] };
        let level = self.centre(cross, u);
        let on = |k: usize| (self.line(w, k, cross) - level).abs() < LEVEL;
        let at = w.by.iter().position(|&p| p == u).expect("it goes by it");
        let before = (0..at).rev().take_while(|&k| on(k));
        before.chain((at + 1..w.by.len()).take_while(|&k| on(k))).map(|k| w.by[k]).collect()
    }

    /// How far each edge with one end in what goes, and all branches there, would have it move.
    fn shifts(&self, us: &[usize], cross: &[f64], bill: &Bill, scratch: &mut Scratch) -> Vec<f64> {
        let goes = &mut scratch.is_moved;
        goes.fill(false);
        for &u in us {
            goes[u] = true;
        }
        let mut shifts = vec![];
        for w in self.parts(us, |at| &at.ways).into_iter().map(|w| &self.ways[w]) {
            for k in 1..w.by.len() {
                let [a, b] = [k - 1, k].map(|k| (goes[w.by[k]], self.line(w, k, cross)));
                if a.0 != b.0 {
                    shifts.push(if a.0 { b.1 - a.1 } else { a.1 - b.1 });
                }
            }
            // From node to node, past the points between: the edge straight, and the two in line.
            let [a, b] = w.ends().map(|u| goes[u]);
            if a != b {
                let [from, to] = w.ends().map(|u| self.centre(cross, u));
                shifts.push(if a { to - from } else { from - to });
                let rise = self.line(w, w.by.len() - 1, cross) - self.line(w, 0, cross);
                shifts.push(if a { rise } else { -rise });
            }
        }
        for b in self.parts(us, |at| &at.branches).into_iter().map(|b| &self.branches[b]) {
            let off = self.off_middle(b, cross);
            if goes[b.node] {
                shifts.push(off);
            } else {
                shifts.push(-off);
                shifts.push(-2.0 * off);
            }
        }
        // As near to what is beside it as it may be, and gaps as wide as each other.
        let items = self.parts(us, |at| &at.items);
        let own = |item: usize| items.binary_search(&item).is_ok();
        for pair in &self.pairs {
            let own = [own(pair.left), own(pair.right)];
            if own[0] != own[1] {
                let free = pair.spare(&bill.spans);
                shifts.push(if own[0] { free } else { -free });
            }
        }
        scratch.work += self.pairs.len();
        for e in self.parts(us, |at| &at.even).into_iter().map(|e| &self.even[e]) {
            let by = self.uneven(e, cross);
            match e.0.map(|u| goes[u]) {
                [true, false, false] => shifts.push(-by),
                [false, true, false] => shifts.push(by / 2.0),
                [false, false, true] => shifts.push(-by),
                _ => {}
            }
        }
        shifts.retain(|s| s.abs() > LEVEL);
        shifts.sort_by(f64::total_cmp);
        shifts.dedup_by(|a, b| (*a - *b).abs() < LEVEL);
        shifts
    }

    /// The move in `shift`, with what was balanced over some of it going to the middle again, what is straight on
    /// from that with it, and so on. None where nothing was.
    fn followed(&self, shift: &[Option<f64>], us: &[usize], cross: &[f64]) -> Option<Vec<Option<f64>>> {
        if self.parts(us, |at| &at.branches).iter().all(|&b| shift[self.branches[b].node].is_some()) {
            return None;
        }
        let mut all = shift.to_vec();
        let mut next = cross.to_vec();
        for (at, by) in next.iter_mut().zip(&all) {
            *at += by.unwrap_or(0.0);
        }
        let mut follow: Vec<usize> = vec![];
        loop {
            let over = self.branches.iter().find_map(|b| {
                let moved = all[b.node].is_none() && b.to.iter().any(|&u| all[u].is_some());
                let by = self.off_middle(b, &next);
                (moved && by.abs() > LEVEL && self.off_middle(b, cross).abs() < LEVEL).then_some((b.node, by))
            });
            let beyond = || {
                self.ways.iter().find_map(|w| {
                    let [a, b] = w.ends();
                    let straight = (self.line(w, 0, cross) - self.line(w, w.by.len() - 1, cross)).abs() < LEVEL;
                    let on = |from: usize, to: usize| {
                        (follow.contains(&from) && all[to].is_none()).then(|| (to, all[from].expect("it follows")))
                    };
                    on(a, b).or_else(|| on(b, a)).filter(|_| straight)
                })
            };
            let Some((u, by)) = over.or_else(beyond) else { break };
            all[u] = Some(by);
            next[u] += by;
            follow.push(u);
        }
        (!follow.is_empty()).then_some(all)
    }

    /// Leaves in `scratch` the placement after the move in its `shift`, with all pushed on that was in the way, and
    /// gives what it costs. None where it does not go, or where it costs `most` or more before anything is pushed: few moves are better for that.
    fn moved(&self, points: Points, cross: &[f64], was: &Bill, most: f64, scratch: &mut Scratch) -> Option<f64> {
        scratch.next.copy_from_slice(cross);
        scratch.spans.copy_from_slice(&was.spans);
        scratch.push.fill(Push::Free);
        scratch.is_moved.fill(false);
        scratch.moved.clear();
        scratch.work += 1 + self.v.len() / 8;
        for (u, &at) in cross.iter().enumerate() {
            if let Some(by) = scratch.shift[u] {
                scratch.put(u, at + by, Push::Held);
            }
        }
        for w in self.parts(&scratch.moved, |at| &at.ways).into_iter().map(|w| &self.ways[w]) {
            let inner = 1..w.by.len() - 1;
            // An edge to the next layer that can go straight does, whatever the points of others do.
            if !self.may_stay(w) && w.ends().iter().any(|&u| scratch.is_moved[u]) {
                let p = w.by[1];
                if let Some(level) = self.level(w, &scratch.next).filter(|_| scratch.shift[p].is_none()) {
                    scratch.put(p, level - self.v.size[p].1 / 2.0, Push::Held);
                    continue;
                }
            }
            let points = match points {
                Points::OnlyHeld if w.held => Points::WithMoved,
                Points::OnlyHeld => Points::Around,
                all => all,
            };
            let to = match (w.ends().map(|u| scratch.shift[u]), points) {
                ([Some(a), Some(b)], _) if a == b => {
                    for &p in &w.by[inner] {
                        if scratch.shift[p].is_none() {
                            scratch.put(p, scratch.next[p] + a, Push::Held);
                        }
                    }
                    continue;
                }
                ([None, None], _) | (_, Points::Around) => continue,
                (_, Points::Stay) => {
                    let [from, to] = w.ends().map(|u| self.centre(&scratch.next, u));
                    let level = (from + w.off[0].from - to - w.off[1].from).abs() < LEVEL;
                    if !level || w.off.iter().any(|off| off.from != off.to) {
                        continue;
                    }
                    0
                }
                (_, Points::Even) => {
                    let (from, to) = (self.line(w, 0, &scratch.next), self.line(w, w.by.len() - 1, &scratch.next));
                    for (k, &p) in w.by.iter().enumerate().skip(1).take(w.by.len() - 2) {
                        let at = from + (to - from) * k as f64 / (w.by.len() - 1) as f64;
                        scratch.put(p, at - self.v.size[p].1 / 2.0, Push::Held);
                    }
                    continue;
                }
                ([Some(_), _], Points::WithMoved) | ([None, Some(_)], Points::WithOther) => 0,
                ([None, Some(_)], Points::WithMoved) | ([Some(_), _], Points::WithOther) => w.by.len() - 1,
                (_, Points::OnlyHeld) => unreachable!("it is one of the others by now"),
            };
            let level = self.line(w, to, &scratch.next);
            for &p in &w.by[inner] {
                scratch.put(p, level - self.v.size[p].1 / 2.0, Push::Held);
            }
        }
        // A note stays by its node.
        for (note, node) in self.v.notes() {
            if scratch.is_moved[node] || scratch.is_moved[note] {
                scratch.put(note, scratch.next[node] + cross[note] - cross[node], scratch.push[node]);
            }
        }
        if self.cost(was, scratch) >= most {
            return None;
        }
        self.measure(&scratch.moved.clone(), scratch);
        // Each time around, a push reaches the next thing beside, at least.
        for round in 0..=self.items.len() {
            let (mut pushed, mut apart) = (false, 0.0);
            scratch.work += self.pairs.len() / 2;
            for pair in &self.pairs {
                let spare = pair.spare(&scratch.spans);
                apart += spare * APART;
                if -spare <= LEVEL / 2.0 {
                    continue;
                }
                let may = |item: usize, way: Push| self.members(item).iter().all(|&u| [Push::Free, way].contains(&scratch.push[u]));
                let (item, way, by) = if may(pair.right, Push::Right) {
                    (pair.right, Push::Right, -spare)
                } else if may(pair.left, Push::Left) {
                    (pair.left, Push::Left, spare)
                } else {
                    return None;
                };
                // A line past other boxes goes as one, and does not bend around what comes near it.
                let line = match self.items[item] {
                    Item::One(u) if u >= self.v.real => self.along(u, cross),
                    _ => vec![],
                };
                let line = line.into_iter().filter(|&u| scratch.push[u] == Push::Free);
                let mut goes: Vec<usize> = self.members(item).iter().copied().chain(line).collect();
                // A note and its node go together too.
                if matches!(self.items[item], Item::One(_)) {
                    let tied: Vec<usize> = goes.iter().filter_map(|&u| self.at[u].tied).collect();
                    goes.extend(tied);
                }
                goes.sort_unstable();
                goes.dedup();
                for &u in &goes {
                    scratch.put(u, scratch.next[u] + by, way);
                }
                self.measure(&goes, scratch);
                pushed = true;
            }
            if !pushed {
                if round > 0 && self.routing == Routing::Curved && self.ways.iter().any(|w| w.held) {
                    apart = self.smoothed(cross, apart, scratch);
                }
                return Some(self.cost(was, scratch) + apart + self.wide(&scratch.spans)).filter(|then| *then < most);
            }
        }
        None
    }

    /// Takes out the dents that a push left in lines that had none. A point of an edge needs less room than a box, so
    /// it is not pushed as far as the boxes, or the other points, on either side of it. It goes level with the nearer of
    /// them, if there is room for it there. Gives what the room to spare between things costs then, from what it was, `apart`.
    fn smoothed(&self, cross: &[f64], mut apart: f64, scratch: &mut Scratch) -> f64 {
        for w in self.parts(&scratch.moved, |at| &at.ways).into_iter().map(|w| &self.ways[w]) {
            for push in [Push::Left, Push::Right] {
                if !w.by.iter().any(|&u| scratch.push[u] == push) {
                    continue;
                }
                let [was, now] = [cross, &scratch.next].map(|at| self.undented(w, push, at));
                for k in 1..w.by.len() - 1 {
                    let point = w.by[k];
                    let may = [Push::Free, push].contains(&scratch.push[point]);
                    let (Some(to), None, true) = (now[k], was[k], may) else { continue };
                    let back = (scratch.next[point], scratch.push[point]);
                    scratch.put(point, to - self.v.size[point].1 / 2.0, push);
                    self.measure(&[point], scratch);
                    scratch.work += self.pairs.len();
                    let spare = |pair: &Pair| pair.spare(&scratch.spans);
                    if self.pairs.iter().all(|pair| -spare(pair) <= LEVEL / 2.0) {
                        apart = self.pairs.iter().map(spare).sum::<f64>() * APART;
                    } else {
                        scratch.put(point, back.0, back.1);
                        self.measure(&[point], scratch);
                    }
                }
            }
        }
        apart
    }

    /// For each thing an edge goes by, where it would be level with the nearer of those that are furthest the way of
    /// the `push` before it and after it. None where it is that far itself.
    fn undented(&self, w: &Way, push: Push, cross: &[f64]) -> Vec<Option<f64>> {
        let sign = if push == Push::Left { -1.0 } else { 1.0 };
        let along = |k: usize| sign * self.line(w, k, cross);
        let all = w.by.len();
        let furthest = |ks: Range<usize>| ks.map(along).fold(f64::MIN, f64::max);
        (0..all)
            .map(|k| {
                let level = furthest(0..k + 1).min(furthest(k..all));
                (level > along(k) + LEVEL).then_some(sign * level)
            })
            .collect()
    }

    /// What a move of `us` is worked out from: all that edges and branches join to them, and what is beside them.
    fn around(&self, us: &[usize]) -> BTreeSet<usize> {
        let items = self.parts(us, |at| &at.items);
        let own = |item: usize| items.binary_search(&item).is_ok();
        let beside = self.pairs.iter().filter(|p| own(p.left) != own(p.right)).flat_map(|p| [p.left, p.right]);
        let mut all: BTreeSet<usize> = beside.flat_map(|item| self.members(item)).chain(us).copied().collect();
        all.extend(self.parts(us, |at| &at.ways).into_iter().flat_map(|w| &self.ways[w].by));
        for b in self.parts(us, |at| &at.branches) {
            all.extend(self.branches[b].to.iter().chain([&self.branches[b].node]));
        }
        all.extend(self.parts(us, |at| &at.even).into_iter().flat_map(|e| &self.even[e].0));
        all
    }

    /// Works out where the items are that hold some of `us`, after these moved.
    fn measure(&self, us: &[usize], scratch: &mut Scratch) {
        for item in self.parts(us, |at| &at.items) {
            scratch.spans[item] = self.across(item, &scratch.next);
            scratch.work += self.members(item).len();
        }
    }

    /// Where an edge runs straight from the one box to the other, as near to both middles as it can.
    fn level(&self, w: &Way, cross: &[f64]) -> Option<f64> {
        let [a, b] = w.ends().map(|u| self.centre(cross, u));
        let (lo, hi) = ((a + w.off[0].from).max(b + w.off[1].from), (a + w.off[0].to).min(b + w.off[1].to));
        (lo <= hi + LEVEL).then(|| f64::midpoint(a, b).max(lo).min(hi.max(lo)))
    }

    /// Only a label, and the points of an edge past other boxes, have a reason to stay where one end goes.
    fn may_stay(&self, w: &Way) -> bool {
        w.by.len() > 3 || self.v.what[w.by[1]] != Use::Pass
    }

    /// Makes the best of some moves of what goes, if it makes the picture better.
    fn take_best(&self, moves: &[f64], goes: &Goes, bill: &mut Bill, cross: &mut [f64], scratch: &mut Scratch) {
        if moves.is_empty() {
            return;
        }
        let us: Vec<usize> = goes.iter().map(|&(u, _)| u).collect();
        let past = |&w: &usize| self.may_stay(&self.ways[w]) && self.ways[w].ends().iter().any(|u| us.contains(u));
        let kinds = match self.routing {
            Routing::Curved => &[Points::Even, Points::WithMoved, Points::WithOther, Points::Stay, Points::Around][..],
            Routing::Orthogonal => &[Points::WithMoved, Points::WithOther, Points::Stay, Points::Around],
        };
        let ways = self.parts(&us, |at| &at.ways);
        let kinds = if ways.iter().any(past) { kinds } else { &kinds[..kinds.len() - 2] };
        let only_held = ways.iter().filter(|w| past(w)).any(|&w| self.ways[w].held).then_some(Points::OnlyHeld);
        let mut best: Option<Vec<f64>> = None;
        let mut cost = bill.total;
        for &by in moves {
            scratch.shift.fill(None);
            for &(u, way) in goes {
                scratch.shift[u] = Some(by * way);
            }
            let followed = self.followed(&scratch.shift, &us, cross);
            for shift in [Some(scratch.shift.clone()), followed].into_iter().flatten() {
                scratch.shift = shift;
                for points in kinds.iter().copied().chain(only_held) {
                    if let Some(then) = self.moved(points, cross, bill, cost - GAIN, scratch) {
                        cost = then;
                        best = Some(scratch.next.clone());
                    }
                }
            }
        }
        if let Some(next) = best {
            cross.copy_from_slice(&next);
            *bill = self.bill(cross);
        }
    }

    /// Moves, for as long as one makes the picture better and there is `work` left, which it takes from.
    fn settle(&self, cross: &mut [f64], left: &mut usize) {
        let v = self.v;
        let mut bill = self.bill(cross);
        let mut scratch = Scratch {
            next: cross.to_vec(),
            push: vec![Push::Free; cross.len()],
            spans: bill.spans.clone(),
            shift: vec![None; cross.len()],
            moved: vec![],
            is_moved: vec![false; cross.len()],
            work: 0,
        };
        let hanging: Vec<[Vec<usize>; 2]> = (0..v.real).map(|u| End::BOTH.map(|side| self.hanging(u, side, |_| true))).collect();
        // The two halves of what is on the branches of a box, with what hangs from it: these go
        // apart or together, as far each.
        let halves = self.branches.iter().filter_map(|b| {
            let mut to = b.to.clone();
            to.sort_by(|a, b| cross[*a].total_cmp(&cross[*b]).then(a.cmp(b)));
            to.dedup();
            let half = |all: &[usize]| {
                let hang = all.iter().filter_map(|&u| hanging.get(u)).flatten().filter(|side| !side.contains(&b.node)).flatten();
                all.iter().chain(hang).copied().collect::<BTreeSet<usize>>()
            };
            let halves = [half(&to[..to.len() / 2]), half(&to[to.len().div_ceil(2)..])];
            let apart = halves[0].is_disjoint(&halves[1]);
            let goes = |k: usize, way: f64| halves[k].iter().map(move |&u| (u, way));
            (to.len() > 1 && apart).then(|| goes(0, -1.0).chain(goes(1, 1.0)).collect::<Goes>())
        });
        let halves: Vec<Goes> = halves.collect();
        // The one point of an edge to the next layer goes with its ends, unless it holds a label.
        let mut alone = vec![true; v.len()];
        for w in self.ways.iter().filter(|w| w.by.len() == 3 && v.what[w.by[1]] == Use::Pass) {
            alone[w.by[1]] = false;
        }
        for (note, _) in v.notes() {
            alone[note] = false;
        }
        let mut tries: Vec<(Option<usize>, Vec<usize>)> = vec![];
        for u in (0..v.len()).filter(|&u| alone[u]) {
            tries.push((Some(u), vec![u]));
            for all in hanging.get(u).into_iter().flatten().filter(|all| all.len() > 1) {
                // What hangs from it moves by itself too, to balance it.
                tries.push((None, all.clone()));
                tries.push((None, all.iter().copied().filter(|&o| o != u).collect()));
            }
        }
        // A route that is held goes on past a box that an edge leads back to.
        if self.ways.iter().any(|w| w.held) {
            let mut known: BTreeSet<Vec<usize>> = tries.iter().map(|(_, goes)| goes.clone()).collect();
            let along = (0..v.real).flat_map(|u| End::BOTH.map(|side| self.hanging(u, side, |w| w.forward)));
            tries.extend(along.filter(|all| all.len() > 1 && known.insert(all.clone())).map(|all| (None, all)).collect::<Vec<_>>());
        }
        tries.extend(self.ways.iter().filter(|w| w.by.len() > 3).map(|w| {
            let mut inner = w.by[1..w.by.len() - 1].to_vec();
            inner.sort_unstable();
            (None, inner)
        }));
        tries.extend((0..self.items.len()).filter(|&item| matches!(self.items[item], Item::Group(_))).map(|item| {
            let mut members = self.members(item).to_vec();
            members.sort_unstable();
            (None, members)
        }));
        // The least first, so that where the work runs out, each box has had its turn.
        tries.sort_by_key(|(_, goes)| goes.len());
        tries.dedup();
        // What did not go anywhere, and after how many moves, and after how many each vertex went
        // last: what has nothing moved around it since is not asked again.
        let mut rests: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
        let mut went = vec![0; v.len()];
        let mut moves_made = 0;
        for _ in 0..ROUNDS {
            let before = bill.total;
            for (one, goes) in &tries {
                // What is in line with it is another after each move, so it is worked out here.
                let line = one.filter(|&u| u < v.real).map(|u| self.in_line(u, cross));
                for goes in [Some(goes.clone()), line].into_iter().flatten() {
                    if let Some(&at) = rests.get(&goes) {
                        scratch.work += v.len() / 4;
                        if self.around(&goes).iter().all(|&u| went[u] <= at) {
                            continue;
                        }
                    }
                    let was = cross.to_vec();
                    let moves = self.shifts(&goes, cross, &bill, &mut scratch);
                    self.take_best(&moves, &goes.iter().map(|&u| (u, 1.0)).collect(), &mut bill, cross, &mut scratch);
                    if !note_moves(&was, cross, &mut went, &mut moves_made) {
                        rests.insert(goes, moves_made);
                    }
                }
                if scratch.work > *left {
                    *left = 0;
                    return;
                }
            }
            for goes in &halves {
                let mut side = |way: f64| {
                    let us: Vec<usize> = goes.iter().filter(|(_, w)| *w == way).map(|&(u, _)| u).collect();
                    self.shifts(&us, cross, &bill, &mut scratch).into_iter().map(|s| s * way).collect::<Vec<f64>>()
                };
                let moves = [side(-1.0), side(1.0)].concat();
                let was = cross.to_vec();
                self.take_best(&moves, goes, &mut bill, cross, &mut scratch);
                note_moves(&was, cross, &mut went, &mut moves_made);
            }
            if bill.total >= before {
                break;
            }
        }
        *left = left.saturating_sub(scratch.work);
    }
}
