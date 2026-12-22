//! Writing SVG: escaped text, stable number formatting, the theme, and a rough
//! measure of text width (no font is loaded, so widths are estimates).

use crate::model::{LineStyle, Marker, Marks, Theme, Tone};
use std::collections::BTreeSet;
use std::fmt::Write;

pub const FONT: &str = "system-ui, -apple-system, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif";
pub const LABEL: f64 = 13.0;
pub const NOTE: f64 = 12.0;
/// A node's tag, in small capitals.
pub const TAG: f64 = 10.0;
pub const TITLE: f64 = 15.0;
pub const LINE_GAP: f64 = 4.0;

/// The width `text` takes at `size` px in a common sans-serif, per character class.
/// Errs a little wide, so boxes fit their text in the fonts people actually have.
pub fn text_width(text: &str, size: f64, bold: bool) -> f64 {
    let em: f64 = text
        .chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | '`' => 0.30,
            'f' | 't' | 'r' | 'I' | '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '"' | '-' => 0.40,
            ' ' => 0.30,
            'm' | 'w' | 'M' | 'W' | '@' | '%' | '—' => 0.90,
            c if c.is_ascii_uppercase() => 0.68,
            c if c.is_ascii_digit() => 0.58,
            c if c.is_ascii() => 0.56,
            _ => 0.80,
        })
        .sum();
    em * size * if bold { 1.07 } else { 1.0 }
}

pub fn lines(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

/// The widest of the lines of `text`.
pub fn block_width(text: &str, size: f64, bold: bool) -> f64 {
    lines(text).iter().map(|l| text_width(l, size, bold)).fold(0.0, f64::max)
}

/// The box `Svg::knockout_text` draws behind `text`: (width, height).
pub fn knockout_size(text: &str) -> (f64, f64) {
    (block_width(text, NOTE, false) + 8.0, block_height(text, NOTE) + 4.0)
}

pub fn block_height(text: &str, size: f64) -> f64 {
    let n = lines(text).len() as f64;
    n * size + (n - 1.0) * LINE_GAP
}

/// Text for an element's content or an attribute value: everything that could end
/// either, or start markup, is escaped. Control characters other than tab and
/// newline are not allowed in XML at all, so they are dropped.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {}
            c => out.push(c),
        }
    }
    out
}

/// A number as SVG wants it: at most one decimal, no "-0", no trailing ".0".
pub fn n(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    let r = if r == 0.0 { 0.0 } else { r };
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r:.1}") }
}

pub fn tone_class(t: Tone) -> &'static str {
    match t {
        Tone::Plain => "plain",
        Tone::Muted => "muted",
        Tone::Accent => "accent",
        Tone::Good => "good",
        Tone::Bad => "bad",
        Tone::Warn => "warn",
    }
}

const TONES: [Tone; 6] = [Tone::Plain, Tone::Muted, Tone::Accent, Tone::Good, Tone::Bad, Tone::Warn];

/// The fixed hue of a tone, or None for the ink colour.
fn hue(t: Tone) -> Option<&'static str> {
    match t {
        Tone::Plain | Tone::Muted => None,
        Tone::Accent => Some("#0a5cff"),
        Tone::Good => Some("#00a05a"),
        Tone::Bad => Some("#e6261f"),
        Tone::Warn => Some("#e09b00"),
    }
}

/// Which end of a path a marker is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PathEnd {
    End,
    Start,
}

/// A marker as a path uses it, which gets one definition however often it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct MarkerUse {
    marker: Marker,
    at: PathEnd,
    tone: Tone,
}

pub struct Svg {
    body: String,
    used: BTreeSet<MarkerUse>,
}

impl Svg {
    pub fn new() -> Svg {
        Svg { body: String::new(), used: BTreeSet::new() }
    }

    pub fn raw(&mut self, s: &str) {
        self.body.push_str(s);
        self.body.push('\n');
    }

    /// A box: tinted fill and coloured stroke for a tone, a quiet outline for plain.
    pub fn rect(&mut self, [x, y, w, h]: [f64; 4], rx: f64, tone: Tone, class: &str) {
        let _ = writeln!(
            self.body,
            r#"<rect class="{class} t-{}" x="{}" y="{}" width="{}" height="{}" rx="{}"/>"#,
            tone_class(tone),
            n(x),
            n(y),
            n(w),
            n(h),
            n(rx)
        );
    }

    /// A node's outline as a path, styled like a box; `filled` false for a line
    /// drawn over one, such as a cylinder's rim.
    pub fn outline(&mut self, d: &str, tone: Tone, filled: bool) {
        let fill = if filled { "" } else { r#" style="fill:none""# };
        let _ = writeln!(self.body, r#"<path class="box t-{}" d="{d}"{fill}/>"#, tone_class(tone));
    }

    /// Text, one <text> per line, top of the first line at `y`.
    pub fn text(&mut self, x: f64, y: f64, s: &str, size: f64, anchor: &str, class: &str) {
        for (i, line) in lines(s).iter().enumerate() {
            let base = y + size * 0.8 + i as f64 * (size + LINE_GAP);
            let _ = writeln!(
                self.body,
                r#"<text class="{class}" x="{}" y="{}" font-size="{}" text-anchor="{anchor}">{}</text>"#,
                n(x),
                n(base),
                n(size),
                esc(line)
            );
        }
    }

    /// A label on a line: an opaque box in the background colour behind it.
    pub fn knockout_text(&mut self, cx: f64, cy: f64, s: &str, tone: Tone) {
        let (w, h) = knockout_size(s);
        let _ = writeln!(
            self.body,
            r#"<rect class="ko" x="{}" y="{}" width="{}" height="{}" rx="3"/>"#,
            n(cx - w / 2.0),
            n(cy - h / 2.0),
            n(w),
            n(h)
        );
        self.text(cx, cy - h / 2.0 + 2.0, s, NOTE, "middle", &format!("lbl t-{}", tone_class(tone)));
    }

    /// A group's title, over the edges that pass under it: a patch of the
    /// background with the group's own tint on it, then the text.
    pub fn group_title(&mut self, x: f64, y: f64, s: &str, tone: Tone) {
        let w = block_width(s, LABEL, true) + 8.0;
        let h = block_height(s, LABEL) + 4.0;
        let r = format!(r#"x="{}" y="{}" width="{}" height="{}" rx="3""#, n(x - 4.0), n(y - 2.0), n(w), n(h));
        let _ = writeln!(self.body, r#"<rect class="ko" {r}/><rect class="tint t-{}" {r}/>"#, tone_class(tone));
        self.text(x, y, s, LABEL, "start", "title");
    }

    /// A path with its markers, in the tone's colour: the head where it ends,
    /// the tail where it starts.
    pub fn arrow(&mut self, d: &str, tone: Tone, style: LineStyle, marks: Marks) {
        let dash = if style == LineStyle::Dashed { r#" stroke-dasharray="6 5""# } else { "" };
        let mut ends = String::new();
        for (marker, at, attribute) in [(marks.tail, PathEnd::Start, "marker-start"), (marks.head, PathEnd::End, "marker-end")] {
            if let Some(marker) = marker {
                let used = MarkerUse { marker, at, tone };
                let _ = write!(ends, r#" {attribute}="url(#{})""#, used.id());
                self.used.insert(used);
            }
        }
        let _ = writeln!(self.body, r#"<path class="edge t-{}" d="{d}"{dash}{ends}/>"#, tone_class(tone));
    }

    pub fn finish(self, w: f64, h: f64, title: &str, theme: Theme, background: bool) -> String {
        let mut s = String::new();
        let (w, h) = (w.ceil(), h.ceil());
        let _ = writeln!(
            s,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{}" font-family="{FONT}">"#,
            esc(title)
        );
        let _ = writeln!(s, "<title>{}</title>", esc(title));
        s.push_str("<style>\n");
        s.push_str(match theme {
            Theme::Auto => "svg{--ink:#16191d;--bg:#ffffff}\n@media (prefers-color-scheme:dark){svg{--ink:#e6e9ee;--bg:#0d1117}}\n",
            Theme::Inherit => "svg{--ink:currentColor;--bg:Canvas}\n",
        });
        s.push_str(".bg{fill:var(--bg)}\n");
        s.push_str("text{fill:var(--ink)}.note,.foot{fill-opacity:.72}.tag{fill-opacity:.6;font-weight:600;letter-spacing:.06em}.title{font-weight:700}.label{font-weight:600}\n");
        s.push_str(".box{fill:none;stroke:var(--ink);stroke-opacity:.38;stroke-width:1.5}\n");
        s.push_str(".grp{fill:none;stroke:var(--ink);stroke-opacity:.3;stroke-width:2}\n");
        s.push_str(".edge{fill:none;stroke:var(--ink);stroke-opacity:.6;stroke-width:2}\n");
        s.push_str(".ko{fill:var(--bg)}.lbl{fill-opacity:.85}\n");
        s.push_str(".rule{stroke:var(--ink);stroke-opacity:.2;stroke-width:2}\n");
        s.push_str(".stop{fill:var(--bg);stroke-width:7}.track{fill:none;stroke-width:10;stroke-linecap:round}\n");
        s.push_str(".stop.t-plain,.track.t-plain{stroke:var(--ink)}.stop.t-muted,.track.t-muted{stroke:var(--ink);stroke-opacity:.45}\n");
        s.push_str(".head.t-plain,.head.t-muted{fill:var(--ink)}\n");
        s.push_str(".box.t-muted,.grp.t-muted{stroke-dasharray:5 4}.tint{fill:none}\n");
        for t in TONES {
            if let Some(c) = hue(t) {
                let k = tone_class(t);
                let _ = writeln!(
                    s,
                    ".box.t-{k},.grp.t-{k}{{stroke:{c};stroke-opacity:1;fill:{c};fill-opacity:.13}}.edge.t-{k},.stop.t-{k},.track.t-{k}{{stroke:{c};stroke-opacity:1}}.head.t-{k}{{fill:{c}}}.tint.t-{k}{{fill:{c};fill-opacity:.13}}.lbl.t-{k},.foot.t-{k}{{fill:{c};fill-opacity:1;font-weight:600}}"
                );
            }
        }
        if self.used.iter().any(|u| hollow(u.marker)) {
            s.push_str(".hollow{fill:var(--bg);stroke:var(--ink);stroke-width:1.5}");
            for t in TONES {
                if let Some(c) = hue(t) {
                    let _ = write!(s, ".hollow.t-{}{{stroke:{c}}}", tone_class(t));
                }
            }
            s.push('\n');
        }
        s.push_str("</style>\n");
        if !self.used.is_empty() {
            s.push_str("<defs>\n");
            for u in &self.used {
                let _ = writeln!(s, "{}", u.def());
            }
            s.push_str("</defs>\n");
        }
        if background {
            let _ = writeln!(s, r#"<rect class="bg" width="{w}" height="{h}"/>"#);
        }
        s.push_str(&self.body);
        s.push_str("</svg>\n");
        s
    }
}

/// How long a marker is along its line, in px, and how wide across it. Ends on a
/// full side are some 10 apart and a tail's straight run is 14: diamonds of 18
/// by 11 ran together into one bar and covered the corner after them.
pub fn marker_size(m: Marker) -> (f64, f64) {
    match m {
        // 7 times its line's width, which is 2.
        Marker::Arrow => (14.0, 14.0),
        Marker::Triangle => (13.0, 13.0),
        Marker::Diamond | Marker::FilledDiamond => (15.0, 9.0),
    }
}

/// Whether a marker is an outline, filled with the background.
fn hollow(m: Marker) -> bool {
    matches!(m, Marker::Triangle | Marker::Diamond)
}

impl MarkerUse {
    fn id(self) -> String {
        let k = match self.marker {
            Marker::Arrow => "a",
            Marker::Triangle => "tri",
            Marker::Diamond => "dia",
            Marker::FilledDiamond => "fdia",
        };
        let at = match self.at {
            PathEnd::End => "",
            PathEnd::Start => "-s",
        };
        format!("{k}{at}-{}", tone_class(self.tone))
    }

    /// Its definition. A marker's tip meets the box's outline: a path's end stops
    /// 2 short of it, its start is on it. Drawn the other way round at the start,
    /// so it points into the box there too.
    fn def(self) -> String {
        let (id, k) = (self.id(), tone_class(self.tone));
        if self.marker == Marker::Arrow {
            // In tenths of its own size, which grows with the line's width.
            let ref_x = if self.at == PathEnd::Start { 10 } else { 9 };
            return format!(
                r#"<marker id="{id}" viewBox="0 0 10 10" refX="{ref_x}" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path class="head t-{k}" d="M0 0L10 5L0 10z"/></marker>"#
            );
        }
        // The tip at (len, wide / 2).
        let (len, wide) = marker_size(self.marker);
        let h = n(wide / 2.0);
        let d = if self.marker == Marker::Triangle {
            format!("M0 0L{len} {h}L0 {wide}z")
        } else {
            let m = n(len / 2.0);
            format!("M0 {h}L{m} 0L{len} {h}L{m} {wide}z")
        };
        // A stroked outline keeps its stroke inside the box's.
        let (class, inset) = if hollow(self.marker) { ("hollow", 0.75) } else { ("head", 0.0) };
        let short = if self.at == PathEnd::Start { 0.0 } else { 2.0 };
        let (w, t) = (n(len + 2.0), n(wide + 2.0));
        format!(
            r#"<marker id="{id}" viewBox="-1 -1 {w} {t}" refX="{}" refY="{h}" markerWidth="{w}" markerHeight="{t}" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="{class} t-{k}" d="{d}"/></marker>"#,
            n(len - inset - short)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_marker_is_a_closed_path_of_points() {
        for marker in [Marker::Arrow, Marker::Triangle, Marker::Diamond, Marker::FilledDiamond] {
            for at in [PathEnd::Start, PathEnd::End] {
                let def = MarkerUse { marker, at, tone: Tone::Plain }.def();
                let d = def.split(" d=\"").nth(1).and_then(|r| r.split('"').next()).expect("a path");
                // Each command is one point: two numbers, a space between them.
                let points: Vec<&str> = d.trim_end_matches('z').split(['M', 'L']).filter(|p| !p.is_empty()).collect();
                assert!(points.iter().all(|p| p.split(' ').filter(|v| v.parse::<f64>().is_ok()).count() == 2), "{marker:?}: {d}");
                assert!(d.ends_with('z'), "{marker:?}: {d}");
            }
        }
    }

    #[test]
    fn text_cannot_break_out_of_its_element_or_attribute() {
        assert_eq!(esc(r#"<a href="x">&'"#), "&lt;a href=&quot;x&quot;&gt;&amp;&apos;");
        assert_eq!(esc("a\u{0}b\u{1b}c\u{7f}"), "abc", "characters XML cannot hold are dropped");
    }

    #[test]
    fn numbers_are_short_and_stable() {
        assert_eq!([n(3.0), n(2.25), n(-0.04), n(10.96), n(-3.5)], ["3", "2.3", "0", "11", "-3.5"]);
    }

    #[test]
    fn wider_text_measures_wider() {
        assert!(text_width("MMMM", 13.0, false) > text_width("iiii", 13.0, false));
        assert!(text_width("abc", 13.0, true) > text_width("abc", 13.0, false));
        assert!(text_width("abc", 26.0, false) > text_width("abc", 13.0, false) * 1.9);
        assert_eq!(block_width("short\na much longer line", 13.0, false), text_width("a much longer line", 13.0, false));
    }
}
