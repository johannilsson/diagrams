# Flow layout decisions

Why `flow` arranges a picture as it does, where more than one way would have
been reasonable. The [README](../README.md#flow) says what the layout does, and
[Reviewing layout changes](../CLAUDE.md#reviewing-layout-changes) how to change it.

Each decision has its rule, the reason, its limits and the tests that hold it.
The code is in [flow.rs](../src/flow.rs), in the functions named with each.

## Principles

### The main route keeps the line

A reader should be able to follow the main route along one straight line. What
leaves it and comes back goes around.

- **The graph says which route it is.** Where a direct edge and a longer route
  meet again, the direct one is taken to be the main route. This is a convention,
  and a tone does not decide it: a colour can stand for a warning as well as for
  the usual way.
- **The direct answer of a diamond gets room for it.** The picture may grow by the
  height of a one-line box each way. A share of the picture would leave small ones
  with none. Labels do not make a choice, as data that is sent has them too.
- **The rest of the picture does not pay for it.** An arrow that runs
  straight bends for it only on a way around the answer, and one that leads back
  never does. The picture may have two more turns for each answer: one off the
  line, one back.
- **Elsewhere it has to fit.** The picture keeps its size, or for curves grows by
  up to 2% when at least two more boxes line up.
- **A chain comes before a shortcut.** An arrow that only skips a step gets no
  extra room for itself. The chain leaves and enters its boxes in the middle, and the
  shortcut goes around beside it, even one that could run straight past boxes that
  sit off the line. An arrow back goes around in the same way.
- **The way around may cost something when the whole chain is in line for it.** It may
  take two more turns, and the gaps the height of a one-line box each way. Half a
  chain in line is not worth a bend. A straight arrow back is not bent for it.

**Limits.** The layout draws the picture with and without each, and keeps the ordinary one
unless the other is better. Crossings and labels on lines cannot increase, nor can
curves that swing back or, routed orthogonally, small steps in a line. A direct
answer that is straight already asks for no extra room. The other drawings are tried
below 40 nodes, to limit the time it takes, so the same choice can look different in
a larger picture.

**Code.** `continuations` finds the edges that get the middle, the direct ones or those of
the chain. `is_better` picks the drawing.

**Tests.** `checkout_continues_straight`, `the_direct_answer`, `a_direct_answer`,
`each_direct_answer`, `random_choices`, `a_chain_keeps_the_line`, `random_chains`,
`a_straight_shortcut`, `golden_pictures`, `a_detour_keeps_the_ordinary_placement`,
`a_route_through_two_review_boxes`

### A bend goes when removing it costs nothing nearby

Two arrows that arrive side by side, or leave as a pair, should look like a pair.

- **A box where two routes join may grow to span both**, so that each arrives
  straight. It grows by up to a quarter, or a short label would get a box that
  looks more important than it is. This is for orthogonal routing, in a picture
  with no groups or notes, where only a chain follows the join.
- **A branch may arrive up to 12 px off the middle of its box** to mirror its
  neighbour, clear of the corners, where no line goes on from there.
- **Otherwise matching bends stay.** Two even bends look arranged. One straight
  arrow beside a bent one does not. In [Network](../examples/network.svg), routed
  orthogonally, the two arrows from the load balancer would have to leave it 26 px
  apart to run straight, and its side has room for 21.

**Limits.** These adjust one join or one pair of branches. They do not change box
sizes or spacing elsewhere.

**Code.** `straighten_join`, `mirror_branch`

**Tests.** `a_join_with_room`, `checkout_mirrors_the_two_queue_branches`

### A label sits where its arrow is easiest to follow

- **On a return, that is halfway along its straight stretch**, away from the
  bends and from what crosses it there.
- **On an answer, it is beside the diamond**, so that the answers are read together.
- **Boxes come first.** A return's label moves after the boxes are placed, and only
  to where it fits. Making room for it earlier bent the main route.

**Limits.** A picture may get slightly larger for a clearer label. A crossing under
the arrow stays where it is.

**Code.** `level_returns`, `return_middle`

**Tests.** `checkout_return_labels`, `an_answer_that_leads_back`

### The same meaning gives the same picture

`a -> b` and `b <-- a` say the same thing, so they draw the same picture. How an
arrow is spelled must not move a box.

**Limits.** This holds for a lone arrowhead. Class markers, double-headed arrows and
lines without a head keep the order they are written in, so that a base class or
an owner can come first.

**Code.** `Edge::into_flow_edge` in [model.rs](../src/model.rs) turns the arrow
around before the layout sees it. `untangle` has to count the last turn of a branch
that shares an arrowhead: without that, two opposing lines once ran on top of each
other (seed 17 of the random graphs).

**Tests.** `writing_checkout_returns`, `reversing_an_arrow`, both in
[output.rs](../tests/output.rs)

## Tried and dropped

| Idea | Why not |
| --- | --- |
| Always run the direct route straight | With a longer detour it can move more bends elsewhere than it removes, or make the picture much wider. With one more step in Checkout's review, routed orthogonally, it saved four turns and added ten. |
| A word in the format for the main route | The graph is enough in the examples we have. A writer can use `[accent]` for emphasis. |
| Give any direct edge the extra room | A shortcut past one step then pushed the chain itself off the line. |
| Give it to a box with a label on every arrow, too | The same, for data that is sent past a step: a write that goes around the cache. |
| Bend a straight shortcut wherever more boxes line up | In Export, routed orthogonally, the store came into line and the client did not, for a bend in the arrow between them. |
| Give the room without looking at the rest | One answer got straight, and the chain after it went up a row. |
| Give the room to an answer that is straight already | It only moved other boxes out of line. |
| Move a return's label while placing boxes | It bent the main route. |

## Still open

- Routed orthogonally, a direct answer that shares its arrowhead with the detour
  turns onto the detour's line. Two plain arrows into one box do share it, so this
  is the usual case.
- Routed curved, an arrow back that is straight, or nearly, can hold a box of the chain
  off the line.
- Routed orthogonally, the label of an arrow back sits near its end, not halfway along it.
- Routed orthogonally, two mirrored routes into one arrowhead round their last corners
  differently.
- Routed curved, a direct answer can still bend where a third arrow leaves the
  choice, and beside an arrow back that is straight already.
- Going down, a detour can need more room across than the height of a box, even
  with a box of ordinary width such as "Manual review". Labels on the arrows change
  the gaps, so the same choice may fit with them and not without.
- The direct answer is not always the usual one. In "Valid?", with *no* straight to
  the end and *yes* through all the work, *no* gets the line.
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

Measurements belong in the pull request that made them. Those for Checkout,
Decision and Network are in
[the first version of this page](https://github.com/johannilsson/diagrams/blob/3299ca15274e190a5ad5b9c24c809c3d99a866c0/docs/flow-layout.md).

## Adding a decision

Put it under the principle it serves, and write a new principle only when none
fits. Say what the rule is and why, without the one diagram that led to it. Name a
test for that. An idea that did not work goes in the table, with what went wrong.
