# `sequence`

Participants side by side, and the messages between them in order, with loops and alternatives.

![A payment: the shop polls until it is settled or declined](../examples/payment.svg)

The nodes are the participants, from left to right in the order they are listed; they take
a `tag`, a `note`, a tone and a shape, as in a [`flow`](flow.md). The edges are the messages, from
top to bottom in the order they are listed: `->` for a call, `..>` for a reply. A message
from a node to itself is drawn as a turn beside its lifeline.

```diagram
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

## Frames and notes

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

## How it is laid out

- Each message has a row of its own. Its label sits above its arrow, between the two
  lifelines, which move apart until it fits.
- A frame holds its own messages and no others, and reaches from the first participant in
  it to the last. The frames in it are inset from its border.
- A note has a row of its own, between the messages it is written between, and covers the
  lifelines it is over and no others.
- A label or a condition sits on no arrow, border or other text. A lifeline stops above a
  text or a note in its way, and goes on below it.

A test lays out hundreds of random sequences and checks each of these.

## Examples

- [order](../examples/order.diagram)
- [payment](../examples/payment.diagram)
