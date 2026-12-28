//! Tightens a picture with groups along the arrows. The layers are as far apart as all in them
//! needs, so what is beside a group would stretch it. Once all is laid out, each row of a group
//! moves back along the arrows by itself, as far as what is before it lets it. Nothing moves
//! across the arrows, and what is before something else in line with it stays so. So nothing new
//! meets or crosses. `Parts::or_tighter` decides whether that is better than how it was.

use super::{Axes, GAP_CROSS, GAP_MAIN, GROUP_PAD, LEVEL, LaidEdge, LaidGroup, LaidNote, Nest, label_rect, source_of, title_height};
use crate::geom::{Rect, Text};
use crate::model::{Graph, Marker, Routing, Shape};
use crate::shaft::Curve;
use crate::sheet::Sheet;
use std::collections::BTreeMap;

/// The room around the turn of an edge, and between two of them.
const TURN_ROOM: f64 = 20.0;
const LANE_ROOM: f64 = 8.0;
/// Around the text of an edge, for its line to be seen before and after it.
const TEXT_ROOM: f64 = 24.0;
/// A straight stretch between two turns no longer than this keeps its length.
const SHORT: f64 = 14.0;
/// How near two things pass each other across the arrows and still count as in line.
const NEAR: f64 = GAP_CROSS / 2.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Node,
    Text,
    /// The part of an edge that is not straight along the arrows.
    Turn,
    /// The same of a curved one, by the edge's place in the graph.
    Curve(usize),
    /// The first border of a group, with its title, or the last one.
    Border(usize),
}

/// What stays in line across the arrows where it is so.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    /// The nodes right in a group, or in none.
    Nodes(Option<usize>),
    /// The texts of the edges in one.
    Texts(Option<usize>),
    /// The texts of the edges out of a decision.
    Answers(usize),
}

/// Something that keeps its size, and the row it moves with.
struct Piece {
    kind: Kind,
    row: usize,
    lead: f64,
    tail: f64,
    lo: f64,
    hi: f64,
}

/// `after` moves back no further than `before` does, and `slack` more.
struct Limit {
    before: usize,
    after: usize,
    slack: f64,
}

/// Which piece is in which row: each points to another of its row, or to itself.
struct Rows(Vec<usize>);

impl Rows {
    fn add(&mut self) -> usize {
        self.0.push(self.0.len());
        self.0.len() - 1
    }
    fn of(&self, mut row: usize) -> usize {
        while self.0[row] != row {
            row = self.0[row];
        }
        row
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// A stretch of an edge's curves: either all straight along the arrows, or none of them.
struct Stretch {
    from: usize,
    to: usize,
    /// The row it moves with, for one that is not straight.
    row: Option<usize>,
}

/// A place on a stretch, and the row it moves with.
struct Anchor {
    at: f64,
    row: usize,
}

/// The rows an end of an edge, or of a straight stretch of it, moves with.
type Ends = [usize; 2];

pub(super) fn tighten(g: &Graph, rects: &mut [Rect], edges: &mut [LaidEdge], notes: &mut [LaidNote], groups: &mut [LaidGroup], axes: Axes) {
    if groups.is_empty() {
        return;
    }
    let nest = Nest::new(g);
    let index: BTreeMap<&str, usize> = g.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    let ends: Vec<Ends> = g.edges.iter().map(|e| [&e.from, &e.to].map(|id| index[id.as_str()])).collect();
    let mut rows = Rows(vec![]);
    let mut pieces: Vec<Piece> = vec![];
    let piece = |kind: Kind, row: usize, r: &Rect| {
        let (lo, hi) = axes.across(r);
        Piece { kind, row, lead: axes.lead(r), tail: axes.tail(r), lo, hi }
    };

    // The nodes in one layer of a group stay in line, and so do the texts in one; but the answers
    // to a decision only with each other, for they are read beside it.
    let mut in_line: Vec<(Line, f64, usize)> = vec![];
    let mut row_at = |rows: &mut Rows, line: Line, mid: f64| {
        if let Some((.., row)) = in_line.iter().find(|(l, m, _)| *l == line && (m - mid).abs() < LEVEL) {
            return *row;
        }
        let row = rows.add();
        in_line.push((line, mid, row));
        row
    };
    let node_rows: Vec<usize> = rects.iter().enumerate().map(|(u, r)| row_at(&mut rows, Line::Nodes(nest.node[u]), axes.mid(r))).collect();
    pieces.extend(rects.iter().zip(&node_rows).map(|(r, &row)| piece(Kind::Node, row, r)));
    pieces.extend(notes.iter().zip(&g.notes).map(|(n, on)| piece(Kind::Node, node_rows[on.on], &n.sheet.rect)));

    let mut borders: Vec<Ends> = vec![];
    for (gr, l) in groups.iter().enumerate() {
        let (lead, tail) = (rows.add(), rows.add());
        borders.push([lead, tail]);
        let (lo, hi) = axes.across(&l.rect);
        pieces.push(piece(Kind::Border(gr), lead, &axes.rect(axes.lead(&l.rect), lo, (0.0, hi - lo))));
        pieces.push(piece(Kind::Border(gr), lead, &l.title_patch()));
        pieces.push(piece(Kind::Border(gr), tail, &axes.rect(axes.tail(&l.rect), lo, (0.0, hi - lo))));
    }

    let mut stretches: Vec<Vec<Stretch>> = vec![];
    let mut label_rows: Vec<Option<usize>> = vec![];
    // What goes with something after it, not before: a group's start, and an answer that leads back.
    let mut late: Vec<usize> = borders.iter().map(|b| b[0]).collect();
    let mut points: Vec<((f64, f64), usize)> = vec![];
    let curved = g.routing != Some(Routing::Orthogonal);
    for (i, ((e, ge), &[from, to])) in edges.iter().zip(&g.edges).zip(&ends).enumerate() {
        let mut own: Vec<Stretch> = vec![];
        for (k, c) in e.curves.iter().enumerate() {
            let straight = c.iter().all(|&p| (axes.cross_of(p) - axes.cross_of(c[0])).abs() < LEVEL);
            match own.last_mut() {
                Some(s) if s.row.is_none() == straight => s.to = k,
                _ => own.push(Stretch { from: k, to: k, row: (!straight).then(|| rows.add()) }),
            }
        }
        for s in &own {
            let Some(row) = s.row else { continue };
            let all = e.curves[s.from..=s.to].iter().flatten();
            let (mut lead, mut tail, mut lo, mut hi) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for &p in all {
                (lead, tail) = (lead.min(axes.main_of(p)), tail.max(axes.main_of(p)));
                (lo, hi) = (lo.min(axes.cross_of(p)), hi.max(axes.cross_of(p)));
            }
            pieces.push(Piece { kind: if curved { Kind::Curve(i) } else { Kind::Turn }, row, lead, tail, lo, hi });
            points.extend([(e.curves[s.from][0], row), (e.curves[s.to][3], row)]);
        }
        stretches.push(own);
        let row = e.label.as_ref().map(|(x, y, text)| {
            let r = label_rect(*x, *y, text, e.tone);
            let source = index[source_of(ge)];
            let line = match g.nodes[source].face.shape {
                Shape::Diamond => Line::Answers(source),
                _ => Line::Texts(nest.common(nest.node[from], nest.node[to])),
            };
            let row = row_at(&mut rows, line, axes.mid(&r));
            if matches!(line, Line::Answers(_)) && axes.mid(&r) < axes.mid(&rects[source]) {
                late.push(row);
            }
            pieces.push(piece(Kind::Text, row, &r));
            row
        });
        label_rows.push(row);
    }
    // Two edges turn into one arrowhead at one point.
    let same = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() < LEVEL && (p.1 - q.1).abs() < LEVEL;
    for (i, (p, a)) in points.iter().enumerate() {
        for (q, b) in &points[..i] {
            if same(*p, *q) {
                rows.join(*a, *b);
            }
        }
    }
    // The ends of each edge go with the node, or where it joins another edge with that place on it.
    let mut holds: Vec<Ends> = vec![];
    let mut end_rows: Vec<Vec<usize>> = vec![];
    for ((e, own), &[from, to]) in edges.iter().zip(&stretches).zip(&ends) {
        let (start, end) = (e.curves[0][0], e.curves[e.curves.len() - 1][3]);
        let mut hold = |p: (f64, f64), node: usize, joins: Option<Marker>| {
            if joins.is_none() {
                return node_rows[node];
            }
            if let Some((_, row)) = points.iter().find(|(q, _)| same(p, *q)) {
                return *row;
            }
            let row = rows.add();
            pieces.push(piece(Kind::Turn, row, &Rect { x: p.0, y: p.1, w: 0.0, h: 0.0 }));
            points.push((p, row));
            row
        };
        let held = [hold(start, from, e.joins.tail), hold(end, to, e.joins.head)];
        for (s, row) in [(own.first(), held[0]), (own.last(), held[1])] {
            if let Some(turn) = s.and_then(|s| s.row) {
                rows.join(turn, row);
            }
        }
        let text_rows = e.end_labels.iter().map(Text::rect).map(|r| {
            let far = |p: (f64, f64)| (p.0 - r.x - r.w / 2.0).hypot(p.1 - r.y - r.h / 2.0);
            let row = node_rows[if far(start) < far(end) { from } else { to }];
            pieces.push(piece(Kind::Text, row, &r));
            row
        });
        end_rows.push(text_rows.collect());
        holds.push(held);
    }

    // Along a straight stretch, all that holds a place on it, in order: its ends, and where others join it.
    let anchors: Vec<Vec<Vec<Anchor>>> = edges
        .iter()
        .zip(&stretches)
        .zip(holds.iter().zip(&label_rows))
        .map(|((e, own), (held, label))| {
            let label = e.label.as_ref().zip(*label).map(|((x, y, _), row)| ((*x, *y), row));
            let row = |k: Option<usize>, end: usize| k.and_then(|k| own.get(k)).and_then(|s| s.row).unwrap_or(end);
            own.iter()
                .enumerate()
                .map(|(k, s)| {
                    let (a, b) = (e.curves[s.from][0], e.curves[s.to][3]);
                    if let Some(row) = s.row {
                        return vec![Anchor { at: axes.main_of(a), row }];
                    }
                    let (lo, hi) = (axes.main_of(a).min(axes.main_of(b)) + LEVEL, axes.main_of(a).max(axes.main_of(b)) - LEVEL);
                    let on =
                        |p: (f64, f64)| (axes.cross_of(p) - axes.cross_of(a)).abs() < LEVEL && lo < axes.main_of(p) && axes.main_of(p) < hi;
                    let mut all = vec![
                        Anchor { at: axes.main_of(a), row: row(k.checked_sub(1), held[0]) },
                        Anchor { at: axes.main_of(b), row: row(Some(k + 1), held[1]) },
                    ];
                    all.extend(points.iter().chain(&label).filter(|(p, _)| on(*p)).map(|&(p, row)| Anchor { at: axes.main_of(p), row }));
                    all.sort_by(|a, b| a.at.total_cmp(&b.at));
                    all
                })
                .collect()
        })
        .collect();

    // A short stretch between two turns is part of them; one at a box can grow.
    let at_box = |row: usize| node_rows.contains(&row);
    for pair in anchors.iter().flatten().flat_map(|all| all.windows(2)) {
        if pair[1].at - pair[0].at < SHORT && !pair.iter().any(|a| at_box(a.row)) {
            rows.join(pair[0].row, pair[1].row);
        }
    }
    let mut limits: Vec<Limit> = vec![];
    // A curve out of a group past its last border crosses that, wherever the border is.
    let leaves = |a: &Piece, b: &Piece| match (a.kind, b.kind) {
        (Kind::Curve(e), Kind::Border(gr)) | (Kind::Border(gr), Kind::Curve(e)) => {
            let last = if matches!(a.kind, Kind::Border(_)) { a.row } else { b.row };
            let [from, to] = ends[e].map(|u| nest.holds(gr, nest.node[u]));
            last == borders[gr][1] && from != to
        }
        _ => false,
    };
    let in_line = |a: &Piece, b: &Piece| a.lo < b.hi + NEAR + LEVEL && b.lo < a.hi + NEAR + LEVEL;
    for (i, a) in pieces.iter().enumerate() {
        for b in &pieces[i + 1..] {
            if rows.of(a.row) == rows.of(b.row) || !in_line(a, b) || leaves(a, b) {
                continue;
            }
            let (a, b) = if a.lead + a.tail <= b.lead + b.tail { (a, b) } else { (b, a) };
            // An edge that turns right beside a border runs no further along it than it did.
            let kinds = [a.kind, b.kind];
            let grazes = kinds.iter().any(|k| matches!(k, Kind::Turn | Kind::Curve(_)))
                && kinds.iter().any(|k| matches!(k, Kind::Border(_)))
                && (a.lo > b.hi - LEVEL || b.lo > a.hi - LEVEL);
            if a.tail > b.lead + LEVEL || grazes {
                // Neither is before the other: they stay as they are.
                rows.join(a.row, b.row);
            }
        }
    }
    for (i, a) in pieces.iter().enumerate() {
        for b in &pieces[i + 1..] {
            let (before, after) = (rows.of(a.row), rows.of(b.row));
            if before == after || !in_line(a, b) {
                continue;
            }
            let (a, b) = if a.lead + a.tail <= b.lead + b.tail { (a, b) } else { (b, a) };
            let gap = b.lead - a.tail;
            limits.push(Limit { before: rows.of(a.row), after: rows.of(b.row), slack: (gap - least(a.kind, b.kind)).max(0.0) });
        }
    }
    // Some of each straight stretch stays, so that an arrowhead has a line behind it.
    for pair in anchors.iter().flatten().flat_map(|all| all.windows(2)) {
        let slack = (pair[1].at - pair[0].at - TURN_ROOM).max(0.0);
        limits.push(Limit { before: rows.of(pair[0].row), after: rows.of(pair[1].row), slack });
    }
    // A border keeps its distance to the nearest of what it holds, and a title its width.
    for (gr, l) in groups.iter().enumerate() {
        let [lead, tail] = borders[gr].map(|row| rows.of(row));
        let of = |row: usize| rows.of(row);
        let inside: Vec<usize> = (0..rects.len()).filter(|&u| nest.holds(gr, nest.node[u])).collect();
        let (start, end) = (axes.lead(&l.rect), axes.tail(&l.rect));
        let first = inside.iter().map(|&u| axes.lead(&rects[u]) - start).fold(f64::MAX, f64::min);
        let last = inside.iter().map(|&u| end - axes.tail(&rects[u])).fold(f64::MAX, f64::min);
        for &u in &inside {
            limits.push(Limit { before: lead, after: of(node_rows[u]), slack: axes.lead(&rects[u]) - start - first });
            limits.push(Limit { before: of(node_rows[u]), after: tail, slack: end - axes.tail(&rects[u]) - last });
        }
        // One in it stays clear of its title.
        for (inner, r) in groups.iter().enumerate().filter(|&(inner, _)| nest.outer[inner] == Some(gr) && axes.down()) {
            let slack = axes.lead(&r.rect) - start - title_height(&l.title) - GROUP_PAD;
            limits.push(Limit { before: lead, after: of(borders[inner][0]), slack: slack.max(0.0) });
        }
        let title = l.title_patch();
        limits.push(Limit { before: lead, after: tail, slack: (end - axes.tail(&title) - l.side).max(0.0) });
    }

    let back = solved(rows.0.len(), &limits, &pieces, &rows, &late);
    let by = |row: usize| -back[rows.of(row)];
    let moved = |r: &Rect, by: f64| {
        let (x, y) = axes.pt(axes.main_of((r.x, r.y)) + by, axes.cross_of((r.x, r.y)));
        Rect { x, y, ..*r }
    };
    for (((e, own), (anchors, label)), texts) in edges.iter_mut().zip(&stretches).zip(anchors.iter().zip(&label_rows)).zip(&end_rows) {
        for (text, &row) in e.end_labels.iter_mut().zip(texts) {
            (text.x, text.y) = axes.pt(axes.main_of((text.x, text.y)) + by(row), axes.cross_of((text.x, text.y)));
        }
        if let (Some((x, y, _)), Some(row)) = (&mut e.label, label) {
            (*x, *y) = axes.pt(axes.main_of((*x, *y)) + by(*row), axes.cross_of((*x, *y)));
        }
        for (s, anchors) in own.iter().zip(anchors) {
            let to = |m: f64| {
                let next = anchors.iter().position(|a| a.at > m).unwrap_or(anchors.len());
                let (a, b) = (&anchors[next.max(1) - 1], &anchors[next.min(anchors.len() - 1)]);
                // What is right at a place on it keeps its distance to that: only the rest is stretched.
                let kept = (TURN_ROOM / 2.0).min((b.at - a.at) / 2.0);
                let rest = b.at - a.at - 2.0 * kept;
                let along = if rest < LEVEL { f64::from(m > a.at + kept) } else { ((m - a.at - kept) / rest).clamp(0.0, 1.0) };
                m + by(a.row) + (by(b.row) - by(a.row)) * along
            };
            for c in &mut e.curves[s.from..=s.to] {
                let new: Curve = c.map(|p| axes.pt(to(axes.main_of(p)), axes.cross_of(p)));
                *c = new;
            }
        }
    }
    for (n, on) in notes.iter_mut().zip(&g.notes) {
        let d = by(node_rows[on.on]);
        n.tie = n.tie.map(|p| axes.pt(axes.main_of(p) + d, axes.cross_of(p)));
        n.sheet = Sheet::new(&on.text, on.tone, moved(&n.sheet.rect, d));
    }
    for (r, &row) in rects.iter_mut().zip(&node_rows) {
        *r = moved(r, by(row));
    }
    for (l, [lead, tail]) in groups.iter_mut().zip(&borders) {
        let (lo, hi) = axes.across(&l.rect);
        let (start, end) = (axes.lead(&l.rect) + by(*lead), axes.tail(&l.rect) + by(*tail));
        l.rect = axes.rect(start, lo, (end - start, hi - lo));
    }
}

/// How near two things in line may come along the arrows.
fn least(a: Kind, b: Kind) -> f64 {
    let turns = [a, b].map(|k| matches!(k, Kind::Turn | Kind::Curve(_)));
    match (a, b) {
        (Kind::Node, Kind::Node) => GAP_MAIN,
        _ if turns == [true, true] => LANE_ROOM,
        (Kind::Text, Kind::Turn | Kind::Curve(_) | Kind::Border(_)) | (Kind::Turn | Kind::Curve(_) | Kind::Border(_), Kind::Text) => {
            TEXT_ROOM
        }
        (Kind::Border(_), Kind::Border(_)) => TURN_ROOM,
        _ if turns != [false, false] => TURN_ROOM,
        _ => GAP_MAIN / 2.0,
    }
}

/// How far each row goes back: as far as the limits let it, but the `late` ones no
/// further from what is after them than they were.
fn solved(count: usize, limits: &[Limit], pieces: &[Piece], rows: &Rows, late: &[usize]) -> Vec<f64> {
    let top = pieces.iter().map(|p| p.lead).fold(f64::MAX, f64::min);
    let mut back = vec![f64::MAX; count];
    for p in pieces {
        let row = rows.of(p.row);
        back[row] = back[row].min(p.lead - top);
    }
    loop {
        let mut still = true;
        for l in limits {
            let most = back[l.before] + l.slack;
            if most < back[l.after] - 1e-6 {
                back[l.after] = most;
                still = false;
            }
        }
        if still {
            break;
        }
    }
    // Out from the last, so that what holds a group moves after it.
    for _ in 0..count {
        let mut still = true;
        for row in late.iter().map(|&row| rows.of(row)) {
            let least =
                limits.iter().filter(|l| l.before == row && l.after != row).map(|l| back[l.after] - l.slack).fold(f64::MIN, f64::max);
            if least > f64::MIN && least < back[row] - 1e-6 {
                back[row] = least;
                still = false;
            }
        }
        if still {
            break;
        }
    }
    back
}
