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
  lighter than the labels in the group, and its border fainter than a box's outline.
- Lines that only divide or guide, such as lifelines and the line between two panels, are the
  faintest.

**A tone is a meaning, and never the only sign of it.**
- A tone means the same in every kind: `accent` is the thing under discussion, `good` what is
  kept or done, `bad` what fails or is removed, `warn` what needs care, `muted` context.
- A picture printed in grey must still say what matters. `muted` has a dashed outline on a box
  and a fainter line on an edge; on a line, a stop that is done is filled, and the track to what
  is left is thin. The other tones look much alike in grey, so what they mean has to be in the
  text too.
- `muted` is ink made fainter, not a hue. The other four are a hue at full strength on lines
  and arrowheads, and `TINT` of it as a fill.

**Every text can be read.**
- A text has a contrast of at least 4.5:1 with what is behind it, in light and in dark, in
  the colours below. A text in a tone reaches that by having ink mixed in: use `--accent-text`,
  not `--accent`.
- One text falls short: a tag in a box with a tone, in light, is 4.3:1 at worst.
- Lines have no such floor. A `muted` edge is 2.9:1 on white, on purpose.
- A text on a line stands on a patch of the ground, or the line stops for it.

**A size is measured before it is drawn.**
- The layout makes room for each text from its size and weight. So a text is measured and drawn
  by its `Role` in `src/geom.rs`, which has its size, its weight and its class.
- For the same reason a page can set the colours, as CSS variables, but no size.

**Arrows are the same everywhere.**
- Every kind that has arrows draws them with `Svg::arrow`: one width, one head, one dash.
  Solid is the plain one; dashed is a reply, a return or a dependency.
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

1. Change the value in `src/style.rs`. For a new rule, change the layout or `styles` in `src/svg.rs`.
2. `cargo run -- build examples/*.diagram`, then look at every picture that changed: in light,
   in dark, in grey, and as narrow as a README shows it.
3. `cargo test`. If a table below is out of step, the test prints the one it should be.
4. Compare the old and the new side by side, at one scale, before keeping either.

## Adding a kind

- [ ] Its texts have a `Role`. A new role only where none of those there fits.
- [ ] Boxes come from `node::draw` or `Svg::filled_box`, borders from `Svg::border`, notes from
      `src/sheet.rs`, arrows from `Svg::arrow`.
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
| `TINT` | .13 | how much of a box's or a group's tone fills it |
| `TONE_IN_TEXT` | 60 | how much of a toned text is the tone, in percent; the rest is ink, as a tone alone is too pale to read at the size of a label |

### Text

| Token | Value | For |
|---|---|---|
| `TITLE` | 15 | size of a compare panel's title |
| `LABEL` | 13 | size of what a thing is called: a node, a stop, a layer |
| `NOTE` | 12 | size of what is said about it: a note, an edge's or a message's label, a footer |
| `GROUP` | 12 | size of a group's title, smaller than the labels in the group: it is the frame around them |
| `TAG` | 10 | size of a node's tag, in capitals |
| `TAG_SPACING` | .06 | between the letters of a tag, in em |
| `BOLD` | 600 | weight of what a thing is called, and of any text in a tone |
| `HEAVY` | 700 | weight of a title that stands alone: a panel's, a stop's, a frame's keyword |
| `LINE_GAP` | 4 | between two lines of one text, and from a label to its tag |
| `NOTE_GAP` | 6 | from a label to the note under it |

### Strength of the ink

| Token | Value | For |
|---|---|---|
| `LABEL_INK` | .85 | an edge's or a message's label |
| `NOTE_INK` | .72 | a note, a footer, a group's title |
| `MUTED_LABEL_INK` | .65 | the label of a `muted` edge |
| `TAG_INK` | .6 | a tag |
| `EDGE_INK` | .6 | an edge |
| `MUTED_INK` | .45 | a `muted` edge, stop or track |
| `OUTLINE_INK` | .38 | a box's outline |
| `BORDER_INK` | .3 | a group's or a frame's border |
| `RULE_INK` | .2 | a line that only divides or guides: between panels, a lifeline |

### Lines

| Token | Value | For |
|---|---|---|
| `OUTLINE` | 1.5 | width of a box's outline, and of a hollow marker's |
| `BORDER` | 2 | width of a group's or a frame's border |
| `EDGE` | 2 | width of an edge; the arrowhead is measured in it |
| `RULE` | 2 | width of a line that only divides or guides |
| `TRACK` | 10 | width of a line's track |
| `TRACK_LEFT` | 4 | width of the track up to what is left |
| `RING` | 7 | width of a stop's ring |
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
| `GROUP_CORNER` | 10 | radius of a group's corners |
| `FRAME_CORNER` | 8 | radius of a sequence's frame's corners |
| `PATCH_CORNER` | 3 | radius of the corners of the patch of ground behind a text |
| `PATCH_X` | 4 | how far that patch reaches past the text, to the sides |
| `PATCH_Y` | 2 | and above and below |
| `MARGIN` | 16 | around the whole picture |
