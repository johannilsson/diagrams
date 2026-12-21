//! What the layouts place, before it is drawn: boxes, and text by where it sits.

use crate::svg;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[cfg(test)]
impl Rect {
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
    pub fn contains(&self, o: &Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.x + o.w <= self.x + self.w && o.y + o.h <= self.y + self.h
    }
}

/// Which point of a text `Text::x` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
}

impl Anchor {
    pub fn svg(self) -> &'static str {
        match self {
            Anchor::Start => "start",
            Anchor::Middle => "middle",
        }
    }
}

/// A text as a layout places it: `x` its anchor, `y` the top of its first line.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub size: f64,
    pub bold: bool,
    pub anchor: Anchor,
}

impl Text {
    /// The box the text takes, as `svg::block_width` measures it.
    #[cfg(test)]
    pub fn rect(&self) -> Rect {
        let w = svg::block_width(&self.text, self.size, self.bold);
        let x = match self.anchor {
            Anchor::Start => self.x,
            Anchor::Middle => self.x - w / 2.0,
        };
        Rect { x, y: self.y, w, h: svg::block_height(&self.text, self.size) }
    }

    /// Draws it, moved by (dx, dy), in `class`.
    pub fn draw(&self, s: &mut svg::Svg, dx: f64, dy: f64, class: &str) {
        s.text(self.x + dx, self.y + dy, &self.text, self.size, self.anchor.svg(), class);
    }
}

/// A small deterministic generator, for the layouts' random tests.
#[cfg(test)]
pub struct Rng(u64);

#[cfg(test)]
impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407))
    }
    /// A number below `n`.
    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as usize
    }
    pub fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}
