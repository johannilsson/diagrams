# `line`

Stops on one track in order, with notes under them and arcs between them.

![A deploy, stop by stop](../examples/deploy.svg)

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

The nodes are the stops, in the order they are written. A stop's label goes above it, and its `note`
below it. `start` and `end` are labels at the ends of the track, so no stop can have either as its id.

## Tones

`tone` at the top is the default for the stops that set none.

A stop's tone also colours the track that leads up to it. So a line can show
[how far things have come](../examples/progress.diagram): `good` for what is done, `accent` for what
is going on and `muted` for what is left. A `good` stop is filled, and the track up to a `muted` stop
is thin. To show which stop is current even in grey, write it in the label, as in
`beta [accent]: Beta · now`.

## Arcs

- Each edge is an arc above the labels, so an arc never crosses a note.
- Arcs over separate stretches can have the same height. Where two overlap, the one with the
  narrower span is lower.
- Each arc has a place of its own at a stop, so no arrowhead sits on another arc. An arrowhead
  points the way its arc comes in.
- An arc leans in as far as the arcs under it and their labels leave room for.
- An arc's label sits just above the arc, between its two ends.
- If the arcs or a label need more room, the stops move apart until they fit.

## Examples

- [deploy](../examples/deploy.diagram)
- [progress](../examples/progress.diagram)
