# How it works, and its limits

## Text

- No font is loaded. The width of a text is estimated from its characters, by class
  ([`src/svg.rs`](../src/svg.rs)).
- The estimate errs on the wide side, so a box fits its text in the usual sans-serif fonts. In an
  unusual font, the text can still be wider than its box.
- Latin, Greek and Cyrillic with their accents, Chinese, Japanese, Korean and emoji are measured
  closely. Other scripts, such as Arabic and Thai, get more room than they take.
- All text from a source is escaped, so a label can never become markup. `tests/output.rs`
  checks this.
- A character that a picture cannot hold, such as a control character, is an error.

## The same bytes every time

The same source always gives the same bytes. That is how `diagrams check` can tell whether a
committed SVG is up to date.

## Small steps with orthogonal routing

An edge can keep a step of a pixel or two. This happens where both its ends, and everything between
them, are held in place by other ends on the same side or by other nodes. In the test with random
graphs, it is about 1 edge in 100.

An arrowhead in the middle of a side can also cost a bend. If the box is off the edge's straight
path, the edge bends to reach the middle, often just before the box.

## Arcs in a `line`

An arc's label can be drawn over another arc, on a patch of the background. There are two cases:

- **The spans of two arcs cross.** One arc goes from the first stop to the third, say, and the other
  from the second to the fourth. They cannot both stay clear: one rises through the middle of the
  other, where the label is.
- **Two arcs rise from one stop, one inside the other.** Arcs lean in as they climb, so the outer
  arc can pass behind the inner arc's label.

The test with random lines checks every label against every other arc.

## What it does not do

- It does not find the fewest crossings there can be. It uses the usual barycentre heuristic, so a
  dense graph can have crossings that a person would avoid.
- It does not join an edge to a group.
- It does not put a node in two groups, unless one of the groups is in the other.
- In a `sequence`, it does not draw activation bars, parallel frames, or participants that come and
  go.

Graphviz's `dot` does the same kind of layered layout, and is far more refined. This project gives
that up for a small, readable format and one look.
