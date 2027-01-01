# `flow`

Boxes and labelled arrows, in layers along the arrows, with groups as boundaries. The lines it
takes are in [the format](format.md#every-line).

![An online shop's components](../examples/components.svg)

`direction: down` runs the layers from top to bottom. `routing: orthogonal` draws every edge
along the axes, with rounded corners. This is the same diagram routed that way:

![An online shop's components, routed orthogonally](../examples/components-orthogonal.svg)

With groups and tags, a `flow` is a component diagram in the spirit of C4, without C4's full
notation. It shows the boundaries, what each part is and does, and what the parts say to each other.

A `note on` a node is a remark on a sheet of its own, beside the node:

![An upload service, with a note on its limits and one on its timing](../examples/notes.svg)

## Shapes

A node's `shape` is its outline:

- `box`: the default
- `round`: a pill, for a start or an end
- `diamond`: a decision
- `cylinder`: a store

![A flowchart: request, cache check, database](../examples/decision.svg)

The layout places the rectangle around the shape, but an edge ends on the outline itself. It
meets the outline square along the arrows, never nearly along it. For that, edges keep to the
middle of a diamond's side, and off the curved part of a pill or a cylinder.

## Markers

An edge in a `flow` or a `compare` can end in more than an arrowhead, as in a class diagram:

```diagram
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

![A class diagram: an order, its lines, its customer and what it extends and implements](../examples/classes.svg)

The arrow has three parts: a marker for the first id, the line, and a marker for the second id.
Either marker can be left out.

| Part | Written | Drawn |
|---|---|---|
| Line | `--` or `-` | solid |
| | `..` | dashed |
| Marker | `>` at the second id, `<` at the first | an arrowhead |
| | `\|>` at the second id, `<\|` at the first | a triangle |
| | `o` | a diamond |
| | `*` | a filled diamond |

Put a space on each side of the arrow. Only `->` and `..>` can go without.

These are the arrows a class diagram uses:

| Arrow | First end, line, second end | In a class diagram |
|---|---|---|
| `a -> b` | none, solid, arrowhead | a uses b |
| `a ..> b` | none, dashed, arrowhead | a depends on b |
| `a <\|-- b` | triangle, solid, none | b extends a |
| `a ..\|> b` | none, dashed, triangle | a implements b |
| `a *-- b` | filled diamond, solid, none | a owns b (composition) |
| `a o-- b` | diamond, solid, none | a holds b (aggregation) |
| `a -- b`, `a .. b` | none, solid or dashed, none | a is associated with b |

`-->` is an error, because other formats draw it solid in one kind of diagram and dashed in another.

### Which node comes first

An arrow can point left. `b <-- a` draws the same picture as `a -> b`, and `b <.. a` the same
picture as `a ..> b`.

With any other arrow, the node before the arrow is laid out first. That goes for class markers,
for edges without an arrowhead and for edges with one at both ends. So write the base class or
the whole before the arrow.

### Text at an end

An edge can have a text at each end, beside the node's box. Write it in quotes, between the node's
id and the arrow. In a class diagram, it says how many of the node there are, as in
`order '1' *-- '1..*' line`. The quotes can be single or double. This is the only text in quotes.
The relationship's name goes after the `:` as usual, and is drawn in the middle.

The text is drawn just past the marker. It is above an edge that runs right, and to the right of
one that runs down. It is clear of every box, line and other text. The
edges on that side of the box spread out to make room, and the box grows if they need more.

### Shared markers

Edges share a marker when they all leave one side of a node, or all arrive at it. The marker, the
tone and the style (solid or dashed) must be the same too. A base class then has one triangle for all the classes that extend it. An end with no marker, or with a text in
quotes, never shares.

Where the markers differ, the box grows until none of them touch. Each marker has a straight run
of the edge behind it, as long where the edge leaves as where it arrives, so it sits square on its box. An end with no marker meets
the outline.

## How it is laid out

Nodes are placed in layers. Each node is one layer after the longest path that reaches it. Within a layer, nodes
are ordered to keep edges short and to have few of them cross.

An edge that closes a cycle does not count when the layers are chosen. It is routed like any other
edge, and drawn back. If two nodes have edges both ways, the one that is reached first comes
first. The other comes first instead if something else leads to it and the edges get shorter
that way.

### Boxes and notes

- Boxes in one layer are one size along the arrows, if they are in the same group or all in none.
  A column of them has one width, and a row one height. A diamond keeps its proportions.
- A note sits right beside its node, tied to it by a dotted line. It is below the node or, with
  `direction: down`, to its right.
- A note goes where its node goes, inside the same group's box. Edges go around notes as they go
  around nodes.

### Groups

What is in a group's box:

- A group's box holds its own nodes and the labels of its own edges, and no others. It is one band
  across the layers it spans, even when other nodes share those layers.
- A node that is joined to a group sits beside it. The label of an edge between two groups sits
  between them.
- A group's box is at least as wide as its title. If its nodes take less room, they sit in the
  middle under the title, and what is outside moves out of the way.
- The border stands further from the nodes along the arrows than across them. The arrowhead of an
  edge that comes into the group is then inside the box, clear of the border.
- Where an edge goes down through a title, there is room under the title to see the edge go on.
  Routed orthogonally, the edge turns above the box, not behind the title.
- A chain inside a group is evenly spaced where nothing is in the way. What is beside the group
  can push some of its layers further apart than others.

How edges go around groups:

- An edge stays out of the box of a group that holds neither of its ends. If the first layout
  takes an edge through such a box, everything is placed again, with each edge kept on one side
  of the groups it runs beside.
- With one or two groups, that always works. With more, a group can lie between two others that
  are joined, with no way around it in these layers. The edge then goes through. Where there are
  many groups and edges, a few more edges can go through too.

Groups in groups:

- The outer group holds the inner group's box, with its title, as it holds a node.
- An edge that leaves the outer group goes around the inner groups it has nothing to do with. With
  one group in another, that always works. With more, an edge can go through.

How groups close up:

- When everything is placed, each group slides as a whole toward what it is joined to. It goes as far as the
  nodes, labels and boxes in its layers allow.
- An edge that only runs along a group's box does not pull the group. The edge goes where the box
  goes.
- With groups in groups, several things can slide at once if that shortens the edges. What sits
  between two groups then does not keep them apart.

### Balance

What is balanced:

- Nodes that are packed against each other in a layer move as one block. The edges that fan out
  of a node then balance about it. The middle one of three runs straight across, whatever the
  widths of the boxes and labels beside it.
- When a placement has closed up, it is balanced, though the picture may get a little larger:
  - An edge that can run straight does.
  - A box sits over the middle of its branches, or on the middle line of what leads to it.
  - Boxes on the branches of one box keep even gaps.
  - A box changes places with others in its layer if fewer edges cross for it.
- An edge that leads back counts for less than one that leads forward. If one of the two has to
  bend, it is the edge that leads back.
- A group does not get wider only to make an edge straight.

Where it stops:

- If balance would make more edges cross, the picture keeps the closed-up placement.
- A picture of 40 boxes or more may be balanced only in part, so that it is still drawn at once.
- The placement always comes to rest. If boxes and labels that are packed together
  would push each other along for good, the layout goes back to the shortest placement it passed.
  From there it slides things only where that shortens the edges, so the picture is not stretched.

A direct edge beside a longer route:

- If a direct edge and a longer route meet again, the direct edge can run through the middle of
  the fork or join. The layout tries this for fewer than 40 nodes. It keeps the result only if more
  boxes have a straight line through them, with no more crossings or edges behind labels.
- With orthogonal routing, the result must fit the original space. With curved routing, it can use
  up to 2% more in either dimension, if at least two more boxes line up.
- A `diamond` gets more room if its direct answer would bend and can run straight. The picture may
  then grow by the height of a one-line box each way. For each such answer it may also have two
  more bends than without it, where the detour turns off and back.
- For an answer that needs this extra room, no straight edge outside the detour bends, and no straight
  edge that leads back does.
- A direct answer that is straight, but off the middle of a box, can move to the middle. The picture may
  then also grow by the height of a one-line box each way. It gets no more bends, and no box leaves the line.
- An edge that leads back can be on the same side of the box where the detour ends. The direct edge can
  keep the middle there if it shares its arrowhead with the detour.
- Where the detour starts, it leaves the box beside the direct edge. If an edge that leads back arrives on
  that side too, the layout does not hold the direct edge in the middle.
- Where the direct edge has the middle, the main route can go on so from box to box. An edge before or after it
  then has the middle too, if only an edge that leads back is beside it. An edge with nothing beside it does not end this.
- With curved routing, an edge that leads back from one end to the other of a direct route that is all in line goes around
  that route. It may swing out and back once more for that, with one more bend.

A chain beside an edge that skips some of its steps, or that leads back over them:

- The layout tries the direct edge in the middle first, as above. If that result is better, the
  direct edge keeps the middle. Otherwise the layout tries the chain there, with the other edge around it.
- An edge out of a `diamond` is an answer. The chain beside a direct answer is its detour, so the
  layout does not try to put that chain in the middle.
- The layout tries the chain for fewer than 40 nodes. It does so where
  the edges on one side of a box meet it in two places. For example, three edges meet a box in two places if
  two of them share an arrowhead. No edge there may have a text at its ends, or another marker than a plain
  arrowhead.
- The other edge can also be a shorter route through boxes of its own. Nothing else may join those boxes,
  and the route may not start at a `diamond`.
- It keeps the result only if more boxes are in line, and none that was in line is moved off it. No
  more edges may cross or run behind labels.
- The picture may grow by the height of a one-line box each way. A direct answer and a chain in one picture
  share that room. The picture may have two more bends for each
  edge or route that goes around a chain that is all in line.
- A straight edge that skips steps, or is part of the shorter route, bends only if the whole chain beside it
  is then in line. No other straight edge bends for the chain, and no straight edge that leads back does.

Two branches that mirror each other:

- When two branches lead to boxes equally far on either side of the box they leave, one straight
  edge can set the position of the other.
- An edge with no label, into a box that no edge leaves, can meet that box up to 12 px off its
  middle to mirror its neighbour. It stays clear of the corners. In
  [Checkout](../examples/checkout.svg), this keeps both edges from Queue straight beside the
  tracking return.

### Labels

- Labels have layers of their own between the layers of nodes, and are placed like small nodes. So
  a label never sits on a node, a group's border or another label.
- A curve may cross the place of another edge's label. The label then slides along its own edge to
  the nearest clear place, if there is one.
- A long edge has its label halfway. If the edge leaves a `diamond`, the label is beside the
  diamond instead, so that the answers to a decision are read together.
- A curved edge that leads back can run level past the boxes it goes around. Where there is room,
  its label sits halfway along that level stretch, between the bends. An answer to a decision
  stays by its diamond.

### Edges

- An edge that passes a layer goes around the nodes in it, never through them.
- Edges leave and meet boxes square. Curves never overshoot the points they pass.
- A long edge runs level wherever nothing in a layer is in the way. Its ends move level with what
  they head for, where the side of the box allows.
- Edges that arrive at one node in the same tone and style meet just before it, and share one
  arrowhead. An edge in another tone or style keeps its own, so colour keeps its meaning.

With curved routing:

- A gap between layers is widened until no curve across it is steeper than about 50°. Edges that
  meet at one arrowhead, or fan out of one box, then spread out gently.
- An edge that runs level keeps its place among the others in a layer.
- An edge crosses a gap that holds no labels in one curve. If it bends at a label, the label stays
  on the slope.

### Orthogonal routing

Lanes:

- Edges run along the axes. Each turn in a gap between layers has a lane of its own, so two edges
  never run along one line.
- Turns that could never touch share a lane, so the outer branches of a fan turn level.
- Where nested turns head the same way, the outer one comes first, so a fan never crosses itself.
- A gap that is too narrow for its lanes is widened.
- Two edges can trade lines in one gap, each turning onto the line that the other leaves. In any
  order of lanes, they would run together on one of the lines. So one edge first moves a lane over,
  and they cross once instead.

Ends:

- Every arrowhead has a straight run before it.
- An edge that is alone on a side of a box normally leaves or meets it in the middle. Several
  spread evenly about the middle.
- Beside a direct route through the middle, a detour or an edge that leads back can take one side.
- An end in the middle can shift by less than 4 px to save its edge a step. A mirrored branch can
  shift further, as [Balance](#balance) says.
- Edges that share an arrowhead join like branches: one turns onto the other's line and stops there.

### What is tested

These rules are for every graph, not only the examples. A test lays out hundreds of random graphs
and checks the rules on each. It draws them with both routings, and with and without shapes, notes
and markers.

[Flow layout decisions](flow-layout.md) has the reasons behind these rules.

## Examples

- [web](../examples/web.diagram)
- [cat](../examples/cat.diagram)
- [request](../examples/request.diagram)
- [components](../examples/components.diagram)
- [network](../examples/network.diagram)
- [orthogonal](../examples/components-orthogonal.diagram)
- [decision](../examples/decision.diagram)
- [large order](../examples/large-order.diagram)
- [verbs](../examples/verbs.diagram)
- [build and tests](../examples/ci.diagram)
- [export](../examples/export.diagram)
- [one log](../examples/one-log.diagram)
- [checkout](../examples/checkout.diagram)
- [states](../examples/states.diagram)
- [terminal](../examples/terminal.diagram)
- [notes](../examples/notes.diagram)
- [classes](../examples/classes.diagram)
- [colours](../examples/colors.diagram)
