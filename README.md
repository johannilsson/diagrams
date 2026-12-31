# diagrams

**Beautiful diagrams from plain text.** Write a few lines of text, and get one self-contained
SVG that looks right in a README, in documentation and in a proposal, in light and in dark.

![A web request, through a cache](examples/web.svg)

```
flow
title: A web request, through a cache.

client [round]: Client
api [accent]: API
cache [good]: Cache
  note: 30 s TTL
db [cylinder]: Database

client -> api
api -> cache [good]: hit
api -> db [warn]: miss
```

[Try it in the editor](https://markupartist.com/diagrams/editor.html), or `cargo install diagrams`.

It is one small, fast program written in Rust. No browser, no JavaScript, and nothing to load
where the picture is shown: commit the SVG next to its source, and GitHub, a docs site or a page
shows it as an image.

> **Experimental.** The format and the pictures can still change between versions, so pin the
> version you install. [Why it exists](#why-it-exists) says what is being tried.

Five kinds of diagram, each with a layout of its own rather than one general engine:

| Kind | Draws | Example |
|---|---|---|
| `flow` | boxes and labelled arrows, in layers along the arrows, with groups as boundaries | [web](examples/web.diagram), [cat](examples/cat.diagram), [request](examples/request.diagram), [components](examples/components.diagram), [network](examples/network.diagram), [orthogonal](examples/components-orthogonal.diagram), [decision](examples/decision.diagram), [large order](examples/large-order.diagram), [verbs](examples/verbs.diagram), [build and tests](examples/ci.diagram), [export](examples/export.diagram), [one log](examples/one-log.diagram), [checkout](examples/checkout.diagram), [states](examples/states.diagram), [terminal](examples/terminal.diagram), [notes](examples/notes.diagram), [classes](examples/classes.diagram), [colours](examples/colors.diagram) |
| `compare` | two or more flows side by side, each under a title, a line under each | [queue](examples/queue.diagram), [before-after](examples/before-after.diagram) |
| `line` | stops on one track in order, notes under them, arcs between them | [deploy](examples/deploy.diagram), [progress](examples/progress.diagram) |
| `stack` | layers from top to bottom | [architecture](examples/architecture.diagram), [layers](examples/layers.diagram), [service](examples/service.diagram), [migration](examples/migration.diagram), [pipelines](examples/pipelines.diagram) |
| `sequence` | participants side by side, and the messages between them in order, with loops and alternatives | [order](examples/order.diagram), [payment](examples/payment.diagram) |

![Before and after: who calls the payment SDK](examples/before-after.svg)

`flow` with groups and tags makes a component diagram in the spirit of C4: boundaries,
what each part is, what it does, and what the parts say to each other, without C4's
full notation.

![An online shop's components](examples/components.svg)

The same diagram with `routing: orthogonal`: every edge runs along the axes and turns
with a rounded corner.

![An online shop's components, routed orthogonally](examples/components-orthogonal.svg)

Nodes take a `shape`, so a flowchart reads as one: a pill to start and end, a diamond
for a decision, a cylinder for a store.

![A flowchart: request, cache check, database](examples/decision.svg)

Edges take a marker at each end, so a class diagram reads as one: a triangle for what
is extended or implemented, a filled diamond for the owner, written with the arrows
Mermaid uses (`<|--`, `*--`, `..|>`).

![A class diagram: an order, its lines, its customer and what it extends and implements](examples/classes.svg)

A note is a remark on a sheet of its own, beside the node it is on.

![An upload service, with a note on its limits and one on its timing](examples/notes.svg)

A `sequence` shows who says what to whom, in order, frames around what repeats or can
go more than one way, and notes.

![A payment: the shop polls until it is settled or declined](examples/payment.svg)

A picture follows its reader's light or dark setting. It can have [colours of its own](#colours)
for both, set once at the top.

![Photos are resized and published, drawn in colours of the picture's own](examples/colors.svg)

## Why it exists

I used to draw my diagrams by hand. Then I moved to Mermaid, and later to PlantUML, because I
liked how it spreads things out and its more compact style. Today I use both, and sometimes
have an agent write the SVG directly. This explores what could come next: pictures that follow
the reader's light or dark theme, and many other small things that make drawing a diagram
easy, fast and fun.

Mermaid, PlantUML and Graphviz still do far more than this does. The experiment asks a
narrower question: how good can the picture and its source be, if
the tool draws only a few kinds of diagram and takes almost no styling?

One principle decides the rest:

> A diagram should look like someone spent twenty minutes arranging it, even when they spent
> thirty seconds writing it.

What it tries out:

- **A layout per kind.** A comparison, a timeline and a sequence are different pictures, so each
  is laid out for what it shows, with promises that a test checks on random input.
- **Meaning instead of styling.** You write that something is `good`, `bad` or `muted`, not which
  colour it has. The diagrams then look alike, in light and dark. What `good` looks like can be set
  [once for the picture](#colours), never for one box.
- **A source worth reading.** It is short plain text without quotes or closing brackets, so a
  change to a diagram can be reviewed like a change to code.
- **Mistakes that show.** A misspelt name is an error with its line and column, not an extra box
  in the picture. That helps a person, and it helps an AI that writes the source and has to
  correct itself.
- **A file that lasts.** The result is one SVG that needs no script, font or service to be shown,
  and the same source gives the same bytes, so CI can tell when a picture is out of date.

What it gives up: the other tools' many diagram types, their fine control, and GitHub drawing
the source for you, as it does with Mermaid. For something settled, or a kind of diagram that
is not here, use [Mermaid](https://mermaid.js.org) or [PlantUML](https://plantuml.com).

## Use

```sh
cargo install diagrams                  # or, from a checkout: cargo install --path .
diagrams render flow.diagram            # the SVG on stdout
diagrams render flow.diagram -o out.svg
diagrams render flow.diagram --scheme dark   # its dark colours alone, for a dark terminal
diagrams build docs/*.diagram           # each as docs/<name>.svg beside its source
diagrams check docs/*.diagram           # exit 1 if an SVG is missing or out of date (for CI)
```

Exit status: 0 done, 1 a diagram is wrong or out of date, 2 a usage error. A wrong
source is reported as compilers report code, so an editor can jump to it:

```text
docs/flow.diagram:7:6: edge "a" -> "zz": no node has the id "zz"
  |
7 | a -> zz: GET
  |      ^^
```

An AI agent can be pointed to [llms.txt](https://markupartist.com/diagrams/llms.txt): how to
write, render and correct a diagram, in one file.

As a library, `diagrams::render(&source)` gives the SVG, or a `diagrams::Error` with the
message and, where the error is about one place, its `location()`; `e.in_file(path)`
displays it as `file:line:column: message`, the way the CLI prints it. `diagrams::parse`
gives a checked `Diagram` to `render()` later, or to `render_in(Scheme::Dark)` for one
scheme's colours alone; it is the only way to make one.

## The format

A source is text: the kind on the first line, then lines of `what [tone]: text`. By
convention it is in a `.diagram` file.

```
# A comment, on a line of its own.
flow
title: A request goes through the cache to the database; a miss fills the cache.

client: Client
group core: The service
  cache [accent]: Cache
    tag: service
    note: 30 s TTL
      per key
  db [cylinder]: Database

client -> cache: GET
cache ..> db [accent]: miss
note on cache [warn]: Misses are about 2 %
  of all requests
```

- **The kind** is `flow`, `compare`, `sequence`, `line` or `stack`.
- **The text** is everything after the first colon, as it is: no quotes, and no escapes. It
  can hold colons, brackets and `#`. The brackets and the text are optional where they say
  nothing: `web -> env` is an edge, and `web` alone is a node.
- **Indentation**, in spaces, means "belongs to": the details of a node, the nodes and groups in a
  group, the steps in a loop. Lines that belong together line up. A text goes on over
  several lines when the next one is indented under it. The exceptions are the lines that hold
  other lines, including `colors:`. For a multiline label on a node, a `row`, a `group`,
  a `panel` or a frame of a `sequence`, indent `label: ...` under it. Long labels and notes
  wrap between words in node boxes and inside Stack containers.
- **Blank lines** mean nothing. A `#` with a space after it starts a comment, on a line of
  its own, also in the middle of a text; `#1 slow` is text.
- **Order**: nodes are drawn in the order they are written, where the edges leave a choice.
  Settings come first, in the diagram and in a panel; then nodes and edges, in any order.

| Line | For |
|---|---|
| `title: ...` | one sentence saying what the picture shows: the SVG's `<title>` and `aria-label`, so screen readers and search see it. The only line a source must have |
| `direction: right` | `flow` and `compare`: `right` (default) or `down` |
| `routing: curved` | `flow` and `compare`: `curved` (default) or `orthogonal` |
| `theme: auto` | `auto` (default) or `inherit`; see [Themes](#themes) |
| `colors:` | under it, the picture's own colours, such as `accent: #7a3cff`; see [Colours](#colours) |
| `background: true` | fill the picture with the theme's background |
| `id [tone, shape]: Label` | a node. The label defaults to the id. For the shapes see [`flow`](#flow), and for the tones [Tones](#tones) |
| `tag: ...`, under a node | `flow`, `compare` and `sequence`: what it is, in small capitals under the label |
| `note: ...`, under a node | smaller, muted text under that |
| `group id [tone]: Label` | `flow` and `compare`: a boundary around the nodes indented under it, and around the groups, to any depth |
| `a -> b [tone]: text` | an edge; `a ..> b` is dashed. A `flow` and a `compare` also take a class diagram's arrows; see [Markers](#markers) |
| `note on id [tone]: ...` | `flow` and `compare`: a remark on a sheet beside a node. A node takes one |

An id is one word of letters, digits, `-`, `_` and `.`, without `--` or `..`, which are the
lines of arrows. It cannot be a word that means
something of its own, in any kind: `title`, `theme`, `colors`, `background`, `direction`, `routing`,
`tone`, `panel`, `footer`, `group`, `label`, `tag`, `note`, `loop`, `opt`, `alt`, `else`; and
in a `line` or a `sequence` also `end`, and in a `line` also `start`.

Unknown words and values are errors, not ignored, so a typo shows up at once. So are an edge
to a node that does not exist, an edge from a node to itself (except in a `sequence`), two
nodes with one id, a group with no nodes, a line that lines up with nothing, a control
character, and what the kind does not draw: a `tag` or a `direction` in a `stack`, a `tone:`
at the top of a `flow`. The error says where, and which kinds take it.

### `flow`

Nodes are placed in layers: each node one layer after the longest path that reaches it.
An edge that closes a cycle does not count for layering; it is routed like any other edge
and drawn back. Of two nodes with edges both ways, the one reached first comes first, unless
something else leads to the other and the edges are shorter the other way around. Within a layer, nodes are ordered to keep edges short and
to have few of them cross.

- An edge that passes a layer goes around the nodes in it, never through them.
- An edge stays out of the box of a group that holds neither of its ends: where the first
  layout takes one through, everything is placed again with each edge kept on one side of
  the groups it runs beside. With one group or two that always works. With more, a group
  can lie between two others that are joined, with no way around it in these layers, and
  the edge then goes through; so may a few more where there are many groups and edges.
- Labels have layers of their own between the node layers, and are placed like small
  nodes, so a label never sits on a node, a group's border or another label. A curve may
  cross the place of another edge's label: the label then slides along its own edge to the
  nearest clear place, if there is one. A long edge has its label halfway, but one that
  is drawn out of a `diamond` has it next to that, so the answers to a decision are read together.
- Each group is one band across the layers it spans, so its box holds its own nodes and
  the labels of its own edges, and no others, even when other nodes share its layers. A
  node joined to a group sits beside it, and the label of an edge between two groups sits
  between them.
- A group's box is as wide as its title. Where its nodes take less, they sit in the middle
  under it, and what is outside moves out of the way. Where an arrow goes down through a
  title, there is room under it to see the arrow go on.
  Routed orthogonally, it turns above the box, not behind the title.
- A group's border stands further from its nodes along the arrows than across them, so the
  arrowhead of an edge that comes into the group is inside it, clear of the border.
- A group in a group is placed the same way inside it: its box, title and all, is held by the
  other's as a node is, and an edge that leaves the outer group goes around the inner ones it has
  nothing to do with. With one group in another that always works; with more, as above.
- A chain inside a group is evenly spaced where nothing is in the way, though what is beside the
  group pushes some of its layers further apart than others.
- Groups then close up: each slides whole toward what it is joined to, as far as the
  nodes, labels and boxes that share its layers allow. A line that runs along its box
  does not pull it: the line goes where the box goes.
  With groups in groups, so do any number of things at once where that shortens the edges, so what
  sits between two groups does not keep them apart.
- A note sits right beside its node, below it or, with `direction: down`, to its right,
  tied to it by a dotted line. It goes where its node goes, inside the same group's box, and
  edges go around it as they go around nodes.
- Boxes drawn together, in one layer and one group (or both in none), are one size
  along the arrows: a column of them is one width, a row one height. A diamond keeps
  its proportions.
- Nodes packed against each other in a layer move as one block, so a fan of edges
  balances about the node it leaves: the middle branch of three runs straight across,
  and the node sits over it, whatever the widths of the boxes and labels beside it.
- A placement that has closed up is then balanced, though the picture may get a little larger:
  a line that can run straight does, a box sits over the middle of its branches, or on the
  middle line of what leads to it, and boxes on the branches of one box keep even gaps. An
  edge that leads back counts for less, so it bends rather than the way there, and a group
  does not get wider only for a line to go straight. A box also changes places along its
  layer where fewer lines cross for it. Where balance would make more lines cross, the
  picture keeps the closed-up placement. A picture of 40 boxes or more may be balanced only
  in part, so that it is still drawn at once.
- If a direct edge and a longer route meet again, the direct edge can run through the
  middle of the fork or join. For fewer than 40 nodes, the layout tries this and keeps
  it only when more boxes have a straight line through them, with no extra crossings
  or lines behind labels. Orthogonal routes must fit the original space. Curved routes
  can use up to 2% more in either dimension if at least two more boxes line up.
  A `diamond` gets more: where its direct answer would bend and can run straight, the
  picture may grow by the height of a one-line box each way, and have two more bends for
  each such answer, for its detour to turn off and back. No straight arrow outside the
  detour bends for it, and none that leads back. Routed orthogonally, the answer still
  bends where it shares its arrowhead with the detour.
  Elsewhere the steps of a chain keep the line, middle to middle, and an arrow past some
  of them or back over them goes around. A straight one past them bends only where the whole
  chain beside it is then in line, and a straight one back does not.
- The placement always comes to rest. Where boxes and labels packed together would push
  each other along for good, it goes back to the shortest placement it passed and slides
  things only where that shortens the edges, so the picture is not stretched.
- Arrows leave and meet boxes square, and curves never overshoot the points they pass.
  Routed curved, a gap is widened until no curve across it runs steeper than about 50°,
  so edges that meet at one arrowhead, or fan out of one box, spread out gently.
- A long edge runs level wherever nothing in a layer is in the way, and ends move level
  with what they head for where the side of the box allows. Routed curved, an edge keeps
  its place among the others in a layer as it does. It crosses a gap that holds no labels
  in one curve, and a label it bends at stays on the slope.
- A curved return with a label can run level past the boxes it goes around. Where
  there is room, the label sits halfway along the straight stretch between the
  bends. An answer to a decision stays by its diamond.
- Edges that arrive at one node in the same tone and style meet just before it and share
  one arrowhead; an edge in another tone or style keeps its own, so colour keeps its meaning.
- When two branches lead to boxes equally far either side of the source, one straight
  arrow can set the position of the other. An unlabelled arrow into a terminal box can
  meet it up to 12 px off centre to mirror its neighbour, clear of the corners. In
  Checkout this keeps both arrows from Queue straight beside the tracking return.
- Routed orthogonally, edges run along the axes, and each turn in a gap between layers
  has a lane of its own, so two edges never run along one line; turns that could never
  touch share one, so a fan's outer branches turn level. Nested turns that head the same
  way take the outer one first, so a fan never crosses itself. A gap too narrow for its
  lanes is widened. Every arrowhead has a straight run before it. An edge that is alone
  on a side of a box normally leaves or meets it in the middle. Several spread evenly
  about the middle. Beside a direct route through the middle, a detour or return
  can take one side. Apart from mirrored branches, a centred end can shift less than
  4 px to save its line a step.
  Edges that share an arrowhead join like branches: one turns onto the other's
  line and stops there. Two edges that trade lines in one gap, each turning onto the line
  the other leaves, would run together on one of them in any order of lanes; one of the
  lines moves a lane over first, so they cross once instead.

- A node's `shape` is its outline: `box`, `round` (a pill, for a start or an end),
  `diamond` (a decision) or `cylinder` (a store). The box around it is what the layout
  places; edges end on the outline itself, still square along the arrows. Ends keep to
  the middle of a diamond's side and off the curved part of a pill's or a cylinder's,
  so no line meets an outline nearly along it.

These hold for every graph, not only the examples: a test lays out hundreds of random
graphs, each with both routings, with and without shapes, notes and markers, and checks each of them.

### Markers

An edge in a `flow` or a `compare` can end in more than an arrowhead, as in a class diagram:

```
flow
title: An order owns its lines, refers to a customer, and can be printed.

order: Order
line: Line
customer: Customer
printable: Printable

order '1' *-- '1..*' line: contains
order o-- customer
order ..|> printable
```

The arrow says what is drawn at both ends: a marker for the first id, the line, and a marker
for the second. `--` (or `-`) is solid and `..` dashed; at the second id `>` is an arrow, `|>` a
triangle, `o` a diamond and `*` a filled one, and at the first their mirror images, `<`, `<|`,
`o` and `*`. These arrows have a space on each side; only `->` and `..>` go without.

| Arrow | First end, line, second end | In a class diagram |
|---|---|---|
| `a -> b` | none, solid, arrow | a uses b |
| `a ..> b` | none, dashed, arrow | a depends on b |
| `a <\|-- b` | triangle, solid, none | b extends a |
| `a ..\|> b` | none, dashed, triangle | a implements b |
| `a *-- b` | filled diamond, solid, none | a owns b (composition) |
| `a o-- b` | diamond, solid, none | a holds b (aggregation) |
| `a -- b`, `a .. b` | none, solid or dashed, none | a is associated with b |

In `flow` and `compare`, `a -> b` and `b <-- a` draw the same picture. So do `a ..> b`
and `b <.. a`. Leave spaces around a left-pointing arrow. For class markers, lines
without an arrowhead and double-headed arrows, the first id still comes first in
layout. Write the base class or the whole first. `-->` is an error because other
formats draw it solid in one kind of diagram and dashed in another.

Text in single (or double) quotes between the arrow and an id stands beside that id's box: in a
class diagram, how many of it there are. It is the only text in quotes; what is after the `:`
stays in the middle, for the relationship's name.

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

```
compare
title: Before: five modules call the payment SDK. After: one module does.

panel: Before
  footer [bad]: 5 modules import the payment SDK
  checkout
  sdk: payments-sdk
  checkout -> sdk [bad]

panel: After
  footer [good]: 1 module imports it
  # ...
```

Each panel is a `flow` with everything in it indented: its own nodes, edges, groups and notes
(ids only need to be unique within a panel), an optional `footer`, a line under it such as its
conclusion, and its own `direction` and `routing` where they differ from the ones at the top. The panels' contents start at the same height, with a rule between them.

### `line`

The nodes are the stops, in the order they are listed. `label` goes above a stop, `note` below
it. Each edge is an arc above the labels, so arcs never cross the notes.
Arcs over separate stretches can sit at the same height. Where they overlap, the narrower
span sits lower.
An arrowhead points the way its arc comes in, and each arc has a place of its own at a stop:
no arrowhead sits on another arc. An arc leans in as far as the arcs under it and their labels
leave room for. An arc's label sits just above it, between its feet. Where the arcs or a label
need more room, the stops move apart until they fit. `tone` at the top is the default for
stops that set none. A stop's tone also colours the track that leads up to it, so a line can
show [how far things have come](examples/progress.diagram): `good` for what is done, `accent`
for what is going on, `muted` for what is left. A `good` stop is filled and the track up to a
`muted` one is thin. To make the current step explicit even in grey, write it in
the label, as in `beta [accent]: Beta · now`.

```
line
title: Services start in order; a failed start stops the ones already started.
tone: accent
start: boot
end: ready

db: Database
api: API
  note: waits for the database
api ..> db [bad]: failed start
```

`start` and `end` are labels at the ends of the track. A stop cannot have either as its id.

### `stack`

Layers run from top to bottom at one width, with a small gap between them. Use a
`row` for peers and a `group` for layers that belong together. Each top-level block has
one outline. There are no edges, so a column in one row implies no connection to a
column in another.

```text
stack
title: Web service

row
  web: Web
  mobile: Mobile
  cli: CLI

group backend: Backend
  api: Application
  row
    orders: Orders
    payments: Payments
    stock: Inventory
  domain: Domain
    note: Shared business rules

row
  db: PostgreSQL
  cache: Redis
```

![Clients, backend and storage](examples/service.svg)

- Indent children in reading order. A row gives each child the same width. A group
  gives each the full width. Either can hold the other. Each needs at least one child.
  Nest up to eight rows and groups in total along any path, counting the outer block.
  Components and their properties do not count. Rows multiply the space needed for
  columns. If the result is too wide to draw accurately, use fewer columns or levels.
- A bare keyword has no heading. In `row clients: Clients` or `group core: Core`, the
  heading spans the block. Omit the label to show the id, or use an indented `label:`
  for several lines. Named containers and components share one set of unique ids.
  `row` alone or with just a label or note still names a component.
- A row takes its tallest child's height. A shorter group divides spare height evenly
  among its children. Text inside containers wraps between words, keeping authored
  breaks. A long word widens the whole picture. Peers stay side by side even when
  the SVG is scaled down. There are no spans or width settings.
- `tone:` sets the default for top-level blocks. As before, even a standalone
  component marked `[plain]` takes that default. A container marked `[plain]` clears it.
  Inside, each surface shows the nearest explicit tone, without assigning a status
  to unmarked children. A local colour replaces the surrounding tint. `[plain]` and
  `[muted]` return to the ground. Only a top-level `[muted]` outline is dashed.
  Write the status in the text too, as in [migration](examples/migration.svg).
  See [pipelines](examples/pipelines.svg) for groups inside a row.

### `sequence`

The nodes are the participants, from left to right in the order they are listed; they take
a `tag`, a `note`, a tone and a shape, as in a `flow`. The edges are the messages, from
top to bottom in the order they are listed: `->` for a call, `..>` for a reply. A message
from a node to itself is drawn as a turn beside its lifeline.

```
sequence
title: The app polls until the job is done or has failed.

app: App
api: API
  tag: service

app -> api: start the job
loop: every 2 s
  app -> api: status?
  note over api: the token lasts an hour
  api -> api: check the token
  alt [good]: done
    api ..> app [good]: the result
  else [bad]: failed
    api ..> app [bad]: the reason
opt: the user asked for it
  app -> api: delete the job
```

Among the messages are notes, and frames around the steps indented under them. Frames hold
frames and notes too:

| Line | For |
|---|---|
| `loop: ...` | steps that repeat; the text says how often or until when |
| `opt: ...` | steps that may not happen; the text says when they do |
| `alt: ...`, then `else: ...` | two or more branches, of which one happens; each text says when. An `else` lines up with its `alt`, and there can be several |
| `note over id: ...` | a remark on a participant; `note over a, b` reaches from the leftmost to the rightmost of several |

Each of them takes a tone. This note is a sheet of its own at one point in time; the `note`
under a node is text in its box. A frame ends where the indentation does, and one with no
messages is an error.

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

A tone says what a mark means. Each has one hue that reads on light and dark grounds;
boxes get a tinted fill and a stroke in it, edges the colour itself. A text in a tone, such as
an edge's label or a panel's footer, has some of the ink mixed in, so that it can be read.

| Tone | For |
|---|---|
| `plain` | the default: the ink colour |
| `muted` | context, not the point: faded, edges and their labels too, with a dashed outline on boxes |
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
scheme, set `background: true`.

## Colours

`colors:` sets the picture's own colours, one on each line under it: `ink`, `bg` and the
tones `accent`, `good`, `bad` and `warn`. Those left out keep their default. `plain` and
`muted` are drawn in the ink.

```
flow
title: The shop charges a payment.
colors:
  ink: #2b1d0e, dark #f3e9dc
  bg: #fffaf0, dark #1a1410
  accent: #7a3cff
  warn: #b36b00, dark #ffb84d

shop: Shop
payments [accent]: Payments
shop -> payments: charge
```

- A colour is `#rrggbb` or `#rgb`. After a comma, `dark` gives another for dark mode.
- `ink` and `bg` need both, since no one text or ground suits both. A tone can have one that
  reads on light and dark.
- `theme: inherit` takes its ink and background from the page and cannot tell whether that is
  dark, so there only a tone can be set, to one colour.
- Only under `colors:` are these words colours: a node can have `accent` as its id. A text
  that is itself a colour, such as `good: #123`, goes in a `label:` under such a node, since
  it is most often a line of `colors:` that lost its indent.

### In a page

A page that has the SVG pasted into it can set the colours too, in either theme, for all its
diagrams or for those inside one element. The page's win over the source's:

```css
:root { --diagrams-accent: #7a3cff; --diagrams-good: #2f8f6b; }
@media (prefers-color-scheme: dark) {
  :root { --diagrams-accent: #a98bff; }
}
```

They are `--diagrams-ink`, `--diagrams-bg`, `--diagrams-accent`, `--diagrams-good`,
`--diagrams-bad` and `--diagrams-warn`; one that is not set stays as it was. A text in a
tone is mixed from that tone and the ink, also when the page sets them. A colour set once
is for light and dark both, so set `ink` and `bg` for each. An SVG in an `<img>`, as on
GitHub, does not see the page's colours.

### In a terminal

What turns an SVG into an image, for a terminal or a document, often knows neither CSS
variables nor dark mode, as `librsvg` and `resvg` do not. It draws the light colours.
`--scheme dark` gives it the dark ones alone, whatever the `theme`, and `--scheme light` the
light. Without a scheme, `theme: inherit` takes its ink from a page that is not there, so texts
in a tone have none mixed in and are paler:

```sh
diagrams render flow.diagram --scheme dark | rsvg-convert -o flow.png
```

The ground around the boxes stays see-through. `background: true` fills it, and `bg` under
`colors:` can be the terminal's own background. `build` and `check` take no scheme: the SVG
beside a source has both.

## How it works, and its limits

- No font is loaded, so text widths are estimated per character class (`src/svg.rs`). The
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

## Development

```sh
cargo test --workspace         # unit tests, the examples, the CLI
cargo clippy --workspace --all-targets   # keep it at zero warnings
cargo run -- build examples/*.diagram golden/*.diagram   # after a change to how anything is drawn
```

`site/index.html` is the project page: plain HTML that shows the committed example SVGs, opened
as a file or served as it is. `tests/site.rs` fails if a source on it differs from its example.

`site/llms.txt` is the format and the commands for an AI agent, in one file of Markdown as
[llmstxt.org](https://llmstxt.org) describes it. `tests/site.rs` renders its sources and checks
that it names every word and every example.

`site/editor.html` is the editor: it draws a source as it is typed, with this same renderer
compiled to WebAssembly (`web/`), and keeps the source in the address, so a copied link opens
the diagram; `editor.html#example=payment` opens that example. It can show, copy and download
the light or the dark colours alone. It has to be built and served over HTTP. `site/build.sh` puts the whole site in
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
