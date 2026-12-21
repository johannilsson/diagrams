//! `stack`: the nodes as layers, the first on top, all one width.

use crate::geom::{Anchor, Picture, Rect, Role, Text};
use crate::model::{self, Tone};
use crate::svg::{self, LABEL, LINE_GAP, NOTE, Svg};

const PAD_X: f64 = 16.0;
const PAD_Y: f64 = 12.0;
const GAP: f64 = 8.0;
const MIN_W: f64 = 360.0;

/// A stack laid out from (0, 0).
pub struct Laid {
    pub w: f64,
    pub h: f64,
    layers: Vec<Layer>,
}

struct Layer {
    rect: Rect,
    tone: Tone,
    label: Text,
    note: Option<Text>,
}

pub fn layout(stack: &model::Stack) -> Laid {
    let nodes = &stack.layers;
    let w = nodes
        .iter()
        .map(|n| {
            svg::block_width(&n.label, LABEL, true).max(n.note.as_deref().map_or(0.0, |t| svg::block_width(t, NOTE, false))) + 2.0 * PAD_X
        })
        .fold(MIN_W, f64::max);
    let mut y = 0.0;
    let mut layers = vec![];
    for n in nodes {
        let lh = svg::block_height(&n.label, LABEL);
        let nh = n.note.as_deref().map_or(0.0, |t| LINE_GAP + 2.0 + svg::block_height(t, NOTE));
        let h = lh + nh + 2.0 * PAD_Y;
        let label = Text { x: PAD_X, y: y + PAD_Y, content: n.label.clone(), role: Role::Layer, anchor: Anchor::Start };
        let note = n.note.as_ref().map(|note| Text {
            x: PAD_X,
            y: y + PAD_Y + lh + LINE_GAP + 2.0,
            content: note.clone(),
            role: Role::Note,
            anchor: Anchor::Start,
        });
        let tone = n.tone;
        layers.push(Layer { rect: Rect { x: 0.0, y, w, h }, tone, label, note });
        y += h + GAP;
    }
    Laid { w, h: y - GAP, layers }
}

impl Picture for Laid {
    fn size(&self) -> (f64, f64) {
        (self.w, self.h)
    }

    fn draw(&self, s: &mut Svg, dx: f64, dy: f64) {
        for layer in &self.layers {
            let r = layer.rect;
            s.rect([r.x + dx, r.y + dy, r.w, r.h], 6.0, layer.tone, "box");
            layer.label.draw(s, dx, dy);
            if let Some(note) = &layer.note {
                note.draw(s, dx, dy);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::testing::Rng;
    use crate::source::parse;

    #[test]
    fn random_stacks_keep_every_invariant() {
        let words = [
            "db",
            "a much longer layer name than the others",
            "x",
            "two\\nlines",
            "the operating system",
            "a note that runs on well past the width that any of the layer labels here would need",
        ];
        let mut broken = vec![];
        for seed in 0..300 {
            let mut r = Rng::new(seed);
            let mut src = "kind = \"stack\"\ntitle = \"t\"\n".to_string();
            for v in 0..=r.below(6) {
                src += &format!("[[node]]\nid = \"n{v}\"\nlabel = \"{}\"\n", r.pick(&words));
                if r.below(2) == 0 {
                    src += &format!("note = \"{}\"\n", r.pick(&words));
                }
            }
            let l = layout(&parse(&src).unwrap().into_stack());
            let mut fail = |what: String| broken.push(format!("seed {seed}: {what}"));
            let picture = Rect { x: 0.0, y: 0.0, w: l.w, h: l.h };
            for (i, layer) in l.layers.iter().enumerate() {
                let r = layer.rect;
                if r.w != l.w || !picture.contains(&r) {
                    fail(format!("layer {i} {r:?} is not the picture's width, or not inside it"));
                }
                if let Some(above) = i.checked_sub(1).map(|j| l.layers[j].rect)
                    && above.y + above.h + GAP > r.y + 0.01
                {
                    fail(format!("layer {i} is not below the one above it, with a gap"));
                }
                let inner = Rect { x: r.x + PAD_X, y: r.y + PAD_Y - 0.01, w: r.w - 2.0 * PAD_X + 0.01, h: r.h - 2.0 * PAD_Y + 0.02 };
                for t in std::iter::once(&layer.label).chain(&layer.note) {
                    if !inner.contains(&t.rect()) {
                        fail(format!("layer {i}: {:?} is outside its padding", t.content));
                    }
                }
                if let Some(note) = &layer.note
                    && note.rect().intersects(&layer.label.rect())
                {
                    fail(format!("layer {i}: the note overlaps the label"));
                }
            }
        }
        assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
    }
}
