//! A checked diagram to SVG: each kind is laid out, then drawn inside the
//! margin. Here rather than in `model`, so the model stays data that the
//! layouts read and does not depend on them.

use crate::geom::Picture;
use crate::model::{Body, Diagram, Look, Scheme};
use crate::svg::Svg;
use crate::{compare, flow, line, sequence, stack};

/// Space around the whole picture.
const MARGIN: f64 = 16.0;

impl Diagram {
    /// The diagram as one self-contained SVG document.
    #[must_use]
    pub fn render(&self) -> String {
        self.drawn(Look::Theme(self.theme))
    }

    /// The diagram in the colours of `scheme` alone, whatever its `theme`: for what shows
    /// an SVG and does not know dark mode, such as an image in a terminal.
    #[must_use]
    pub fn render_in(&self, scheme: Scheme) -> String {
        self.drawn(Look::Only(scheme))
    }

    fn drawn(&self, look: Look) -> String {
        let mut s = Svg::new(look, &self.palette);
        // Each kind lays itself out from (0, 0), then draws inside the margin.
        let (w, h) = match &self.body {
            Body::Flow(g) => put(&flow::layout(g), &mut s),
            Body::Compare(panels) => put(&compare::layout(panels), &mut s),
            Body::Line(line) => put(&line::layout(line), &mut s),
            Body::Stack(stack) => put(&stack::layout(stack), &mut s),
            Body::Sequence(sequence) => put(&sequence::layout(sequence), &mut s),
        };
        s.finish(w + 2.0 * MARGIN, h + 2.0 * MARGIN, &self.title, self.background)
    }
}

/// Draws `p` inside the margin, and gives its size.
fn put(p: &impl Picture, s: &mut Svg) -> (f64, f64) {
    p.draw(s, MARGIN, MARGIN);
    p.size()
}
