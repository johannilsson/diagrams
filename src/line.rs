//! `line`: the nodes as stops on one track, in the order they are listed, like a
//! metro line. Labels above the stops, notes below; each edge an arc above the
//! labels, so it never crosses a note.

use crate::model::{Diagram, Marker};
use crate::svg::{self, Svg, LABEL, NOTE};

const R: f64 = 13.0;
const MIN_COL: f64 = 130.0;
const COL_PAD: f64 = 36.0;
const ARC_STEP: f64 = 30.0;
const LEAD: f64 = 30.0;

pub fn draw(d: &Diagram, s: &mut Svg, ox: f64, oy: f64) -> (f64, f64) {
    let stops = &d.graph.nodes;
    let cols: Vec<f64> = stops.iter().map(|n| {
        let w = svg::block_width(n.label(), LABEL, true).max(n.note.as_deref().map_or(0.0, |t| svg::block_width(t, NOTE, false)));
        (w + COL_PAD).max(MIN_COL)
    }).collect();
    let mut cx = vec![];
    let mut x = ox;
    for w in &cols {
        cx.push(x + w / 2.0);
        x += w;
    }
    let pos = |id: &str| stops.iter().position(|n| n.id == id).unwrap();

    // Arcs, nested by span: the widest outermost. Each needs a row of its own.
    let mut arcs: Vec<(usize, usize, usize)> = d.graph.edges.iter().enumerate().map(|(i, e)| (pos(&e.from), pos(&e.to), i)).collect();
    arcs.sort_by_key(|(a, b, i)| (a.abs_diff(*b), *i));
    let has_label = d.graph.edges.iter().any(|e| e.label.is_some());
    let arc_room = if arcs.is_empty() { 0.0 } else { arcs.len() as f64 * ARC_STEP + if has_label { NOTE + 16.0 } else { 8.0 } };
    let label_h = stops.iter().map(|n| svg::block_height(n.label(), LABEL)).fold(0.0, f64::max);
    let label_top = oy + arc_room;
    let track = label_top + label_h + 14.0 + R;

    let x0 = cx[0] - cols[0] / 2.0 + 4.0;
    let mut x1 = cx[cx.len() - 1] + LEAD;
    if let Some(end) = &d.end {
        x1 += 10.0;
        s.text(x1 + R, track - LABEL * 0.6, end, LABEL, "start", "title");
    }
    s.raw(&format!(r#"<path class="track t-{}" d="M{} {} L{} {}"/>"#, svg::tone_class(d.tone), svg::n(x0), svg::n(track), svg::n(x1), svg::n(track)));
    let mut bottom: f64 = track + R;
    for (i, n) in stops.iter().enumerate() {
        let t = if n.tone == crate::model::Tone::Plain { d.tone } else { n.tone };
        s.raw(&format!(r#"<circle class="stop t-{}" cx="{}" cy="{}" r="{}"/>"#, svg::tone_class(t), svg::n(cx[i]), svg::n(track), svg::n(R)));
        let lh = svg::block_height(n.label(), LABEL);
        s.text(cx[i], label_top + (label_h - lh), n.label(), LABEL, "middle", "title");
        if let Some(note) = &n.note {
            let top = track + R + 12.0;
            s.text(cx[i], top, note, NOTE, "middle", "note");
            bottom = bottom.max(top + svg::block_height(note, NOTE));
        }
    }
    // Arcs: up from the top of one stop's label, over, and down to the other's.
    for (row, (a, b, i)) in arcs.iter().enumerate() {
        let e = &d.graph.edges[*i];
        // The narrowest lowest, so no arc crosses another's ends.
        let level = (row + 1) as f64;
        let (xa, xb) = (cx[*a] + if a < b { 10.0 } else { -10.0 }, cx[*b] + if a < b { -10.0 } else { 10.0 });
        let foot = label_top - 4.0;
        // A cubic's apex is three quarters of the way to its control points.
        let top = foot - level * ARC_STEP / 0.75;
        let path = format!("M{} {} C{} {} {} {} {} {}", svg::n(xa), svg::n(foot), svg::n(xa), svg::n(top), svg::n(xb), svg::n(top), svg::n(xb), svg::n(foot));
        s.arrow(&path, e.tone, e.style, Marker::Arrow, Marker::None);
        if let Some(l) = &e.label {
            // Just above the curve's highest point, clear of the arc itself.
            let apex = foot - level * ARC_STEP;
            s.knockout_text((xa + xb) / 2.0, apex - NOTE / 2.0 - 5.0, l, e.tone);
        }
    }
    let w = x1 - ox + d.end.as_deref().map_or(R, |t| R + svg::text_width(t, LABEL, true) + 6.0);
    (w, bottom - oy)
}
