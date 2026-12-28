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
use std::collections::BTreeSet;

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
/// Curved, what each pixel costs that the point between two nodes is off the middle of its slope.
const OFF_SLOPE: f64 = 0.5;
/// The least a move has to gain.
const GAIN: f64 = 0.5;
/// The most rounds over all boxes.
const ROUNDS: usize = 24;
/// The most work, in boxes and points looked at: far more than a picture that can be read
/// takes, so that one that cannot is still drawn at once.
const MOST_WORK: usize = 6_000_000;

/// What a line that goes so far across the arrows in one go costs beside its length.
fn bend(far: f64) -> f64 {
    if far.abs() > LEVEL { BEND + STEP * (1.0 - far.abs() / SMALL_STEP).max(0.0) } else { 0.0 }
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
}

/// What there is to put right in a placement: by each edge, each box with branches, and each
/// three boxes that keep gaps as wide as each other.
struct Bill {
    ways: Vec<f64>,
    branches: Vec<f64>,
    even: Vec<f64>,
    total: f64,
}

/// What a move is worked out in, kept from one to the next.
struct Scratch {
    next: Vec<f64>,
    push: Vec<Push>,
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
}

/// Arranges a placement that is in order. `off` is how far off the middle of its two nodes each edge may end.
pub(super) fn balance(v: &Verts, lays: &[Lay], off: &[[Off; 2]], bands: &[Band], title_room: f64, routing: Routing, cross: &mut [f64]) {
    let ways: Vec<Way> = lays
        .iter()
        .zip(off)
        .map(|(lay, &off)| Way { by: [lay.a].into_iter().chain(lay.chain.iter().copied()).chain([lay.b]).collect(), off })
        .collect();
    let mut branches = vec![];
    for node in 0..v.real {
        // One that leads back is no branch: it goes around what is.
        let on = || ways.iter().zip(lays).filter(|(_, lay)| lay.forward).map(|(w, _)| w);
        let after = on().filter(|w| w.by[0] == node).map(|w| w.by[2]);
        let before = on().filter(|w| w.ends()[1] == node).map(|w| w.by[w.by.len() - 3]);
        for to in [before.collect::<Vec<usize>>(), after.collect()] {
            // Nor are one in a group and one outside it alike, or a box and a line on its way past it.
            let kind = |u: usize| (v.nest.outward(v.group[u]).count(), v.what[u] == Use::Node);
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
    let mut all = Balance { v, title_room, routing, items: vec![], pairs: vec![], ways, branches, even };
    all.keep_apart(bands, cross);
    all.settle(cross);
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
                let room = if passes(left) && passes(right) { GAP_CROSS / 2.0 } else { GAP_CROSS };
                pairs.push(Pair { left, right, room: room.min(lo - hi) });
            }
        }
        self.pairs.extend(pairs);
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
        let total = ways.iter().chain(&branches).chain(&even).sum();
        Bill { ways, branches, even, total }
    }

    /// What there is to put right after a move from `cross`, which has the bill `was`: only what the move
    /// changed is worked out anew.
    fn cost(&self, next: &[f64], cross: &[f64], was: &Bill) -> f64 {
        let same = |us: &[usize]| us.iter().all(|&u| next[u].to_bits() == cross[u].to_bits());
        let mut cost = was.total;
        for (b, was) in self.branches.iter().zip(&was.branches) {
            if !(same(&[b.node]) && same(&b.to)) {
                cost += self.branch_cost(b, next) - was;
            }
        }
        for (e, was) in self.even.iter().zip(&was.even) {
            if !same(&e.0) {
                cost += self.uneven(e, next).abs() * UNEVEN - was;
            }
        }
        for (w, was) in self.ways.iter().zip(&was.ways) {
            if !same(&w.by) {
                cost += self.way_cost(w, next) - was;
            }
        }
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
        cost
    }

    /// How much wider the second gap between three boxes is than the first.
    fn uneven(&self, &Three([a, b, c]): &Three, cross: &[f64]) -> f64 {
        let end = |u: usize| cross[u] + self.v.size[u].1;
        (cross[c] - end(b)) - (cross[b] - end(a))
    }

    /// The nodes that go with `u` when it moves: those that only it leads to, on one side, and so on.
    fn hanging(&self, u: usize, side: End) -> Vec<bool> {
        let mut goes = vec![false; self.v.len()];
        goes[u] = true;
        let (near, far) = if side == End::Leaving { (0, 1) } else { (1, 0) };
        loop {
            let next = (0..self.v.real).find(|&o| {
                let mut to = self.ways.iter().filter(|w| w.ends()[far] == o).peekable();
                !goes[o] && to.peek().is_some() && to.all(|w| goes[w.ends()[near]])
            });
            let Some(next) = next else { return goes };
            goes[next] = true;
        }
    }

    /// The nodes that straight edges join to `u`.
    fn in_line(&self, u: usize, cross: &[f64]) -> Vec<bool> {
        let mut goes = vec![false; self.v.len()];
        goes[u] = true;
        let straight = |w: &Way| (1..w.by.len()).all(|k| (self.line(w, k, cross) - self.line(w, 0, cross)).abs() < LEVEL);
        let ways: Vec<[usize; 2]> = self.ways.iter().filter(|w| straight(w)).map(Way::ends).collect();
        while let Some([a, b]) = ways.iter().find(|[a, b]| goes[*a] != goes[*b]) {
            (goes[*a], goes[*b]) = (true, true);
        }
        goes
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

    /// How far each edge with one end in `goes`, and all branches there, would have it move.
    fn shifts(&self, goes: &[bool], cross: &[f64]) -> Vec<f64> {
        let mut shifts = vec![];
        for w in &self.ways {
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
        for b in &self.branches {
            let off = self.off_middle(b, cross);
            if goes[b.node] {
                shifts.push(off);
            } else if b.to.iter().any(|&u| goes[u]) {
                shifts.push(-off);
                shifts.push(-2.0 * off);
            }
        }
        // As near to what is beside it as it may be, and gaps as wide as each other.
        for pair in &self.pairs {
            let own = [pair.left, pair.right].map(|k| self.members(k).iter().any(|&u| goes[u]));
            if own[0] != own[1] {
                let free = self.across(pair.right, cross).0 - self.across(pair.left, cross).1 - pair.room;
                shifts.push(if own[0] { free } else { -free });
            }
        }
        for e in &self.even {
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

    /// A move with what was balanced over some of it going to the middle again, what is straight on
    /// from that with it, and so on. None where nothing was.
    fn followed(&self, shift: impl Fn(usize) -> Option<f64>, cross: &[f64]) -> Option<Vec<Option<f64>>> {
        let over = |b: &Branches| shift(b.node).is_none() && b.to.iter().any(|&u| shift(u).is_some());
        if !self.branches.iter().any(over) {
            return None;
        }
        let mut all: Vec<Option<f64>> = (0..self.v.len()).map(&shift).collect();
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

    /// Leaves in `scratch` the placement after a move, with all pushed on that was in the way, and
    /// gives what it costs. None where it does not go, or where it costs `most` or more before anything is pushed: few moves are better for that.
    fn moved(
        &self,
        shift: impl Fn(usize) -> Option<f64>,
        points: Points,
        cross: &[f64],
        was: &Bill,
        most: f64,
        scratch: &mut Scratch,
    ) -> Option<f64> {
        let Scratch { next, push } = scratch;
        next.copy_from_slice(cross);
        push.fill(Push::Free);
        for u in 0..next.len() {
            if let Some(by) = shift(u) {
                next[u] += by;
                push[u] = Push::Held;
            }
        }
        for w in &self.ways {
            let inner = 1..w.by.len() - 1;
            let to = match (w.ends().map(&shift), points) {
                ([Some(a), Some(b)], _) if a == b => {
                    for &p in w.by[inner].iter().filter(|&&p| shift(p).is_none()) {
                        next[p] += a;
                        push[p] = Push::Held;
                    }
                    continue;
                }
                ([None, None], _) => continue,
                (_, Points::Stay) => {
                    let [from, to] = w.ends().map(|u| self.centre(next, u));
                    let level = (from + w.off[0].from - to - w.off[1].from).abs() < LEVEL;
                    if !level || w.off.iter().any(|off| off.from != off.to) {
                        continue;
                    }
                    0
                }
                (_, Points::Even) => {
                    let (from, to) = (self.line(w, 0, next), self.line(w, w.by.len() - 1, next));
                    for (k, &p) in w.by.iter().enumerate().skip(1).take(w.by.len() - 2) {
                        next[p] = from + (to - from) * k as f64 / (w.by.len() - 1) as f64 - self.v.size[p].1 / 2.0;
                        push[p] = Push::Held;
                    }
                    continue;
                }
                ([Some(_), _], Points::WithMoved) | ([None, Some(_)], Points::WithOther) => 0,
                ([None, Some(_)], Points::WithMoved) | ([Some(_), _], Points::WithOther) => w.by.len() - 1,
            };
            let level = self.line(w, to, next);
            for &p in &w.by[inner] {
                next[p] = level - self.v.size[p].1 / 2.0;
                push[p] = Push::Held;
            }
        }
        // A note stays by its node.
        for (note, node) in self.v.notes() {
            next[note] = next[node] + cross[note] - cross[node];
            push[note] = push[node];
        }
        if self.cost(next, cross, was) >= most {
            return None;
        }
        // Each time around, a push reaches the next thing beside, at least.
        for _ in 0..=self.items.len() {
            let mut pushed = false;
            for pair in &self.pairs {
                let (left, right) = (self.across(pair.left, next), self.across(pair.right, next));
                let short = pair.room - (right.0 - left.1);
                if short <= LEVEL / 2.0 {
                    continue;
                }
                let may = |item: usize, way: Push| self.members(item).iter().all(|&u| push[u] == Push::Free || push[u] == way);
                let (item, way, by) = if may(pair.right, Push::Right) {
                    (pair.right, Push::Right, short)
                } else if may(pair.left, Push::Left) {
                    (pair.left, Push::Left, -short)
                } else {
                    return None;
                };
                // A line past other boxes goes as one, and does not bend around what comes near it.
                let line = match self.items[item] {
                    Item::One(u) if u >= self.v.real => self.along(u, cross),
                    _ => vec![],
                };
                let line = line.into_iter().filter(|&u| push[u] == Push::Free).collect::<Vec<usize>>();
                for &u in self.members(item).iter().chain(&line) {
                    next[u] += by;
                    push[u] = way;
                    for (other, node) in
                        self.v.notes().filter(|(note, node)| (*note == u || *node == u) && matches!(self.items[item], Item::One(_)))
                    {
                        let other = if other == u { node } else { other };
                        next[other] += by;
                        push[other] = way;
                    }
                }
                pushed = true;
            }
            if !pushed {
                return Some(self.cost(next, cross, was)).filter(|then| *then < most);
            }
        }
        None
    }

    /// Makes the best of some moves, if it makes the picture better: `shift` has how far each
    /// vertex goes in one, if it does. How much work that was.
    fn take_best(
        &self,
        moves: &[f64],
        shift: impl Fn(f64, usize) -> Option<f64>,
        bill: &mut Bill,
        cross: &mut [f64],
        scratch: &mut Scratch,
    ) -> usize {
        // Only a label, and the points of an edge past other boxes, have a reason to stay.
        let past = |w: &Way| {
            (w.by.len() > 3 || self.v.what[w.by[1]] != Use::Pass)
                && w.ends().iter().any(|&u| moves.first().is_some_and(|&by| shift(by, u).is_some()))
        };
        let kinds = match self.routing {
            Routing::Curved => &[Points::Even, Points::WithMoved, Points::WithOther, Points::Stay][..],
            Routing::Orthogonal => &[Points::WithMoved, Points::WithOther, Points::Stay],
        };
        let kinds = if self.ways.iter().any(past) { kinds } else { &kinds[..kinds.len() - 1] };
        let mut best: Option<Vec<f64>> = None;
        let mut cost = bill.total;
        for &by in moves {
            for &points in kinds {
                if let Some(then) = self.moved(|u| shift(by, u), points, cross, bill, cost - GAIN, scratch) {
                    cost = then;
                    best = Some(scratch.next.clone());
                }
            }
            if let Some(all) = self.followed(|u| shift(by, u), cross) {
                for &points in kinds {
                    if let Some(then) = self.moved(|u| all[u], points, cross, bill, cost - GAIN, scratch) {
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
        moves.len() * kinds.len() * (self.v.len() + self.pairs.len())
    }

    /// Moves, for as long as one makes the picture better.
    fn settle(&self, cross: &mut [f64]) {
        let v = self.v;
        let mut bill = self.bill(cross);
        let mut scratch = Scratch { next: cross.to_vec(), push: vec![Push::Free; cross.len()] };
        let mut work = 0;
        let hanging: Vec<[Vec<bool>; 2]> = (0..v.real).map(|u| End::BOTH.map(|side| self.hanging(u, side))).collect();
        let groups: Vec<Vec<bool>> = self
            .items
            .iter()
            .filter_map(|item| match item {
                Item::One(_) => None,
                Item::Group(band) => Some((0..v.len()).map(|u| band.members.contains(&u)).collect()),
            })
            .collect();
        // The two halves of what is on the branches of a box, with what hangs from it: these go
        // apart or together, as far each.
        let halves: Vec<[Vec<bool>; 2]> = self
            .branches
            .iter()
            .filter_map(|b| {
                let mut to = b.to.clone();
                to.sort_by(|a, b| cross[*a].total_cmp(&cross[*b]).then(a.cmp(b)));
                to.dedup();
                let half = |all: &[usize]| {
                    let mut goes = vec![false; v.len()];
                    for &u in all {
                        goes[u] = true;
                        for side in hanging.get(u).into_iter().flatten().filter(|side| !side[b.node]) {
                            goes.iter_mut().zip(side).for_each(|(goes, hangs)| *goes |= hangs);
                        }
                    }
                    goes
                };
                let halves = [half(&to[..to.len() / 2]), half(&to[to.len().div_ceil(2)..])];
                let apart = (0..v.len()).all(|u| !(halves[0][u] && halves[1][u]));
                (to.len() > 1 && apart).then_some(halves)
            })
            .collect();
        // What does not go anywhere from this placement, so it is asked once.
        let mut rests: BTreeSet<Vec<bool>> = BTreeSet::new();
        // The one point of an edge to the next layer goes with its ends, unless it holds a label.
        let mut alone = vec![true; v.len()];
        for w in self.ways.iter().filter(|w| w.by.len() == 3 && v.what[w.by[1]] == Use::Pass) {
            alone[w.by[1]] = false;
        }
        for (note, _) in v.notes() {
            alone[note] = false;
        }
        for _ in 0..ROUNDS {
            let before = bill.total;
            let mut tries: Vec<(Option<usize>, Vec<bool>)> = vec![];
            for u in (0..v.len()).filter(|&u| alone[u]) {
                let only = |u: usize| (0..v.len()).map(|o| o == u).collect::<Vec<bool>>();
                tries.push((Some(u), only(u)));
                if u < v.real {
                    for all in &hanging[u] {
                        // What hangs from it moves by itself too, to balance it.
                        let mut rest = all.clone();
                        rest[u] = false;
                        tries.push((None, all.clone()));
                        tries.push((None, rest));
                    }
                }
            }
            tries.extend(self.ways.iter().filter(|w| w.by.len() > 3).map(|w| {
                let inner = &w.by[1..w.by.len() - 1];
                (None, (0..v.len()).map(|u| inner.contains(&u)).collect())
            }));
            tries.extend(groups.iter().map(|g| (None, g.clone())));
            for (one, goes) in tries {
                // What is in line with it is another after each move, so it is worked out here.
                let line = one.filter(|&u| u < v.real).map(|u| self.in_line(u, cross));
                for goes in [Some(goes), line].into_iter().flatten().filter(|g| g.contains(&true)) {
                    if rests.contains(&goes) {
                        continue;
                    }
                    let was = bill.total;
                    let moves = self.shifts(&goes, cross);
                    work += self.take_best(&moves, |by, u| goes[u].then_some(by), &mut bill, cross, &mut scratch);
                    if bill.total < was {
                        rests.clear();
                    } else {
                        rests.insert(goes);
                    }
                }
                if work > MOST_WORK {
                    return;
                }
            }
            for [left, right] in &halves {
                let moves: Vec<f64> = self.shifts(left, cross).into_iter().map(|s| -s).chain(self.shifts(right, cross)).collect();
                let one = |by: f64, u: usize| if left[u] { Some(-by) } else { right[u].then_some(by) };
                let was = bill.total;
                work += self.take_best(&moves, one, &mut bill, cross, &mut scratch);
                if bill.total < was {
                    rests.clear();
                }
            }
            if bill.total >= before {
                return;
            }
        }
    }
}
