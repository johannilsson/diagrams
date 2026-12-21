//! `line`: the nodes as stops on one track, in the order they are listed, like a
//! metro line. Labels above the stops, notes below; each edge an arc above the
//! labels, so it never crosses a note.

use crate::geom::{Anchor, Text};
use crate::model::{Diagram, LineStyle, Tone};
use crate::svg::{self, Svg, LABEL, NOTE};

const R: f64 = 13.0;
const MIN_COL: f64 = 130.0;
const COL_PAD: f64 = 36.0;
const ARC_STEP: f64 = 30.0;
const LEAD: f64 = 30.0;

/// A line laid out from (0, 0).
pub struct Laid {
    pub w: f64,
    pub h: f64,
    /// From `x0` to `x1`, at height `y`.
    track: (f64, f64, f64),
    tone: Tone,
    stops: Vec<Stop>,
    arcs: Vec<Arc>,
    /// The label after the last stop.
    end: Option<Text>,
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
    /// The centre of its label, which sits in a box of the background.
    label: Option<(f64, f64, String)>,
}

pub fn layout(d: &Diagram) -> Laid {
    let stops = &d.graph.nodes;
    let cols: Vec<f64> = stops.iter().map(|n| {
        let w = svg::block_width(n.label(), LABEL, true).max(n.note.as_deref().map_or(0.0, |t| svg::block_width(t, NOTE, false)));
        (w + COL_PAD).max(MIN_COL)
    }).collect();
    let mut cx = vec![];
    let mut x = 0.0;
    for w in &cols {
        cx.push(x + w / 2.0);
        x += w;
    }
    // Every id was checked to be a stop's.
    let pos = |id: &str| stops.iter().position(|n| n.id == id).unwrap_or_default();

    // Arcs, nested by span: the widest outermost. Each needs a row of its own.
    let mut order: Vec<(usize, usize, usize)> = d.graph.edges.iter().enumerate().map(|(i, e)| (pos(&e.from), pos(&e.to), i)).collect();
    order.sort_by_key(|(a, b, i)| (a.abs_diff(*b), *i));
    let has_label = d.graph.edges.iter().any(|e| e.label.is_some());
    let arc_room = if order.is_empty() { 0.0 } else { order.len() as f64 * ARC_STEP + if has_label { NOTE + 16.0 } else { 8.0 } };
    let label_h = stops.iter().map(|n| svg::block_height(n.label(), LABEL)).fold(0.0, f64::max);
    let label_top = arc_room;
    let track = label_top + label_h + 14.0 + R;

    let x0 = cx[0] - cols[0] / 2.0 + 4.0;
    let mut x1 = cx[cx.len() - 1] + LEAD;
    let end = d.end.as_ref().map(|end| {
        x1 += 10.0;
        Text { x: x1 + R, y: track - LABEL * 0.6, text: end.clone(), size: LABEL, bold: true, anchor: Anchor::Start }
    });
    let mut bottom: f64 = track + R;
    let stops = stops.iter().enumerate().map(|(i, n)| {
        let lh = svg::block_height(n.label(), LABEL);
        let label = Text { x: cx[i], y: label_top + (label_h - lh), text: n.label().to_string(), size: LABEL, bold: true, anchor: Anchor::Middle };
        let note = n.note.as_ref().map(|note| {
            let top = track + R + 12.0;
            bottom = bottom.max(top + svg::block_height(note, NOTE));
            Text { x: cx[i], y: top, text: note.clone(), size: NOTE, bold: false, anchor: Anchor::Middle }
        });
        Stop { cx: cx[i], tone: if n.tone == Tone::Plain { d.tone } else { n.tone }, label, note }
    }).collect();
    // Arcs: up from the top of one stop's label, over, and down to the other's.
    let arcs = order.iter().enumerate().map(|(row, &(a, b, i))| {
        let e = &d.graph.edges[i];
        // The narrowest lowest, so no arc crosses another's ends.
        let level = (row + 1) as f64;
        let (xa, xb) = (cx[a] + if a < b { 10.0 } else { -10.0 }, cx[b] + if a < b { -10.0 } else { 10.0 });
        let foot = label_top - 4.0;
        // A cubic's apex is three quarters of the way to its control points.
        let top = foot - level * ARC_STEP / 0.75;
        // Just above the curve's highest point, clear of the arc itself.
        let apex = foot - level * ARC_STEP;
        let label = e.label.as_ref().map(|l| ((xa + xb) / 2.0, apex - NOTE / 2.0 - 5.0, l.clone()));
        Arc { curve: [(xa, foot), (xa, top), (xb, top), (xb, foot)], tone: e.tone, style: e.style, label }
    }).collect();
    let w = x1 + d.end.as_deref().map_or(R, |t| R + svg::text_width(t, LABEL, true) + 6.0);
    Laid { w, h: bottom, track: (x0, x1, track), tone: d.tone, stops, arcs, end }
}

/// Draws `l` moved by (dx, dy).
pub fn draw(l: &Laid, s: &mut Svg, dx: f64, dy: f64) {
    let (x0, x1, y) = l.track;
    if let Some(end) = &l.end {
        end.draw(s, dx, dy, "title");
    }
    s.raw(&format!(r#"<path class="track t-{}" d="M{} {} L{} {}"/>"#, svg::tone_class(l.tone), svg::n(x0 + dx), svg::n(y + dy), svg::n(x1 + dx), svg::n(y + dy)));
    for stop in &l.stops {
        s.raw(&format!(r#"<circle class="stop t-{}" cx="{}" cy="{}" r="{}"/>"#, svg::tone_class(stop.tone), svg::n(stop.cx + dx), svg::n(y + dy), svg::n(R)));
        stop.label.draw(s, dx, dy, "title");
        if let Some(note) = &stop.note {
            note.draw(s, dx, dy, "note");
        }
    }
    for arc in &l.arcs {
        let p = arc.curve.map(|(x, y)| (svg::n(x + dx), svg::n(y + dy)));
        let path = format!("M{} {} C{} {} {} {} {} {}", p[0].0, p[0].1, p[1].0, p[1].1, p[2].0, p[2].1, p[3].0, p[3].1);
        s.arrow(&path, arc.tone, arc.style, true);
        if let Some((x, y, text)) = &arc.label {
            s.knockout_text(x + dx, y + dy, text, arc.tone);
        }
    }
}
