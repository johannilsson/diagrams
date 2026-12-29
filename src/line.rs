//! `line`: the nodes as stops on one track, in the order they are listed, like a
//! metro line. Labels above the stops, notes below; each edge an arc above the
//! labels, so it never crosses a note.

use crate::geom::{Anchor, Picture, Rect, Role, Text};
use crate::model::{self, LineStyle, Marks, Tone};
use crate::shaft::{self, Shaft};
use crate::style::{ACTIVE_RADIUS, RING, STOP_RADIUS};
use crate::svg::{self, Svg};

/// Keep text and track ends in place independently of the painted ring.
const R: f64 = 13.0;
const MIN_COL: f64 = 130.0;
const COL_PAD: f64 = 36.0;
/// From the bottom of a stop's label to its circle.
const LABEL_DROP: f64 = 14.0;
/// From a stop's circle to the top of its note.
const NOTE_DROP: f64 = 12.0;
/// How far the track runs past its first and last stops' centres.
const LEAD: f64 = 30.0;
/// How much further it runs to a label at its end.
const LEAD_LABELLED: f64 = 10.0;
/// Around a label at an end of the track.
const END_ROOM: f64 = 6.0;
/// The arc's end nearest its stop's centre is this far from it, on its own side.
const FOOT: f64 = 10.0;
/// Between two arcs' ends on one side of a stop.
const FOOT_STEP: f64 = 17.0;
/// Between the ends of arcs at two stops, which lean toward each other.
const FEET_APART: f64 = 36.0;
/// The room an arrowhead has, along its arc and across it.
const HEAD: f64 = 14.0;
/// An arc runs straight this far from each foot, so its arrowhead is in line with it.
const LEG: f64 = HEAD + 1.0;
/// Between two arcs, one inside the other: their arrowheads fit side by side.
const ARC_CLEAR: f64 = HEAD + 1.0;
/// How far in from its foot an arc is level, at most, for each unit it rises.
const LEAN: f64 = 2.6;
/// How far in from its foot an arc is level, at least.
const MIN_LEAN: f64 = 24.0;
/// How much less an arc leans in at each try to clear the arcs under it.
const LEAN_LESS: f64 = 0.85;
/// The lowest arc's height above its feet.
const FIRST_RISE: f64 = 32.0;
/// Between two arcs' tops, where no label needs more.
const ARC_STEP: f64 = 30.0;
/// From an arc's top to the bottom of its label's box.
const LABEL_LIFT: f64 = 3.0;
/// Between the top of an arc's label and the arc above it.
const LABEL_GAP: f64 = 11.0;
/// Above the highest label.
const TOP_ROOM: f64 = 5.0;
/// From the top of the stops' labels to the arcs' feet.
const FOOT_LIFT: f64 = 4.0;
/// The least room between a label's box and each foot of its arc.
const LABEL_CLEAR: f64 = 4.0;

/// A line laid out from (0, 0).
pub struct Laid {
    pub w: f64,
    pub h: f64,
    track: Track,
    stops: Vec<Stop>,
    active: Option<usize>,
    arcs: Vec<Arc>,
    /// The label before the first stop.
    start: Option<Text>,
    /// The label after the last stop.
    end: Option<Text>,
}

/// The line the stops sit on, at height `y`.
struct Track {
    y: f64,
    /// From the left, each starting where the one before it ends, at a stop's centre.
    runs: Vec<Run>,
}

/// A part of the track in one tone, from `x0` to `x1`.
struct Run {
    x0: f64,
    x1: f64,
    tone: Tone,
}

struct Stop {
    /// The centre of its circle, on the track.
    cx: f64,
    tone: Tone,
    label: Text,
    note: Option<Text>,
}

/// Up from one stop's label, leaning toward the other stop, level over the middle,
/// and down to the other's label the same way.
#[derive(Clone)]
struct Arc {
    /// Where it leaves its first stop, and where it meets its second.
    from: f64,
    to: f64,
    /// The height of both feet, and of the level part.
    foot: f64,
    top: f64,
    /// How far in from each foot it is level.
    lean: f64,
    tone: Tone,
    style: LineStyle,
    label: Option<ArcLabel>,
}

/// One side of an arc: straight from its foot to `leg`, then a quadratic curve
/// with the control point `bend` to `level`.
struct Side {
    foot: (f64, f64),
    leg: (f64, f64),
    bend: (f64, f64),
    level: (f64, f64),
}

impl Arc {
    /// Its side at `from`, and its side at `to`.
    fn sides(&self) -> [Side; 2] {
        let inward = self.lean * (self.to - self.from).signum();
        [(self.from, inward), (self.to, -inward)].map(|(x, inward)| {
            let rise = self.foot - self.top;
            // On the line from the foot to `bend`, so the curve goes on from it smoothly.
            let part = LEG / rise.hypot(inward / 2.0);
            Side {
                foot: (x, self.foot),
                leg: (x + part * inward / 2.0, self.foot - part * rise),
                bend: (x + inward / 2.0, self.top),
                level: (x + inward, self.top),
            }
        })
    }

    /// Points along it, close enough that straight lines between them are the arc.
    fn points(&self) -> Vec<(f64, f64)> {
        const STEPS: i32 = 8;
        let [a, b] = self.sides().map(|s| {
            let curve = (0..=STEPS).map(move |k| {
                let t = f64::from(k) / f64::from(STEPS);
                let at = |p: f64, q: f64, r: f64| (1.0 - t).powi(2) * p + 2.0 * t * (1.0 - t) * q + t * t * r;
                (at(s.leg.0, s.bend.0, s.level.0), at(s.leg.1, s.bend.1, s.level.1))
            });
            std::iter::once(s.foot).chain(curve).collect::<Vec<_>>()
        });
        a.into_iter().chain(b.into_iter().rev()).collect()
    }

    /// Whether it keeps clear of `inner`, an arc under it, and of that one's label.
    fn clears(&self, inner: &Arc) -> bool {
        let points = self.points();
        let label = inner.label.as_ref().map(ArcLabel::rect);
        gap(&points, &inner.points(), ARC_CLEAR) >= ARC_CLEAR && !label.is_some_and(|r| points.windows(2).any(|s| crosses(&r, s[0], s[1])))
    }
}

/// How far `p` is from the line from `a` to `b`.
fn distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
    (a.0 + t * dx - p.0).hypot(a.1 + t * dy - p.1)
}

/// How near two lines, each through its points, come to each other: 0 where they cross,
/// and `far` where they are at least that far apart.
fn gap(a: &[(f64, f64)], b: &[(f64, f64)], far: f64) -> f64 {
    let side = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    // How far apart two ranges are, each between two numbers in any order.
    let apart = |a: f64, b: f64, c: f64, d: f64| (c.min(d) - a.max(b)).max(a.min(b) - c.max(d));
    let mut near = far;
    for s in a.windows(2) {
        for t in b.windows(2) {
            // Most are nowhere near each other, and this tells at little cost.
            if apart(s[0].0, s[1].0, t[0].0, t[1].0).max(apart(s[0].1, s[1].1, t[0].1, t[1].1)) >= near {
                continue;
            }
            if side(s[0], s[1], t[0]) * side(s[0], s[1], t[1]) < 0.0 && side(t[0], t[1], s[0]) * side(t[0], t[1], s[1]) < 0.0 {
                return 0.0;
            }
            let ends = [distance(s[0], t[0], t[1]), distance(s[1], t[0], t[1]), distance(t[0], s[0], s[1]), distance(t[1], s[0], s[1])];
            near = ends.into_iter().fold(near, f64::min);
        }
    }
    near
}

/// Whether the line from `a` to `b` has a part inside `r`.
fn crosses(r: &Rect, a: (f64, f64), b: (f64, f64)) -> bool {
    // The part of the line, from 0 to 1, that is between two parallel sides.
    let within = |a: f64, b: f64, lo: f64, hi: f64| {
        let d = b - a;
        if d == 0.0 {
            return if lo < a && a < hi { (0.0, 1.0) } else { (1.0, 0.0) };
        }
        let (s, t) = ((lo - a) / d, (hi - a) / d);
        (s.min(t).max(0.0), s.max(t).min(1.0))
    };
    let (x, y) = (within(a.0, b.0, r.x, r.x + r.w), within(a.1, b.1, r.y, r.y + r.h));
    x.0.max(y.0) < x.1.min(y.1)
}

/// An arc's label, centred on (`cx`, `cy`) in a box of the background.
#[derive(Clone)]
struct ArcLabel {
    cx: f64,
    cy: f64,
    text: String,
    tone: Tone,
}

impl ArcLabel {
    /// Its box, as `Svg::knockout_text` draws it.
    fn rect(&self) -> Rect {
        let (w, h) = svg::knockout_size(&self.text, self.tone);
        Rect { x: self.cx - w / 2.0, y: self.cy - h / 2.0, w, h }
    }
}

/// How far a link's two feet are from their stops' centres, each toward the other stop.
#[derive(Clone, Copy, Default)]
struct Feet {
    from: f64,
    to: f64,
}

/// How far the feet at one stop reach, to its left and to its right.
#[derive(Clone, Copy, Default)]
struct Reach {
    left: f64,
    right: f64,
}

/// What is past the first or the last stop, measured from its centre.
struct Past {
    /// How far the track runs.
    lead: f64,
    /// How far the picture does.
    room: f64,
}

/// The width of a stop's texts.
fn text_width(stop: &model::Stop) -> f64 {
    svg::block_width(&stop.label, Role::Stop).max(stop.note.as_deref().map_or(0.0, |t| svg::block_width(t, Role::Note)))
}

/// What is past `stop`, the first or the last, with `label` at that end of the track.
fn past(stop: &model::Stop, label: Option<&str>) -> Past {
    let half = text_width(stop) / 2.0;
    let Some(label) = label else {
        return Past { lead: LEAD, room: half.max(LEAD + R) };
    };
    let lead = LEAD + LEAD_LABELLED;
    // A label too tall to stand between the stop's label and its note stands past them.
    let tall = svg::block_height(label, Role::Stop) / 2.0 + END_ROOM > R + LABEL_DROP.min(NOTE_DROP);
    let lead = if tall { lead.max(half) } else { lead };
    Past { lead, room: half.max(lead + R + svg::block_width(label, Role::Stop) + END_ROOM) }
}

/// Each link's feet. Every end has a foot of its own, so no arrowhead sits on
/// another arc: on each side of a stop, the outermost arc's is nearest the centre.
/// `order` is the links from the innermost out.
fn feet(line: &model::Line, order: &[usize]) -> (Vec<Feet>, Vec<Reach>) {
    let mut feet = vec![Feet::default(); line.links.len()];
    let mut reach = vec![Reach::default(); line.stops.len()];
    let next = |reach: &mut f64| {
        *reach = if *reach == 0.0 { FOOT } else { *reach + FOOT_STEP };
        *reach
    };
    for &i in order.iter().rev() {
        let (a, b) = (line.links[i].from, line.links[i].to);
        feet[i] = if a < b {
            Feet { from: next(&mut reach[a].right), to: next(&mut reach[b].left) }
        } else {
            Feet { from: next(&mut reach[a].left), to: next(&mut reach[b].right) }
        };
    }
    (feet, reach)
}

/// The stops' centres, the first at `first`: a column each, and more between two
/// where the feet there or the label of an arc over them need it.
fn centres(line: &model::Line, first: f64, order: &[usize], feet: &[Feet], reach: &[Reach]) -> Vec<f64> {
    let cols: Vec<f64> = line.stops.iter().map(|n| (text_width(n) + COL_PAD).max(MIN_COL)).collect();
    let mut gaps: Vec<f64> = cols
        .windows(2)
        .zip(reach.windows(2))
        .map(|(col, reach)| {
            let (right, left) = (reach[0].right, reach[1].left);
            // Each foot is nearer its own stop than the other.
            f64::midpoint(col[0], col[1]).max(right + FEET_APART + left).max(2.0 * right.max(left) + FOOT)
        })
        .collect();
    for &i in order {
        let link = &line.links[i];
        let label = link.label.as_deref().map_or(0.0, |l| svg::knockout_size(l, link.tone).0 + 2.0 * LABEL_CLEAR);
        let need = feet[i].from + feet[i].to + label.max(2.0 * MIN_LEAN);
        let under = &mut gaps[link.from.min(link.to)..link.from.max(link.to)];
        let short = need - under.iter().sum::<f64>();
        if short > 0.0 {
            let each = short / under.len() as f64;
            for gap in under {
                *gap += each;
            }
        }
    }
    let mut cx = vec![first];
    for gap in gaps {
        cx.push(cx[cx.len() - 1] + gap);
    }
    cx
}

/// The track from `x0` to `x1`: up to each stop in that stop's tone, so that it shows
/// how far things have come, and after the last in the last one's.
fn runs(stops: &[Stop], x0: f64, x1: f64) -> Vec<Run> {
    let mut runs: Vec<Run> = vec![];
    for stop in stops {
        match runs.last_mut() {
            Some(run) if run.tone == stop.tone => run.x1 = stop.cx,
            last => {
                let from = last.map_or(x0, |run| run.x1);
                runs.push(Run { x0: from, x1: stop.cx, tone: stop.tone });
            }
        }
    }
    runs.last_mut().expect("`parse` refuses a line with no stops").x1 = x1;
    runs
}

pub fn layout(line: &model::Line) -> Laid {
    let first = line.stops.first().expect("`parse` refuses a line with no stops");
    let last = line.stops.last().expect("it has a first stop");
    // The arcs from the lowest up, nested by span: the widest outermost.
    let mut order: Vec<usize> = (0..line.links.len()).collect();
    order.sort_by_key(|&i| (line.links[i].from.abs_diff(line.links[i].to), i));
    let (feet, reach) = feet(line, &order);
    let (before, after) = (past(first, line.start.as_deref()), past(last, line.end.as_deref()));
    let cx = centres(line, before.room, &order, &feet, &reach);

    // Keep the next free height over each gap between stops. Both the arc and
    // its label fit between its feet, so disjoint spans can share a height.
    let label_box = |i: usize| line.links[i].label.as_deref().map(|l| svg::knockout_size(l, line.links[i].tone).1);
    let mut rise = vec![0.0; line.links.len()];
    let mut next = vec![FIRST_RISE; cx.len() - 1];
    let mut arc_room = 0.0;
    for &i in &order {
        let link = &line.links[i];
        let under = &mut next[link.from.min(link.to)..link.from.max(link.to)];
        rise[i] = under.iter().copied().fold(FIRST_RISE, f64::max);
        let step = label_box(i).map_or(ARC_STEP, |h| ARC_STEP.max(LABEL_LIFT + h + LABEL_GAP));
        under.fill(rise[i] + step);
        let above = label_box(i).map_or(FOOT_LIFT, |h| LABEL_LIFT + h + TOP_ROOM);
        arc_room = f64::max(arc_room, rise[i] + FOOT_LIFT + above);
    }
    let label_h = line.stops.iter().map(|n| svg::block_height(&n.label, Role::Stop)).fold(0.0, f64::max);
    let above_track = label_h + LABEL_DROP + R;
    // A label at an end of the track is centred on it, and may be the tallest thing here.
    let ends_h = [&line.start, &line.end].into_iter().flatten().map(|t| svg::block_height(t, Role::Stop)).fold(0.0, f64::max);
    let track = (arc_room + above_track).max(ends_h / 2.0);
    let label_top = track - above_track;

    let (x0, x1) = (cx[0] - before.lead, cx[cx.len() - 1] + after.lead);
    let at_end = |label: &Option<String>, x: f64, anchor: Anchor| {
        label.as_ref().map(|l| Text { x, y: track - svg::block_height(l, Role::Stop) / 2.0, content: l.clone(), role: Role::Stop, anchor })
    };
    let start = at_end(&line.start, x0 - R, Anchor::End);
    let end = at_end(&line.end, x1 + R, Anchor::Start);
    let stops: Vec<Stop> = line
        .stops
        .iter()
        .zip(&cx)
        .map(|(n, &cx)| {
            let lh = svg::block_height(&n.label, Role::Stop);
            let label = Text { x: cx, y: label_top + (label_h - lh), content: n.label.clone(), role: Role::Stop, anchor: Anchor::Middle };
            let note = n.note.as_ref().map(|note| Text {
                x: cx,
                y: track + R + NOTE_DROP,
                content: note.clone(),
                role: Role::Note,
                anchor: Anchor::Middle,
            });
            Stop { cx, tone: n.tone, label, note }
        })
        .collect();
    let mut arcs: Vec<Arc> = vec![];
    for (n, &i) in order.iter().enumerate() {
        let e = &line.links[i];
        let toward = if e.from < e.to { 1.0 } else { -1.0 };
        let (from, to) = (cx[e.from] + toward * feet[i].from, cx[e.to] - toward * feet[i].to);
        let foot = label_top - FOOT_LIFT;
        let top = foot - rise[i];
        let label = e.label.as_ref().zip(label_box(i)).map(|(l, h)| ArcLabel {
            cx: f64::midpoint(from, to),
            cy: top - h / 2.0 - LABEL_LIFT,
            text: l.clone(),
            tone: e.tone,
        });
        let lean = (LEAN * rise[i]).min((to - from).abs() / 2.0);
        let mut arc = Arc { from, to, foot, top, lean, tone: e.tone, style: e.style, label };
        // It leans in as far as it can over the arcs under it.
        let span = |i: usize| (line.links[i].from.min(line.links[i].to), line.links[i].from.max(line.links[i].to));
        let under = |&(j, _): &(&usize, &Arc)| span(i).0 <= span(*j).0 && span(*j).1 <= span(i).1;
        while arc.lean > MIN_LEAN && order[..n].iter().zip(&arcs).filter(under).any(|(_, inner)| !arc.clears(inner)) {
            arc.lean = (arc.lean * LEAN_LESS).max(MIN_LEAN);
        }
        arcs.push(arc);
    }
    let w = cx[cx.len() - 1] + after.room;
    let notes = stops.iter().filter_map(|s| s.note.as_ref()).chain(&start).chain(&end).map(Text::rect);
    let h = notes.map(|r| r.y + r.h).fold(track + R, f64::max);
    let runs = runs(&stops, x0, x1);
    Laid { w, h, track: Track { y: track, runs }, stops, active: line.active, arcs, start, end }
}

impl Picture for Laid {
    fn size(&self) -> (f64, f64) {
        (self.w, self.h)
    }

    fn draw(&self, s: &mut Svg, dx: f64, dy: f64) {
        let l = self;
        let y = l.track.y;
        for label in l.start.iter().chain(&l.end) {
            label.draw(s, dx, dy);
        }
        // Where two runs meet, the stop there covers their ends.
        for run in &l.track.runs {
            s.raw(&format!(
                r#"<path class="track t-{}" d="M{} {} L{} {}"/>"#,
                svg::tone_class(run.tone),
                svg::n(run.x0 + dx),
                svg::n(y + dy),
                svg::n(run.x1 + dx),
                svg::n(y + dy)
            ));
        }
        for (i, stop) in l.stops.iter().enumerate() {
            // A muted ring lets through what is under it, so the track stops short of it.
            if stop.tone == Tone::Muted {
                s.raw(&format!(
                    r#"<circle class="ko" cx="{}" cy="{}" r="{}"/>"#,
                    svg::n(stop.cx + dx),
                    svg::n(y + dy),
                    svg::n(STOP_RADIUS + RING / 2.0)
                ));
            }
            let tone = svg::tone_class(stop.tone);
            let (cx, cy) = (svg::n(stop.cx + dx), svg::n(y + dy));
            let circle = |class: &str, radius| format!(r#"<circle class="{class} t-{tone}" cx="{cx}" cy="{cy}" r="{}"/>"#, svg::n(radius));
            if l.active == Some(i) {
                s.raw(&circle("stop active", STOP_RADIUS));
                s.raw(&circle("dot", ACTIVE_RADIUS));
            } else {
                s.raw(&circle("stop", STOP_RADIUS));
            }
            stop.label.draw(s, dx, dy);
            if let Some(note) = &stop.note {
                note.draw(s, dx, dy);
            }
        }
        for arc in &l.arcs {
            let at = |(x, y): (f64, f64)| format!("{} {}", svg::n(x + dx), svg::n(y + dy));
            let [a, b] = arc.sides();
            let end = shaft::line_end(b.foot, b.leg);
            let path = format!(
                "M{} L{} Q{} {} L{} Q{} {} L{}",
                at(a.foot),
                at(a.leg),
                at(a.bend),
                at(a.level),
                at(b.level),
                at(b.bend),
                at(b.leg),
                at(end)
            );
            let length = shaft::apart(a.foot, a.leg)
                + shaft::quadratic_length(a.leg, a.bend, a.level)
                + shaft::apart(a.level, b.level)
                + shaft::quadratic_length(b.level, b.bend, b.leg)
                + shaft::apart(b.leg, end);
            s.arrow(&Shaft { d: path, length, joins: Marks::NONE }, arc.tone, arc.style, Marks::default());
        }
        // Over every arc: an arc whose span crosses a labelled one's must rise
        // through its top, and the label's box hides it there.
        for arc in &l.arcs {
            if let Some(ArcLabel { cx, cy, text, tone }) = &arc.label {
                s.knockout_text(cx + dx, cy + dy, text, *tone);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::geom::testing::{Rng, line};
    use crate::source::parse;

    fn random_line(seed: u64) -> String {
        let mut r = Rng::new(seed);
        let words = [
            "db",
            "a much longer stop name",
            "x",
            "two\nlines",
            "build",
            "the final stop of all",
            "one\ntwo\nthree",
            "one\ntwo\nthree\nfour\nfive",
        ];
        let tones = ["plain", "accent", "good", "bad", "muted", "warn"];
        let mut src = format!("line\ntitle: t\ntone: {}\n", r.pick(&tones));
        for end in ["start", "end"] {
            if r.below(2) == 0 {
                src += &line(0, &format!("{end}: {}", r.pick(&words)));
            }
        }
        let n = 1 + r.below(7);
        for v in 0..n {
            let tone = if r.below(2) == 0 { format!(" [{}]", r.pick(&tones)) } else { String::new() };
            src += &format!("n{v}{tone}\n{}", line(2, &format!("label: {}", r.pick(&words))));
            if r.below(2) == 0 {
                src += &line(2, &format!("note: {}", r.pick(&words)));
            }
        }
        // Now and then so many arcs that their feet need more room than the stops' texts do.
        let links = if r.below(4) == 0 { 4 * n + r.below(4 * n) } else { r.below(n + 3) };
        // Without the short ones, only the feet hold two neighbours apart.
        let nearest = 1 + r.below(2);
        for _ in 0..links {
            let (a, b) = (r.below(n), r.below(n));
            if a.abs_diff(b) >= nearest {
                let label = if r.below(2) == 0 { format!(": {}", r.pick(&words)) } else { String::new() };
                src += &line(0, &format!("n{a} -> n{b}{label}"));
            }
        }
        src
    }

    /// The room of the arrowhead at the end of the arc: its tip and its back's corners.
    fn head(a: &Arc) -> [(f64, f64); 3] {
        let [_, Side { foot, leg, .. }] = a.sides();
        let len = (leg.0 - foot.0).hypot(leg.1 - foot.1);
        let (ux, uy) = ((leg.0 - foot.0) / len, (leg.1 - foot.1) / len);
        let back = (foot.0 + ux * HEAD, foot.1 + uy * HEAD);
        let half = HEAD / 2.0;
        [foot, (back.0 - uy * half, back.1 + ux * half), (back.0 + uy * half, back.1 - ux * half)]
    }

    #[test]
    fn the_track_does_not_show_through_a_muted_stop() {
        let svg = parse("line\ntitle: t\na: A\nb [muted]: B\n").unwrap().render();
        let at = |what: &str| svg.find(what).unwrap_or_else(|| panic!("no {what}"));
        let (track, ground, stop) = (at("<path class=\"track"), at("<circle class=\"ko\""), at("<circle class=\"stop t-muted"));
        assert!(track < ground && ground < stop, "the ground is not between the track and the stop");
        assert_eq!(svg.matches("<circle class=\"ko\"").count(), 1, "only a muted stop needs one");
        let radius = svg[ground..].split_once(" r=\"").and_then(|(_, r)| r.split_once('"')).expect("the ground's radius").0;
        assert_eq!(radius, svg::n(STOP_RADIUS + RING / 2.0), "the ground reaches to the ring's outer edge");
    }

    #[test]
    fn a_gap_is_measured_up_to_how_far_matters() {
        let flat = [(0.0, 0.0), (50.0, 0.0), (100.0, 0.0)];
        assert_eq!(gap(&flat, &[(20.0, 10.0), (80.0, 10.0)], 15.0), 10.0, "beside it");
        assert_eq!(gap(&flat, &[(103.0, 4.0), (200.0, 4.0)], 15.0), 5.0, "past its end");
        assert_eq!(gap(&flat, &[(20.0, 10.0), (80.0, 10.0)], 5.0), 5.0, "farther than matters");
        assert_eq!(gap(&flat, &[(60.0, -30.0), (70.0, 30.0)], 15.0), 0.0, "across it");
    }

    #[test]
    fn an_arrowhead_has_the_room_every_other_layout_gives_it() {
        assert_eq!(svg::marker_size(model::Marker::Arrow), (HEAD, HEAD));
    }

    #[test]
    fn labels_are_drawn_over_every_arc() {
        let src = "line\ntitle: t\na: A\nb: B\nc: C\nd: D\na -> c: over\nb -> d: across\n";
        let mut s = Svg::new(crate::model::Look::Theme(crate::model::Theme::Auto), &crate::model::Palette::new());
        layout(&parse(src).unwrap().into_line()).draw(&mut s, 0.0, 0.0);
        let svg = s.finish(1.0, 1.0, "t", false);
        let (last_arc, first_label) = (svg.rfind("class=\"edge").unwrap(), svg.find("class=\"ko\"").unwrap());
        assert!(first_label > last_arc, "a label is drawn under an arc");
    }

    #[test]
    fn separate_returns_share_a_height_below_a_return_over_both() {
        let src = "line\ntitle: t\na: A\nb: B\nc: C\nd: D\nb ..> a: fix\nd ..> c: try\n  again\nd ..> a: reset\n";
        let l = layout(&parse(src).unwrap().into_line());
        let [left, right, outer] = &l.arcs[..] else { panic!("expected three returns") };
        assert_eq!(left.top, right.top);
        assert!(outer.top + LABEL_GAP <= right.label.as_ref().unwrap().rect().y + 0.01);
        assert!(outer.to < left.to && outer.from > right.from);
    }

    #[test]
    fn random_lines_keep_every_invariant() {
        let mut broken = vec![];
        for seed in 0..500 {
            let src = random_line(seed);
            let line = parse(&src).unwrap().into_line();
            let l = layout(&line);
            let mut fail = |what: String| broken.push(format!("seed {seed}: {what}"));
            // The picture, give or take rounding.
            let picture = Rect { x: -0.01, y: -0.01, w: l.w + 0.02, h: l.h + 0.02 };
            let Track { y: track, ref runs } = l.track;
            let (x0, x1) = (runs[0].x0, runs[runs.len() - 1].x1);
            let texts: Vec<Rect> = l.stops.iter().flat_map(|s| std::iter::once(&s.label).chain(&s.note)).map(Text::rect).collect();
            let labels: Vec<Rect> = l.arcs.iter().filter_map(|a| a.label.as_ref().map(ArcLabel::rect)).collect();
            // Each arc's span, in stops: the arcs are drawn from the narrowest span to the widest.
            let mut spans: Vec<(usize, usize)> = line.links.iter().map(|e| (e.from.min(e.to), e.from.max(e.to))).collect();
            spans.sort_by_key(|(a, b)| b - a);
            // Two spans cross when each holds one end of the other inside it: then one
            // arc's leg must rise through the other's top, and its label's box covers it.
            let cross = |(a, b): (usize, usize), (c, d): (usize, usize)| (a < c && c < b && b < d) || (c < a && a < d && d < b);
            let labelled: Vec<(usize, Rect)> =
                l.arcs.iter().enumerate().filter_map(|(i, a)| a.label.as_ref().map(|a| (i, a.rect()))).collect();
            for (i, a) in texts.iter().enumerate() {
                if texts[..i].iter().any(|b| a.intersects(b)) {
                    fail(format!("a stop's text overlaps another's: {a:?}"));
                }
            }
            for (i, a) in labels.iter().enumerate() {
                if labels[..i].iter().any(|b| a.intersects(b)) || texts.iter().any(|b| a.intersects(b)) {
                    fail(format!("an arc's label overlaps other text: {a:?}"));
                }
            }
            for (i, arc) in l.arcs.iter().enumerate() {
                let (lo, hi) = (arc.from.min(arc.to), arc.from.max(arc.to));
                let (a, b) = spans[i];
                if lo < l.stops[a].cx || hi > l.stops[b].cx || hi - lo < 2.0 * MIN_LEAN - 0.01 {
                    fail(format!("arc {i} from {lo} to {hi} is not between its stops"));
                }
                for [foot, leg] in arc.sides().map(|s| [s.foot, s.leg]) {
                    if (leg.0 - foot.0).hypot(leg.1 - foot.1) < HEAD {
                        fail(format!("arc {i} bends under its arrowhead"));
                    }
                }
                let nearest = |x: f64, own: usize| l.stops.iter().all(|s| (x - l.stops[own].cx).abs() <= (x - s.cx).abs());
                if !nearest(lo, a) || !nearest(hi, b) {
                    fail(format!("arc {i} from {lo} to {hi} ends nearer another stop than its own"));
                }
                // Only an earlier arc over a common gap can force this one higher.
                let mut expected = FIRST_RISE;
                for (other, &(c, d)) in l.arcs[..i].iter().zip(&spans) {
                    if a < d && c < b {
                        let top = other.label.as_ref().map_or(other.top, |label| label.rect().y);
                        expected = expected.max(other.foot - other.top + ARC_STEP).max(other.foot - top + LABEL_GAP);
                    }
                }
                if (arc.foot - arc.top - expected).abs() > 0.01 {
                    fail(format!("arc {i} should rise {expected}"));
                }
                // It leans in as far as it can: a little more, and it is too near one under it.
                let more = Arc { lean: arc.lean / LEAN_LESS, ..arc.clone() };
                let full = (LEAN * (arc.foot - arc.top)).min((hi - lo) / 2.0);
                let under = |j: &usize| a <= spans[*j].0 && spans[*j].1 <= b;
                if arc.lean < full - 0.01 && (0..i).filter(under).all(|j| more.clears(&l.arcs[j])) {
                    fail(format!("arc {i} leans in {} where {} is clear too", arc.lean, more.lean));
                }
                let [tip, left, right] = head(arc);
                if [left, right].iter().any(|c| c.1 > tip.1) {
                    fail(format!("arc {i}'s arrowhead reaches below its tip"));
                }
                for (j, other) in l.arcs.iter().enumerate().filter(|(j, _)| *j != i) {
                    let near = gap(&[left, tip, right, left], &other.points(), f64::MAX);
                    if near < 1.0 {
                        fail(format!("arc {i} {:?}'s arrowhead is {near} from arc {j} {:?}", spans[i], spans[j]));
                    }
                    if j < i
                        && !cross(spans[i], spans[j])
                        && spans[j].0 < spans[i].1
                        && spans[i].0 < spans[j].1
                        && gap(&arc.points(), &other.points(), ARC_CLEAR) < ARC_CLEAR - 0.01
                    {
                        fail(format!("arc {i} {:?} runs into arc {j} {:?}", spans[i], spans[j]));
                    }
                }
                if let Some(label) = &arc.label
                    && let r = label.rect()
                    && (r.x < lo + LABEL_CLEAR - 0.01 || r.x + r.w > hi - LABEL_CLEAR + 0.01)
                {
                    fail(format!("arc {i}'s label {r:?} is not between its feet {lo}..{hi}"));
                }
                let points = arc.points();
                for s in points.windows(2) {
                    if texts.iter().any(|r| crosses(r, s[0], s[1])) {
                        fail(format!("arc {i} runs through a stop's text at {:?}", s[0]));
                    }
                    // Its own label too: that sits above the arc's top.
                    if let Some((j, _)) = labelled.iter().find(|(j, r)| crosses(r, s[0], s[1]) && !cross(spans[i], spans[*j])) {
                        fail(format!("arc {i} {:?} runs under the label of arc {j} {:?} at {:?}", spans[i], spans[*j], s[0]));
                    }
                }
                if arc.top < 0.0 || arc.foot > track - R {
                    fail(format!("arc {i} leaves the room above the stops"));
                }
            }
            if runs.windows(2).any(|r| {
                (r[0].x1 - r[1].x0).abs() > 0.01 || r[0].tone == r[1].tone || l.stops.iter().all(|s| (s.cx - r[0].x1).abs() > 0.01)
            }) {
                fail("two parts of the track do not meet at a stop, or are one".to_string());
            }
            // Up to each stop, and after the last, the track is in the stop's tone.
            let tone_at = |x: f64| runs.iter().find(|r| r.x0 < x && x < r.x1).map(|r| r.tone);
            let ends = l.stops.iter().map(|s| (s.cx - R, s.tone)).chain(l.stops.last().map(|s| (s.cx + R, s.tone)));
            for (x, tone) in ends {
                if tone_at(x) != Some(tone) {
                    fail(format!("the track at {x} is {:?}, not its stop's {tone:?}", tone_at(x)));
                }
            }
            for s in &l.stops {
                if s.cx - R < x0 || s.cx + R > x1 {
                    fail(format!("the stop at {} is off the track {x0}..{x1}", s.cx));
                }
            }
            for label in l.start.iter().chain(&l.end) {
                let r = label.rect();
                let around = Rect {
                    x: r.x - END_ROOM + 0.01,
                    y: r.y - END_ROOM + 0.01,
                    w: r.w + 2.0 * END_ROOM - 0.02,
                    h: r.h + 2.0 * END_ROOM - 0.02,
                };
                if texts.iter().any(|t| around.intersects(t)) || (r.x < x1 && r.x + r.w > x0) {
                    fail(format!("the label {r:?} at an end of the track overlaps it or a stop's text"));
                }
                if (r.y + r.h / 2.0 - track).abs() > 0.01 {
                    fail(format!("the label {r:?} at an end of the track is not level with it"));
                }
            }
            let circles = l.stops.iter().map(|s| Rect { x: s.cx - R, y: track - R, w: 2.0 * R, h: 2.0 * R });
            for r in texts.iter().chain(&labels).copied().chain(circles).chain(l.start.iter().chain(&l.end).map(Text::rect)) {
                if !picture.contains(&r) {
                    fail(format!("{r:?} is outside the picture {picture:?}"));
                }
            }
        }
        assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
    }
}
