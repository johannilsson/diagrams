//! The look every kind shares, each value once, by what it is for. The style sheet, the
//! layouts and the tables in `STYLE.md`, which says how to use them, are all made from
//! these. The room one kind leaves between its things stays with that kind.

use crate::svg;
use std::fmt;

/// A part of one, written as CSS writes it: `.72`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part(pub f64);

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = svg::repeated(self.0);
        f.write_str(s.strip_prefix('0').filter(|rest| !rest.is_empty()).unwrap_or(&s))
    }
}

/// Defines the constants, and for the test of `STYLE.md` lists them with what they are for.
macro_rules! tokens {
    ($($section:literal { $($(#[doc = $doc:literal])+ $name:ident: $type:ty = $value:expr;)+ })+) => {
        $($($(#[doc = $doc])+ pub const $name: $type = $value;)+)+

        /// Each section's title and its rows, in Markdown.
        #[cfg(test)]
        fn tables() -> Vec<(&'static str, String)> {
            vec![$(($section, [
                $(format!("| `{}` | {} | {} |\n", stringify!($name), $name, concat!($($doc),+).trim()),)+
            ].concat()),)+]
        }
    };
}

tokens! {
    "Colours" {
        /// text and lines, in light
        INK: &str = "#16191d";
        /// text and lines, in dark
        INK_DARK: &str = "#e6e9ee";
        /// the ground, in light
        GROUND: &str = "#ffffff";
        /// the ground, in dark
        GROUND_DARK: &str = "#0d1117";
        /// the tone `accent`, in light and in dark
        ACCENT: &str = "#0a5cff";
        /// the tone `good`
        GOOD: &str = "#00a05a";
        /// the tone `bad`
        BAD: &str = "#e6261f";
        /// the tone `warn`
        WARN: &str = "#e09b00";
        /// how much of its tone fills a box, a group, a frame or a note's sheet
        TINT: Part = Part(0.13);
        /// how much of a toned text is the tone, in percent; the rest is ink, as a tone alone
        /// is too pale to read at the size of a label
        TONE_IN_TEXT: u8 = 55;
    }
    "Text" {
        /// size of a compare panel's title
        TITLE: f64 = 15.0;
        /// size of what a thing is called: a node, a stop, a layer
        LABEL: f64 = 13.0;
        /// size of what is said about it: a note, an edge's or a message's label, a footer, a frame's keyword and condition
        NOTE: f64 = 12.0;
        /// size of a group's title, smaller than the labels in the group: it is the frame around them
        GROUP: f64 = 12.0;
        /// size of a node's tag, in capitals
        TAG: f64 = 10.0;
        /// between the letters of a tag, in em
        TAG_SPACING: Part = Part(0.06);
        /// weight of what a node, a layer or a group is called, of a tag, and of any text in a tone
        BOLD: u16 = 600;
        /// weight of a title that stands alone: a panel's, a stop's, a frame's keyword
        HEAVY: u16 = 700;
        /// between two lines of one text, and from a label to its tag
        LINE_GAP: f64 = 4.0;
        /// from a label to the note under it
        NOTE_GAP: f64 = LINE_GAP + 2.0;
    }
    "Strength of the ink" {
        /// an edge's or a message's label
        LABEL_INK: Part = Part(0.85);
        /// a note, a footer, a group's title
        NOTE_INK: Part = Part(0.72);
        /// the label of a `muted` edge
        MUTED_LABEL_INK: Part = Part(0.65);
        /// a tag
        TAG_INK: Part = Part(0.63);
        /// an edge
        EDGE_INK: Part = Part(0.6);
        /// a `muted` edge, stop or track
        MUTED_INK: Part = Part(0.45);
        /// the outline of a box or a note's sheet, and the line that ties a note to its node
        OUTLINE_INK: Part = Part(0.38);
        /// a group's or a frame's border
        BORDER_INK: Part = Part(0.3);
        /// a line that only divides or guides: between panels, a lifeline
        RULE_INK: Part = Part(0.2);
    }
    "Lines" {
        /// width of a box's outline, and of a hollow marker's
        OUTLINE: f64 = 1.5;
        /// width of a group's or a frame's border
        BORDER: f64 = 2.0;
        /// width of an edge; the arrowhead is measured in it
        EDGE: f64 = 2.0;
        /// width of a line that only divides or guides
        RULE: f64 = 2.0;
        /// width of a line's track
        TRACK: f64 = 8.0;
        /// width of the track up to what is left
        TRACK_LEFT: f64 = 4.0;
        /// width of a stop's ring
        RING: f64 = 5.0;
        /// radius to the middle of a stop's ring
        STOP_RADIUS: f64 = 11.0;
        /// radius of the dot in the active stop
        ACTIVE_RADIUS: f64 = 3.5;
        /// a dash of a dashed edge
        DASH: f64 = 6.0;
        /// between two of them, a little more or less where an arrowhead has to meet a dash
        DASH_GAP: f64 = 5.0;
        /// the dashes of a `muted` box or group, and of the line between a frame's branches
        OUTLINE_DASH: &str = "5 4";
        /// the dashes of the line that ties a note to its node
        TIE_DASH: &str = "2 3";
    }
    "Arrowhead" {
        /// its length, notch and all
        HEAD_LONG: f64 = 6.5 * EDGE;
        /// its width
        HEAD_WIDE: f64 = 5.0 * EDGE;
        /// how deep its back is notched, where the line enters it
        HEAD_NOTCH: f64 = EDGE;
        /// how far its tip is past the end of its line, which would blunt a tip nearer
        HEAD_PAST: f64 = 2.0 * EDGE;
        /// how much of the line is under it, from the notch to the line's end
        HEAD_UNDER: f64 = HEAD_LONG - HEAD_NOTCH - HEAD_PAST;
    }
    "Corners and room" {
        /// radius of a box's corners, and a layer's
        BOX_CORNER: f64 = 6.0;
        /// radius of a line's turn
        TURN_CORNER: f64 = 6.0;
        /// radius of the corners of a group and of a sequence's frame
        GROUP_CORNER: f64 = 10.0;
        /// radius of the corners of the patch of ground behind a text
        PATCH_CORNER: f64 = 3.0;
        /// how far that patch reaches past the text, to the sides
        PATCH_X: f64 = 4.0;
        /// and above and below
        PATCH_Y: f64 = 2.0;
        /// around the whole picture
        MARGIN: f64 = 16.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_written_as_css_writes_it() {
        assert_eq!([0.72, 0.6, 0.45 / 0.6, 1.0, 0.0].map(|v| Part(v).to_string()), [".72", ".6", ".75", "1", "0"]);
    }

    /// The guide's tables are these constants, all of them and no others.
    #[test]
    fn the_guide_lists_every_token_as_it_is() {
        let guide = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/STYLE.md")).expect("the guide");
        let (_, listed) = guide.split_once("## Tokens\n\n").expect("the tokens, last in the guide");
        let tables: Vec<String> = tables()
            .into_iter()
            .map(|(section, rows)| format!("### {section}\n\n| Token | Value | For |\n|---|---|---|\n{rows}"))
            .collect();
        let tables = tables.join("\n");
        assert!(listed == tables, "STYLE.md is out of step with src/style.rs. Its tokens should be:\n\n{tables}");
    }
}
