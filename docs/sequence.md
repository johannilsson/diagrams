# `sequence`

Participants side by side, and the messages between them in order, with loops and alternatives.

![A payment: the shop polls until it is settled or declined](../examples/payment.svg)

The nodes are the participants, from left to right in the order they are written. They take a `tag`,
a `note`, a tone and a shape, as in a [`flow`](flow.md).

The edges are the messages, from top to bottom in the order they are written: `->` for a call, `..>`
for a reply. Each participant has a lifeline, the line down from its box. A message from a node to
itself goes out from the lifeline and turns back to it.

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

A frame is a border around the steps indented under it. A frame can hold messages, notes and other
frames. Notes and frames go among the messages, at the point where they happen:

| Line | For |
|---|---|
| `loop: ...` | steps that repeat; the text says how often or until when |
| `opt: ...` | steps that may not happen; the text says when they do |
| `alt: ...`, then `else: ...` | two or more branches, of which one happens; each text says when its branch happens. An `else` lines up with its `alt`, and there can be several |
| `note over id: ...` | a remark on a participant; `note over a, b` reaches from the leftmost to the rightmost of several |

Each of them takes a tone. A frame ends where the indentation does. A frame with nothing in it is an
error.

`note over` is a sheet of its own, at one point in time. The `note` under a node is text in the
node's box.

To show where a phase of a long sequence begins, put a note there over the first and the last
participant, such as `note over app, api: Check the job`.

## How it is laid out

- Each message has a row of its own. Its label sits above it, between the two
  lifelines. The lifelines move apart until the label fits.
- A long label, note or text of a frame wraps between words, and keeps the line breaks you write. It
  stays on one line where the participants are far enough apart for it. A message from a node to
  itself, or a note over one participant, wraps in any case.
- A frame holds its own messages and no others. It reaches from the first participant in it to the
  last. A frame inside another is inset from the outer one's border.
- A note has a row of its own, between the messages it is written between. It covers the lifelines
  it is over and no others.
- A label, or the text that says when a frame's steps happen, sits on no message, border or other
  text. A lifeline stops above a
  text or a note in its way, and goes on below it. Between two that are close, it is left out.
- Frames among the same steps that start at the same participant have their left borders in line.

A test lays out hundreds of random sequences and checks each of these.
[Sequence layout decisions](sequence-layout.md) has what we tried and why it is not used.

## Examples

- [order](../examples/order.diagram)
- [payment](../examples/payment.diagram)
