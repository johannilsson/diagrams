# How it works, and its limits

- No font is loaded, so text widths are estimated per character class ([`src/svg.rs`](../src/svg.rs)). The
  estimate errs wide, so a box fits its text in the usual sans-serif fonts; an unusual font
  can still be wider. Chinese, Japanese and Korean, emoji, and Latin, Greek and Cyrillic with
  their accents are measured closely. Other scripts, such as Arabic and Thai, get more room
  than they take.
- All text from a source is escaped, and characters XML cannot hold are dropped: a label
  can never become markup (`tests/output.rs`).
- Output is deterministic: the same source gives the same bytes, so `diagrams check` can
  tell whether a committed SVG is current.
- Routed orthogonally, a step of a pixel or two can remain where an edge's two ends and
  everything between them are pinned, by other ends on the same side or by other nodes:
  in the random-graph test, about 1 edge in 100. Centred arrowheads make the line bend
  where the box it heads for is off its straight path, often just before that box.
- In a `line`, two arcs whose spans cross (one from the first stop to the third, one from
  the second to the fourth) cannot both stay clear of the other: one rises through the
  other's middle, and the label there is drawn over it, on a patch of the background. And
  arcs that rise from one stop, one holding the other, lean in as they climb, so the outer
  one can pass behind the inner one's label in the same way. The random-line test checks
  every label against every other arc.
- What it does not do: minimise edge crossings exactly (it uses the usual barycentre
  heuristic, so a dense graph can have crossings a person would avoid), join an edge to a
  group, or put a node in two groups that are not one in the other; in a `sequence`, activation bars, parallel frames, or
  participants that come and go. Graphviz's `dot` does the same kind of layered layout, far
  more refined; this trades that for a small, readable format and one look.
