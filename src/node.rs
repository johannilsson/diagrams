//! A node's box, as `flow`, `compare` and `sequence` draw it: how large its text and
//! its outline make it, and both drawn.

use crate::geom::Rect;
use crate::model::{Face, Shape};
use crate::svg::{self, LABEL, LINE_GAP, NOTE, Svg, TAG};

const PAD_X: f64 = 14.0;
const PAD_Y: f64 = 10.0;
const MIN_W: f64 = 64.0;

/// The size of the box a face is drawn in: its text, padded, inside its outline.
pub fn size(n: &Face) -> (f64, f64) {
    let label = &n.label;
    let mut w = svg::block_width(label, LABEL, true);
    let mut h = svg::block_height(label, LABEL);
    if let Some(tag) = &n.tag {
        w = w.max(svg::block_width(&tag.to_uppercase(), TAG, true) * 1.08);
        h += LINE_GAP + svg::block_height(tag, TAG);
    }
    if let Some(note) = &n.note {
        w = w.max(svg::block_width(note, NOTE, false));
        h += LINE_GAP + 2.0 + svg::block_height(note, NOTE);
    }
    match n.shape {
        Shape::Box => ((w + 2.0 * PAD_X).max(MIN_W), h + 2.0 * PAD_Y),
        // The text on the straight stretch, the ends half circles beyond it.
        Shape::Round => {
            let h = h + 2.0 * PAD_Y;
            ((w + h).max(MIN_W), h)
        }
        // The text's box, padded, inside the diamond: its corners on the
        // diamond's sides, which are flatter than the box is.
        Shape::Diamond => {
            let (w, h) = (w + 12.0, h + 8.0);
            ((w * (1.0 + DIAMOND)).max(MIN_W), h * (1.0 + 1.0 / DIAMOND))
        }
        // Room for the top's whole ellipse and the bottom's front half.
        Shape::Cylinder => {
            let w = (w + 2.0 * PAD_X).max(MIN_W);
            (w, h + 2.0 * PAD_Y + 3.0 * cap(w))
        }
    }
}

/// A diamond's flatness: the share of its half-width the text's box takes is
/// 1 / (1 + this), of its half-height this / (1 + this).
const DIAMOND: f64 = 0.6;

/// A cylinder's caps: the half-height of the ellipse at each end.
pub fn cap(w: f64) -> f64 {
    (w * 0.08).clamp(6.0, 10.0)
}

/// Draws it in the box `r`, moved by (dx, dy).
pub fn draw(n: &Face, r: &Rect, s: &mut Svg, dx: f64, dy: f64) {
    let (x, y, w, h) = (r.x + dx, r.y + dy, r.w, r.h);
    let p = |a: f64, b: f64| format!("{} {}", svg::n(a), svg::n(b));
    let mut lower = 0.0;
    match n.shape {
        Shape::Box => s.rect([x, y, w, h], 6.0, n.tone, "box"),
        Shape::Round => s.rect([x, y, w, h], w.min(h) / 2.0, n.tone, "box"),
        Shape::Diamond => {
            let d = format!("M{}L{}L{}L{}Z", p(x + w / 2.0, y), p(x + w, y + h / 2.0), p(x + w / 2.0, y + h), p(x, y + h / 2.0));
            s.outline(&d, n.tone, true);
        }
        Shape::Cylinder => {
            let c = cap(w);
            let arc = |a: f64, b: f64, sweep: u8| format!("A{} 0 0 {sweep} {}", p(w / 2.0, c), p(a, b));
            let body = format!("M{}{}V{}{}Z", p(x, y + c), arc(x + w, y + c, 1), svg::n(y + h - c), arc(x, y + h - c, 1));
            s.outline(&body, n.tone, true);
            // The top's front rim, over the body.
            s.outline(&format!("M{}{}", p(x, y + c), arc(x + w, y + c, 0)), n.tone, false);
            // The text sits on the body, below the top.
            lower = c / 2.0;
        }
    }
    let label = &n.label;
    let lh = svg::block_height(label, LABEL);
    let th = n.tag.as_deref().map_or(0.0, |t| LINE_GAP + svg::block_height(t, TAG));
    let nh = n.note.as_deref().map_or(0.0, |t| LINE_GAP + 2.0 + svg::block_height(t, NOTE));
    let top = y + (h - lh - th - nh) / 2.0 + lower;
    let x = r.x + dx + r.w / 2.0;
    s.text(x, top, label, LABEL, "middle", "label");
    if let Some(tag) = &n.tag {
        s.text(x, top + lh + LINE_GAP, &tag.to_uppercase(), TAG, "middle", "tag");
    }
    if let Some(note) = &n.note {
        s.text(x, top + lh + th + LINE_GAP + 2.0, note, NOTE, "middle", "note");
    }
}
