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

mod error;
mod flow;
mod line;
mod model;
mod source;
mod stack;
mod svg;

pub use error::{Error, Location};
pub use model::{Diagram, Kind};
pub use source::parse;
use svg::{Svg, NOTE, TITLE};

/// Space around the whole picture.
const MARGIN: f64 = 16.0;
const PANEL_GAP: f64 = 56.0;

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
        let (w, h) = match self.kind {
            Kind::Flow => {
                let l = flow_layout(&self.graph);
                flow::draw(&l, &mut s, MARGIN, MARGIN);
                (l.w, l.h)
            }
            Kind::Line => line::draw(self, &mut s, MARGIN, MARGIN),
            Kind::Stack => stack::draw(self, &mut s, MARGIN, MARGIN),
            Kind::Compare => compare(self, &mut s),
        };
        s.finish(w + 2.0 * MARGIN, h + 2.0 * MARGIN, &self.title, self.theme, self.background)
    }
}

/// `flow::layout` lays out every checked graph; its `Result` is about to go.
fn flow_layout(g: &model::Graph) -> flow::Laid {
    match flow::layout(g) {
        Ok(l) => l,
        Err(e) => unreachable!("flow::layout never fails: {e}"),
    }
}

/// Panels side by side, a rule between them, each flow under its title and
/// above its footer; every panel's content starts at the same height.
fn compare(d: &Diagram, s: &mut Svg) -> (f64, f64) {
    let laid: Vec<flow::Laid> = d.panels.iter().map(|p| flow_layout(&p.graph)).collect();
    let title_h = d.panels.iter().map(|p| svg::block_height(&p.title, TITLE)).fold(0.0, f64::max);
    let body_top = MARGIN + title_h + 16.0;
    let body_h = laid.iter().map(|l| l.h).fold(0.0, f64::max);
    let has_footer = d.panels.iter().any(|p| p.footer.is_some());
    let footer_h = d.panels.iter().filter_map(|p| p.footer.as_deref()).map(|f| svg::block_height(f, NOTE)).fold(0.0, f64::max);
    let total_h = title_h + 16.0 + body_h + if has_footer { 18.0 + footer_h } else { 0.0 };
    let mut x = MARGIN;
    for (i, (p, l)) in d.panels.iter().zip(&laid).enumerate() {
        let footer_w = p.footer.as_deref().map_or(0.0, |f| svg::block_width(f, NOTE, true));
        let w = l.w.max(svg::block_width(&p.title, TITLE, true)).max(footer_w);
        if i > 0 {
            let rx = x - PANEL_GAP / 2.0;
            s.raw(&format!(r#"<line class="rule" x1="{}" y1="{}" x2="{}" y2="{}"/>"#, svg::n(rx), svg::n(MARGIN), svg::n(rx), svg::n(MARGIN + total_h)));
        }
        s.text(x, MARGIN, &p.title, TITLE, "start", "title");
        flow::draw(l, s, x + (w - l.w) / 2.0, body_top);
        if let Some(f) = &p.footer {
            s.text(x + w / 2.0, body_top + body_h + 18.0, f, NOTE, "middle", &format!("foot t-{}", svg::tone_class(p.footer_tone)));
        }
        x += w + PANEL_GAP;
    }
    (x - PANEL_GAP - MARGIN, total_h)
}
