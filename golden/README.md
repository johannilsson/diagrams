# Golden diagrams for `flow`

Pictures that say what a good layout is. The small ones have one rule each. The
[larger ones](#larger-pictures) show what happens where rules meet, or where size matters. The rules are those of
[Flow layout decisions](../docs/flow-layout.md). [examples/](../examples) shows what the
format can do; this shows what the layout has to get right.

Both routings are held to the same rules. A picture marked **Not yet** breaks its rule: it
shows what the layout draws now, not what it should draw. `golden_pictures_keep_their_rules`
in [flow.rs](../src/flow.rs) checks each rule and lists those pictures, and fails when one of
them gets good too, so that its verdict here is changed with it. An SVG that differs is for
looking at; a broken rule is for mending.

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
| Good. | Good. |

## Routes join as a pair

Two routes of the same length mirror each other, out and back in.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](routes-join-as-a-pair.svg) | ![Orthogonal](routes-join-as-a-pair-orthogonal.svg) |
| Good. | **Not yet.** At the shared arrowhead one corner is 6 px and the other 3. |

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
| Good. | **Not yet.** The chain is straight, but the label is by Draft, not halfway. |

## Group out of the way

The chain runs straight through the group, and the arrow that skips it stays outside its box.

| Curved | Orthogonal |
| --- | --- |
| ![Curved](group-out-of-the-way.svg) | ![Orthogonal](group-out-of-the-way-orthogonal.svg) |
| Good. | Good. |

## Larger pictures

Some rules only matter in a larger picture: they compete for the same space, or the layout does
less to save time. Each picture here is about one such case. Its test asks only for what is named
here, not for a perfect picture.

### Rules compete

A main route, a detour, a fan and two edges that lead back share one picture. The main route is one straight line from Claim to Closed. The fan is even about it, and no lines cross.

- Curved: **Not yet.** The fan is even and nothing crosses, but from Approve on the boxes are 10 px lower.
- Orthogonal: **Not yet.** The fan is even and nothing crosses, but *no* bends, and from Approve on the boxes are 21 px lower.

![Curved](large-rules-compete.svg)

![Orthogonal](large-rules-compete-orthogonal.svg)

### Boxes change places

Services share their stores. Search and Stock change places from the source, so that no lines cross.

- Curved: Good.
- Orthogonal: **Not yet.** Lines cross twice, and two of them start at Orders.

![Curved](large-boxes-change-places.svg)

![Orthogonal](large-boxes-change-places-orthogonal.svg)

### Around groups

The main route runs through three groups in one straight line. The other route stays out of every group that it has nothing to do with, and no lines cross.

- Curved: **Not yet.** Nothing crosses or enters a group, but from Split on the boxes are 14 px higher.
- Orthogonal: **Not yet.** Nothing crosses or enters a group, but from Split on the boxes are 10 px higher.

![Curved](large-around-groups.svg)

![Orthogonal](large-around-groups-orthogonal.svg)

### 39 boxes

The chain at the start keeps the line beside an edge that skips a step, as in [Chain before shortcut](#chain-before-shortcut).

- Curved: Good.
- Orthogonal: Good.

![Curved](large-39-boxes.svg)

![Orthogonal](large-39-boxes-orthogonal.svg)

### 40 boxes

One more city at the end changes nothing at the start.

- Curved: Good, but the first edge leaves Receive a little above its middle.
- Orthogonal: **Not yet.** Receive is below the chain, so its first edge bends. The layout tries to hold a chain in line only below 40 nodes.

![Curved](large-40-boxes.svg)

![Orthogonal](large-40-boxes-orthogonal.svg)
