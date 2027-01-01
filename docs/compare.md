# `compare`

Two or more flows side by side, each under a title, with a line under each.

![Before and after: who calls the payment SDK](../examples/before-after.svg)

```diagram
compare
title: Before: five modules call the payment SDK. After: one module does.

panel: Before
  footer [bad]: 5 modules import the payment SDK
  checkout
  sdk: payments-sdk
  checkout -> sdk [bad]

panel: After
  footer [good]: 1 module imports it
  checkout
  payments
  sdk: payments-sdk
  checkout -> payments
  payments -> sdk [good]
```

Each `panel` is a [`flow`](flow.md). Indent everything in it under the `panel` line.

- It has its own nodes, edges, groups and notes. An id only needs to be unique within its panel.
- `footer` is a line of text under the panel, such as its conclusion. It is optional.
- `direction` and `routing` at the top are for every panel. A panel can set its own instead.

The contents of all panels start at the same height, with a line between the panels.

## Examples

- [queue](../examples/queue.diagram)
- [before-after](../examples/before-after.diagram)
