# `stack`

Layers run from top to bottom at one width, with a small gap between them. Use a
`row` for peers and a `group` for layers that belong together. Each top-level block has
one outline. There are no edges, so a column in one row implies no connection to a
column in another.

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
  Write the status in the text too, as in [migration](../examples/migration.svg).
  See [pipelines](../examples/pipelines.svg) for groups inside a row.

## Examples

- [architecture](../examples/architecture.diagram)
- [layers](../examples/layers.diagram)
- [service](../examples/service.diagram)
- [migration](../examples/migration.diagram)
- [pipelines](../examples/pipelines.diagram)
