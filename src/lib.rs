//! A small, fast diagramming tool written in Rust: a text file in, one self-contained SVG out.
//!
//! The format is in [docs/format.md](https://github.com/johannilsson/diagrams/blob/main/docs/format.md). [`parse`] reads and checks a source into a
//! [`Diagram`], which is the only way to make one, so a `Diagram` always draws;
//! [`render`] does both.
//!
//! ```
//! let svg = diagrams::render("stack\ntitle: One layer.\napp: App\n")?;
//! assert!(svg.starts_with("<svg"));
//! # Ok::<(), diagrams::Error>(())
//! ```

/// The Rust in this page is run with the tests.
#[cfg(doctest)]
#[doc = include_str!("../docs/library.md")]
struct LibraryGuide;

mod check;
mod compare;
mod edge;
mod error;
mod flow;
mod geom;
mod line;
mod model;
mod node;
mod read_text;
mod render;
mod sequence;
mod shaft;
mod sheet;
mod source;
mod stack;
mod style;
mod svg;

pub use error::{Error, InFile, Location};
pub use model::{Diagram, Kind, Scheme};
pub use source::parse;

/// The SVG for a diagram's source.
///
/// # Errors
///
/// What is wrong with the source, as [`parse`] finds it.
pub fn render(src: &str) -> Result<String, Error> {
    Ok(parse(src)?.render())
}
