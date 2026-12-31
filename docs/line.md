# `line`

Stops on one track in order, with notes under them and arcs between them.

![A deploy, stop by stop](../examples/deploy.svg)

The nodes are the stops, in the order they are listed. `label` goes above a stop, `note` below
it. Each edge is an arc above the labels, so arcs never cross the notes.
Arcs over separate stretches can sit at the same height. Where they overlap, the narrower
span sits lower.
An arrowhead points the way its arc comes in, and each arc has a place of its own at a stop:
no arrowhead sits on another arc. An arc leans in as far as the arcs under it and their labels
leave room for. An arc's label sits just above it, between its feet. Where the arcs or a label
need more room, the stops move apart until they fit. `tone` at the top is the default for
stops that set none. A stop's tone also colours the track that leads up to it, so a line can
show [how far things have come](../examples/progress.diagram): `good` for what is done, `accent`
for what is going on, `muted` for what is left. A `good` stop is filled and the track up to a
`muted` one is thin. To make the current step explicit even in grey, write it in
the label, as in `beta [accent]: Beta · now`.

```diagram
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

## Examples

- [deploy](../examples/deploy.diagram)
- [progress](../examples/progress.diagram)
