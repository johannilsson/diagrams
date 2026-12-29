# The look of a diagram

The five kinds should look like illustrations from one book. This says what they share, why,
and how to change it or add to it. What a writer can set is in [the README](README.md).

The values are in `src/style.rs`, each once, named by what it is for. The style sheet, the
layouts and the tables below are made from them.

## The rules

**Read first what is said first.**
- What a thing is called is the strongest text in the picture. What is said about it, a note
  or an edge's label, is smaller and lighter.
- What only holds other things is quieter than what it holds: a group's title is smaller and
  lighter than the labels in the group, and its border fainter than a box's outline. A group in
  a tone is the exception, as that is what the writer points at, and so is a frame's keyword:
  `loop`, `opt` or `alt` changes what every message under it means.
- Lines that only divide or guide, such as lifelines and the line between two panels, are the
  faintest. The line that ties a note to its node is as strong as the note's outline, which it
  belongs to.

**A tone is a meaning, and never the only sign of it.**
- A tone means the same in every kind: `accent` is the thing under discussion, `good` what is
  kept or done, `bad` what fails or is removed, `warn` what needs care, `muted` context.
- A picture printed in grey must still say what matters. `muted` has a dashed outline on a box
  and a fainter line on an edge; on a line, a completed stop is filled, the active one has a centre dot, and the track to what
  is left is thin. The other tones look much alike in grey, and a `muted` footer looks like a
  plain one even in colour, so what those mean has to be in the text too.
- `muted` is ink made fainter, not a hue. The other four are a hue at full strength on lines
  and arrowheads, and `TINT` of it as a fill. Only a `good` stop is filled with all of it.

**Every text can be read.**
- A text has a contrast of at least 4.5:1, in light and in dark, on the ground and on the tint
  of any tone, in the colours below. A text in a tone reaches that by having ink mixed in: use
  `--accent-text`, not `--accent`. Tests hold both.
- So a tint is never laid over another: what is tinted has the ground under it, also inside
  something else that is. Only `theme: inherit`, which leaves the ground out, adds them up.
- Lines have no such floor. A `muted` edge is 2.9:1 on white, on purpose.
- A text on a line stands on a patch of the ground, or the line stops for it.

**A size is measured before it is drawn.**
- The layout makes room for each text from its size and weight. So a text is measured and drawn
  by its `Role` in `src/geom.rs`, which has its size, its weight and its class.
- For the same reason a page can set the colours, as CSS variables, but no size.

**Arrows are the same everywhere.**
- Every kind that has arrows draws them with `Svg::arrow`: one width, one head, one dash.
  Solid is the plain one; dashed is a reply, a return or a dependency. Only a `flow` or a
  `compare` has a class diagram's triangle and diamonds, with sizes of their own in `marker_size`.
- An arrowhead meets a box square, with a straight run before it, and lies on no group's border.

## What stays with one kind

Room between things belongs to the kind that has them: the gap between two layers of a flow
has nothing to do with the one between two stops. Those constants stand at the top of each
kind's file. That two of them are the same number is no reason to share one. Share a value
when changing it in one kind and not in the other would look like a mistake.

These differ on purpose:
- A layer in a `stack` has more room around its text than a node: it is as wide as the picture.
- A pill, a diamond and a cylinder have room of their own, as their outline cuts into the box.

## Changing the look

To choose a value, try some before changing any:

```sh
cargo run -p tune -- track-left=6,8 label=14
```

Each token has its name below in small letters, with hyphens. `target/tune/compare.png` then
has every example as it is and with each way to combine the values, in light, dark and grey, at
one scale; `examples/` beside it has those that changed in full size; and `report.md` says which
they are, their sizes before and after, and which texts get below 4.5:1. It warns if a
variant looks no different from now, or from another. It tries values, not rules, and what looks
right is yours to say. The pictures need Node.js with Playwright. Then:

1. Change the value in `src/style.rs`. For a new rule, change the layout, or `styles` in
   `src/svg.rs`.
2. `cargo run -- build examples/*.diagram`, then look at every picture that changed: in light,
   in dark, in grey, and as narrow as a README shows it. Compare the old and the new side by
   side, at one scale, before keeping either.
3. `cargo test`, and tell apart what fails:
   - The tables below, or a picture that is out of date: the test says what to do.
   - The site's own copies, listed next.
   - A number written out in a test, such as an arrowhead's outline: put in the new one, once
     the picture is right.
   - A limit on how often something imperfect may happen in the random graphs, such as
     `crossings <= 1238`. A new size moves all of them, so a few more can be chance. Run more
     seeds with the old value and the new. If they come out level, move the limit and say why
     beside it. If not, the layout has to change.
   - Any other promise of a random test: the layout is at fault, not the test.
4. Bring the site along. Tests hold the arrow pictures in `site/docs.html`, the `.arrow` rules
   in `site/style.css` and the sizes of the pictures in `site/index.html`. Nothing holds these:
   the `.button` rule in `site/style.css`, which is drawn like an `accent` box, the colours in
   `site/icon.svg`, and `site/preview.png`, which `site/preview/index.html` says how to retake.

## Adding a kind

This is about how it looks. `CLAUDE.md` says where the code goes, and every place that a new
word or example has to be added to.

- [ ] It is a `Picture`: `layout` decides every place and size from (0, 0), `draw` only writes.
- [ ] Its texts have a `Role`. A new role only where none of those there fits. The font is one
      for all, `FONT` in `src/svg.rs`.
- [ ] Boxes come from `node::draw` or `Svg::filled_box`, borders from `Svg::border`, notes from
      `src/sheet.rs`, arrows from `Svg::arrow`.
- [ ] A line that divides or guides has the class `rule`, through `Svg::raw`.
- [ ] A text on a line is drawn by `Svg::knockout_text`, which hides the line. `Svg::patch` does
      not in `theme: inherit`: it is for a text on the page, and a line has to stop for that.
- [ ] It writes no colour, opacity, width of a line, dash or radius itself: those are tokens.
- [ ] It takes every tone, and what a tone says there can be told without colour.
- [ ] It reads with `theme: auto`, with `theme: inherit`, and where there are no CSS variables.
- [ ] Its promises are checked on random input, as each kind's are.
- [ ] It has an example, and that looks right beside the others.

## Tokens

### Colours

| Token | Value | For |
|---|---|---|
| `INK` | #16191d | text and lines, in light |
| `INK_DARK` | #e6e9ee | text and lines, in dark |
| `GROUND` | #ffffff | the ground, in light |
| `GROUND_DARK` | #0d1117 | the ground, in dark |
| `ACCENT` | #0a5cff | the tone `accent`, in light and in dark |
| `GOOD` | #00a05a | the tone `good` |
| `BAD` | #e6261f | the tone `bad` |
| `WARN` | #e09b00 | the tone `warn` |
| `TINT` | .13 | how much of its tone fills a box, a group, a frame or a note's sheet |
| `TONE_IN_TEXT` | 55 | how much of a toned text is the tone, in percent; the rest is ink, as a tone alone is too pale to read at the size of a label |

### Text

| Token | Value | For |
|---|---|---|
| `TITLE` | 15 | size of a compare panel's title |
| `LABEL` | 13 | size of what a thing is called: a node, a stop, a layer |
| `NOTE` | 12 | size of what is said about it: a note, an edge's or a message's label, a footer, a frame's keyword and condition |
| `GROUP` | 12 | size of a group's title, smaller than the labels in the group: it is the frame around them |
| `TAG` | 10 | size of a node's tag, in capitals |
| `TAG_SPACING` | .06 | between the letters of a tag, in em |
| `BOLD` | 600 | weight of what a node, a layer or a group is called, of a tag, and of any text in a tone |
| `HEAVY` | 700 | weight of a title that stands alone: a panel's, a stop's, a frame's keyword |
| `LINE_GAP` | 4 | between two lines of one text, and from a label to its tag |
| `NOTE_GAP` | 6 | from a label to the note under it |

### Strength of the ink

| Token | Value | For |
|---|---|---|
| `LABEL_INK` | .85 | an edge's or a message's label |
| `NOTE_INK` | .72 | a note, a footer, a group's title |
| `MUTED_LABEL_INK` | .65 | the label of a `muted` edge |
| `TAG_INK` | .63 | a tag |
| `EDGE_INK` | .6 | an edge |
| `MUTED_INK` | .45 | a `muted` edge, stop or track |
| `OUTLINE_INK` | .38 | the outline of a box or a note's sheet, and the line that ties a note to its node |
| `BORDER_INK` | .3 | a group's or a frame's border |
| `RULE_INK` | .2 | a line that only divides or guides: between panels, a lifeline |

### Lines

| Token | Value | For |
|---|---|---|
| `OUTLINE` | 1.5 | width of a box's outline, and of a hollow marker's |
| `BORDER` | 2 | width of a group's or a frame's border |
| `EDGE` | 2 | width of an edge; the arrowhead is measured in it |
| `RULE` | 2 | width of a line that only divides or guides |
| `TRACK` | 8 | width of a line's track |
| `TRACK_LEFT` | 4 | width of the track up to what is left |
| `RING` | 5 | width of a stop's ring |
| `STOP_RADIUS` | 11 | radius to the middle of a stop's ring |
| `ACTIVE_RADIUS` | 3.5 | radius of the dot in the active stop |
| `DASH` | 6 | a dash of a dashed edge |
| `DASH_GAP` | 5 | between two of them, a little more or less where an arrowhead has to meet a dash |
| `OUTLINE_DASH` | 5 4 | the dashes of a `muted` box or group, and of the line between a frame's branches |
| `TIE_DASH` | 2 3 | the dashes of the line that ties a note to its node |

### Arrowhead

| Token | Value | For |
|---|---|---|
| `HEAD_LONG` | 13 | its length, notch and all |
| `HEAD_WIDE` | 10 | its width |
| `HEAD_NOTCH` | 2 | how deep its back is notched, where the line enters it |
| `HEAD_PAST` | 4 | how far its tip is past the end of its line, which would blunt a tip nearer |
| `HEAD_UNDER` | 7 | how much of the line is under it, from the notch to the line's end |

### Corners and room

| Token | Value | For |
|---|---|---|
| `BOX_CORNER` | 6 | radius of a box's corners, and a layer's |
| `TURN_CORNER` | 6 | radius of a line's turn |
| `GROUP_CORNER` | 10 | radius of the corners of a group and of a sequence's frame |
| `PATCH_CORNER` | 3 | radius of the corners of the patch of ground behind a text |
| `PATCH_X` | 4 | how far that patch reaches past the text, to the sides |
| `PATCH_Y` | 2 | and above and below |
| `MARGIN` | 16 | around the whole picture |
