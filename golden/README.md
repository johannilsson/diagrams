# Golden diagrams for `flow` (draft)

Small pictures with one rule each, to say what a good layout is. The rules are those of
[Flow layout decisions](../docs/flow-layout.md). [examples/](../examples) shows what the
format can do; this shows what the layout has to get right.

**This is a draft.** The pictures are what the layout draws now, not what it should draw, and
the verdicts are proposals. No test or CI step reads this folder yet. Once a picture is
approved, it gets a test of its rule as well as of its SVG, so that a rebuild cannot hide a
broken rule.

After a change to a source or the layout: `cargo run -- build golden/*.diagram`. The
`-orthogonal` source is the same one with `routing: orthogonal`.

## Main route keeps the line

The direct answer runs straight from the shop to home, and the review goes around it.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](main-route-keeps-the-line.svg) | ![Orthogonal](main-route-keeps-the-line-orthogonal.svg) |
| Good. *Yes* sits on a slope. | **Not yet.** *No* bends down to Pack. This is the shared arrowhead in [Still open](../docs/flow-layout.md#still-open). |

## Chain before shortcut

The chain is one straight line, and the arrow that skips a step goes around.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](chain-before-shortcut.svg) | ![Orthogonal](chain-before-shortcut-orthogonal.svg) |
| Good. The first arrow leaves Parse a little above its middle. | **Not yet.** Parse is below the chain, so its first arrow bends. |

## Routes join as a pair

Two routes of the same length mirror each other, out and back in.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](routes-join-as-a-pair.svg) | ![Orthogonal](routes-join-as-a-pair-orthogonal.svg) |
| Good. | Good. |

## Fan of three

The middle branch is straight, the outer two mirror each other and the gaps are even.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](fan-of-three.svg) | ![Orthogonal](fan-of-three-orthogonal.svg) |
| Good. | Good. |

## Return goes around

The way forward is straight. The return goes around it, with its label halfway along its straight stretch.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](return-goes-around.svg) | ![Orthogonal](return-goes-around-orthogonal.svg) |
| Good. | **Not yet.** Check to Review bends, and the label is by Draft, not halfway. |

## Group out of the way

The chain runs straight through the group, and the arrow that skips it stays outside its box.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](group-out-of-the-way.svg) | ![Orthogonal](group-out-of-the-way-orthogonal.svg) |
| Rule kept, but App is 13 px below the chain. | **Not yet.** The arrow around stays outside, but App is below the chain, so its first arrow bends. |
