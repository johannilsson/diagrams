//! `line`: the nodes as stops on one track, in the order they are listed, like a
//! metro line. Labels above the stops, notes below; each edge an arc above the
//! labels, so it never crosses a note.

use crate::geom::{Anchor, Picture, Role, Text};
use crate::model::{self, LineStyle, Marks, Tone};
use crate::svg::{self, LABEL, NOTE, Svg};

const R: f64 = 13.0;
/// The width of a stop's ring, half of it outside `R`: the `.stop` style's stroke.
const RING: f64 = 7.0;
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
/// Outside a label at an end of the track.
const END_ROOM: f64 = 6.0;
/// The arc's end nearest its stop's centre is this far from it, on its own side.
const FOOT: f64 = 10.0;
/// Between two arcs' ends: an arrowhead is 14 wide.
const FOOT_STEP: f64 = 18.0;
/// An arc's leg runs straight at least this far, so its arrowhead, 14 long, is
/// in line with it.
const LEG: f64 = 18.0;
/// The radius of an arc's two corners.
const CORNER: f64 = 24.0;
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

/// Straight up from one stop's label, level over the stops between, and straight
/// down to the other's, with round corners.
struct Arc {
    /// Where it leaves its first stop, and where it meets its second.
    from: f64,
    to: f64,
    /// The height of both feet, and of the level part.
    foot: f64,
    top: f64,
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
    svg::block_width(&stop.label, LABEL, true).max(stop.note.as_deref().map_or(0.0, |t| svg::block_width(t, NOTE, false)))
}

/// What is past `stop`, the first or the last, with `label` at that end of the track.
fn past(stop: &model::Stop, label: Option<&str>) -> Past {
    let half = text_width(stop) / 2.0;
    let Some(label) = label else {
        return Past { lead: LEAD, room: half.max(LEAD + R) };
    };
    let lead = LEAD + LEAD_LABELLED;
    // A label too tall to stand between the stop's label and its note stands past them.
    let tall = svg::block_height(label, LABEL) / 2.0 > R + LABEL_DROP.min(NOTE_DROP);
    let lead = if tall { lead.max(half) } else { lead };
    Past { lead, room: half.max(lead + R + svg::block_width(label, LABEL, true) + END_ROOM) }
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
        .map(|(col, reach)| f64::midpoint(col[0], col[1]).max(reach[0].right + FOOT_STEP + reach[1].left))
        .collect();
    for &i in order {
        let link = &line.links[i];
        let label = link.label.as_deref().map_or(0.0, |l| svg::knockout_size(l).0 + 2.0 * LABEL_CLEAR);
        let need = feet[i].from + feet[i].to + label.max(2.0 * CORNER);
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

    // How high each arc rises above its feet: each has a row of its own, above the
    // one below it, and higher where that one's label needs it.
    let label_box = |i: usize| line.links[i].label.as_deref().map(|l| svg::knockout_size(l).1);
    let mut rise = vec![0.0; line.links.len()];
    let mut next = LEG + CORNER;
    let mut arc_room = 0.0;
    for &i in &order {
        rise[i] = next;
        next += label_box(i).map_or(ARC_STEP, |h| ARC_STEP.max(LABEL_LIFT + h + LABEL_GAP));
        let above = label_box(i).map_or(FOOT_LIFT, |h| LABEL_LIFT + h + TOP_ROOM);
        arc_room = f64::max(arc_room, rise[i] + FOOT_LIFT + above);
    }
    let label_h = line.stops.iter().map(|n| svg::block_height(&n.label, LABEL)).fold(0.0, f64::max);
    let above_track = label_h + LABEL_DROP + R;
    // A label at an end of the track is centred on it, and may be the tallest thing here.
    let ends_h = [&line.start, &line.end].into_iter().flatten().map(|t| svg::block_height(t, LABEL)).fold(0.0, f64::max);
    let track = (arc_room + above_track).max(ends_h / 2.0);
    let label_top = track - above_track;

    let (x0, x1) = (cx[0] - before.lead, cx[cx.len() - 1] + after.lead);
    let at_end = |label: &Option<String>, x: f64, anchor: Anchor| {
        label.as_ref().map(|l| Text { x, y: track - svg::block_height(l, LABEL) / 2.0, content: l.clone(), role: Role::Stop, anchor })
    };
    let start = at_end(&line.start, x0 - R, Anchor::End);
    let end = at_end(&line.end, x1 + R, Anchor::Start);
    let stops: Vec<Stop> = line
        .stops
        .iter()
        .zip(&cx)
        .map(|(n, &cx)| {
            let lh = svg::block_height(&n.label, LABEL);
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
    let arcs = line
        .links
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let toward = if e.from < e.to { 1.0 } else { -1.0 };
            let (from, to) = (cx[e.from] + toward * feet[i].from, cx[e.to] - toward * feet[i].to);
            let foot = label_top - FOOT_LIFT;
            let top = foot - rise[i];
            let label = e.label.as_ref().zip(label_box(i)).map(|(l, h)| ArcLabel {
                cx: f64::midpoint(from, to),
                cy: top - h / 2.0 - LABEL_LIFT,
                text: l.clone(),
            });
            Arc { from, to, foot, top, tone: e.tone, style: e.style, label }
        })
        .collect();
    let w = cx[cx.len() - 1] + after.room;
    let notes = stops.iter().filter_map(|s| s.note.as_ref()).chain(&start).chain(&end).map(Text::rect);
    let h = notes.map(|r| r.y + r.h).fold(track + R, f64::max);
    let runs = runs(&stops, x0, x1);
    Laid { w, h, track: Track { y: track, runs }, stops, arcs, start, end }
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
        for stop in &l.stops {
            // A muted ring lets through what is under it, so the track stops short of it.
            if stop.tone == Tone::Muted {
                s.raw(&format!(
                    r#"<circle class="ko" cx="{}" cy="{}" r="{}"/>"#,
                    svg::n(stop.cx + dx),
                    svg::n(y + dy),
                    svg::n(R + RING / 2.0)
                ));
            }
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
            let toward = if arc.from < arc.to { CORNER } else { -CORNER };
            // Clockwise when it runs to the right.
            let sweep = i32::from(arc.from < arc.to);
            let (x, y) = (|x: f64| svg::n(x + dx), |y: f64| svg::n(y + dy));
            let (foot, top, turn, r) = (y(arc.foot), y(arc.top), y(arc.top + CORNER), svg::n(CORNER));
            let (from, to, after, before) = (x(arc.from), x(arc.to), x(arc.from + toward), x(arc.to - toward));
            let path = format!(
                "M{from} {foot} L{from} {turn} A{r} {r} 0 0 {sweep} {after} {top} L{before} {top} A{r} {r} 0 0 {sweep} {to} {turn} L{to} {foot}"
            );
            s.arrow(&path, arc.tone, arc.style, Marks::default());
        }
        // Over every arc: an arc whose span crosses a labelled one's must rise
        // through its top, and the label's box hides it there.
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
    use crate::geom::testing::{Rng, line};
    use crate::source::parse;

    fn random_line(seed: u64) -> String {
        let mut r = Rng::new(seed);
        let words = ["db", "a much longer stop name", "x", "two\nlines", "build", "the final stop of all", "one\ntwo\nthree\nfour\nfive"];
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
        for _ in 0..links {
            let (a, b) = (r.below(n), r.below(n));
            if a != b {
                let label = if r.below(2) == 0 { format!(": {}", r.pick(&words)) } else { String::new() };
                src += &line(0, &format!("n{a} -> n{b}{label}"));
            }
        }
        src
    }

    fn knockout(a: &ArcLabel) -> Rect {
        let (w, h) = svg::knockout_size(&a.text);
        Rect { x: a.cx - w / 2.0, y: a.cy - h / 2.0, w, h }
    }

    /// Points along the arc, corners and all.
    fn points(a: &Arc) -> Vec<(f64, f64)> {
        let toward = (a.to - a.from).signum();
        let leg = |x: f64| (0..=20).map(move |k| (x, a.foot + (a.top + CORNER - a.foot) * f64::from(k) / 20.0));
        let corner = |x: f64, toward: f64| {
            (0..=10).map(move |k| {
                let (sin, cos) = (f64::from(k) / 10.0 * std::f64::consts::FRAC_PI_2).sin_cos();
                (x + toward * CORNER * (1.0 - cos), a.top + CORNER * (1.0 - sin))
            })
        };
        let (l, r) = (a.from + toward * CORNER, a.to - toward * CORNER);
        let level = (0..=40).map(|k| (l + (r - l) * f64::from(k) / 40.0, a.top));
        leg(a.from).chain(corner(a.from, toward)).chain(level).chain(corner(a.to, -toward)).chain(leg(a.to)).collect()
    }

    fn inside(r: &Rect, (x, y): (f64, f64)) -> bool {
        x > r.x + 0.5 && x < r.x + r.w - 0.5 && y > r.y + 0.5 && y < r.y + r.h - 0.5
    }

    #[test]
    fn the_track_does_not_show_through_a_muted_stop() {
        let svg = parse("line\ntitle: t\na: A\nb [muted]: B\n").unwrap().render();
        let at = |what: &str| svg.find(what).unwrap_or_else(|| panic!("no {what}"));
        let (track, ground, stop) = (at("<path class=\"track"), at("<circle class=\"ko\""), at("<circle class=\"stop t-muted"));
        assert!(track < ground && ground < stop, "the ground is not between the track and the stop");
        let style = svg.split_once(".stop{").and_then(|(_, rest)| rest.split_once('}')).expect("a style for stops").0;
        assert!(style.contains(&format!("stroke-width:{RING}")), "the ring is not as wide as its ground takes it to be: {style}");
        assert_eq!(svg.matches("<circle class=\"ko\"").count(), 1, "only a muted stop needs one");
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
            let labels: Vec<Rect> = l.arcs.iter().filter_map(|a| a.label.as_ref().map(knockout)).collect();
            // Each arc's span, in stops.
            let spans: Vec<(usize, usize)> = line.links.iter().map(|e| (e.from.min(e.to), e.from.max(e.to))).collect();
            // Two spans cross when each holds one end of the other inside it: then one
            // arc's leg must rise through the other's top, and its label's box covers it.
            let cross = |(a, b): (usize, usize), (c, d): (usize, usize)| (a < c && c < b && b < d) || (c < a && a < d && d < b);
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
                let (lo, hi) = (arc.from.min(arc.to), arc.from.max(arc.to));
                let (a, b) = spans[i];
                if lo < l.stops[a].cx || hi > l.stops[b].cx || hi - lo < 2.0 * CORNER - 0.01 {
                    fail(format!("arc {i} from {lo} to {hi} is not between its stops"));
                }
                // The arrowhead is 14 long.
                if arc.foot - (arc.top + CORNER) < 14.0 {
                    fail(format!("arc {i} bends under its arrowhead"));
                }
                if let Some(label) = &arc.label
                    && let r = knockout(label)
                    && (r.x < lo + LABEL_CLEAR - 0.01 || r.x + r.w > hi - LABEL_CLEAR + 0.01)
                {
                    fail(format!("arc {i}'s label {r:?} is not between its feet {lo}..{hi}"));
                }
                for p in points(arc) {
                    if texts.iter().any(|r| inside(r, p)) {
                        fail(format!("arc {i} runs through a stop's text at {p:?}"));
                    }
                    // Its own label too: that sits above the arc's top.
                    if let Some((j, _)) = labelled.iter().find(|(j, r)| inside(r, p) && !cross(spans[i], spans[*j])) {
                        fail(format!("arc {i} {:?} runs under the label of arc {j} {:?} at {p:?}", spans[i], spans[*j]));
                    }
                    if p.1 < 0.0 || p.1 > track - R {
                        fail(format!("arc {i} leaves the room above the stops at {p:?}"));
                    }
                }
            }
            // Each end has a foot of its own, with room for an arrowhead, 14 wide.
            let mut feet: Vec<f64> = l.arcs.iter().flat_map(|a| [a.from, a.to]).collect();
            feet.sort_by(f64::total_cmp);
            if let Some(f) = feet.windows(2).find(|f| f[1] - f[0] < 16.0) {
                fail(format!("two arcs' ends touch: {f:?}"));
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
                if texts.iter().any(|t| r.intersects(t)) || (r.x < x1 && r.x + r.w > x0) {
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
