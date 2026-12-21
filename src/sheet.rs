//! A note as a sheet of paper, as `flow`, `compare` and `sequence` draw it: how
//! large its text makes it, and the sheet drawn, its top right corner folded over.

use crate::geom::{Anchor, Rect, Role, Text};
use crate::model::Tone;
use crate::svg::{self, Svg};

/// From its border to its text.
pub const PAD_X: f64 = 12.0;
pub const PAD_Y: f64 = 8.0;
/// The size of its folded corner.
const FOLD: f64 = 8.0;

pub struct Sheet {
    pub rect: Rect,
    pub tone: Tone,
    pub text: Text,
}

/// The size of a sheet around `text`.
pub fn size(text: &str) -> (f64, f64) {
    let Rect { w, h, .. } = words(text).rect();
    (w + 2.0 * PAD_X, h + 2.0 * PAD_Y)
}

fn words(text: &str) -> Text {
    Text { x: 0.0, y: 0.0, content: text.to_string(), role: Role::Note, anchor: Anchor::Middle }
}

impl Sheet {
    /// `text` on a sheet that takes the box `rect`, which is at least its `size`.
    pub fn new(text: &str, tone: Tone, rect: Rect) -> Sheet {
        let text = Text { x: rect.x + rect.w / 2.0, y: rect.y + PAD_Y, ..words(text) };
        Sheet { rect, tone, text }
    }

    /// Draws it, moved by (dx, dy).
    pub fn draw(&self, s: &mut Svg, dx: f64, dy: f64) {
        let p = |x: f64, y: f64| format!("{} {}", svg::n(x + dx), svg::n(y + dy));
        let Rect { x, y, w, h } = self.rect;
        let (right, bottom) = (x + w, y + h);
        let (fold, below) = (p(right - FOLD, y), p(right, y + FOLD));
        let paper = format!("M{}L{fold}L{below}L{}L{}Z", p(x, y), p(right, bottom), p(x, bottom));
        s.ground(&paper);
        s.outline(&paper, self.tone, true);
        s.outline(&format!("M{fold}L{}L{below}", p(right - FOLD, y + FOLD)), self.tone, false);
        self.text.draw(s, dx, dy);
    }
}
