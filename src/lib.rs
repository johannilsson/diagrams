//! Diagrams as data: a small TOML file in, one self-contained SVG out.
//! The format is in README.md; `parse` checks a document, `render` draws it.

mod flow;
mod line;
pub mod model;
mod stack;
mod svg;

use model::{Diagram, Kind};
use svg::{Svg, NOTE, TITLE};

/// Space around the whole picture.
const MARGIN: f64 = 16.0;
const PANEL_GAP: f64 = 56.0;

pub use model::parse;

/// The SVG for a diagram's TOML source, or what is wrong with the source.
pub fn render(src: &str) -> Result<String, String> {
    let d = parse(src)?;
    render_diagram(&d)
}

pub fn render_diagram(d: &Diagram) -> Result<String, String> {
    let mut s = Svg::new();
    let (w, h) = match d.kind {
        Kind::Flow => {
            let l = flow::layout(&d.graph)?;
            flow::draw(&l, &mut s, MARGIN, MARGIN);
            (l.w, l.h)
        }
        Kind::Line => line::draw(d, &mut s, MARGIN, MARGIN),
        Kind::Stack => stack::draw(d, &mut s, MARGIN, MARGIN),
        Kind::Compare => compare(d, &mut s)?,
    };
    Ok(s.finish(w + 2.0 * MARGIN, h + 2.0 * MARGIN, &d.title, d.theme, d.background))
}

/// Panels side by side, a rule between them, each flow under its title and
/// above its footer; every panel's content starts at the same height.
fn compare(d: &Diagram, s: &mut Svg) -> Result<(f64, f64), String> {
    let laid = d.panels.iter().map(|p| flow::layout(&p.graph).map_err(|e| format!("panel {:?}: {e}", p.title))).collect::<Result<Vec<_>, _>>()?;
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
    Ok((x - PANEL_GAP - MARGIN, total_h))
}
