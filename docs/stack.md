# `stack`

Layers from top to bottom, all one width. Use a `row` for peers and a `group` for layers that belong
together. There are no edges, so a column in one row implies no connection to a column in another.

```diagram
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

![Clients, backend and storage](../examples/service.svg)

Each node is a layer, a column in a `row`, or a layer in a `group`. Rows and groups are containers.
Each node or container at the left edge of the source is a block, with one outline. There is a small
gap between the blocks.

## Rows and groups

- Indent what is in a container under it, in reading order. A row gives its children equal widths. A
  group gives each child its full width.
- A row can hold groups, and a group can hold rows, up to eight levels of containers in all. The
  outermost counts as one.
- A container needs at least one child. The exception is the word `row` alone, or with only a `label`
  or a `note` under it: that is a node with the id `row`.
- Without an id, a container has no heading. With one, as in `row clients: Clients` or
  `group core: Core`, a heading runs across it. Leave out the label to show the id. For a label of
  several lines, indent `label:` under the container.
- Every id is unique in the whole `stack`: no two nodes or containers can have the same one.

## Sizes

- A stack is as wide as its texts need, but never narrower than a set minimum.
- A text in a container first makes the picture wider, up to a limit. Only past that limit does it wrap.
- A row is as high as its tallest child. A shorter group in it divides the spare height evenly among
  its own children.
- In a container, a text wraps between words, and keeps the line breaks you write. A long word makes
  the whole picture wider, past the limit too. A node that is a block of its own never wraps.
- A row inside a row divides its column again, so the picture has to be wider. If it gets too wide to
  draw accurately, that is an error: use fewer columns or levels.
- Columns stay side by side even when the SVG is scaled down. There is no setting for a width, and a
  column cannot span several.

## Tones

- `tone:` at the top is the default for the blocks. A container marked `[plain]` clears it. A node
  that is a block of its own takes the default even if it is marked `[plain]`.
- A container's tone is a tint behind everything in it. A tone inside replaces the tint, and
  `[plain]` or `[muted]` inside clears it, back to the background. The tint does not say that each
  child has that tone.
- Only a block whose own tone is `muted` has a dashed outline. A muted part inside a block has none.
- Write what the tone means in the text too, as in [migration](../examples/migration.svg).
  [Pipelines](../examples/pipelines.svg) has groups inside a row.

## Examples

- [architecture](../examples/architecture.diagram)
- [layers](../examples/layers.diagram)
- [service](../examples/service.diagram)
- [migration](../examples/migration.diagram)
- [pipelines](../examples/pipelines.diagram)
