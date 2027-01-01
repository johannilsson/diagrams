# Changelog

## 0.2.0

A source is now text, no longer TOML, so every 0.1.0 source has to be rewritten: see
[the format](docs/format.md). The same picture in both:

```toml
kind = "flow"
title = "A request goes through the cache."
edges = ["client -> cache: GET"]

[nodes]
client = "Client"
cache = { label = "Cache", tone = "accent" }
```

```text
flow
title: A request goes through the cache.

client: Client
cache [accent]: Cache

client -> cache: GET
```

New:

- `sequence`, a fifth kind: messages between participants, with loops, alternatives and notes.
- Notes beside the nodes of a `flow` and a `compare`.
- A `group` can hold groups, to any depth.
- A class diagram's arrows, such as `<|--` and `*--`, and texts at an edge's ends.
- `colors:` sets a picture's own colours, for light and dark. A page can set them too, with CSS
  variables such as `--diagrams-accent`.
- `start:` in a `line`, a label before the first stop, as `end:` is one after the last. Neither
  can be a stop's id.
- In a `line`, a stop's tone also colours the track up to it, to show how far things have come.
- `diagrams render --scheme light|dark` draws one scheme's colours alone, for a terminal.
- Errors show the line, and mark what is wrong in it.
- A smaller arrowhead, with a sharp tip and a notched back. Its tip stops just short of a box and lands
  on a lifeline, and a dashed arrow starts and ends with a dash, not a gap.
- A text in a tone, such as an edge's label, has some of the ink mixed in: it is easier to read on
  light, on dark and on a tint. Lines, boxes and arrowheads keep the tone itself. A tag is
  stronger too.
- In a `sequence`, a frame with a tone inside another no longer adds its tint to that one's, which
  made the texts in it hard to read. A frame's corners are as round as a group's.
- In a `line`, a `good` stop is filled and the track up to a `muted` one is thin, so that how far
  things have come reads without the colours.
- A `muted` edge, its arrowhead and its label are fainter than a plain one's.
- A long line in a node's box is broken between words, so that the box does not get wide.
- In a `sequence`, frames that start at the same participant have their left borders in line, and no speck of
  a lifeline is left between two texts.
- In a `sequence`, a long label, note or text of a frame wraps where it would push two participants apart.
- Boxes stay in line across groups, except where that would make the whole picture much longer: there each group keeps its own spacing along the arrows.
- A `stack` is only as wide as its texts need, so a small one fits on a phone.
- Routed orthogonally, edges into one arrowhead turn there together.
- A `flow` and each side of a `compare` is balanced: a box sits over the middle of its branches,
  lines run straight where they can, fewer lines cross, and routed orthogonally an edge alone on
  a side of its box leaves from the middle.
- A group's title is smaller and fainter than the labels of the nodes in it.
- An arrowhead that comes into a group no longer lies on the group's border.
- The label of an edge that leaves a `diamond` stands next to it, however long the edge is, so
  the answers to a decision are read together.
- [An editor](https://markupartist.com/diagrams/editor.html) that draws as you type.

Fixed:

- What knows no CSS variables, such as `librsvg` and `resvg`, no longer draws the boxes black,
  and in `resvg` the arrows point the right way.
- In a `line`, an arrowhead points the way its arc comes in, two arcs at one stop no longer end on
  each other, an `end:` of several lines keeps clear of the last stop's note, and the track
  no longer shows through a `muted` stop.
- In a `flow` and a `compare`, a curved edge runs straight where it can, and no longer wobbles by
  a few pixels on its way.
- Chinese, Japanese and Korean texts and emoji no longer run out of their boxes or over lifelines, and
  accents, Greek and Cyrillic no longer get more room than they take.
- The line from a `muted` note to its node has the dashes of every other note's.
- The patch behind a label in a tone is as wide as its text, which is heavier than a plain one's.

In the library:

- `parse` and `render` give a `diagrams::Error`, with its `location()`, in place of a `String`.
- `Diagram::render` takes the place of `render_diagram`, and `Diagram::render_in(Scheme)` is new.
- The `model` module is no longer public: `parse` is the only way to make a `Diagram`.

## 0.1.0

The first release.
