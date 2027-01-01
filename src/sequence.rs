//! `sequence`: the nodes side by side, a lifeline down from each, and the messages
//! between them as rows, in the order they are sent. A frame is a box around the
//! rows of its steps, and a note a row of its own, over the lifelines it is about.
//!
//! The columns come first. Everything that needs room between two lifelines says
//! how much (`Need`), and the gaps widen until all of them have it; then the rows
//! go down the page, each below the one before.
//!
//! A long text is broken first, so that it does not push two lifelines apart. Once the
//! lifelines are placed, one that has more room than that is broken to the room it has.

use crate::geom::{Anchor, Picture, Rect, Role, Text};
use crate::model::{self, Face, Frame, LineStyle, Marks, Message, Remark, Shape, Step, Tone};
use crate::node;
use crate::shaft::{self, Shaft};
use crate::sheet::{self, Sheet};
use crate::style::{GROUP_CORNER, OUTLINE_DASH, TURN_CORNER};
use crate::svg::{self, Svg};

/// Between two participants' boxes.
const BOX_GAP: f64 = 28.0;
/// The least room between a lifeline and a label or a frame's border beside it.
const CLEAR: f64 = 14.0;
/// Between two rows.
const ROW_GAP: f64 = 12.0;
/// The room an arrow needs above and below, its head included.
const HEAD: f64 = 7.0;
/// From the bottom of a message's label to its arrow.
const LABEL_LIFT: f64 = 7.0;
/// A message from a participant to itself: how far out it goes, and how far down.
const BACK_W: f64 = 28.0;
const BACK_H: f64 = 20.0;
const BACK_LABEL: f64 = 8.0;
/// From a frame's border to what it holds: a lifeline, a label, another frame.
const INSET: f64 = 16.0;
/// From a frame's border to its keyword, and from that to its condition.
const TITLE_PAD: f64 = 10.0;
/// From the top of a frame or a branch to its condition, and from that to its first row.
const TITLE_TOP: f64 = 9.0;
const TITLE_BELOW: f64 = 14.0;
/// The lifelines run this far past the boxes before the first row, and past the last one.
const LEAD: f64 = 18.0;
/// How far a note over several lifelines goes past the first and the last.
const NOTE_OUT: f64 = 20.0;
/// Between a lifeline and the text it stops for.
const CUT: f64 = 5.0;
/// A piece of a lifeline up to this long is not drawn between two texts or notes: any
/// shorter than `ROW_GAP`, give or take rounding.
const SPECK: f64 = ROW_GAP - 0.01;

/// A sequence laid out from (0, 0).
pub struct Laid {
    w: f64,
    h: f64,
    participants: Vec<Participant>,
    arrows: Vec<Arrow>,
    /// Each before the frames inside it.
    frames: Vec<LaidFrame>,
    notes: Vec<Sheet>,
}

struct Participant {
    rect: Rect,
    face: Face,
    /// Where its lifeline is.
    x: f64,
    lifeline: Vec<Run>,
}

/// A piece of a lifeline, which stops above a text or a note and goes on below it.
#[derive(Debug, Clone, Copy)]
struct Run {
    top: f64,
    bottom: f64,
}

struct Arrow {
    way: Way,
    tone: Tone,
    style: LineStyle,
    label: Option<Text>,
}

/// Where an arrow runs.
#[derive(Debug, Clone, Copy)]
enum Way {
    /// From one lifeline to another, level.
    Across { from: f64, to: f64, y: f64 },
    /// Out from a lifeline and back to it.
    Back { x: f64, top: f64, bottom: f64 },
}

struct LaidFrame {
    rect: Rect,
    /// The border's.
    tone: Tone,
    keyword: Text,
    /// From top to bottom; together they fill the frame.
    branches: Vec<LaidBranch>,
}

struct LaidBranch {
    top: f64,
    bottom: f64,
    /// The tint behind it, when it is not the whole frame's.
    tint: Option<Tone>,
    when: Text,
}

/// Lifelines `from` and `to`, which is right of it, are at least `by` apart.
struct Need {
    from: usize,
    to: usize,
    by: f64,
}

/// A place beside lifeline `of`, `by` away.
#[derive(Clone, Copy)]
struct Reach {
    of: usize,
    by: f64,
}

/// How wide a frame is, before the lifelines are placed.
struct Extent {
    /// The first and the last participant in it.
    lo: usize,
    hi: usize,
    /// From lifeline `lo` left to its border: more the more frames it holds.
    out: f64,
    /// Its right border is at the furthest of these.
    reach: Vec<Reach>,
}

impl Extent {
    fn left(&self, xs: &[f64]) -> f64 {
        xs[self.lo] - self.out
    }

    fn right(&self, xs: &[f64]) -> f64 {
        self.reach.iter().map(|r| xs[r.of] + r.by).fold(f64::NEG_INFINITY, f64::max)
    }
}

/// A step, with each frame's extent.
enum Measured<'a> {
    Message(&'a Message),
    Frame { frame: &'a Frame, extent: Extent, branches: Vec<Vec<Measured<'a>>> },
    Remark(&'a Remark),
}

fn text(content: &str, role: Role, anchor: Anchor) -> Text {
    Text { x: 0.0, y: 0.0, content: content.to_string(), role, anchor }
}

/// `content` with its long lines broken, where it has `room`.
fn broken(content: &str, role: Role, room: f64) -> String {
    svg::broken(content, role, node::LONGEST.max(room))
}

/// A message's label, where there is `room` for it between the lifelines.
fn label_of(m: &Message, room: f64) -> Option<Text> {
    let anchor = if m.from == m.to { Anchor::Start } else { Anchor::Middle };
    let role = Role::Label(m.tone);
    m.label.as_deref().map(|l| text(&broken(l, role, room), role, anchor))
}

/// How far right of its lifeline a message to itself reaches, label and all.
fn back_reach(m: &Message) -> f64 {
    BACK_W + label_of(m, 0.0).map_or(0.0, |l| BACK_LABEL + l.rect().w)
}

/// A note's text, where there is `room` for it on the sheet.
fn note_text(r: &Remark, room: f64) -> String {
    broken(&r.text, Role::Note, room)
}

/// How far a note goes left of its first lifeline, and right of its last.
fn note_out(r: &Remark) -> f64 {
    if r.from == r.to { sheet::size(&note_text(r, 0.0)).0 / 2.0 } else { NOTE_OUT }
}

fn keyword_of(f: &Frame) -> Text {
    text(f.keyword(), Role::Keyword, Anchor::Start)
}

/// When a branch happens, where there is `room` for it in the frame.
fn when_of(b: &model::Branch, room: f64) -> Text {
    let role = Role::Label(b.tone);
    text(&broken(&b.when, role, room), role, Anchor::Start)
}

/// From a frame's left border to where its conditions start, one below the other.
fn when_at(f: &Frame) -> f64 {
    TITLE_PAD + keyword_of(f).rect().w + TITLE_PAD
}

/// Measures the steps, and adds the room they need between lifelines, of which there are `count`.
fn measure<'a>(steps: &'a [Step], count: usize, needs: &mut Vec<Need>) -> Vec<Measured<'a>> {
    let mut out = vec![];
    for step in steps {
        out.push(match step {
            Step::Message(m) => {
                let (lo, hi) = (m.from.min(m.to), m.from.max(m.to));
                if lo < hi {
                    let label = label_of(m, 0.0).map_or(0.0, |l| l.rect().w);
                    needs.push(Need { from: lo, to: hi, by: label + 2.0 * CLEAR });
                } else if lo + 1 < count {
                    needs.push(Need { from: lo, to: lo + 1, by: back_reach(m) + CLEAR });
                }
                Measured::Message(m)
            }
            Step::Frame(frame) => {
                let branches: Vec<Vec<Measured>> = frame.branches().iter().map(|b| measure(&b.steps, count, needs)).collect();
                let extent = extent(branches.iter().flatten());
                Measured::Frame { frame, extent, branches }
            }
            Step::Remark(r) => {
                let out = note_out(r);
                if r.from < r.to {
                    needs.push(Need { from: r.from, to: r.to, by: sheet::size(&note_text(r, 0.0)).0 - 2.0 * out });
                }
                if r.from > 0 {
                    needs.push(Need { from: r.from - 1, to: r.from, by: out + CLEAR });
                }
                if r.to + 1 < count {
                    needs.push(Need { from: r.to, to: r.to + 1, by: out + CLEAR });
                }
                Measured::Remark(r)
            }
        });
    }
    line_up(&mut out);
    for step in &mut out {
        if let Measured::Frame { frame, extent, .. } = step {
            let when = frame.branches().iter().map(|b| when_of(b, 0.0).rect().w).fold(0.0, f64::max);
            extent.reach.push(Reach { of: extent.lo, by: when_at(frame) + when + TITLE_PAD - extent.out });
            if extent.lo > 0 {
                needs.push(Need { from: extent.lo - 1, to: extent.lo, by: extent.out + CLEAR });
            }
            if extent.hi + 1 < count {
                needs.extend(extent.reach.iter().map(|r| Need { from: r.of, to: extent.hi + 1, by: r.by + CLEAR }));
            }
        }
    }
    out
}

/// Frames among the same steps that start at one lifeline have their left borders in line: as
/// far out as the one that holds the most there.
fn line_up(steps: &mut [Measured]) {
    let outs: Vec<Reach> = steps
        .iter()
        .filter_map(|s| match s {
            Measured::Frame { extent, .. } => Some(Reach { of: extent.lo, by: extent.out }),
            _ => None,
        })
        .collect();
    for step in steps {
        if let Measured::Frame { extent, .. } = step {
            extent.out = outs.iter().filter(|o| o.of == extent.lo).map(|o| o.by).fold(extent.out, f64::max);
        }
    }
}

/// The extent of a frame around `steps`, but for what its own texts need.
fn extent<'a>(steps: impl Iterator<Item = &'a Measured<'a>>) -> Extent {
    let mut e = Extent { lo: usize::MAX, hi: 0, out: INSET, reach: vec![] };
    // How far left of a lifeline each frame and note in it goes. Only those at the
    // first one count: any other keeps clear of the lifeline before its own.
    let mut outs: Vec<Reach> = vec![];
    for step in steps {
        match step {
            Measured::Message(m) => {
                (e.lo, e.hi) = (e.lo.min(m.from).min(m.to), e.hi.max(m.from).max(m.to));
                if m.from == m.to {
                    e.reach.push(Reach { of: m.from, by: back_reach(m) + INSET });
                }
            }
            Measured::Frame { extent: inner, .. } => {
                (e.lo, e.hi) = (e.lo.min(inner.lo), e.hi.max(inner.hi));
                outs.push(Reach { of: inner.lo, by: inner.out + INSET });
                e.reach.extend(inner.reach.iter().map(|r| Reach { of: r.of, by: r.by + INSET }));
            }
            Measured::Remark(r) => {
                (e.lo, e.hi) = (e.lo.min(r.from), e.hi.max(r.to));
                outs.push(Reach { of: r.from, by: note_out(r) + INSET });
                e.reach.push(Reach { of: r.to, by: note_out(r) + INSET });
            }
        }
    }
    e.out = outs.iter().filter(|o| o.of == e.lo).map(|o| o.by).fold(e.out, f64::max);
    e.reach.push(Reach { of: e.hi, by: INSET });
    e
}

/// Where each lifeline is, the first at 0. The narrowest needs first; a wider one
/// that is still short widens the gaps it spans evenly.
fn columns(count: usize, mut needs: Vec<Need>) -> Vec<f64> {
    needs.sort_by_key(|n| n.to - n.from);
    let mut gaps = vec![0.0; count - 1];
    for n in needs {
        let span = &mut gaps[n.from..n.to];
        let short = n.by - span.iter().sum::<f64>();
        if short > 0.0 {
            let each = short / span.len() as f64;
            for g in span {
                *g += each;
            }
        }
    }
    let mut xs = vec![0.0];
    for g in gaps {
        xs.push(xs[xs.len() - 1] + g);
    }
    xs
}

/// The rows, going down the page.
struct Rows<'a> {
    xs: &'a [f64],
    arrows: Vec<Arrow>,
    frames: Vec<LaidFrame>,
    notes: Vec<Sheet>,
}

impl Rows<'_> {
    /// Places the steps from `y` down, and gives where the last one ends.
    fn steps(&mut self, steps: &[Measured], mut y: f64) -> f64 {
        for (i, step) in steps.iter().enumerate() {
            let top = if i == 0 { y } else { y + ROW_GAP };
            y = match step {
                Measured::Message(m) => self.message(m, top),
                Measured::Frame { frame, extent, branches } => self.frame(frame, extent, branches, top),
                Measured::Remark(r) => self.note(r, top),
            };
        }
        y
    }

    fn message(&mut self, m: &Message, top: f64) -> f64 {
        let (from, to) = (self.xs[m.from], self.xs[m.to]);
        let mut label = label_of(m, (to - from).abs() - 2.0 * CLEAR);
        let label_h = label.as_ref().map_or(0.0, |l| l.rect().h);
        let (way, bottom) = if m.from == m.to {
            // The label beside it, both about one middle.
            let h = label_h.max(BACK_H);
            let mid = top + h / 2.0;
            if let Some(l) = &mut label {
                (l.x, l.y) = (from + BACK_W + BACK_LABEL, mid - label_h / 2.0);
            }
            (Way::Back { x: from, top: mid - BACK_H / 2.0, bottom: mid + BACK_H / 2.0 }, top + h + HEAD)
        } else {
            let y = if let Some(l) = &mut label {
                (l.x, l.y) = (f64::midpoint(from, to), top);
                top + label_h + LABEL_LIFT
            } else {
                top + HEAD
            };
            (Way::Across { from, to, y }, y + HEAD)
        };
        self.arrows.push(Arrow { way, tone: m.tone, style: m.style, label });
        bottom
    }

    fn note(&mut self, r: &Remark, top: f64) -> f64 {
        let (left, right) = (self.xs[r.from] - note_out(r), self.xs[r.to] + note_out(r));
        let text = note_text(r, right - left - 2.0 * sheet::PAD_X);
        let rect = Rect { x: left, y: top, w: right - left, h: sheet::size(&text).1 };
        self.notes.push(Sheet::new(&text, r.tone, rect));
        top + rect.h
    }

    fn frame(&mut self, frame: &Frame, extent: &Extent, inner: &[Vec<Measured>], top: f64) -> f64 {
        let (left, right) = (extent.left(self.xs), extent.right(self.xs));
        let mut keyword = keyword_of(frame);
        (keyword.x, keyword.y) = (left + TITLE_PAD, top + TITLE_TOP);
        // A frame of one branch has that one's tone; an `alt` tints each of its own.
        let (tone, tinted) = match frame {
            Frame::Loop(b) | Frame::Opt(b) => (b.tone, false),
            Frame::Alt(_) => (Tone::Plain, true),
        };
        // Its place is before the frames inside it, which are placed first.
        let at = self.frames.len();
        let mut y = top;
        let mut branches = vec![];
        for (b, steps) in frame.branches().iter().zip(inner) {
            let mut when = when_of(b, right - left - when_at(frame) - TITLE_PAD);
            (when.x, when.y) = (left + when_at(frame), y + TITLE_TOP);
            let bottom = self.steps(steps, y + TITLE_TOP + when.rect().h + TITLE_BELOW) + INSET - HEAD;
            branches.push(LaidBranch { top: y, bottom, tint: tinted.then_some(b.tone), when });
            y = bottom;
        }
        self.frames.insert(at, LaidFrame { rect: Rect { x: left, y: top, w: right - left, h: y - top }, tone, keyword, branches });
        y
    }
}

/// A lifeline at `x` from `top` to `bottom`, stopping for each of `stops` it would
/// run through. Those are in order down the page. A piece too short to read as a line is
/// left out. No arrow meets such a piece, as an arrow has more room than that around it.
fn lifeline(x: f64, top: f64, bottom: f64, stops: &[Rect]) -> Vec<Run> {
    let mut runs = vec![];
    let mut from = top;
    for s in stops.iter().filter(|s| s.x < x && x < s.x + s.w) {
        if s.y - from > SPECK {
            runs.push(Run { top: from, bottom: s.y });
        }
        from = from.max(s.y + s.h);
    }
    runs.push(Run { top: from, bottom });
    runs
}

pub fn layout(sequence: &model::Sequence) -> Laid {
    let faces = &sequence.participants;
    let natural: Vec<(f64, f64)> = faces.iter().map(node::size).collect();
    let boxes_h = natural.iter().map(|s| s.1).fold(0.0, f64::max);
    // One height, but for a diamond, which keeps its proportions; a taller pill's
    // ends are wider.
    let sizes: Vec<(f64, f64)> = faces
        .iter()
        .zip(&natural)
        .map(|(f, &(w, h))| match f.shape {
            Shape::Box | Shape::Cylinder => (w, boxes_h),
            Shape::Round => (w + boxes_h - h, boxes_h),
            Shape::Diamond => (w, h),
        })
        .collect();

    let mut needs: Vec<Need> =
        sizes.windows(2).enumerate().map(|(i, s)| Need { from: i, to: i + 1, by: f64::midpoint(s[0].0, s[1].0) + BOX_GAP }).collect();
    let steps = measure(&sequence.steps, faces.len(), &mut needs);
    let mut xs = columns(faces.len(), needs);
    // Everything right of 0: the boxes, and the left borders of frames and notes.
    let borders = steps.iter().filter_map(|s| match s {
        Measured::Message(_) => None,
        Measured::Frame { extent, .. } => Some(extent.left(&xs)),
        Measured::Remark(r) => Some(xs[r.from] - note_out(r)),
    });
    let left = xs.iter().zip(&sizes).map(|(x, s)| x - s.0 / 2.0).chain(borders).fold(f64::INFINITY, f64::min);
    for x in &mut xs {
        *x -= left;
    }

    let mut rows = Rows { xs: &xs, arrows: vec![], frames: vec![], notes: vec![] };
    let h = rows.steps(&steps, boxes_h + LEAD) + LEAD - HEAD;
    let Rows { arrows, frames, notes, .. } = rows;

    let texts: Vec<Rect> =
        arrows.iter().filter_map(|a| a.label.as_ref()).chain(frames.iter().flat_map(LaidFrame::texts)).map(Text::rect).collect();
    // Lifelines keep a little off a text, and end at a note's border.
    let mut stops: Vec<Rect> = texts
        .iter()
        .map(|t| Rect { x: t.x - CUT, y: t.y - CUT, w: t.w + 2.0 * CUT, h: t.h + 2.0 * CUT })
        .chain(notes.iter().map(|n| n.rect))
        .collect();
    stops.sort_by(|a, b| a.y.total_cmp(&b.y));
    let participants: Vec<Participant> = faces
        .iter()
        .zip(&xs)
        .zip(&sizes)
        .map(|((face, &x), &(w, fh))| Participant {
            rect: Rect { x: x - w / 2.0, y: boxes_h - fh, w, h: fh },
            face: face.clone(),
            x,
            lifeline: lifeline(x, boxes_h, h, &stops),
        })
        .collect();
    // A message to itself without a label goes out no further than its participant's box.
    let rects = participants.iter().map(|p| p.rect).chain(frames.iter().map(|f| f.rect)).chain(notes.iter().map(|n| n.rect)).chain(texts);
    let w = rects.map(|r| r.x + r.w).fold(0.0, f64::max);
    Laid { w, h, participants, arrows, frames, notes }
}

impl LaidFrame {
    fn texts(&self) -> impl Iterator<Item = &Text> {
        std::iter::once(&self.keyword).chain(self.branches.iter().map(|b| &b.when))
    }
}

impl Way {
    /// Its line, moved by (dx, dy): the head's tip is on the lifeline.
    fn shaft(self, dx: f64, dy: f64) -> Shaft {
        let (px, py) = (|v: f64| svg::n(v + dx), |v: f64| svg::n(v + dy));
        match self {
            Way::Across { from, to, y } => {
                let end = shaft::line_end((to, y), (from, y));
                Shaft { d: format!("M{} {}H{}", px(from), py(y), px(end.0)), length: shaft::apart((from, y), end), joins: Marks::NONE }
            }
            Way::Back { x, top, bottom } => {
                let last = (x + BACK_W - TURN_CORNER, bottom);
                let end = shaft::line_end((x, bottom), last);
                let (out, turn, r) = (px(x + BACK_W), px(x + BACK_W - TURN_CORNER), svg::n(TURN_CORNER));
                let d = format!(
                    "M{} {}H{turn}A{r} {r} 0 0 1 {out} {}V{}A{r} {r} 0 0 1 {turn} {}H{}",
                    px(x),
                    py(top),
                    py(top + TURN_CORNER),
                    py(bottom - TURN_CORNER),
                    py(bottom),
                    px(end.0)
                );
                let down = bottom - top - 2.0 * TURN_CORNER;
                let length = (BACK_W - TURN_CORNER) + 2.0 * shaft::corner_length(TURN_CORNER) + down + shaft::apart(last, end);
                Shaft { d, length, joins: Marks::NONE }
            }
        }
    }
}

impl Picture for Laid {
    fn size(&self) -> (f64, f64) {
        (self.w, self.h)
    }

    fn draw(&self, s: &mut Svg, dx: f64, dy: f64) {
        let l = self;
        // A frame stands on one ground with all that is in it, so that its tint is
        // even; a label in no frame has a patch of its own.
        let framed = |r: &Rect| l.frames.iter().any(|f| f.rect != *r && f.rect.contains(r));
        for r in l.arrows.iter().filter_map(|a| a.label.as_ref()).map(Text::rect).filter(|r| !framed(r)) {
            s.patch([r.x + dx, r.y + dy, r.w, r.h]);
        }
        for f in &l.frames {
            let r = f.rect;
            let at = [r.x + dx, r.y + dy, r.w, r.h];
            // One in another has no ground of its own, unless it is tinted: its tint is not
            // laid over the other's, where the two would be too dark for the texts.
            let inner = framed(&r);
            let tinted = |tone: Tone| svg::paint(tone).is_some();
            if !inner || tinted(f.tone) {
                s.ground(at, GROUP_CORNER);
            }
            for b in &f.branches {
                if let Some(tone) = b.tint.filter(|t| tinted(*t)) {
                    let band = [r.x + dx, b.top + dy, r.w, b.bottom - b.top];
                    let corners = [b.top == r.y, b.bottom == r.y + r.h].map(|end| if end { GROUP_CORNER } else { 0.0 });
                    if inner {
                        s.band_ground(band, corners);
                    }
                    s.band(band, corners, tone);
                }
            }
            s.border(at, GROUP_CORNER, f.tone);
            for b in &f.branches[1..] {
                let y = svg::n(b.top + dy);
                s.raw(&format!(
                    r#"<path class="rule" d="M{} {y}H{}" stroke-dasharray="{OUTLINE_DASH}"/>"#,
                    svg::n(r.x + dx),
                    svg::n(r.x + r.w + dx)
                ));
            }
        }
        for p in &l.participants {
            let x = svg::n(p.x + dx);
            let runs: Vec<String> = p.lifeline.iter().map(|r| format!("M{x} {}V{}", svg::n(r.top + dy), svg::n(r.bottom + dy))).collect();
            s.raw(&format!(r#"<path class="rule" d="{}"/>"#, runs.join("")));
        }
        for a in &l.arrows {
            s.arrow(&a.way.shaft(dx, dy), a.tone, a.style, Marks::default());
        }
        for p in &l.participants {
            node::draw(&p.face, &p.rect, s, dx, dy);
        }
        for t in l.arrows.iter().filter_map(|a| a.label.as_ref()).chain(l.frames.iter().flat_map(LaidFrame::texts)) {
            t.draw(s, dx, dy);
        }
        for n in &l.notes {
            n.draw(s, dx, dy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::testing::{Rng, line};
    use crate::source::parse;

    const WORDS: [&str; 6] = ["ok", "a much longer label than the others", "x", "two\nlines", "GET /orders/42", "every 2 s"];
    const TONES: [&str; 6] = ["plain", "accent", "good", "bad", "muted", "warn"];

    /// One to four steps among `n` participants, indented by `at`, frames in them up to
    /// `depth` deep.
    fn random_steps(r: &mut Rng, n: usize, depth: usize, at: usize) -> String {
        let mut out = String::new();
        // A frame's first line: its text can have several, so it is a label.
        let frame = |word: &str, tone: &str, when: &str| {
            format!("{}{}", line(at, &format!("{word} [{tone}]")), line(at + 2, &format!("label: {when}")))
        };
        for _ in 0..=r.below(4) {
            let tone = r.pick(&TONES);
            // Now and then a call, its reply and another call, which seldom follow by chance.
            if n > 1 && r.below(5) == 0 {
                let (a, b) = (r.below(n - 1), n - 1);
                for (from, arrow, to) in [(a, "->", b), (b, "..>", a), (a, "->", b)] {
                    out += &line(at, &format!("n{from} {arrow} n{to} [{tone}]: {}", r.pick(&WORDS)));
                }
            }
            match r.below(if depth == 0 { 7 } else { 10 }) {
                k @ 0..=5 => {
                    let label = if k == 0 { String::new() } else { format!(": {}", r.pick(&WORDS)) };
                    out += &line(at, &format!("n{} {} n{} [{tone}]{label}", r.below(n), r.pick(&["->", "..>"]), r.below(n)));
                }
                6 => {
                    let over = if r.below(2) == 0 { format!("n{}", r.below(n)) } else { format!("n{}, n{}", r.below(n), r.below(n)) };
                    out += &line(at, &format!("note over {over} [{tone}]: {}", r.pick(&WORDS)));
                }
                k @ (7 | 8) => {
                    out += &frame(if k == 7 { "loop" } else { "opt" }, tone, r.pick(&WORDS));
                    out += &random_steps(r, n, depth - 1, at + 2);
                }
                _ => {
                    for i in 0..2 + r.below(2) {
                        let (when, tone) = (r.pick(&WORDS), r.pick(&TONES));
                        out += &frame(if i == 0 { "alt" } else { "else" }, tone, when);
                        out += &random_steps(r, n, depth - 1, at + 2);
                    }
                }
            }
        }
        out
    }

    fn random_sequence(seed: u64) -> String {
        let mut r = Rng::new(seed);
        let n = 1 + r.below(5);
        // Now and then frames so deep that their borders need room beside a lifeline.
        let depth = if r.below(4) == 0 { 7 } else { 0 };
        let mut deep: String = (0..depth).map(|d| line(2 * d, "loop: x")).collect();
        deep += &line(2 * depth, &format!("n{} -> n{}", r.below(n), r.below(n)));
        let mut src = format!("sequence\ntitle: t\n{}{deep}", random_steps(&mut r, n, 3, 0));
        for i in 0..n {
            let (label, shape) = (r.pick(&WORDS), r.pick(&["box", "round", "diamond", "cylinder"]));
            src += &format!("n{i} [{shape}]\n{}", line(2, &format!("label: {label}")));
            if r.below(2) == 0 {
                src += "  tag: service\n";
            }
        }
        src
    }

    /// What one frame of the model holds, by index: messages in the order they
    /// happen, frames each before the ones inside it.
    #[derive(Default)]
    struct Holds {
        messages: Vec<usize>,
        frames: Vec<usize>,
        notes: Vec<usize>,
    }

    /// A note of the model, and how many messages come before it.
    struct NoteAt<'a> {
        note: &'a Remark,
        after: usize,
    }

    /// Fills in each frame's `Holds`, and collects the messages and the notes.
    fn walk<'a>(
        steps: &'a [Step],
        around: &mut Vec<usize>,
        messages: &mut Vec<&'a Message>,
        notes: &mut Vec<NoteAt<'a>>,
        holds: &mut Vec<Holds>,
    ) {
        for s in steps {
            match s {
                Step::Message(m) => {
                    for &f in around.iter() {
                        holds[f].messages.push(messages.len());
                    }
                    messages.push(m);
                }
                Step::Frame(f) => {
                    let i = holds.len();
                    for &f in around.iter() {
                        holds[f].frames.push(i);
                    }
                    holds.push(Holds::default());
                    around.push(i);
                    for b in f.branches() {
                        walk(&b.steps, around, messages, notes, holds);
                    }
                    around.pop();
                }
                Step::Remark(note) => {
                    for &f in around.iter() {
                        holds[f].notes.push(notes.len());
                    }
                    notes.push(NoteAt { note, after: messages.len() });
                }
            }
        }
    }

    /// The box an arrow is drawn in, its head included.
    fn arrow_rect(a: &Arrow) -> Rect {
        match a.way {
            Way::Across { from, to, y } => Rect { x: from.min(to), y: y - HEAD, w: (to - from).abs(), h: 2.0 * HEAD },
            Way::Back { x, top, bottom } => Rect { x, y: top, w: BACK_W, h: bottom + HEAD - top },
        }
    }

    /// `o` is inside `r`, at least `by` from its border, give or take rounding.
    fn holds(r: &Rect, o: &Rect, by: f64) -> bool {
        let by = by - 0.01;
        Rect { x: r.x + by, y: r.y + by, w: r.w - 2.0 * by, h: r.h - 2.0 * by }.contains(o)
    }

    /// The steps of a picture, taken in the order they are written.
    struct Placed<'a> {
        arrows: std::slice::Iter<'a, Arrow>,
        frames: std::slice::Iter<'a, LaidFrame>,
        notes: std::slice::Iter<'a, Sheet>,
    }

    impl Placed<'_> {
        /// Where a step starts and ends, its label included. Collects each gap in it.
        fn span(&mut self, step: &Step, gaps: &mut Vec<f64>) -> Run {
            match step {
                Step::Message(_) => {
                    let a = self.arrows.next().expect("each message has an arrow");
                    let (r, label) = (arrow_rect(a), a.label.as_ref().map(Text::rect));
                    let top = label.map_or(r.y, |l| r.y.min(l.y));
                    let bottom = label.map_or(r.y + r.h, |l| (r.y + r.h).max(l.y + l.h + HEAD));
                    Run { top, bottom }
                }
                Step::Frame(f) => {
                    let rect = self.frames.next().expect("each frame is laid out").rect;
                    for b in f.branches() {
                        self.gaps(&b.steps, gaps);
                    }
                    Run { top: rect.y, bottom: rect.y + rect.h }
                }
                Step::Remark(_) => {
                    let rect = self.notes.next().expect("each note is laid out").rect;
                    Run { top: rect.y, bottom: rect.y + rect.h }
                }
            }
        }

        /// Collects the gap between each two steps that follow each other, in frames too.
        fn gaps(&mut self, steps: &[Step], gaps: &mut Vec<f64>) {
            let mut spans = vec![];
            for s in steps {
                spans.push(self.span(s, gaps));
            }
            gaps.extend(spans.windows(2).map(|w| w[1].top - w[0].bottom));
        }
    }

    /// The gaps between steps that are not `ROW_GAP`. Even rows have none: a gap says nothing
    /// about which messages belong together, because the source does not.
    fn uneven_gaps(steps: &[Step], l: &Laid) -> Vec<f64> {
        let mut gaps = vec![];
        Placed { arrows: l.arrows.iter(), frames: l.frames.iter(), notes: l.notes.iter() }.gaps(steps, &mut gaps);
        gaps.retain(|g| (g - ROW_GAP).abs() > 0.01);
        gaps
    }

    /// How far left each frame among `steps` reaches from the lifeline it starts at, and which
    /// one that is. Takes the frames in the order they are written, and checks those inside first.
    fn borders_in_line<'a>(steps: &[Step], frames: &mut impl Iterator<Item = &'a LaidFrame>, xs: &[f64]) -> bool {
        let mut left: Vec<Option<f64>> = vec![None; xs.len()];
        let mut in_line = true;
        for s in steps {
            if let Step::Frame(f) = s {
                let rect = frames.next().expect("each frame is laid out").rect;
                in_line &= f.branches().iter().all(|b| borders_in_line(&b.steps, frames, xs));
                let first = xs.iter().position(|x| *x > rect.x).expect("a frame holds a lifeline");
                in_line &= left[first].replace(rect.x).is_none_or(|x| (x - rect.x).abs() < 0.01);
            }
        }
        in_line
    }

    /// Each sequence in `golden/` with its rule, and whether the layout keeps it. One that it does
    /// not keep is known, not wanted: when a change mends it, say so here and in `golden/README.md`.
    #[test]
    fn golden_sequences_keep_their_rules() {
        type Rule = fn(&model::Sequence, &Laid) -> bool;
        let even: Rule = |s, l| uneven_gaps(&s.steps, l).is_empty();
        // No text pushes two lifelines further apart than the longest line that it may have.
        let close: Rule = |_, l| l.participants.windows(2).all(|p| p[1].x - p[0].x <= node::LONGEST + 2.0 * CLEAR);
        let pictures: [(&str, Rule, bool); 5] = [
            ("overlapping-jobs", even, true),
            ("sign-in", even, true),
            ("long-checkout", even, true),
            ("long-texts", close, true),
            // The loop holds the other two.
            ("frames-in-frames", |_, l| (l.frames[1].rect.x - l.frames[2].rect.x).abs() < 0.01, true),
        ];
        for (name, keeps, kept) in pictures {
            let path = format!("{}/golden/sequence-{name}.diagram", env!("CARGO_MANIFEST_DIR"));
            let model = parse(&std::fs::read_to_string(&path).expect(&path)).expect(&path).into_sequence();
            assert_eq!(keeps(&model, &layout(&model)), kept, "{name}: whether it keeps its rule, against the list");
        }
    }

    /// Whether `drawn` has the words of `source` and its line breaks, and has others only if
    /// `source` is wider than both `room` and `LONGEST`.
    fn breaks_as_it_should(source: &str, drawn: &Text, room: f64) -> bool {
        let wide = svg::block_width(source, drawn.role);
        let words = drawn.content.replace('\n', " ") == source.replace('\n', " ");
        let kept =
            source.lines().all(|l| drawn.content.replace('\n', " ").contains(l)) && drawn.content.lines().count() >= source.lines().count();
        words && kept && (drawn.content == source || wide > room.max(node::LONGEST))
    }

    #[test]
    fn a_frame_lines_up_only_with_those_that_start_where_it_does() {
        let steps = "opt: x\n  note over a, b: n\nloop: y\n  a -> b: m\nloop: z\n  b -> c: m\n";
        let l = layout(&parse(&format!("sequence\ntitle: t\n{steps}a: A\nb: B\nc: C\n")).unwrap().into_sequence());
        let outs: Vec<f64> = l.frames.iter().zip([0, 0, 1]).map(|(f, first)| l.participants[first].x - f.rect.x).collect();
        let wanted = [NOTE_OUT + INSET, NOTE_OUT + INSET, INSET];
        assert!(outs.iter().zip(wanted).all(|(o, w)| (o - w).abs() < 0.01), "{outs:?}, not {wanted:?}");
    }

    #[test]
    fn a_long_text_wraps_only_where_it_has_no_room() {
        const LONG: &str = "a label that is far too long for the gap between two boxes";
        let drawn = |steps: &str| {
            let l = layout(&parse(&format!("sequence\ntitle: t\n{steps}a: A\nb: B\nc: C\nd: D\ne: E\nf: F\n")).unwrap().into_sequence());
            let texts = l.arrows.iter().filter_map(|a| a.label.as_ref()).chain(l.notes.iter().map(|n| &n.text));
            texts.chain(l.frames.iter().map(|f| &f.branches[0].when)).map(|t| t.content.clone()).collect::<Vec<_>>()
        };
        for near in ["a -> b: ", "b ..> a: ", "a -> a: ", "f -> f: ", "note over a: ", "note over a, b: "] {
            let content = &drawn(&format!("{near}{LONG}\n"))[0];
            assert!(content.contains('\n') && content.replace('\n', " ") == LONG, "{near}{content:?}");
        }
        for far in ["a -> f: ", "f ..> a: ", "note over a, f: "] {
            assert_eq!(drawn(&format!("{far}{LONG}\n")), [LONG], "{far}");
        }
        assert!(drawn(&format!("loop: {LONG}\n  a -> b: x\n"))[1].contains('\n'));
        assert_eq!(drawn(&format!("loop: {LONG}\n  a -> f: x\n"))[1], LONG);
        assert_eq!(drawn("a -> f: two\n  lines\n"), ["two\nlines"], "a line break of the writer's stays");
    }

    #[test]
    fn random_sequences_keep_every_invariant() {
        let mut broken = vec![];
        for seed in 0..600 {
            let model = parse(&random_sequence(seed)).unwrap().into_sequence();
            let l = layout(&model);
            let mut fail = |what: String| broken.push(format!("seed {seed}: {what}"));
            let (mut messages, mut notes, mut held) = (vec![], vec![], vec![]);
            walk(&model.steps, &mut vec![], &mut messages, &mut notes, &mut held);
            assert_eq!((messages.len(), notes.len(), held.len()), (l.arrows.len(), l.notes.len(), l.frames.len()), "seed {seed}");
            let xs: Vec<f64> = l.participants.iter().map(|p| p.x).collect();
            let texts: Vec<Rect> = l
                .arrows
                .iter()
                .filter_map(|a| a.label.as_ref())
                .chain(l.frames.iter().flat_map(LaidFrame::texts))
                .map(Text::rect)
                .collect();
            let arrows: Vec<Rect> = l.arrows.iter().map(arrow_rect).collect();

            // Everything is inside the picture, and below the boxes, which stand apart.
            let picture = Rect { x: 0.0, y: 0.0, w: l.w, h: l.h };
            let boxes: Vec<Rect> = l.participants.iter().map(|p| p.rect).collect();
            let below = boxes.iter().map(|b| b.y + b.h).fold(0.0, f64::max);
            for r in texts.iter().chain(&arrows).chain(l.frames.iter().map(|f| &f.rect)).chain(l.notes.iter().map(|n| &n.rect)) {
                if !holds(&picture, r, 0.0) || r.y < below {
                    fail(format!("{r:?} is outside the picture, or not below the boxes"));
                }
            }
            for (i, b) in boxes.iter().enumerate() {
                if !holds(&picture, b, 0.0) || i > 0 && b.x < boxes[i - 1].x + boxes[i - 1].w + BOX_GAP - 0.01 {
                    fail(format!("box {i} {b:?} is outside the picture, or too near the one before"));
                }
            }

            let uneven = uneven_gaps(&model.steps, &l);
            if !uneven.is_empty() {
                fail(format!("gaps between steps that are not {ROW_GAP}: {uneven:?}"));
            }

            if !borders_in_line(&model.steps, &mut l.frames.iter(), &xs) {
                fail("frames that start at one lifeline have borders out of line".to_string());
            }

            // No text on another text, or on any arrow.
            for (i, t) in texts.iter().enumerate() {
                // Two that touch may overlap by a rounding.
                if texts[..i].iter().chain(&arrows).any(|o| t.grown(-0.01).intersects(o)) {
                    fail(format!("text {t:?} is on another text or an arrow"));
                }
            }

            // A note holds its text and touches nothing else, is between the messages it
            // was written between, and covers its own lifelines and no others.
            for (i, (laid, at)) in l.notes.iter().zip(&notes).enumerate() {
                let r = laid.rect;
                let room = if at.note.from == at.note.to { 0.0 } else { r.w - 2.0 * sheet::PAD_X };
                if !breaks_as_it_should(&at.note.text, &laid.text, room) {
                    fail(format!("note {i} {:?} is broken as {:?} with room for {room}", at.note.text, laid.text.content));
                }
                if !holds(&r, &laid.text.rect(), sheet::PAD_Y) {
                    fail(format!("note {i} {r:?} does not hold its text"));
                }
                if texts.iter().chain(&arrows).chain(l.notes[..i].iter().map(|n| &n.rect)).any(|o| r.intersects(o)) {
                    fail(format!("note {i} {r:?} is on a text, an arrow or another note"));
                }
                let (before, next) = (at.after.checked_sub(1).map(|j| arrows[j]), arrows.get(at.after));
                if before.is_some_and(|b| b.y + b.h > r.y) || next.is_some_and(|n| r.y + r.h > n.y) {
                    fail(format!("note {i} {r:?} is not after message {} and before the next", at.after));
                }
                for (j, x) in xs.iter().enumerate() {
                    let over = r.x < x + CLEAR - 0.01 && x - CLEAR + 0.01 < r.x + r.w;
                    if over != (at.note.from..=at.note.to).contains(&j) {
                        fail(format!("note {i} {r:?} and lifeline {j} at {x}: it is over {} to {}", at.note.from, at.note.to));
                    }
                }
            }

            // Each arrow joins its two lifelines, below the one before it, its label
            // clear of both; one to itself keeps clear of the next lifeline.
            for (i, (a, m)) in l.arrows.iter().zip(&messages).enumerate() {
                let r = arrows[i];
                let joins = match a.way {
                    Way::Across { from, to, .. } => m.from != m.to && from == xs[m.from] && to == xs[m.to],
                    Way::Back { x, .. } => m.from == m.to && x == xs[m.from],
                };
                if let (Some(t), Some(source)) = (&a.label, &m.label) {
                    let room = if m.from == m.to { 0.0 } else { (xs[m.from] - xs[m.to]).abs() - 2.0 * CLEAR };
                    if !breaks_as_it_should(source, t, room) {
                        fail(format!("arrow {i}'s label {source:?} is broken as {:?} with room for {room}", t.content));
                    }
                }
                if !joins {
                    fail(format!("arrow {i} {:?} does not join {} and {}", a.way, m.from, m.to));
                }
                if i > 0 && r.y < arrows[i - 1].y + arrows[i - 1].h + ROW_GAP - 0.01 {
                    fail(format!("arrow {i} is not below the one before it"));
                }
                let (lo, hi) = (xs[m.from.min(m.to)], if m.from == m.to { xs.get(m.to + 1).copied() } else { Some(xs[m.from.max(m.to)]) });
                if let Some(t) = a.label.as_ref().map(Text::rect)
                    && (t.x < lo + CLEAR - 0.01 || hi.is_some_and(|hi| t.x + t.w > hi - CLEAR + 0.01))
                {
                    fail(format!("arrow {i}'s label {t:?} is not between its lifelines {lo}, {hi:?}"));
                }
            }

            // A lifeline runs from its box to the bottom, runs through no text or
            // note, and is there where an arrow meets it.
            for (i, p) in l.participants.iter().enumerate() {
                let on = |t: &&Rect| t.x < xs[i] && xs[i] < t.x + t.w;
                let runs = &p.lifeline;
                if runs[0].top != p.rect.y + p.rect.h || runs[runs.len() - 1].bottom != l.h || runs.iter().any(|r| r.top >= r.bottom) {
                    fail(format!("lifeline {i} does not run from its box to the bottom: {runs:?}"));
                }
                if runs.iter().any(|r| r.bottom - r.top < ROW_GAP - 1.0 && r.bottom != l.h) {
                    fail(format!("lifeline {i} has a speck: {runs:?}"));
                }
                for t in texts.iter().chain(l.notes.iter().map(|n| &n.rect)).filter(on) {
                    if runs.iter().any(|r| r.top < t.y + t.h && t.y < r.bottom) {
                        fail(format!("lifeline {i} runs through {t:?}"));
                    }
                }
                for (a, m) in l.arrows.iter().zip(&messages) {
                    let ys = match a.way {
                        Way::Across { y, .. } => vec![y],
                        Way::Back { top, bottom, .. } => vec![top, bottom],
                    };
                    if (m.from == i || m.to == i) && !ys.iter().all(|y| runs.iter().any(|r| r.top <= *y && *y <= r.bottom)) {
                        fail(format!("lifeline {i} is not there where {:?} meets it", a.way));
                    }
                }
            }

            for (i, (f, held)) in l.frames.iter().zip(&held).enumerate() {
                // It holds its own messages, labels and frames, and keeps clear of all others.
                for (j, a) in l.arrows.iter().enumerate() {
                    for r in a.label.as_ref().map(Text::rect).iter().chain([&arrows[j]]) {
                        let mine = held.messages.contains(&j);
                        if if mine { !holds(&f.rect, r, INSET - HEAD) } else { f.rect.intersects(r) } {
                            fail(format!("frame {i} {:?} and message {j} {r:?}, which is {}in it", f.rect, if mine { "" } else { "not " }));
                        }
                    }
                }
                for (j, o) in l.frames.iter().enumerate().skip(i + 1) {
                    let mine = held.frames.contains(&j);
                    if if mine { !holds(&f.rect, &o.rect, INSET - HEAD) } else { f.rect.intersects(&o.rect) } {
                        fail(format!("frames {i} {:?} and {j} {:?}, which is {}in it", f.rect, o.rect, if mine { "" } else { "not " }));
                    }
                }
                for (j, n) in l.notes.iter().enumerate() {
                    let mine = held.notes.contains(&j);
                    if if mine { !holds(&f.rect, &n.rect, INSET - HEAD) } else { f.rect.intersects(&n.rect) } {
                        fail(format!("frame {i} {:?} and note {j} {:?}, which is {}in it", f.rect, n.rect, if mine { "" } else { "not " }));
                    }
                }
                for t in f.texts() {
                    if !holds(&f.rect, &t.rect(), TITLE_TOP) {
                        fail(format!("frame {i} {:?} does not hold its {:?}", f.rect, t.content));
                    }
                }
                // It reaches no lifeline but those from its first participant to its last.
                let ends = || {
                    let of_notes = held.notes.iter().flat_map(|&n| [notes[n].note.from, notes[n].note.to]);
                    held.messages.iter().flat_map(|&m| [messages[m].from, messages[m].to]).chain(of_notes)
                };
                let (lo, hi) = (ends().min().unwrap(), ends().max().unwrap());
                for (j, x) in xs.iter().enumerate() {
                    let inside = f.rect.x < x + CLEAR - 0.01 && x - CLEAR + 0.01 < f.rect.x + f.rect.w;
                    if inside != (lo..=hi).contains(&j) {
                        fail(format!("frame {i} {:?} and lifeline {j} at {x}: it spans {lo} to {hi}", f.rect));
                    }
                }
                // Its branches fill it, top to bottom, each under its own condition.
                let mut y = f.rect.y;
                for b in &f.branches {
                    if b.top != y || b.when.y < b.top || b.when.rect().y + b.when.rect().h > b.bottom {
                        fail(format!("frame {i}: a branch at {}..{} after {y}", b.top, b.bottom));
                    }
                    y = b.bottom;
                }
                if (y - f.rect.y - f.rect.h).abs() > 0.01 {
                    fail(format!("frame {i}'s branches end at {y}: {:?}", f.rect));
                }
            }
        }
        broken.truncate(30);
        assert!(broken.is_empty(), "broken:\n{}", broken.join("\n"));
    }
}
