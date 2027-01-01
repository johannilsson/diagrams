//! A node's box, as `flow`, `compare` and `sequence` draw it: how large its text and
//! its outline make it, and both drawn.

use crate::geom::{Anchor, Rect, Role};
use crate::model::{Face, Shape};
use crate::style::{BOX_CORNER, LINE_GAP, NOTE_GAP};
use crate::svg::{self, Svg};

const PAD_X: f64 = 14.0;
const PAD_Y: f64 = 10.0;
const MIN_W: f64 = 64.0;

/// The width past which a line in a box is broken, and a line of a text in a `sequence` that
/// would push two participants apart.
pub const LONGEST: f64 = 160.0;

/// The face with its long lines broken, so that one of them does not make a box wide.
pub fn broken(face: Face) -> Face {
    let label = svg::broken(&face.label, Role::Name, LONGEST);
    let note = face.note.as_deref().map(|note| svg::broken(note, Role::Note, LONGEST));
    Face { label, note, ..face }
}

/// How high a box is with this height of text in it.
fn padded(h: f64) -> f64 {
    h + 2.0 * PAD_Y
}

/// How high a box is with one line in it, its name.
pub fn one_line() -> f64 {
    padded(Role::Name.size())
}

/// The size of the box a face is drawn in: its text, padded, inside its outline.
pub fn size(n: &Face) -> (f64, f64) {
    let label = &n.label;
    let mut w = svg::block_width(label, Role::Name);
    let mut h = svg::block_height(label, Role::Name);
    if let Some(tag) = &n.tag {
        w = w.max(svg::block_width(&tag.to_uppercase(), Role::Tag));
        h += LINE_GAP + svg::block_height(tag, Role::Tag);
    }
    if let Some(note) = &n.note {
        w = w.max(svg::block_width(note, Role::Note));
        h += NOTE_GAP + svg::block_height(note, Role::Note);
    }
    match n.shape {
        Shape::Box => ((w + 2.0 * PAD_X).max(MIN_W), padded(h)),
        // The text on the straight stretch, the ends half circles beyond it.
        Shape::Round => {
            let h = padded(h);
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
            (w, padded(h) + 3.0 * cap(w))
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
        Shape::Box => s.filled_box([x, y, w, h], BOX_CORNER, n.tone),
        Shape::Round => s.filled_box([x, y, w, h], w.min(h) / 2.0, n.tone),
        Shape::Diamond => {
            let d = format!("M{}L{}L{}L{}Z", p(x + w / 2.0, y), p(x + w, y + h / 2.0), p(x + w / 2.0, y + h), p(x, y + h / 2.0));
            s.filled_shape(&d, n.tone);
        }
        Shape::Cylinder => {
            let c = cap(w);
            let arc = |a: f64, b: f64, sweep: u8| format!("A{} 0 0 {sweep} {}", p(w / 2.0, c), p(a, b));
            let body = format!("M{}{}V{}{}Z", p(x, y + c), arc(x + w, y + c, 1), svg::n(y + h - c), arc(x, y + h - c, 1));
            s.filled_shape(&body, n.tone);
            // The top's front rim, over the body.
            s.crease(&format!("M{}{}", p(x, y + c), arc(x + w, y + c, 0)), n.tone);
            // The text sits on the body, below the top.
            lower = c / 2.0;
        }
    }
    let label = &n.label;
    let lh = svg::block_height(label, Role::Name);
    let th = n.tag.as_deref().map_or(0.0, |t| LINE_GAP + svg::block_height(t, Role::Tag));
    let nh = n.note.as_deref().map_or(0.0, |t| NOTE_GAP + svg::block_height(t, Role::Note));
    let top = y + (h - lh - th - nh) / 2.0 + lower;
    let x = r.x + dx + r.w / 2.0;
    s.text(x, top, label, Role::Name, Anchor::Middle);
    if let Some(tag) = &n.tag {
        s.text(x, top + lh + LINE_GAP, &tag.to_uppercase(), Role::Tag, Anchor::Middle);
    }
    if let Some(note) = &n.note {
        s.text(x, top + lh + th + NOTE_GAP, note, Role::Note, Anchor::Middle);
    }
}
