# Golden diagrams

These pictures say what a good layout is, for `flow` and for [`sequence`](#sequences).

## Flows

Each small picture is about one rule. The [larger pictures](#larger-pictures) show what happens
where rules meet, or where size matters.
[Flow layout decisions](../docs/flow-layout.md) explains the rules.

Both routings have to keep the same rules. A picture marked **Not yet** breaks one. It shows what
the layout draws now, not what it should draw.

`golden_pictures_keep_their_rules` in [flow.rs](../src/flow.rs) checks each rule, and lists the
pictures that do not keep it yet. It measures lines, mirror images, crossings, groups and labels.
Look at the picture to see that an edge goes around. The test also fails when a picture on that list starts to keep its
rule. Then take the picture off the list, and change its verdict here.

After a change to a source or the layout, run `cargo run -- build golden/*.diagram`. If an SVG
changed, look at it. If a rule broke, fix the layout.

Each source is here twice. The one whose name ends in `-orthogonal` has `routing: orthogonal`, and is
otherwise the same.

### Main route keeps the line

The route from Shop to Home is one straight line, through the direct answer. The detour through the review goes around it.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](main-route-keeps-the-line.svg) | ![Orthogonal](main-route-keeps-the-line-orthogonal.svg) |
| Good. *Yes* sits on a slope. | **Not yet.** *No* bends down to Pack, because it shares its arrowhead with the detour. |

### Chain before shortcut

A shortcut is an edge that skips a step. The chain is one straight line, and the shortcut goes around it.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](chain-before-shortcut.svg) | ![Orthogonal](chain-before-shortcut-orthogonal.svg) |
| Good. | Good. |

### Routes join as a pair

Two routes of the same length mirror each other, both where they part and where they meet.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](routes-join-as-a-pair.svg) | ![Orthogonal](routes-join-as-a-pair-orthogonal.svg) |
| Good. | **Not yet.** At the shared arrowhead, one corner has a radius of 6 px and the other 3 px. |

### Fan of three

The middle branch is straight, and the outer two mirror each other.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](fan-of-three.svg) | ![Orthogonal](fan-of-three-orthogonal.svg) |
| Good. | Good. |

### Edge that leads back goes around

The chain is one straight line. The edge that leads back goes around it. Its label is halfway along the straight part of that edge.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](return-goes-around.svg) | ![Orthogonal](return-goes-around-orthogonal.svg) |
| Good. | **Not yet.** The chain is straight, but the label is near Draft, not halfway. |

### Group out of the way

The chain runs straight through the group. The edge that skips the group stays outside it.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](group-out-of-the-way.svg) | ![Orthogonal](group-out-of-the-way-orthogonal.svg) |
| Good. | Good. |

### Larger pictures

Some problems only show in a larger picture. Rules compete for the same space there, or the layout
does less to save time. Each picture is about one such case. The test checks only what the text here
says, so a picture marked "Good" can still have other flaws.

#### Rules compete

A main route, a detour, a fan and two edges that lead back share one picture. The main route is one straight line from Claim to Closed. The outer branches of the fan mirror each other, and no edges cross.

- Curved: **Not yet.** The edge from Intake to Check papers runs 10 px above the line. From Approve on,
  the boxes are 10 px lower.
- Orthogonal: **Not yet.** The edge from Intake to Check papers runs 10 px above the line. *No* bends,
  and from Approve on, the boxes are 21 px lower.

![Curved](large-rules-compete.svg)

![Orthogonal](large-rules-compete-orthogonal.svg)

#### Boxes change places

Some services share a store. The source has Stock before Search. The layout swaps them, so that no edges cross.

- Curved: Good.
- Orthogonal: **Not yet.** Edges cross in two places.

![Curved](large-boxes-change-places.svg)

![Orthogonal](large-boxes-change-places-orthogonal.svg)

#### Around groups

The main route runs through three groups in one straight line. No edge runs through a group that holds neither of its ends, and no edges cross.

- Curved: **Not yet.** From Split on, the boxes are 14 px higher. The rest is as it should be.
- Orthogonal: **Not yet.** From Split on, the boxes are 10 px higher. The rest is as it should be.

![Curved](large-around-groups.svg)

![Orthogonal](large-around-groups-orthogonal.svg)

#### 39 boxes

The chain from Receive to Sort is one straight line, and the shortcut goes around it, as in
[Chain before shortcut](#chain-before-shortcut). The next picture has one box more.

- Curved: Good.
- Orthogonal: Good.

![Curved](large-39-boxes.svg)

![Orthogonal](large-39-boxes-orthogonal.svg)

#### 40 boxes

This is the same diagram with one more city. The chain from Receive to Sort should still be one straight line.

- Curved: **Not yet.** The boxes are in line, but the edge from Receive to Weigh runs 5 px above the middle.
- Orthogonal: **Not yet.** Receive is below the chain, so the edge to Weigh bends.

The layout tries to hold a chain in line only below 40 nodes.

![Curved](large-40-boxes.svg)

![Orthogonal](large-40-boxes-orthogonal.svg)

## Sequences

A picture marked **Not yet** breaks its rule here too. `golden_sequences_keep_their_rules` in
[sequence.rs](../src/sequence.rs) checks each rule. [`sequence`](../docs/sequence.md#how-it-is-laid-out)
says what the layout does.

The first three pictures have one rule: the gap between two steps is always the same. The source
does not say which call a reply answers, so the picture must not suggest it.

### Overlapping jobs

The reply "job 1 done" comes just after the call "job 2", and does not answer it. It is no nearer to
that call than to the next one.

Good.

![Overlapping jobs](sequence-overlapping-jobs.svg)

### Sign-in

Calls and replies stand beside a message to itself, a note and frames. The gaps are the same there too.

Good.

![Sign-in](sequence-sign-in.svg)

### Long checkout

This picture has 28 messages. Use it to see whether a reader still knows the participants near the end.

Good. The participants are only at the top.

![Long checkout](sequence-long-checkout.svg)

### Long texts

No text pushes two participants further apart than its longest line may be, 160 px and the space beside
it. The call from Gateway to Log goes past Auth, so its label has room for one line.

Good.

![Long texts](sequence-long-texts.svg)

### Frames in frames

The `opt` and the `alt` are in the same `loop`, and both start at Shop. Their left borders are in line.

**Not yet.** The left border of the `opt` is 20 px further out, because the `opt` has a note over Shop.

![Frames in frames](sequence-frames-in-frames.svg)
