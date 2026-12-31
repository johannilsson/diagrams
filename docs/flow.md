# `flow`

Boxes and labelled arrows, in layers along the arrows, with groups as boundaries. The lines it
takes are in [the format](format.md#every-line).

![An online shop's components](../examples/components.svg)

`direction: down` runs the layers from top to bottom, and `routing: orthogonal` draws every edge
along the axes, with rounded corners. The same diagram routed that way:

![An online shop's components, routed orthogonally](../examples/components-orthogonal.svg)

With groups and tags it is a component diagram in the spirit of C4: boundaries, what each part
is, what it does, and what the parts say to each other, without C4's full notation.

A `note on` a node is a remark on a sheet of its own, beside it:

![An upload service, with a note on its limits and one on its timing](../examples/notes.svg)

## Shapes

A node's `shape` is its outline: `box`, `round` (a pill, for a start or an end),
`diamond` (a decision) or `cylinder` (a store). The box around it is what the layout
places; edges end on the outline itself, still square along the arrows. Ends keep to
the middle of a diamond's side and off the curved part of a pill's or a cylinder's,
so no line meets an outline nearly along it.

![A flowchart: request, cache check, database](../examples/decision.svg)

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

## How it is laid out

Nodes are placed in layers: each node one layer after the longest path that reaches it.
An edge that closes a cycle does not count for layering; it is routed like any other edge
and drawn back. Of two nodes with edges both ways, the one reached first comes first, unless
something else leads to the other and the edges are shorter the other way around. Within a layer, nodes are ordered to keep edges short and
to have few of them cross.

### Boxes and notes

- Boxes drawn together, in one layer and one group (or both in none), are one size
  along the arrows: a column of them is one width, a row one height. A diamond keeps
  its proportions.
- A note sits right beside its node, below it or, with `direction: down`, to its right,
  tied to it by a dotted line. It goes where its node goes, inside the same group's box, and
  edges go around it as they go around nodes.

### Groups

- An edge stays out of the box of a group that holds neither of its ends: where the first
  layout takes one through, everything is placed again with each edge kept on one side of
  the groups it runs beside. With one group or two that always works. With more, a group
  can lie between two others that are joined, with no way around it in these layers, and
  the edge then goes through; so may a few more where there are many groups and edges.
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
  nothing to do with. With one group in another that always works; with more, an edge can go through, as in the first rule here.
- A chain inside a group is evenly spaced where nothing is in the way, though what is beside the
  group pushes some of its layers further apart than others.
- Groups then close up: each slides whole toward what it is joined to, as far as the
  nodes, labels and boxes that share its layers allow. A line that runs along its box
  does not pull it: the line goes where the box goes.
  With groups in groups, so do any number of things at once where that shortens the edges, so what
  sits between two groups does not keep them apart.

### Balance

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
- When two branches lead to boxes equally far either side of the source, one straight
  arrow can set the position of the other. An unlabelled arrow into a terminal box can
  meet it up to 12 px off centre to mirror its neighbour, clear of the corners. In
  [Checkout](../examples/checkout.svg) this keeps both arrows from Queue straight beside the tracking return.
- The placement always comes to rest. Where boxes and labels packed together would push
  each other along for good, it goes back to the shortest placement it passed and slides
  things only where that shortens the edges, so the picture is not stretched.

### Labels

- Labels have layers of their own between the node layers, and are placed like small
  nodes, so a label never sits on a node, a group's border or another label. A curve may
  cross the place of another edge's label: the label then slides along its own edge to the
  nearest clear place, if there is one. A long edge has its label halfway, but one that
  is drawn out of a `diamond` has it next to that, so the answers to a decision are read together.
- A curved return with a label can run level past the boxes it goes around. Where
  there is room, the label sits halfway along the straight stretch between the
  bends. An answer to a decision stays by its diamond.

### Edges

- An edge that passes a layer goes around the nodes in it, never through them.
- Arrows leave and meet boxes square, and curves never overshoot the points they pass.
  Routed curved, a gap is widened until no curve across it runs steeper than about 50°,
  so edges that meet at one arrowhead, or fan out of one box, spread out gently.
- A long edge runs level wherever nothing in a layer is in the way, and ends move level
  with what they head for where the side of the box allows. Routed curved, an edge keeps
  its place among the others in a layer as it does. It crosses a gap that holds no labels
  in one curve, and a label it bends at stays on the slope.
- Edges that arrive at one node in the same tone and style meet just before it and share
  one arrowhead; an edge in another tone or style keeps its own, so colour keeps its meaning.

### Orthogonal routing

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

### What is tested

These hold for every graph, not only the examples: a test lays out hundreds of random
graphs, each with both routings, with and without shapes, notes and markers, and checks each of them.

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
