# diagrams

Diagrams as data. A small TOML file describes the boxes, groups and labelled arrows, and
`diagrams` lays them out and writes one self-contained SVG. No browser, no JavaScript, and
nothing to load where the picture is shown: commit the SVG next to its source, and GitHub,
a docs site or a page shows it as an image.

![Before and after: who calls the payment SDK](examples/before-after.svg)

Five kinds of diagram, each with a layout of its own rather than one general engine:

| Kind | Draws | Example |
|---|---|---|
| `flow` | boxes and labelled arrows, in layers along the arrows, with groups as boundaries | [request](examples/request.toml), [components](examples/components.toml), [orthogonal](examples/components-orthogonal.toml), [decision](examples/decision.toml), [terminal](examples/terminal.toml), [notes](examples/notes.toml), [classes](examples/classes.toml) |
| `compare` | two or more flows side by side, each under a title, a line under each | [before-after](examples/before-after.toml) |
| `line` | stops on one track in order, notes under them, arcs between them | [deploy](examples/deploy.toml) |
| `stack` | layers from top to bottom | [layers](examples/layers.toml) |
| `sequence` | participants side by side, and the messages between them in order, with loops and alternatives | [order](examples/order.toml), [payment](examples/payment.toml) |

`flow` with groups and tags makes a component diagram in the spirit of C4: boundaries,
what each part is, what it does, and what the parts say to each other, without C4's
full notation.

![An online shop's components](examples/components.svg)

The same diagram with `routing = "orthogonal"`: every edge runs along the axes and turns
with a rounded corner.

![An online shop's components, routed orthogonally](examples/components-orthogonal.svg)

Nodes take a `shape`, so a flowchart reads as one: a pill to start and end, a diamond
for a decision, a cylinder for a store.

![A flowchart: request, cache check, database](examples/decision.svg)

Edges take a marker at each end, so a class diagram reads as one: a triangle for what
is extended or implemented, a filled diamond for the owner, written with the arrows
Mermaid uses (`<|--`, `*--`, `..|>`, `-->`).

![A class diagram: an editor window controller, its subclasses and its parts](examples/classes.svg)

A note is a remark on a sheet of its own, beside the node it is on.

![An upload service, with a note on its limits and one on its timing](examples/notes.svg)

A `sequence` shows who says what to whom, in order, frames around what repeats or can
go more than one way, and notes.

![A payment: the shop polls until it is settled or declined](examples/payment.svg)

## Use

```sh
cargo install diagrams               # or, from a checkout: cargo install --path .
diagrams render flow.toml            # the SVG on stdout
diagrams render flow.toml -o out.svg
diagrams build docs/*.toml           # each as docs/<name>.svg beside its source
diagrams check docs/*.toml           # exit 1 if an SVG is missing or out of date (for CI)
```

Exit status: 0 done, 1 a diagram is wrong or out of date, 2 a usage error. A wrong
source is reported as compilers report code, so an editor can jump to it:

```text
docs/flow.toml:7:6: edge "a" -> "zz": no node has the id "zz"
  |
7 | to = "zz"
  |      ^^^^
```

As a library, `diagrams::render(&source)` gives the SVG, or a `diagrams::Error` with the
message and, where the error is about one place, its `location()`; `e.in_file(path)`
displays it as `file:line:column: message`, the way the CLI prints it. `diagrams::parse`
gives a checked `Diagram` to `render()` later; it is the only way to make one.

## The format

Every document has a `kind` and a `title`. The title is one sentence saying what the
picture shows: it becomes the SVG's `<title>` and `aria-label`, so screen readers and
search see it.

```toml
kind = "flow"
title = "A request goes through the cache to the database; a miss fills the cache."
direction = "right"        # flow and compare: "right" (default) or "down"
routing = "curved"         # flow and compare: "curved" (default) or "orthogonal"; a compare's
                           # panels take both from the top unless they set their own
theme = "auto"             # "auto" (default) or "inherit"; see Themes
background = false         # fill the picture with the theme's background

[[node]]
id = "cache"               # what edges and groups refer to
label = "Cache"            # defaults to the id; "\n" starts a new line
tag = "service"            # flow and compare: what it is, in small capitals under the label
note = "30 s TTL"          # smaller, muted text under that
tone = "accent"            # see Tones
shape = "box"              # flow and compare: "box" (default), "round", "diamond" or "cylinder"
group = "core"             # flow and compare: the [[group]] it is drawn inside

[[edge]]
from = "client"
to = "cache"
label = "GET"
tone = "plain"
style = "solid"            # or "dashed"
head = "arrow"             # flow and compare: what is drawn at `to`; see Markers
tail = "none"              # and at `from`
head_label = "1..*"        # flow and compare: text beside the end at `to`; see Markers
tail_label = "1"           # and at `from`

[[group]]                  # flow and compare
id = "core"
label = "The service"
tone = "plain"
```

### The short form

The same diagram, written shorter: nodes and groups as `id = "Label"` or `id = { ... }`
under `[nodes]` and `[groups]`, in the order written, and each edge as one string.

```toml
kind = "flow"
title = "A request goes through the cache to the database; a miss fills the cache."

edges = [
  "client -> cache: GET",            # solid
  "cache ..> db [accent]: miss",     # ..> is dashed; [tone] is optional
]

[groups]
core = "The service"

[nodes]
client = "Client"
cache = { label = "Cache", note = "30 s TTL", tone = "accent", group = "core" }
db = { label = "Database", tag = "postgres", group = "core" }
```

An edge string is `from -> to` or `from ..> to`, then an optional `[tone]`, then an
optional `: label`; the label is everything after the first colon. The arrow can also
be a class diagram's, as a word of its own (see Markers). Put `edges` above
the first `[table]` line: in TOML, every key after one belongs to that table. The two
forms mix, short entries first. In `compare`, each `[[panel]]` takes `edges = [...]`
and `[panel.nodes]`, `[panel.groups]`. `examples/components.toml` is written this way.

In `flow` and `compare`, a table among the `edges` is a note on a node:

```toml
edges = [
  "client -> cache: GET",
  { note = "Misses are about 2 %\nof all requests", on = "cache", tone = "accent" },
]
```

`tone` is optional. A node takes one note; a second is an error, since both fit on one sheet.
(A node's own `note` is different: smaller text inside its box.) In a `sequence` a note is
`over` a lifeline instead; see there.

Unknown keys and values are errors, not ignored, so a typo shows up at once. So are an edge
to a node that does not exist, an edge from a node to itself, two nodes with one id, a group
with no nodes, and a key the kind does not draw: `tag` or `direction` on a `stack`, `tone`
at the top of a `flow`, `end` anywhere but a `line`. (A `sequence` does take an edge from a node to itself.) The error says which kinds take it.

### `flow`

Nodes are placed in layers: each node one layer after the longest path that reaches it.
An edge that closes a cycle does not count for layering; it is routed like any other edge
and drawn back. Within a layer, nodes are ordered to keep edges short.

- An edge that passes a layer goes around the nodes in it, never through them.
- Labels have layers of their own between the node layers, and are placed like small
  nodes, so a label never sits on a node, a group's border or another label.
- Each group is one band across the layers it spans, so its box holds its own nodes and
  the labels of its own edges, and no others, even when other nodes share its layers. A
  node joined to a group sits beside it, and the label of an edge between two groups sits
  between them.
- Groups then close up: each slides whole toward what it is joined to, as far as the
  nodes, labels and boxes that share its layers allow.
- A note sits right beside its node, below it or, with `direction = "down"`, to its right,
  tied to it by a dotted line. It goes where its node goes, inside the same group's box, and
  edges go around it as they go around nodes.
- Boxes drawn together, in one layer and one group (or both in none), are one size
  along the arrows: a column of them is one width, a row one height. A diamond keeps
  its proportions.
- Nodes packed against each other in a layer move as one block, so a fan of edges
  balances about the node it leaves: the middle branch of three runs straight across,
  and the node sits over it, whatever the widths of the boxes and labels beside it.
- The placement always comes to rest. Where boxes and labels packed together would push
  each other along for good, it goes back to the shortest placement it passed and slides
  things only where that shortens the edges, so the picture is not stretched.
- Arrows leave and meet boxes square, and curves never overshoot the points they pass.
  Routed curved, a gap is widened until no curve across it runs steeper than about 50°,
  so edges that meet at one arrowhead, or fan out of one box, spread out gently.
- Edges that arrive at one node in the same tone and style meet just before it and share
  one arrowhead; an edge in another tone or style keeps its own, so colour keeps its meaning.
- Routed orthogonally, edges run along the axes, and each turn in a gap between layers
  has a lane of its own, so two edges never run along one line; turns that could never
  touch share one, so a fan's outer branches turn level. Nested turns that head the same
  way take the outer one first, so a fan never crosses itself. A gap too narrow for its
  lanes is widened. A long edge runs level wherever nothing in a layer is in the way, ends
  move level with what they head for where the side of the box allows, and every
  arrowhead has a straight run before it. Arrowheads that meet a side alone, with no
  edge leaving from it, sit at its middle, spread evenly if there are several; one moves
  off the middle by less than 4 px only where that saves its line a step. Edges that share an arrowhead join like
  branches: one turns onto the other's line and stops there. Two edges that trade lines
  in one gap, each turning onto the line the other leaves, would run together on one
  of them in any order of lanes; one of the lines moves a lane over first, so they
  cross once instead.

- A node's `shape` is its outline: `box`, `round` (a pill, for a start or an end),
  `diamond` (a decision) or `cylinder` (a store). The box around it is what the layout
  places; edges end on the outline itself, still square along the arrows. Ends keep to
  the middle of a diamond's side and off the curved part of a pill's or a cylinder's,
  so no line meets an outline nearly along it.

These hold for every graph, not only the examples: a test lays out hundreds of random
graphs, each with both routings, with and without shapes, notes and markers, and checks each of them.

### Markers

`head` is drawn where an edge meets `to`, `tail` where it leaves `from`: `arrow` (the
default head), `none` (the default tail), `triangle` (hollow), `diamond` (hollow) or
`filled-diamond`. The edge is still laid out from `from` to `to`, whatever its ends
show, so write the base class or the whole first and it comes first.

In an edge string the arrow says both: a marker for the tail, the line, a marker for
the head. `--` (or `-`) is solid and `..` dashed; at the head `>` is an arrow, `|>` a
triangle, `o` a diamond and `*` a filled one, and at the tail their mirror images,
`<`, `<|`, `o` and `*`.

| Arrow | Tail, line, head | In a class diagram |
|---|---|---|
| `a -> b`, `a --> b` | none, solid, arrow | a uses b |
| `a ..> b` | none, dashed, arrow | a depends on b |
| `a <\|-- b` | triangle, solid, none | b extends a |
| `a ..\|> b` | none, dashed, triangle | a implements b |
| `a *-- b` | filled diamond, solid, none | a owns b (composition) |
| `a o-- b` | diamond, solid, none | a holds b (aggregation) |
| `a -- b`, `a .. b` | none, solid or dashed, none | a is associated with b |

`head_label` and `tail_label` are short texts beside the two ends, each by the node it is
about: in a class diagram, how many of it there are. In an edge string they are in single
(or double) quotes, on their side of the arrow, and what is after the `:` stays in the
middle, for the relationship's name. Only a word in quotes between the two ids is such a
text, so an id may start with a quote itself:

```toml
edges = ["order '1' *-- '1..*' line: contains"]
```

Such a text sits just past the marker, above a line that runs right and to the right of
one that runs down, clear of every box, line and other text. The ends on that side of
the box spread out for it, and the box grows where they need more than it has.

Edges that show the same marker at the same end, on one side of a node, share it when
their tone and style are the same too: a base class has one triangle for all that extend
it. Ends with no marker, or with a text, never share. Where the markers differ, the box
grows until none of them touch. An end with no marker meets the outline. A marked tail
has as long a straight run after it as an arrowhead has before it, so a diamond sits
square on its box.

### `compare`

```toml
kind = "compare"
title = "Before: five modules call the payment SDK. After: one module does."

[[panel]]
title = "Before"
footer = "5 modules import the payment SDK"
footer_tone = "bad"
direction = "right"
[[panel.node]]
id = "checkout"
[[panel.edge]]
from = "checkout"
to = "sdk"

[[panel]]
title = "After"
# ...
```

Each panel is a `flow` with its own nodes, edges and groups (ids only need to be unique
within a panel). The panels' contents start at the same height, with a rule between them.

### `line`

The nodes are the stops, in the order they are listed. `label` goes above a stop, `note`
below it. Each edge is an arc above the labels, the narrowest lowest, so arcs never cross
the notes. An arc's label sits just above it, between its feet: where a label is wider than
its arc, the stops it spans move apart until it fits. `tone` at the top colours the track
and the stops; a node's own `tone` overrides it for its stop.

```toml
kind = "line"
title = "Services start in order; a failed start stops the ones already started."
tone = "accent"
end = "ready"              # a label at the end of the track
```

### `stack`

The nodes are layers, the first on top, all one width. No edges. `tone` at the top is the
default for layers that set none.

### `sequence`

The nodes are the participants, from left to right in the order they are listed; they take
`label`, `tag`, `note`, `tone` and `shape`, as in a `flow`. The edges are the messages, from
top to bottom in the order they are listed: `->` for a call, `..>` for a reply. A message
from a node to itself is drawn as a turn beside its lifeline.

```toml
kind = "sequence"
title = "The app polls until the job is done or has failed."
edges = [
  "app -> api: start the job",
  { loop = "every 2 s", edges = [
    "app -> api: status?",
    { note = "the token lasts an hour", over = "api" },
    "api -> api: check the token",
    { alt = [
      { when = "done", tone = "good", edges = ["api ..> app [good]: the result"] },
      { when = "failed", tone = "bad", edges = ["api ..> app [bad]: the reason"] },
    ] },
  ] },
  { opt = "the user asked for it", edges = ["app -> api: delete the job"] },
]

[nodes]
app = "App"
api = { label = "API", tag = "service" }
```

Among the messages in `edges`, a table is a note, or a frame around messages of its own.
Frames hold frames and notes too:

| Table | For |
|---|---|
| `{ loop = "...", edges = [...] }` | steps that repeat; the text says how often or until when |
| `{ opt = "...", edges = [...] }` | steps that may not happen; the text says when they do |
| `{ alt = [{ when = "...", edges = [...] }, ...] }` | two or more branches, of which one happens |
| `{ note = "...", over = "id" }` | a remark on a participant; `over = ["a", "b"]` reaches from the leftmost to the rightmost of several |

A `loop`, an `opt`, each branch of an `alt` and a `note` take a `tone`. This note is a sheet
of its own at one point in time; the `note` of a node is text in its box. A frame or a branch with no
messages is an error. Messages can also be written as `[[edge]]`s, which come after everything
in `edges`; frames and notes cannot.

- Each message has a row of its own. Its label sits above its arrow, between the two
  lifelines, which move apart until it fits.
- A frame holds its own messages and no others, and reaches from the first participant in
  it to the last. The frames in it are inset from its border.
- A note has a row of its own, between the messages it is written between, and covers the
  lifelines it is over and no others.
- A label or a condition sits on no arrow, border or other text. A lifeline stops above a
  text or a note in its way, and goes on below it.

A test lays out hundreds of random sequences and checks each of these.

## Tones

A tone says what a mark means. Each has one fixed hue that reads on light and dark
grounds; boxes get a tinted fill and a stroke in it, edges and their labels the colour
itself.

| Tone | For |
|---|---|
| `plain` | the default: the ink colour |
| `muted` | context, not the point: faded, with a dashed outline on boxes |
| `accent` | the thing under discussion |
| `good` | what is kept, passes or is chosen |
| `bad` | what is removed, fails or is refused |
| `warn` | what needs care |

Use one or two per picture. With every box in a colour, none of them stands out.

## Themes

- `auto` (default): the SVG has its own light and dark colours and switches with the
  viewer's `prefers-color-scheme`. Use it for SVG files shown as images, as GitHub does.
- `inherit`: text and lines take the surrounding text colour (`currentColor`), and the
  patches where a label crosses a line are the browser's `Canvas`. Nodes are see-through. Use
  it for SVG pasted into an HTML page, and give a dark page `color-scheme: dark`, which is
  what makes `Canvas` dark.

An SVG's styles apply to that SVG alone, so several can be pasted into one page.

In `auto`, nodes, notes, a sequence's frames and the labels on edges are filled with the
theme's background, so their text reads on a page of any colour. Lines, a `compare`'s titles
and the names along a `line` stand on the page itself: where it may not match the viewer's
scheme, set `background = true`.

## How it works, and its limits

- No font is loaded, so text widths are estimated per character class (`src/svg.rs`). The
  estimate errs wide, so a box fits its text in the usual sans-serif fonts; an unusual font
  can still be wider.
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
  heuristic, so a dense graph can have crossings a person would avoid), nest groups, or
  put a node in two groups; in a `sequence`, activation bars, parallel frames, or
  participants that come and go. Graphviz's `dot` does the same kind of layered layout, far
  more refined; this trades that for a small, readable format and one look.

## Development

```sh
cargo test --workspace         # unit tests, the examples, the CLI
cargo clippy --workspace --all-targets   # keep it at zero warnings
cargo run -- build examples/*.toml   # after a change to how anything is drawn
```

`site/index.html` is the project page: plain HTML that shows the committed example SVGs, opened
as a file or served as it is. `tests/site.rs` fails if a source on it differs from its example.

`site/editor.html` is the editor: it draws a source as it is typed, with this same renderer
compiled to WebAssembly (`web/`), and keeps the source in the address, so a copied link opens
the diagram. It has to be built and served over HTTP. `site/build.sh` puts the whole site in
`_site/`, which any static host can serve:

```sh
rustup target add wasm32-unknown-unknown   # once
site/build.sh
node web/check.mjs _site                   # the WebAssembly draws the examples as committed
python3 -m http.server -d _site            # then open http://localhost:8000/editor.html
```

`tests/output.rs` fails if a committed example SVG is not what its source renders now, so a
layout change shows up as a diff in `examples/*.svg`. Look at it before committing.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT),
at your option.
