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
mod node;
mod render;
mod sequence;
mod sheet;
mod source;
mod stack;
mod svg;

pub use error::{Error, InFile, Location};
pub use model::{Diagram, Kind};
pub use source::parse;

/// The SVG for a diagram's TOML source.
///
/// # Errors
///
/// What is wrong with the source, as [`parse`] finds it.
pub fn render(src: &str) -> Result<String, Error> {
    Ok(parse(src)?.render())
}
