//! An edge's line as it is drawn. A layout runs an edge to its arrowhead's tip; the line
//! itself stops inside the head, where its square end cannot blunt the tip, and its
//! dashes are placed so that one of them runs into the head.

use crate::model::{Marker, Marks};
use crate::svg::{HEAD_PAST, HEAD_UNDER};
use std::f64::consts::FRAC_PI_2;

/// A cubic curve: start, two control points, end.
pub type Curve = [(f64, f64); 4];

/// A line to draw, up to where it stops inside its arrowheads.
#[derive(Debug)]
pub struct Shaft {
    /// Its path data.
    pub d: String,
    pub length: f64,
}

/// Points nearer each other than this are one point: they give no direction.
const NEAR: f64 = 0.01;

/// How far apart two points are: the length of the line between them.
pub fn apart(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The point `by` from `tip` toward `from`, which is another point.
fn back(tip: (f64, f64), from: (f64, f64), by: f64) -> (f64, f64) {
    let part = by / apart(tip, from);
    (tip.0 + (from.0 - tip.0) * part, tip.1 + (from.1 - tip.1) * part)
}

/// Where a line that comes straight from `from` stops for an arrowhead whose tip is at
/// `tip`: the two are further apart than that.
pub fn line_end(tip: (f64, f64), from: (f64, f64)) -> (f64, f64) {
    back(tip, from, HEAD_PAST)
}

/// Stops the curves short of where they end, their tip: `by` behind it, in the direction
/// they come in there. That direction stays as it is, however short the last curves are
/// and wherever their control points; curves shorter than that in all become a line
/// under the head, which still points the same way.
pub fn cut_short(curves: &mut Vec<Curve>, by: f64) {
    let tip = curves[curves.len() - 1][3];
    // A control point on the tip says nothing of the direction; the one before it does.
    let Some(from) = curves.iter().rev().flat_map(|c| [c[2], c[1], c[0]]).find(|p| apart(*p, tip) > NEAR) else { return };
    let end = back(tip, from, by);
    while curves.len() > 1 && apart(curves[curves.len() - 1][0], tip) <= by + NEAR {
        curves.pop();
    }
    let n = curves.len() - 1;
    let [start, a, b, old] = curves[n];
    if apart(start, tip) <= by + NEAR {
        let under = back(tip, from, 2.0 * by);
        curves[n] = [under, under, end, end];
        return;
    }
    // How far a point is from the line the head is on.
    let off = |p: (f64, f64)| ((p.0 - tip.0) * (from.1 - tip.1) - (p.1 - tip.1) * (from.0 - tip.0)).abs() / apart(from, tip);
    if [start, a, b, old].iter().all(|p| off(*p) < NEAR) && apart(start, old) > NEAR {
        // Straight: the same line, shorter.
        let part = apart(start, end) / apart(start, old);
        let along = |p: (f64, f64)| (start.0 + (p.0 - start.0) * part, start.1 + (p.1 - start.1) * part);
        // All by one sum: two points that were one still are, once they are rounded.
        curves[n] = [start, along(a), along(b), along(old)];
    } else {
        // The last control point at least `by` off, so that rounding does not turn the end.
        curves[n] = [start, a, back(tip, from, by + apart(b, old).max(by)), end];
    }
}

/// As `cut_short`, at the other end: the curves start `by` past where they started.
pub fn cut_start(curves: &mut Vec<Curve>, by: f64) {
    turn(curves);
    cut_short(curves, by);
    turn(curves);
}

/// Turns the curves the other way round.
pub fn turn(curves: &mut [Curve]) {
    curves.reverse();
    for c in curves {
        c.reverse();
    }
}

/// Where a curve is at `t`, from 0 to 1.
pub fn on_curve(c: &Curve, t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let f = |i: usize| if i == 0 { |p: (f64, f64)| p.0 } else { |p: (f64, f64)| p.1 };
    let at = |k: usize| u * u * u * f(k)(c[0]) + 3.0 * u * u * t * f(k)(c[1]) + 3.0 * u * t * t * f(k)(c[2]) + t * t * t * f(k)(c[3]);
    (at(0), at(1))
}

/// How long a curve is, to well within a dash.
pub fn curve_length(c: &Curve) -> f64 {
    const STEPS: i32 = 32;
    let at = |k: i32| on_curve(c, f64::from(k) / f64::from(STEPS));
    (0..STEPS).map(|k| apart(at(k), at(k + 1))).sum()
}

/// The length of a quadratic curve with the control point `bend`.
pub fn quadratic_length(start: (f64, f64), bend: (f64, f64), end: (f64, f64)) -> f64 {
    let toward = |p: (f64, f64)| (p.0 + (bend.0 - p.0) * 2.0 / 3.0, p.1 + (bend.1 - p.1) * 2.0 / 3.0);
    curve_length(&[start, toward(start), toward(end), end])
}

/// The length of a corner rounded with a quarter circle.
pub fn corner_length(radius: f64) -> f64 {
    radius * FRAC_PI_2
}

/// How a dashed line's dashes run: `dash` drawn and `gap` not, over and over, the first
/// time `offset` into that where the line starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dashes {
    pub dash: f64,
    pub gap: f64,
    pub offset: f64,
}

const DASH: f64 = 6.0;
const GAP: f64 = 5.0;
/// How far the dash next to an arrowhead reaches into it past the notch, so that no seam shows.
const INTO: f64 = 1.0;
/// From the line's end to that dash: all of this is under the head.
const UNDER: f64 = HEAD_UNDER - INTO;

impl Dashes {
    /// The dashes of a line of this length, one of them ending inside each arrowhead: a gap
    /// there would cut the head off its line. With a head at one end the dashes move
    /// along; with one at both, the gaps are also a little wider or narrower. Dashes at an end
    /// with no arrowhead fall as they may.
    pub fn new(length: f64, marks: Marks) -> Dashes {
        let arrow = |m: Option<Marker>| m == Some(Marker::Arrow);
        // Where the first dash starts, and the gap.
        let (first, gap) = match (arrow(marks.tail), arrow(marks.head)) {
            (false, false) => (0.0, GAP),
            (true, false) => (UNDER, GAP),
            (false, true) => (length - UNDER - DASH, GAP),
            (true, true) => {
                let shown = length - 2.0 * UNDER;
                let count = ((shown + GAP) / (DASH + GAP)).round().max(2.0);
                (UNDER, ((shown - count * DASH) / (count - 1.0)).max(0.0))
            }
        };
        // As it is written, to a tenth: a whole round of dash and gap is none.
        let offset = ((-first).rem_euclid(DASH + gap) * 10.0).round() / 10.0;
        Dashes { dash: DASH, gap, offset: if offset < DASH + gap { offset } else { 0.0 } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The direction a renderer turns a marker at the end to: along the last control points that differ.
    fn direction(curves: &[Curve]) -> (f64, f64) {
        let c = curves[curves.len() - 1];
        let from = [c[2], c[1], c[0]].into_iter().find(|p| apart(*p, c[3]) > 0.0).expect("a direction");
        let d = apart(from, c[3]);
        ((c[3].0 - from.0) / d, (c[3].1 - from.1) / d)
    }

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        apart(a, b) < 0.001
    }

    #[test]
    fn a_line_stops_behind_its_tip_and_still_points_at_it() {
        let straight = |a, b| [a, a, b, b];
        let diagonal = (0.6, 0.8);
        let cases: [(&str, Vec<Curve>, (f64, f64)); 10] = [
            ("control points on the ends", vec![straight((0.0, 0.0), (50.0, 0.0))], (1.0, 0.0)),
            ("a third of the way each", vec![[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)]], (1.0, 0.0)),
            ("right to left", vec![straight((50.0, 7.0), (0.0, 7.0))], (-1.0, 0.0)),
            ("diagonal", vec![straight((0.0, 0.0), (30.0, 40.0))], diagonal),
            ("a last piece shorter than the cut", vec![straight((0.0, 0.0), (30.0, 40.0)), straight((30.0, 40.0), (31.2, 41.6))], diagonal),
            ("a last piece of no length", vec![straight((0.0, 0.0), (30.0, 40.0)), straight((30.0, 40.0), (30.0, 40.0))], diagonal),
            ("shorter than the cut in all", vec![straight((0.0, 0.0), (0.6, 0.8))], diagonal),
            ("curved to the end", vec![[(0.0, 0.0), (20.0, 0.0), (27.0, 36.0), (30.0, 40.0)]], diagonal),
            ("curved, the last control point on the tip", vec![[(0.0, 10.0), (6.0, 8.0), (30.0, 40.0), (30.0, 40.0)]], diagonal),
            ("curved, the last control point all but on the tip", vec![[(0.0, 0.0), (20.0, 0.0), (29.97, 39.96), (30.0, 40.0)]], diagonal),
        ];
        for (what, curves, along) in cases {
            let tip = curves[curves.len() - 1][3];
            let mut cut = curves.clone();
            cut_short(&mut cut, HEAD_PAST);
            assert!(close(direction(&cut), along), "{what}: it points {:?}", direction(&cut));
            let end = cut[cut.len() - 1][3];
            assert!(close((end.0 + along.0 * HEAD_PAST, end.1 + along.1 * HEAD_PAST), tip), "{what}: the head's tip is off {tip:?}");
            // As it is written, to a tenth, it still points that way.
            let tenth = |p: (f64, f64)| ((p.0 * 10.0).round() / 10.0, (p.1 * 10.0).round() / 10.0);
            let written: Vec<Curve> = cut.iter().map(|c| c.map(tenth)).collect();
            assert!(apart(direction(&written), along) < 0.04, "{what}: rounded, it points {:?}", direction(&written));
            assert!(cut.windows(2).all(|w| w[0][3] == w[1][0]), "{what}: it has a hole: {cut:?}");
            // And at the start, the same way round.
            let mut turned = curves.clone();
            turn(&mut turned);
            cut_start(&mut turned, HEAD_PAST);
            turn(&mut turned);
            assert_eq!(turned, cut, "{what}");
        }
    }

    #[test]
    fn curves_with_no_direction_stay_as_they_are() {
        let dot = vec![[(3.0, 3.0); 4]];
        let mut cut = dot.clone();
        cut_short(&mut cut, HEAD_PAST);
        assert_eq!(cut, dot);
    }

    #[test]
    fn lengths_are_those_of_the_shapes() {
        assert!((curve_length(&[(0.0, 0.0), (0.0, 0.0), (30.0, 40.0), (30.0, 40.0)]) - 50.0).abs() < 0.001);
        // A quarter circle, as a cubic curve comes near it.
        let quarter = [(0.0, 0.0), (55.23, 0.0), (100.0, 44.77), (100.0, 100.0)];
        assert!((curve_length(&quarter) - corner_length(100.0)).abs() < 0.1);
        assert!((quadratic_length((0.0, 0.0), (50.0, 0.0), (100.0, 0.0)) - 100.0).abs() < 0.001);
    }

    /// Whether the line is drawn at `at` along it.
    fn drawn(d: Dashes, at: f64) -> bool {
        (at + d.offset).rem_euclid(d.dash + d.gap) < d.dash
    }

    #[test]
    fn a_dash_runs_into_every_arrowhead() {
        let marks = |tail: bool, head: bool| Marks { head: head.then_some(Marker::Arrow), tail: tail.then_some(Marker::Arrow) };
        // A tenth at a time, so in every phase the dashes can end in, from the shortest line there
        // is: a message's between two lifelines, and between two boxes one with a head at both ends.
        for length in (240..6000).map(|l| f64::from(l) / 10.0) {
            for (tail, head) in [(false, true), (true, false), (true, true)] {
                if tail && head && length < 50.0 {
                    continue;
                }
                let d = Dashes::new(length, marks(tail, head));
                assert!((3.5..=7.0).contains(&d.gap), "{length}: a gap of {}", d.gap);
                let written = Dashes { gap: (d.gap * 1000.0).round() / 1000.0, ..d };
                // Under the notch, and 2 out from it: enough of a dash to see that it joins.
                for out in [0.0, 1.0, 2.0] {
                    assert!(!head || drawn(written, length - HEAD_UNDER - out), "{length}: a gap {out} before the head: {d:?}");
                    assert!(!tail || drawn(written, HEAD_UNDER + out), "{length}: a gap {out} after the tail's head: {d:?}");
                }
            }
        }
        // Lengths a hair off a whole round, either way, have no offset rather than all but a round.
        for length in [122.0 - 1e-9, 122.0, 122.0 + 1e-9] {
            assert_eq!(Dashes::new(length, marks(false, true)).offset, 0.0, "{length}");
        }
        assert_eq!(Dashes::new(100.0, marks(false, false)), Dashes { dash: DASH, gap: GAP, offset: 0.0 });
    }
}
