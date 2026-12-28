//! `compare`: flows side by side, a rule between them, each under its title and
//! above its footer; every panel's flow starts at the same height.

use crate::flow;
use crate::geom::{Anchor, Picture, Point, Role, Text};
use crate::model::Panel;
use crate::svg::{self, Svg};

const PANEL_GAP: f64 = 56.0;
/// From the panels' titles to their flows, and from the flows to their footers.
const TITLE_GAP: f64 = 16.0;
const FOOTER_GAP: f64 = 18.0;

/// A compare laid out from (0, 0).
pub struct Laid {
    pub w: f64,
    pub h: f64,
    panels: Vec<Column>,
}

/// One panel: its column, from `x` to the next one's less the gap (or to the
/// picture's `w`), and what is in it.
struct Column {
    x: f64,
    title: Text,
    flow: flow::Laid,
    /// Where the flow's (0, 0) is.
    at: Point,
    footer: Option<Text>,
}

pub fn layout(panels: &[Panel]) -> Laid {
    let laid: Vec<flow::Laid> = panels.iter().map(|p| flow::layout(&p.graph)).collect();
    let title_h = panels.iter().map(|p| svg::block_height(&p.title, Role::Heading)).fold(0.0, f64::max);
    let body_top = title_h + TITLE_GAP;
    let body_h = laid.iter().map(|l| l.h).fold(0.0, f64::max);
    let has_footer = panels.iter().any(|p| p.footer.is_some());
    let footer_h =
        panels.iter().filter_map(|p| Some(svg::block_height(p.footer.as_deref()?, Role::Foot(p.footer_tone)))).fold(0.0, f64::max);
    let h = title_h + TITLE_GAP + body_h + if has_footer { FOOTER_GAP + footer_h } else { 0.0 };
    let mut x = 0.0;
    let mut columns = vec![];
    for (p, l) in panels.iter().zip(laid) {
        let footer_w = p.footer.as_deref().map_or(0.0, |f| svg::block_width(f, Role::Foot(p.footer_tone)));
        let w = l.w.max(svg::block_width(&p.title, Role::Heading)).max(footer_w);
        let title = Text { x, y: 0.0, content: p.title.clone(), role: Role::Heading, anchor: Anchor::Start };
        let footer = p.footer.as_ref().map(|f| {
            let (x, y) = (x + w / 2.0, body_top + body_h + FOOTER_GAP);
            Text { x, y, content: f.clone(), role: Role::Foot(p.footer_tone), anchor: Anchor::Middle }
        });
        let at = Point { x: x + (w - l.w) / 2.0, y: body_top };
        columns.push(Column { x, title, flow: l, at, footer });
        x += w + PANEL_GAP;
    }
    Laid { w: x - PANEL_GAP, h, panels: columns }
}

impl Picture for Laid {
    fn size(&self) -> (f64, f64) {
        (self.w, self.h)
    }

    fn draw(&self, s: &mut Svg, dx: f64, dy: f64) {
        let l = self;
        for (i, p) in l.panels.iter().enumerate() {
            // A rule in the middle of the gap before each panel but the first.
            if i > 0 {
                let rx = p.x - PANEL_GAP / 2.0;
                s.raw(&format!(
                    r#"<line class="rule" x1="{}" y1="{}" x2="{}" y2="{}"/>"#,
                    svg::n(rx + dx),
                    svg::n(dy),
                    svg::n(rx + dx),
                    svg::n(dy + l.h)
                ));
            }
            p.title.draw(s, dx, dy);
            p.flow.draw(s, p.at.x + dx, p.at.y + dy);
            if let Some(f) = &p.footer {
                f.draw(s, dx, dy);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::geom::testing::{Rng, line};
    use crate::source::parse;

    fn random_compare(seed: u64) -> String {
        let mut r = Rng::new(seed);
        let words = ["db", "a much longer panel title than the flow", "x", "two\nlines", "After"];
        let mut src = format!("compare\ntitle: t\ndirection: {}\n", r.pick(&["right", "down"]));
        for _ in 0..2 + r.below(3) {
            src += &format!("panel\n{}", line(2, &format!("label: {}", r.pick(&words))));
            if r.below(2) == 0 {
                src += &line(2, &format!("footer: {}", r.pick(&words)));
            }
            let n = 1 + r.below(5);
            for v in 0..n {
                src += &format!("  n{v}\n{}", line(4, &format!("label: {}", r.pick(&words))));
            }
            for v in 1..n {
                src += &format!("  n{} -> n{v}\n", r.below(v));
            }
        }
        src
    }

    #[test]
    fn random_compares_keep_every_invariant() {
        let mut broken = vec![];
        for seed in 0..300 {
            let l = layout(&parse(&random_compare(seed)).unwrap().into_panels());
            let mut fail = |what: String| broken.push(format!("seed {seed}: {what}"));
            let tops: Vec<f64> = l.panels.iter().map(|p| p.at.y).collect();
            if tops.iter().any(|t| *t != tops[0]) {
                fail(format!("the flows do not start at one height: {tops:?}"));
            }
            for (i, p) in l.panels.iter().enumerate() {
                // A panel's column ends at the gap before the next, or at the picture's edge.
                let end = l.panels.get(i + 1).map_or(l.w, |q| q.x - PANEL_GAP);
                let column = Rect { x: p.x - 0.01, y: -0.01, w: end - p.x + 0.02, h: l.h + 0.02 };
                let flow = Rect { x: p.at.x, y: p.at.y, w: p.flow.w, h: p.flow.h };
                if !column.contains(&flow) || !column.contains(&p.title.rect()) {
                    fail(format!("panel {i}: its flow or title is outside its column {column:?}"));
                }
                if p.title.rect().y + p.title.rect().h > flow.y {
                    fail(format!("panel {i}: the title runs into the flow"));
                }
                if let Some(f) = &p.footer
                    && (!column.contains(&f.rect()) || f.rect().y < flow.y + flow.h)
                {
                    fail(format!("panel {i}: the footer is outside its column, or over the flow"));
                }
                if i > 0 {
                    let rule = p.x - PANEL_GAP / 2.0;
                    let prev = &l.panels[i - 1];
                    if !(prev.x < rule && rule < p.x) {
                        fail(format!("panel {i}: the rule at {rule} is not between the columns"));
                    }
                }
            }
        }
        assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
    }
}
