//! `line`: the nodes as stops on one track, in the order they are listed, like a
//! metro line. Labels above the stops, notes below; each edge an arc above the
//! labels, so it never crosses a note.

use crate::geom::{Anchor, Picture, Role, Text};
use crate::model::{self, LineStyle, Marks, Tone};
use crate::svg::{self, LABEL, NOTE, Svg};

const R: f64 = 13.0;
const MIN_COL: f64 = 130.0;
const COL_PAD: f64 = 36.0;
const ARC_STEP: f64 = 30.0;
const LEAD: f64 = 30.0;
/// An arc's ends sit this far inside its stops' centres.
const FOOT: f64 = 10.0;
/// From an arc's highest point to the bottom of its label's box.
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
    tone: Tone,
    stops: Vec<Stop>,
    arcs: Vec<Arc>,
    /// The label after the last stop.
    end: Option<Text>,
}

/// The line the stops sit on: from `x0` to `x1`, at height `y`.
struct Track {
    x0: f64,
    x1: f64,
    y: f64,
}

struct Stop {
    /// The centre of its circle, on the track.
    cx: f64,
    tone: Tone,
    label: Text,
    note: Option<Text>,
}

struct Arc {
    /// One cubic curve: start, two control points, end.
    curve: [(f64, f64); 4],
    tone: Tone,
    style: LineStyle,
    label: Option<ArcLabel>,
}

/// An arc's label, centred on (`cx`, `cy`) in a box of the background.
struct ArcLabel {
    cx: f64,
    cy: f64,
    text: String,
}

pub fn layout(line: &model::Line) -> Laid {
    let stops = &line.stops;
    let cols: Vec<f64> = stops
        .iter()
        .map(|n| {
            let w = svg::block_width(&n.label, LABEL, true).max(n.note.as_deref().map_or(0.0, |t| svg::block_width(t, NOTE, false)));
            (w + COL_PAD).max(MIN_COL)
        })
        .collect();
    // Arcs, nested by span: the widest outermost. Each needs a row of its own.
    let mut order: Vec<(usize, usize, usize)> = line.links.iter().enumerate().map(|(i, e)| (e.from, e.to, i)).collect();
    order.sort_by_key(|(a, b, i)| (a.abs_diff(*b), *i));
    // The box each arc's label sits in, as `Svg::knockout_text` draws it.
    let boxes: Vec<Option<(f64, f64)>> = order.iter().map(|&(_, _, i)| line.links[i].label.as_deref().map(svg::knockout_size)).collect();

    // Each label fits between its arc's feet: where it does not, the gaps
    // between the stops the arc spans widen, evenly, until it does.
    let centres = |extra: &[f64]| -> Vec<f64> {
        // Each stop's column starts where the last one ended, after its extra room.
        cols.iter()
            .zip(extra)
            .scan(0.0, |x, (w, e)| {
                *x += e;
                let c = *x + w / 2.0;
                *x += w;
                Some(c)
            })
            .collect()
    };
    let mut extra = vec![0.0; stops.len()];
    let mut cx = centres(&extra);
    for (&(a, b, _), bx) in order.iter().zip(&boxes) {
        let Some((w, _)) = bx else { continue };
        let (lo, hi) = (a.min(b), a.max(b));
        let short = w + 2.0 * (FOOT + LABEL_CLEAR) - (cx[hi] - cx[lo]);
        if short > 0.0 {
            for e in &mut extra[lo + 1..=hi] {
                *e += short / (hi - lo) as f64;
            }
            cx = centres(&extra);
        }
    }

    // How high each arc rises above its feet: a row above the one below it, and
    // more where that one's label needs it.
    let below = std::iter::once(None).chain(boxes.iter().copied());
    let rise: Vec<f64> = below
        .take(boxes.len())
        .scan(0.0, |rise, bx| {
            *rise += bx.map_or(ARC_STEP, |(_, h)| ARC_STEP.max(LABEL_LIFT + h + LABEL_GAP));
            Some(*rise)
        })
        .collect();
    let tallest = boxes.iter().flatten().map(|b| b.1).reduce(f64::max);
    let arc_room = rise.last().map_or(0.0, |r| r + FOOT_LIFT + tallest.map_or(FOOT_LIFT, |h| LABEL_LIFT + h + TOP_ROOM));
    let label_h = stops.iter().map(|n| svg::block_height(&n.label, LABEL)).fold(0.0, f64::max);
    let label_top = arc_room;
    let track = label_top + label_h + 14.0 + R;

    let x0 = cx[0] - cols[0] / 2.0 + 4.0;
    // The track runs a little further when a label follows it.
    let x1 = cx[cx.len() - 1] + LEAD + if line.end.is_some() { 10.0 } else { 0.0 };
    let end = line.end.as_ref().map(|end| Text {
        x: x1 + R,
        y: track - LABEL * 0.6,
        content: end.clone(),
        role: Role::Stop,
        anchor: Anchor::Start,
    });
    let stops: Vec<Stop> = stops
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let lh = svg::block_height(&n.label, LABEL);
            let label =
                Text { x: cx[i], y: label_top + (label_h - lh), content: n.label.clone(), role: Role::Stop, anchor: Anchor::Middle };
            let note = n.note.as_ref().map(|note| Text {
                x: cx[i],
                y: track + R + 12.0,
                content: note.clone(),
                role: Role::Note,
                anchor: Anchor::Middle,
            });
            Stop { cx: cx[i], tone: n.tone, label, note }
        })
        .collect();
    // Arcs: up from the top of one stop's label, over, and down to the other's.
    let arcs = order
        .iter()
        .zip(&rise)
        .zip(&boxes)
        .map(|((&(a, b, i), rise), bx)| {
            let e = &line.links[i];
            // The narrowest lowest, so no arc crosses another's ends.
            let (xa, xb) = (cx[a] + if a < b { FOOT } else { -FOOT }, cx[b] + if a < b { -FOOT } else { FOOT });
            let foot = label_top - FOOT_LIFT;
            // A cubic's apex is three quarters of the way to its control points.
            let top = foot - rise / 0.75;
            // Just above the curve's highest point, clear of the arc itself.
            let apex = foot - rise;
            let label = e.label.as_ref().zip(*bx).map(|(l, (_, h))| ArcLabel {
                cx: f64::midpoint(xa, xb),
                cy: apex - h / 2.0 - LABEL_LIFT,
                text: l.clone(),
            });
            Arc { curve: [(xa, foot), (xa, top), (xb, top), (xb, foot)], tone: e.tone, style: e.style, label }
        })
        .collect();
    // The picture holds the track, the end label and every stop's text, however wide.
    let texts: Vec<_> = stops.iter().flat_map(|s| std::iter::once(&s.label).chain(&s.note)).chain(&end).map(Text::rect).collect();
    let right = end.as_ref().map_or(x1 + R, |e| e.rect().x + e.rect().w + 6.0);
    let w = texts.iter().map(|r| r.x + r.w).fold(right, f64::max);
    let h = texts.iter().map(|r| r.y + r.h).fold(track + R, f64::max);
    Laid { w, h, track: Track { x0, x1, y: track }, tone: line.tone, stops, arcs, end }
}

impl Picture for Laid {
    fn size(&self) -> (f64, f64) {
        (self.w, self.h)
    }

    fn draw(&self, s: &mut Svg, dx: f64, dy: f64) {
        let l = self;
        let Track { x0, x1, y } = l.track;
        if let Some(end) = &l.end {
            end.draw(s, dx, dy);
        }
        s.raw(&format!(
            r#"<path class="track t-{}" d="M{} {} L{} {}"/>"#,
            svg::tone_class(l.tone),
            svg::n(x0 + dx),
            svg::n(y + dy),
            svg::n(x1 + dx),
            svg::n(y + dy)
        ));
        for stop in &l.stops {
            s.raw(&format!(
                r#"<circle class="stop t-{}" cx="{}" cy="{}" r="{}"/>"#,
                svg::tone_class(stop.tone),
                svg::n(stop.cx + dx),
                svg::n(y + dy),
                svg::n(R)
            ));
            stop.label.draw(s, dx, dy);
            if let Some(note) = &stop.note {
                note.draw(s, dx, dy);
            }
        }
        for arc in &l.arcs {
            let p = arc.curve.map(|(x, y)| (svg::n(x + dx), svg::n(y + dy)));
            let path = format!("M{} {} C{} {} {} {} {} {}", p[0].0, p[0].1, p[1].0, p[1].1, p[2].0, p[2].1, p[3].0, p[3].1);
            s.arrow(&path, arc.tone, arc.style, Marks::default());
        }
        // Over every arc: an arc whose span crosses a labelled one's must rise
        // through its middle, and the label's box hides it there.
        for arc in &l.arcs {
            if let Some(ArcLabel { cx, cy, text }) = &arc.label {
                s.knockout_text(cx + dx, cy + dy, text, arc.tone);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::geom::testing::Rng;
    use crate::source::parse;

    fn random_line(seed: u64) -> String {
        let mut r = Rng::new(seed);
        let words = ["db", "a much longer stop name", "x", "two\\nlines", "build", "the final stop of all"];
        let tones = ["plain", "accent", "good", "bad", "muted", "warn"];
        let mut src = format!("kind = \"line\"\ntitle = \"t\"\ntone = \"{}\"\n", r.pick(&tones));
        if r.below(2) == 0 {
            src += &format!("end = \"{}\"\n", r.pick(&words));
        }
        let n = 1 + r.below(7);
        for v in 0..n {
            src += &format!("[[node]]\nid = \"n{v}\"\nlabel = \"{}\"\n", r.pick(&words));
            if r.below(2) == 0 {
                src += &format!("note = \"{}\"\n", r.pick(&words));
            }
        }
        for _ in 0..r.below(n + 3) {
            let (a, b) = (r.below(n), r.below(n));
            if a != b {
                src += &format!("[[edge]]\nfrom = \"n{a}\"\nto = \"n{b}\"\n");
                if r.below(2) == 0 {
                    src += &format!("label = \"{}\"\n", r.pick(&words));
                }
            }
        }
        src
    }

    fn knockout(a: &ArcLabel) -> Rect {
        let (w, h) = svg::knockout_size(&a.text);
        Rect { x: a.cx - w / 2.0, y: a.cy - h / 2.0, w, h }
    }

    fn on_curve(c: &[(f64, f64); 4], t: f64) -> (f64, f64) {
        let u = 1.0 - t;
        let at =
            |p: fn((f64, f64)) -> f64| u * u * u * p(c[0]) + 3.0 * u * u * t * p(c[1]) + 3.0 * u * t * t * p(c[2]) + t * t * t * p(c[3]);
        (at(|p| p.0), at(|p| p.1))
    }

    fn inside(r: &Rect, (x, y): (f64, f64)) -> bool {
        x > r.x + 0.5 && x < r.x + r.w - 0.5 && y > r.y + 0.5 && y < r.y + r.h - 0.5
    }

    #[test]
    fn labels_are_drawn_over_every_arc() {
        let src = "kind = \"line\"\ntitle = \"t\"\nedges = [\"a -> c: over\", \"b -> d: across\"]\n[nodes]\na = \"A\"\nb = \"B\"\nc = \"C\"\nd = \"D\"\n";
        let mut s = Svg::new();
        layout(&parse(src).unwrap().into_line()).draw(&mut s, 0.0, 0.0);
        let svg = s.finish(1.0, 1.0, "t", crate::model::Theme::Auto, false);
        let (last_arc, first_label) = (svg.rfind("class=\"edge").unwrap(), svg.find("class=\"ko\"").unwrap());
        assert!(first_label > last_arc, "a label is drawn under an arc");
    }

    #[test]
    fn random_lines_keep_every_invariant() {
        let mut broken = vec![];
        for seed in 0..500 {
            let src = random_line(seed);
            let l = layout(&parse(&src).unwrap().into_line());
            let mut fail = |what: String| broken.push(format!("seed {seed}: {what}"));
            // The picture, give or take rounding.
            let picture = Rect { x: -0.01, y: -0.01, w: l.w + 0.02, h: l.h + 0.02 };
            let Track { x0, x1, y: track } = l.track;
            let texts: Vec<Rect> = l.stops.iter().flat_map(|s| std::iter::once(&s.label).chain(&s.note)).map(Text::rect).collect();
            let labels: Vec<Rect> = l.arcs.iter().filter_map(|a| a.label.as_ref().map(knockout)).collect();
            // Each arc's span, in stops: from the stop nearest one foot to the stop nearest the other.
            let stop_at =
                |x: f64| l.stops.iter().enumerate().min_by(|a, b| (a.1.cx - x).abs().total_cmp(&(b.1.cx - x).abs())).map_or(0, |(i, _)| i);
            let span = |a: &Arc| {
                let (p, q) = (stop_at(a.curve[0].0), stop_at(a.curve[3].0));
                (p.min(q), p.max(q))
            };
            // Two spans cross when each holds one end of the other inside it: then one
            // arc's leg must rise through the other's middle, and its label's box covers it.
            let cross = |(a, b): (usize, usize), (c, d): (usize, usize)| (a < c && c < b && b < d) || (c < a && a < d && d < b);
            // One holds the other and they share a stop: both rise from it, the outer
            // leaning in over the inner one's span as it climbs.
            let share = |(a, b): (usize, usize), (c, d): (usize, usize)| a == c || b == d;
            let labelled: Vec<(usize, Rect)> =
                l.arcs.iter().enumerate().filter_map(|(i, a)| a.label.as_ref().map(|a| (i, knockout(a)))).collect();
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
                let (lo, hi) = (arc.curve[0].0.min(arc.curve[3].0), arc.curve[0].0.max(arc.curve[3].0));
                if let Some(label) = &arc.label
                    && let r = knockout(label)
                    && (r.x < lo + LABEL_CLEAR - 0.01 || r.x + r.w > hi - LABEL_CLEAR + 0.01)
                {
                    fail(format!("arc {i}'s label {r:?} is not between its feet {lo}..{hi}"));
                }
                for k in 0..=40 {
                    let p = on_curve(&arc.curve, f64::from(k) / 40.0);
                    if texts.iter().any(|r| inside(r, p)) {
                        fail(format!("arc {i} runs through a stop's text at {p:?}"));
                    }
                    // Its own label too: that sits above the arc's highest point.
                    if let Some((j, _)) = labelled
                        .iter()
                        .find(|(j, r)| inside(r, p) && !cross(span(arc), span(&l.arcs[*j])) && !share(span(arc), span(&l.arcs[*j])))
                    {
                        fail(format!("arc {i} {:?} runs under the label of arc {j} {:?} at {p:?}", span(arc), span(&l.arcs[*j])));
                    }
                    if p.1 < 0.0 || p.1 > track - R {
                        fail(format!("arc {i} leaves the room above the stops at {p:?}"));
                    }
                }
            }
            for s in &l.stops {
                if s.cx - R < x0 - 4.0 || s.cx + R > x1 {
                    fail(format!("the stop at {} is off the track {x0}..{x1}", s.cx));
                }
            }
            if let Some(end) = &l.end {
                let r = end.rect();
                if texts.iter().any(|t| r.intersects(t)) || l.stops.iter().any(|s| r.x < s.cx + R) {
                    fail(format!("the end label overlaps a stop: {r:?}"));
                }
            }
            let circles = l.stops.iter().map(|s| Rect { x: s.cx - R, y: track - R, w: 2.0 * R, h: 2.0 * R });
            for r in texts.iter().chain(&labels).copied().chain(circles).chain(l.end.as_ref().map(Text::rect)) {
                if !picture.contains(&r) {
                    fail(format!("{r:?} is outside the picture {picture:?}"));
                }
            }
        }
        assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
    }
}
