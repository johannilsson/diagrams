# Flow layout decisions

Why `flow` arranges a picture as it does, where more than one way would have
been reasonable. The [README](../README.md#flow) says what the layout does, and
[Reviewing layout changes](../CLAUDE.md#reviewing-layout-changes) how to change it.

Each decision has its rule, the reason, its limits and the tests that hold it.
The code is in [flow.rs](../src/flow.rs).

## Principles

### The main route keeps the line

A reader should be able to follow the main route along one straight line. What
leaves it and comes back goes around.

- **The graph says which route it is.** Where a direct edge and a longer route
  meet again, the direct one is the main route. A tone does not decide it: a
  colour can stand for a warning as well as for the usual way.
- **A choice gets room for it, whatever the size of the picture.** The room is a
  fixed amount across the arrows, about the height of a box (`DETOUR_ROOM`). A
  share of the picture would leave small ones with none. A choice is a diamond,
  or a box with a label on every arrow out of it.
- **Elsewhere it has to fit.** The picture keeps its size, or for curves grows by
  up to 2% when at least two more boxes line up.
- **A chain comes before a shortcut.** An arrow that only skips a step gets no
  extra room, so where space is short it goes around and the chain keeps the line.

**Limits.** The layout draws the picture both ways and keeps the ordinary one
unless the other is better. Crossings, labels on lines and reversals cannot
increase; a detour may take one more turn. A direct answer that is straight
already asks for no extra room. The second drawing is tried below 40 nodes, to
limit the time it takes.

**Tests.** `checkout_continues_straight`, `the_direct_answer`,
`a_chain_keeps_the_line`, `a_detour_keeps_the_ordinary_placement`,
`a_route_through_two_review_boxes`

### A bend goes when removing it costs nothing nearby

Two arrows that arrive side by side, or leave as a pair, should look like a pair.

- **A box where two routes join may grow to span both**, so that each arrives
  straight. It grows by up to a quarter, or a short label would get a box that
  looks more important than it is.
- **A branch may arrive a little off the middle of its box** to mirror its
  neighbour, clear of the corners, where no line goes on from there.
- **Otherwise matching bends stay.** Two even bends look arranged. One straight
  arrow beside a bent one does not.

**Limits.** These adjust one join or one pair of branches. They do not change box
sizes or spacing elsewhere.

**Tests.** `a_join_with_room`, `checkout_mirrors_the_two_queue_branches`

### A label sits where its arrow is easiest to follow

- **On a return, that is halfway along its straight stretch**, away from the
  bends and from what crosses it there.
- **On an answer, it is beside the diamond**, so that the answers are read together.
- **Boxes come first.** A return's label moves after the boxes are placed, and only
  to where it fits. Making room for it earlier bent the main route.

**Limits.** A picture may get slightly larger for a clearer label. A crossing under
the arrow stays where it is.

**Tests.** `checkout_return_labels`, `an_answer_that_leads_back`

### The same meaning gives the same picture

`a -> b` and `b <-- a` say the same thing, so they draw the same picture. How an
arrow is spelled must not move a box.

**Limits.** This holds for a lone arrowhead. Class markers, double-headed arrows and
lines without a head keep the order they are written in, so that a base class or
an owner can come first.

**Tests.** `writing_checkout_returns`, `reversing_an_arrow`, both in
[output.rs](../tests/output.rs)

## Tried and dropped

| Idea | Why not |
| --- | --- |
| Always run the direct route straight | With a longer detour it can move more bends elsewhere than it removes, or make the picture much wider. |
| A word in the format for the main route | The graph is enough in the examples we have. A writer can use `[accent]` for emphasis. |
| Give any direct edge the extra room | A shortcut past one step then pushed the chain itself off the line. |
| Give the room to an answer that is straight already | It only moved other boxes out of line. |
| Move a return's label while placing boxes | It bent the main route. |

## Still open

- Routed orthogonally, a direct answer that shares its arrowhead with the detour
  turns onto the detour's line.
- Routed curved, a direct answer can bend where an arrow leads back from the join
  to a box before the choice.
- Adding a branch or lengthening a label can move boxes that have nothing to do
  with it.
- We check geometry and compare pictures by eye. We have not measured how well
  readers follow them.

## Checking a decision again

Run its tests by name, such as `cargo test --lib the_direct_answer`, or
`cargo test --test output reversing_an_arrow` for those in output.rs. Then compare
pictures with both routings: [Checkout](../examples/checkout.svg) has a choice, a
detour, returns and paired branches, and [Decision](../examples/decision.svg) a
join. Try a chain with a single choice too, as a small picture has the least room
to spare.

Measurements belong in the pull request that made them, such as those for
[Checkout, Decision and Network](https://github.com/johannilsson/diagrams/pull/40).

## Adding a decision

Put it under the principle it serves, and write a new principle only when none
fits. Say what the rule is and why, without the one diagram that led to it. Name a
test for that. An idea that did not work goes in the table, with what went wrong.
