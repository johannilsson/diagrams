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

Each panel is a [`flow`](flow.md) with everything in it indented: its own nodes, edges, groups and notes
(ids only need to be unique within a panel), an optional `footer`, a line under it such as its
conclusion, and its own `direction` and `routing` where they differ from the ones at the top. The panels' contents start at the same height, with a rule between them.

## Examples

- [queue](../examples/queue.diagram)
- [before-after](../examples/before-after.diagram)
