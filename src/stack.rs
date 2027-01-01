//! `stack`: one width, with a gap only between top-level blocks.

use crate::geom::{Anchor, Picture, Rect, Role, Text};
use crate::model::{Content, Direction, Layer, Stack, Tone};
use crate::style::{BOX_CORNER, NOTE_GAP};
use crate::svg::{self, Svg, n};

const PAD_X: f64 = 16.0;
const PAD_Y: f64 = 12.0;
const GAP: f64 = 8.0;
/// Even a stack of short names is this wide, so that it reads as layers.
const MIN_W: f64 = 240.0;
/// Text in a container widens the picture up to here before it wraps.
const WRAP_W: f64 = 360.0;

pub struct Laid {
    pub w: f64,
    pub h: f64,
    layers: Vec<Block>,
}

struct Block {
    rect: Rect,
    tone: Tone,
    cells: Vec<Cell>,
    rules: Vec<Rule>,
}

struct Rule {
    from: (f64, f64),
    to: (f64, f64),
}

struct Cell {
    rect: Rect,
    tone: Tone,
    label: Text,
    note: Option<Text>,
}

/// Equal-width rows multiply the required width at each level. Below 2^48
/// even the far edge can still be positioned more finely than SVG's tenths.
pub fn fits(layer: &Layer) -> bool {
    minimum(&layer.content) < (1_u64 << 48) as f64
}

/// Which pieces of a text stay whole when a width is worked out for it.
#[derive(Clone, Copy)]
enum Whole {
    Lines,
    Words,
}

/// Only top-level components keep their authored lines at their full width.
/// Inside a block the widest word sets the minimum, even in a deeply nested row.
fn minimum(content: &Content) -> f64 {
    match content {
        Content::Component { .. } => needed(content, Whole::Lines),
        Content::Container { .. } => needed(content, Whole::Words),
    }
}

/// The width a block asks for: no line wraps, unless that takes more than `WRAP_W`.
fn preferred(content: &Content) -> f64 {
    needed(content, Whole::Lines).min(WRAP_W).max(minimum(content))
}

/// The least width at which every column holds its texts with these pieces whole.
fn needed(content: &Content, whole: Whole) -> f64 {
    let width = |s: &str, role| {
        let w = match whole {
            Whole::Lines => svg::block_width(s, role),
            Whole::Words => s.split(svg::breaks).map(|word| svg::block_width(word, role)).fold(0.0, f64::max),
        };
        w + 2.0 * PAD_X
    };
    match content {
        Content::Component { label, note } => width(label, Role::Name).max(note.as_ref().map_or(0.0, |s| width(s, Role::Note))),
        Content::Container { heading, direction, children } => {
            let child = children.iter().map(|l| needed(&l.content, whole)).fold(0.0, f64::max);
            let body = child * columns(*direction, children.len());
            body.max(heading.as_ref().map_or(0.0, |s| width(s, Role::Group)))
        }
    }
}

fn columns(direction: Direction, count: usize) -> f64 {
    match direction {
        Direction::Right => count as f64,
        Direction::Down => 1.0,
    }
}

/// Measure bottom up at the final column widths, before sharing spare height.
enum Measured {
    Cell(Cell),
    Split { direction: Direction, height: f64, heading: Option<Cell>, children: Vec<Measured> },
}

impl Cell {
    fn new(w: f64, tone: Tone, label: &str, role: Role, note: Option<&str>) -> Self {
        let text = |s: &str, role| Text {
            x: PAD_X,
            y: PAD_Y,
            content: svg::in_column(s, role, w - 2.0 * PAD_X + 1e-8),
            role,
            anchor: Anchor::Start,
        };
        let label = text(label, role);
        let mut h = label.rect().h + 2.0 * PAD_Y;
        let note = note.map(|s| {
            let mut t = text(s, Role::Note);
            t.y = h - PAD_Y + NOTE_GAP;
            h += NOTE_GAP + t.rect().h;
            t
        });
        Self { rect: Rect { x: 0.0, y: 0.0, w, h }, tone, label, note }
    }

    fn place(mut self, rect: Rect, block: &mut Block) {
        let top = rect.y + (rect.h - self.rect.h) / 2.0;
        for t in std::iter::once(&mut self.label).chain(&mut self.note) {
            t.x += rect.x;
            t.y += top;
        }
        self.rect = rect;
        block.cells.push(self);
    }
}

impl Measured {
    fn new(content: &Content, w: f64, tone: Tone) -> Self {
        match content {
            Content::Component { label, note } => Self::Cell(Cell::new(w, tone, label, Role::Name, note.as_deref())),
            Content::Container { heading, direction, children } => {
                let heading = heading.as_ref().map(|s| Cell::new(w, tone, s, Role::Group, None));
                let width = w / columns(*direction, children.len());
                let children: Vec<_> = children.iter().map(|l| Self::new(&l.content, width, l.tone.unwrap_or(tone))).collect();
                let heights = children.iter().map(Self::height);
                let body = match direction {
                    Direction::Right => heights.fold(0.0, f64::max),
                    Direction::Down => heights.sum(),
                };
                Self::Split { direction: *direction, height: body + heading.as_ref().map_or(0.0, |c| c.rect.h), heading, children }
            }
        }
    }

    fn height(&self) -> f64 {
        match self {
            Self::Cell(c) => c.rect.h,
            Self::Split { height, .. } => *height,
        }
    }

    fn place(self, mut r: Rect, block: &mut Block) {
        match self {
            Self::Cell(cell) => cell.place(r, block),
            Self::Split { direction, height, heading, children } => {
                let extra = (r.h - height) / children.len() as f64;
                if let Some(cell) = heading {
                    let h = cell.rect.h;
                    cell.place(Rect { h, ..r }, block);
                    r.y += h;
                    r.h -= h;
                    block.rules.push(Rule { from: (r.x, r.y), to: (r.x + r.w, r.y) });
                }
                let width = r.w / columns(direction, children.len());
                for (i, child) in children.into_iter().enumerate() {
                    if i > 0 {
                        let to = match direction {
                            Direction::Right => (r.x, r.y + r.h),
                            Direction::Down => (r.x + r.w, r.y),
                        };
                        block.rules.push(Rule { from: (r.x, r.y), to });
                    }
                    match direction {
                        Direction::Right => {
                            child.place(Rect { w: width, ..r }, block);
                            r.x += width;
                        }
                        Direction::Down => {
                            let h = child.height() + extra;
                            child.place(Rect { h, ..r }, block);
                            r.y += h;
                        }
                    }
                }
            }
        }
    }
}

pub fn layout(stack: &Stack) -> Laid {
    let w = stack.layers.iter().map(|l| preferred(&l.content)).fold(MIN_W, f64::max);
    let mut y = 0.0;
    let mut layers = vec![];
    for Layer { tone, content } in &stack.layers {
        // Historically even a standalone [plain] layer takes the diagram default.
        let tone = match (tone, content) {
            (Some(Tone::Plain), Content::Component { .. }) | (None, _) => stack.tone,
            (Some(t), _) => *t,
        };
        let measured = Measured::new(content, w, tone);
        let rect = Rect { x: 0.0, y, w, h: measured.height() };
        let mut block = Block { rect, tone, cells: vec![], rules: vec![] };
        measured.place(rect, &mut block);
        layers.push(block);
        y += rect.h + GAP;
    }
    Laid { w, h: y - GAP, layers }
}

impl Picture for Laid {
    fn size(&self) -> (f64, f64) {
        (self.w, self.h)
    }

    fn draw(&self, s: &mut Svg, dx: f64, dy: f64) {
        let at = |r: Rect| [r.x + dx, r.y + dy, r.w, r.h];
        for block in &self.layers {
            let b = block.rect;
            if block.cells.len() == 1 && block.cells[0].tone == block.tone {
                s.filled_box(at(b), BOX_CORNER, block.tone);
            } else {
                // Paint disjoint surfaces, even on a transparent inherited ground.
                s.ground(at(b), BOX_CORNER);
                for cell in &block.cells {
                    if svg::paint(cell.tone).is_none() {
                        continue;
                    }
                    let r = cell.rect;
                    let left = r.x == b.x;
                    let right = (r.x + r.w - b.w).abs() < 0.01;
                    let top = r.y == b.y;
                    let bottom = (r.y + r.h - b.y - b.h).abs() < 0.01;
                    let corners = [top && left, top && right, bottom && right, bottom && left];
                    s.cell(at(r), corners.map(|outer| if outer { BOX_CORNER } else { 0.0 }), cell.tone);
                }
                for rule in &block.rules {
                    s.raw(&format!(
                        r#"<line class="rule" x1="{}" y1="{}" x2="{}" y2="{}"/>"#,
                        n(rule.from.0 + dx),
                        n(rule.from.1 + dy),
                        n(rule.to.0 + dx),
                        n(rule.to.1 + dy)
                    ));
                }
                s.crease(&svg::rounded(at(b), [BOX_CORNER; 4]), block.tone);
            }
            for cell in &block.cells {
                cell.label.draw(s, dx, dy);
                if let Some(note) = &cell.note {
                    note.draw(s, dx, dy);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::testing::{Rng, line};
    use crate::source::parse;
    fn arranged(body: &str) -> Laid {
        layout(&parse(&format!("stack\ntitle: t\n{body}")).unwrap().into_stack())
    }

    #[test]
    fn unequal_groups_share_height_without_a_common_grid() {
        let l = arranged("row apps\n  group a: One\n    a1\n    a2\n    a3\n  group b: Two\n    b1\n    b2\n");
        let block = &l.layers[0];
        let c = &block.cells;
        let labels: Vec<_> = c.iter().map(|c| c.label.content.as_str()).collect();
        assert_eq!(labels, ["apps", "One", "a1", "a2", "a3", "Two", "b1", "b2"]);
        assert_eq!(c[0].rect.w, l.w);
        assert_eq!(c[1].rect.w, l.w / 2.0);
        assert_eq!(c[5].rect.x, l.w / 2.0);
        assert_eq!(c[6].rect.h, 1.5 * c[2].rect.h);
        assert_eq!(c[6].rect.h, c[7].rect.h);
        assert_eq!(c[7].rect.y + c[7].rect.h, l.h);
        assert_eq!(block.rules.len(), 7);
    }

    #[test]
    fn backgrounds_are_local_and_plain_can_clear_a_default() {
        let l = arranged("tone: good\nold [plain]\ngroup\n  row [accent]\n    a\n    b [plain]\n    c [muted]\n  d\nrow [plain]\n  e");
        assert_eq!(l.layers[0].tone, Tone::Good);
        let tones: Vec<_> = l.layers[1].cells.iter().map(|c| c.tone).collect();
        assert_eq!(tones, [Tone::Accent, Tone::Plain, Tone::Muted, Tone::Good]);
        assert_eq!(l.layers[2].tone, Tone::Plain);
    }

    #[test]
    fn wrapping_keeps_words_and_authored_breaks() {
        let word = "a_very_long_unbreakable_identifier";
        let l = arranged(&format!("row\n  a: {word}\n  b\n    label: first\n      second\n"));
        assert!(l.w > WRAP_W);
        assert_eq!(l.layers[0].cells[0].label.content, word);
        assert_eq!(l.layers[0].cells[1].label.content, "first\nsecond");
        let l = arranged(
            "group\n  row\n    x: a much longer name than fits on one line\n      note: a long note that also needs several lines of its own\n    y",
        );
        let cell = &l.layers[0].cells[0];
        assert_eq!(l.w, WRAP_W);
        assert!(cell.label.content.contains('\n'));
        assert!(cell.note.as_ref().unwrap().content.contains('\n'));
    }

    #[test]
    fn a_stack_is_as_wide_as_its_text_asks_for() {
        // Short names: the least width.
        assert_eq!(arranged("a\nb").w, MIN_W);
        assert_eq!(arranged("row\n  a\n  b").w, MIN_W);
        // A layer of its own never wraps, and the picture is no wider than the longest one.
        let name = "a layer whose name is somewhat longer than the rest";
        let l = arranged(&format!("a: {name}\nb"));
        assert!(l.w > MIN_W);
        assert_eq!(l.w, svg::block_width(name, Role::Name) + 2.0 * PAD_X);
        // Columns get the room their texts need on one line, rather than wrap at the least width.
        let l = arranged("row\n  a: Order history\n  b: Payments\n  c: Stock");
        assert!(MIN_W < l.w && l.w < WRAP_W, "{}", l.w);
        assert_eq!(l.layers[0].cells[0].label.content, "Order history");
    }

    #[test]
    fn random_columns_tile_the_block_and_keep_their_padding() {
        for seed in 0..100 {
            let mut rng = Rng::new(seed);
            let mut body = String::from("row\n");
            for i in 0..2 + rng.below(3) {
                body += "  group\n";
                for j in 0..=rng.below(4) {
                    body += &format!("    n{i}_{j}: several words for a label\n");
                    if rng.below(2) == 1 {
                        body += "      note: enough words to wrap the note across several lines\n";
                    }
                }
            }
            let l = arranged(&body);
            let block = &l.layers[0];
            let wraps = block.cells.iter().flat_map(|c| std::iter::once(&c.label).chain(&c.note)).any(|t| t.content.contains('\n'));
            assert!(!wraps || l.w >= WRAP_W, "seed {seed}: a text wraps at {}, with room to widen", l.w);
            let mut area = 0.0;
            for (i, c) in block.cells.iter().enumerate() {
                let r = c.rect;
                area += r.w * r.h;
                assert!(block.rect.grown(0.01).contains(&r));
                assert!(block.cells[..i].iter().all(|other| !other.rect.intersects(&r.grown(-0.01))));
                let inner = Rect { x: r.x + PAD_X, y: r.y + PAD_Y, w: r.w - 2.0 * PAD_X, h: r.h - 2.0 * PAD_Y }.grown(0.01);
                for t in std::iter::once(&c.label).chain(&c.note) {
                    assert!(inner.contains(&t.rect()), "seed {seed}: {t:?} outside {inner:?}");
                }
                if let Some(note) = &c.note {
                    assert!(!note.rect().intersects(&c.label.rect()));
                }
            }
            assert!((area - l.w * l.h).abs() < 0.01);
        }
    }

    #[test]
    fn random_stacks_keep_every_invariant() {
        let words = [
            "db",
            "a much longer layer name than the others",
            "x",
            "two\nlines",
            "the operating system",
            "a note that runs on well past the width that any of the layer labels here would need",
        ];
        let mut broken = vec![];
        for seed in 0..300 {
            let mut r = Rng::new(seed);
            let mut src = "stack\ntitle: t\n".to_string();
            for v in 0..=r.below(6) {
                src += &format!("n{v}\n{}", line(2, &format!("label: {}", r.pick(&words))));
                if r.below(2) == 0 {
                    src += &line(2, &format!("note: {}", r.pick(&words)));
                }
            }
            let l = layout(&parse(&src).unwrap().into_stack());
            let mut fail = |what: String| broken.push(format!("seed {seed}: {what}"));
            let picture = Rect { x: 0.0, y: 0.0, w: l.w, h: l.h };
            let texts = l.layers.iter().flat_map(|b| &b.cells).flat_map(|c| std::iter::once(&c.label).chain(&c.note));
            let widest = texts.map(|t| t.rect().w + 2.0 * PAD_X).fold(MIN_W, f64::max);
            if (l.w - widest).abs() > 0.01 {
                fail(format!("{} wide, where its text asks for {widest}", l.w));
            }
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
                let layer = &layer.cells[0];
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
