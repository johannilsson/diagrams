//! What the layouts place, before it is drawn: boxes, and text by where it sits.

use crate::model::Tone;
use crate::style;
use crate::svg::{self, Svg};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
    /// With `by` more on every side.
    pub fn grown(&self, by: f64) -> Rect {
        Rect { x: self.x - by, y: self.y - by, w: self.w + 2.0 * by, h: self.h + 2.0 * by }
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
    End,
}

impl Anchor {
    pub fn svg(self) -> &'static str {
        match self {
            Anchor::Start => "start",
            Anchor::Middle => "middle",
            Anchor::End => "end",
        }
    }
}

/// A point: a flow's (0, 0) inside a compare, say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// What a text is for, which decides its size, its weight and its class
/// together, so the box it is measured in is the one it is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A compare panel's title.
    Heading,
    /// A line's stop's label, or the label at either end of its track.
    Stop,
    /// What a node or a stack's layer is called.
    Name,
    /// A node's tag, in capitals.
    Tag,
    /// A group's title.
    Group,
    Note,
    /// A compare panel's footer, in its tone.
    Foot(Tone),
    /// A sequence's frame's keyword: `loop`, `opt`, `alt`.
    Keyword,
    /// A sequence's message's label, when a frame's steps happen, or the text
    /// beside one end of a flow's edge, in its tone.
    Label(Tone),
}

impl Role {
    pub fn size(self) -> f64 {
        match self {
            Role::Heading => style::TITLE,
            Role::Stop | Role::Name => style::LABEL,
            Role::Tag => style::TAG,
            Role::Group => style::GROUP,
            Role::Note | Role::Foot(_) | Role::Keyword | Role::Label(_) => style::NOTE,
        }
    }

    /// Whether its class sets a weight of 600 or more, which `svg::text_width`
    /// measures wider.
    pub fn bold(self) -> bool {
        match self {
            Role::Heading | Role::Stop | Role::Name | Role::Tag | Role::Group | Role::Foot(_) | Role::Keyword => true,
            Role::Note => false,
            Role::Label(tone) => svg::paint(tone).is_some(),
        }
    }

    pub fn class(self) -> String {
        match self {
            Role::Heading | Role::Stop | Role::Keyword => "title".to_string(),
            Role::Name => "label".to_string(),
            Role::Tag => "tag".to_string(),
            Role::Group => "grp-title".to_string(),
            Role::Note => "note".to_string(),
            Role::Foot(tone) => format!("foot t-{}", svg::tone_class(tone)),
            Role::Label(tone) => format!("lbl t-{}", svg::tone_class(tone)),
        }
    }
}

/// A text as a layout places it: `x` its anchor, `y` the top of its first line.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub x: f64,
    pub y: f64,
    pub content: String,
    pub role: Role,
    pub anchor: Anchor,
}

impl Text {
    /// The box the text takes, as `svg::block_width` measures it.
    pub fn rect(&self) -> Rect {
        let (w, h) = svg::block_size(&self.content, self.role);
        let x = match self.anchor {
            Anchor::Start => self.x,
            Anchor::Middle => self.x - w / 2.0,
            Anchor::End => self.x - w,
        };
        Rect { x, y: self.y, w, h }
    }

    /// Draws it, moved by (dx, dy).
    pub fn draw(&self, s: &mut Svg, dx: f64, dy: f64) {
        s.text(self.x + dx, self.y + dy, &self.content, self.role, self.anchor);
    }
}

/// What a kind lays out from (0, 0): its size, and how to draw it anywhere.
pub trait Picture {
    fn size(&self) -> (f64, f64);
    /// Draws it moved by (dx, dy).
    fn draw(&self, s: &mut Svg, dx: f64, dy: f64);
}

/// For the layouts' random tests.
#[cfg(test)]
pub mod testing {
    /// A line of a source, `what` indented by `indent`; its further lines go on under it.
    pub fn line(indent: usize, what: &str) -> String {
        let pad = " ".repeat(indent);
        format!("{pad}{}\n", what.replace('\n', &format!("\n{pad}  ")))
    }

    /// A small deterministic generator: Knuth's MMIX linear congruential one.
    pub struct Rng(u64);

    const MUL: u64 = 6_364_136_223_846_793_005;
    const INC: u64 = 1_442_695_040_888_963_407;

    impl Rng {
        pub fn new(seed: u64) -> Rng {
            Rng(seed.wrapping_mul(MUL).wrapping_add(INC))
        }

        /// A number below `n`.
        pub fn below(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_mul(MUL).wrapping_add(INC);
            ((self.0 >> 33) % n as u64) as usize
        }

        pub fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
            of[self.below(of.len())]
        }
    }
}
