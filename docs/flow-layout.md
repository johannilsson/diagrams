# Flow layout decisions

[PR #40](https://github.com/johannilsson/diagrams/pull/40) compared with
`main` at `95b6047`. The results below are for `e2f5565`, except where a
decision names another revision. For the current
format, see the [README](../README.md). For the review process, see
[Reviewing layout changes](../CLAUDE.md#reviewing-layout-changes).

## What should run straight?

In [Checkout](../examples/checkout.diagram), follow Web shop → API → Payments
→ Risky? → Bank. The direct payment goes through three intermediate boxes.
A risky payment takes a detour through Manual review. Counting straight
arrows alone misses whether the reader can follow the whole payment route
along one line.

**Keep the direct route centred when the whole drawing improves.** For
fewer than 40 nodes, the layout can try a second placement where a direct
edge and a longer forward route meet again. The cutoff limits the cost of
trying both. Compare the routed results and keep the original on a tie.

- More boxes must carry a straight line through them. Crossings, labels on
  other lines, turning segments and small steps or reversals cannot increase.
- The trial must fit the original dimensions. For curves, aligning at least
  two more boxes allows up to 2% growth in each dimension. This lets Checkout
  gain three aligned boxes for 23 px of width and 4 px of height. The limit
  applies to this placement decision alone.

**Let a small picture grow for the direct answer of a choice.** Shop → Large?
→ Pack, with Review as the detour, drew the detour straight and bent the direct
answer around it. Straightening took 21 px of height, and 2% of a picture 58 px
high is 1 px. Compared with `main` at `667764f`, we tried 18 small sources, most of them choices, with curved
routing, and 15 of them with orthogonal too. Where the answer went straight, it
took 0–33 px across the arrows and at most one more turn each. `DETOUR_ROOM`
allows 33 px, about a box, and one turn for each answer that goes from bent to
straight. Crossings, labels on lines and reversals still cannot increase.

- An answer that is straight already gets nothing. Forcing the trial there only
  moved other boxes out of line, as in
  `a_detour_keeps_the_ordinary_placement_when_centring_would_grow_it`.
- A choice is a diamond, or a box with a label on every arrow out of it. In
  Parse → Cache → Draw with an arrow from Parse to Draw, the chain is the main
  route, so the arrow that skips a step goes around.
- Not covered: routed orthogonally, an answer that shares its arrowhead with the
  detour still turns onto the detour's line. With an arrow back from the join to
  a box before the choice, a curved answer bends in the trial too, so it stays.

| Source, curved | Picture before → after |
| --- | --- |
| Shop → Large? → Pack → Customer, Review as the detour | 844 × 90 → 844 × 111 |
| The same with two boxes on the detour | 865 × 94 → 865 × 111 |
| Two choices, one after the other | 860 × 103 → 860 × 112 |
| API → Page: cached, or through Database: miss | 731 × 109 → 731 × 122 |
| API → Store: writes, or through Worker, which also leads to Mail | 545 × 137 → 545 × 170 |

To see the first, render this, then again with `DETOUR_ROOM` at 0:

```
flow
title: A large order is checked by hand.

shop [round]: Shop
order: Order
large [diamond]: Large?
review [warn]: Review
pack: Pack
home [round]: Customer

shop -> order
order -> large
large -> pack: no
large -> review [warn]: yes
review -> pack
pack -> home
```

No committed example changed. The tests are
`the_direct_answer_runs_straight_in_a_small_picture` and
`a_chain_keeps_the_line_beside_an_edge_that_skips_a_step`.

**Rejected after testing.** Add Fraud check before Manual review. Forcing
Risky? → Bank straight in the orthogonal drawing saved four turns but added
ten elsewhere. Six landed on the review branch, two between Orders and Queue
and two on tracking. Both versions had three crossings. The curved candidate
grew over 7% wider. We kept the bends into Bank. The regression case is
`a_route_through_two_review_boxes_can_leave_the_direct_line_clear` in
[flow.rs](../src/flow.rs).

**Deferred.** The draft main-path branch was a design reference. We found
no need for a new path keyword in these examples. Authors can use `[accent]`
for emphasis. A colour change alone gives no reliable indication of which
branch should take the centre. The placement trial uses graph structure.

## When is a bend worth keeping?

| Case | Decision and reason |
| --- | --- |
| [Decision](../examples/decision.svg) | Let Answer span its two incoming lines. An isolated orthogonal join can grow up to 25% across the flow if the continuation fits. This removes two turns without enlarging the drawing. The cap keeps a short label from gaining too much visual weight. |
| [Checkout](../examples/checkout.svg) | Shipping shares a side with tracking. Mirror its straight arrow at Email, where there is no outgoing line to break. Allow the terminal arrival up to 12 px off centre while preserving corner clearance. Both Queue arrows now run straight. |
| [Network](../examples/network.diagram) | Keep the matching bends from Load balancer. In the orthogonal drawing, API and Worker are 47 px apart centre to centre. With 6 px corner clearance, moving both arrivals inward still leaves 26 px between them. The source offers only 21 px. |

These are local decisions. See `straighten_join` and `mirror_branch` in
[flow.rs](../src/flow.rs). A global change to box sizes or spacing remains
untested here. In particular, we have no general guarantee that adding a
branch or lengthening a label will leave unrelated nodes in place.

## Where should return labels sit?

Moving labels to the other middle gap during placement broke the straight
payment route in curved Checkout. Instead, `level_returns` uses the available
space after the boxes have been placed. `return_middle` finds the midpoint of
a straight stretch between bends. The label moves there only if it fits and
clears the surrounding drawing. A decision's answer stays by the diamond.

This moved **refused** away from the crossing with **save** and put
**tracking** below Queue. The latter cost another 8 px of height. We accepted
that cost because the boxes stayed put and the two labels became easier to
associate with their arrows. The crossing itself remains.

## Should spelling an arrow backwards change the picture?

We rewrote Checkout’s three return arrows with the destination first.
For example, `bank ..> pay` became `pay <.. bank`. The payment still
settles from Bank to Payments, but the old layout assigned layers in
written order. With curved routing, Payments → Risky? gained a bend.
With orthogonal routing, Web shop moved below the main payment route.

**Keep equivalent spellings identical.** After source validation,
[`Edge::into_flow_edge`](../src/model.rs) swaps the endpoints and their
quoted labels for a lone left-pointing arrowhead. This takes constant work
per edge during graph construction. It applies to `flow` and `compare`.
Class markers, double-headed arrows and unmarked lines retain written order
so authors can still put a base class or owner first.

Changing the graph exposed an existing routing assumption. In the random
suite, seed 17 with nested groups, markers and orthogonal routing put two
opposing lines on top of each other. A branch still turns onto a shared line
even when another edge draws its marker. `untangle` now checks that turn.
The original overlap assertion passes.

## Evidence and checks

The comparison used the same sources on both revisions. Sizes are SVG
width × height in pixels. Each pair reads from baseline to PR.

| Drawing | Size | Straight arrows | Crossings | Orthogonal turns |
| --- | --- | --- | --- | --- |
| Checkout, curved | 1233 × 376 → 1256 × 388 | 5 → 7 | 1 → 1 | — |
| Checkout, orthogonal | 1192 × 443 → 1192 × 411 | 6 → 7 | 1 → 1 | 20 → 18 |
| Decision, orthogonal | 212 × 625 → 212 × 625 | 5 → 6 | 0 → 0 | 2 → 0 |
| Network, orthogonal | 933 × 404 → 933 × 404 | 2 → 2 | 0 → 0 | 14 → 14 |

We compared 39 renders across 23 examples and two Checkout variations
(downward flow and the extra review step). We also reversed 89 arrows in
13 examples and got byte-identical SVGs. Checkout matched in both directions
with both routing modes. All 224 workspace tests passed. These checks cover
geometry and output stability. We did not measure reader comprehension.

To revisit the decisions, start with the focused tests below. The first
command covers payment alignment, Queue and return labels. The last two
exercise SVG equality and endpoint labels in [output.rs](../tests/output.rs).

```sh
cargo test --lib checkout_
cargo test --lib a_join_with_room
cargo test --lib the_direct_answer
cargo test --lib a_chain_keeps_the_line
cargo test --lib a_route_through_two_review_boxes
cargo test --lib a_detour_keeps_the_ordinary_placement
cargo test --test output writing_checkout_returns
cargo test --test output reversing_an_arrow
```
