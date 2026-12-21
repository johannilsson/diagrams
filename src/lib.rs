//! Diagrams as data: a small TOML file in, one self-contained SVG out.
//!
//! The format is in README.md. [`parse`] reads and checks a source into a
//! [`Diagram`], which is the only way to make one, so a `Diagram` always draws;
//! [`render`] does both.
//!
//! ```
//! let svg = diagrams::render("kind = \"stack\"\ntitle = \"One layer.\"\n[nodes]\napp = \"App\"\n")?;
//! assert!(svg.starts_with("<svg"));
//! # Ok::<(), diagrams::Error>(())
//! ```

mod compare;
mod error;
mod flow;
mod geom;
mod line;
mod model;
mod source;
mod stack;
mod svg;

pub use error::{Error, InFile, Location};
pub use model::{Diagram, Kind};
pub use source::parse;
use model::Body;
use geom::Picture;
use svg::Svg;

/// Space around the whole picture.
const MARGIN: f64 = 16.0;

/// The SVG for a diagram's TOML source.
///
/// # Errors
///
/// What is wrong with the source, as [`parse`] finds it.
pub fn render(src: &str) -> Result<String, Error> {
    Ok(parse(src)?.render())
}

impl Diagram {
    /// The diagram as one self-contained SVG document.
    #[must_use]
    pub fn render(&self) -> String {
        let mut s = Svg::new();
        // Each kind lays itself out from (0, 0), then draws inside the margin.
        let (w, h) = match &self.body {
            Body::Flow(g) => put(&flow::layout(g), &mut s),
            Body::Compare(panels) => put(&compare::layout(panels), &mut s),
            Body::Line(line) => put(&line::layout(line), &mut s),
            Body::Stack(stack) => put(&stack::layout(stack), &mut s),
        };
        s.finish(w + 2.0 * MARGIN, h + 2.0 * MARGIN, &self.title, self.theme, self.background)
    }
}

/// Draws `p` inside the margin, and gives its size.
fn put(p: &impl Picture, s: &mut Svg) -> (f64, f64) {
    p.draw(s, MARGIN, MARGIN);
    p.size()
}
