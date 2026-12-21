//! `stack`: the nodes as layers, the first on top, all one width.

use crate::model::Stack;
use crate::svg::{self, Svg, LABEL, LINE_GAP, NOTE};

const PAD_X: f64 = 16.0;
const PAD_Y: f64 = 12.0;
const GAP: f64 = 8.0;
const MIN_W: f64 = 360.0;

pub fn draw(stack: &Stack, s: &mut Svg, ox: f64, oy: f64) -> (f64, f64) {
    let layers = &stack.layers;
    let w = layers.iter().map(|n| {
        svg::block_width(&n.label, LABEL, true).max(n.note.as_deref().map_or(0.0, |t| svg::block_width(t, NOTE, false))) + 2.0 * PAD_X
    }).fold(MIN_W, f64::max);
    let mut y = oy;
    for n in layers {
        let lh = svg::block_height(&n.label, LABEL);
        let nh = n.note.as_deref().map_or(0.0, |t| LINE_GAP + 2.0 + svg::block_height(t, NOTE));
        let h = lh + nh + 2.0 * PAD_Y;
        s.rect([ox, y, w, h], 6.0, n.tone, "box");
        s.text(ox + PAD_X, y + PAD_Y, &n.label, LABEL, "start", "label");
        if let Some(note) = &n.note {
            s.text(ox + PAD_X, y + PAD_Y + lh + LINE_GAP + 2.0, note, NOTE, "start", "note");
        }
        y += h + GAP;
    }
    (w, y - GAP - oy)
}
