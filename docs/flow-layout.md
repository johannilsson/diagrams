# Flow layout decisions

Why `flow` arranges a picture as it does, where more than one way would have
been reasonable. [`flow`](flow.md#how-it-is-laid-out) says what the layout does, and
[Reviewing layout changes](../CLAUDE.md#reviewing-layout-changes) how to change it.

Each decision has its rule, the reason, its limits and the tests that hold it.
The code is in [flow.rs](../src/flow.rs), in the functions named with each.

## Principles

### The main route keeps the line

A reader should be able to follow the main route along one straight line. A detour
leaves that line, goes around and comes back.

- **The graph says which route is the main one.** Where a direct edge and a longer
  route meet again, the layout takes the direct edge to be the main route. This is a
  convention. A tone does not decide it, because a colour can stand for a warning as
  well as for the usual way.
- **The direct answer of a diamond gets room to run straight.** The picture may grow
  by the height of a one-line box each way. The room is not a share of the picture's
  size, because a small picture would then get almost none.
- **Only an edge out of a diamond is an answer.** A label does not make an edge one,
  because an edge that stands for data has a label too.
- **The rest of the picture does not pay for it.** A straight edge that leads
  forward may bend for the answer only if it is on the detour. A straight edge that
  leads back never bends for it. The picture may have two more bends
  for each answer, where the detour leaves the line and comes back.
- **Any other direct edge has to fit.** The picture keeps its size. With curved routing
  it may grow by up to 2%, if at least two more boxes line up.
- **A chain comes before a shortcut.** An edge that only skips a step gets no extra
  room to run straight. The chain leaves and enters its boxes in the middle. The edge that skips goes around
  beside it, even if it could run straight past boxes that are off the line. An edge
  that leads back goes around in the same way.
- **A chain also comes before a shorter way through other boxes.** It is the same case as a
  shortcut, with boxes on it. This holds only if nothing else joins those boxes, and if the shorter way
  does not leave a diamond: there, neither route is the direct answer.
- **The main route has the middle of a side, whatever shares that side with it.** An edge that leads back or a
  detour often meets the main route at a box. If the edges there were spread about the middle, the main route
  would step sideways at that box. Edges that share an arrowhead count as one.
- **What is beside the main route gives way.** The fork is not balanced over its branches,
  and the edges beside the main route may be pushed aside.
- **What goes around may cost something, if the whole chain is then in line.** It may
  have two more bends, and the picture may grow by the height of a one-line box each
  way. Half a chain in line is not worth a bend. An edge that leads back and is already
  straight does not bend for the chain.

**Limits.**

- The layout draws the ordinary picture, then those with the direct edge in the middle, and
  then those with the chain there. It tries each of the two twice: first only where one other edge is beside the
  main route, and then with the rest giving way. It keeps what it has unless the next one is better.
- All these together may use the height of a one-line box each way, not one box each.
- The next picture may not have more crossings, or more labels on lines. Nor may it
  have more curves that swing back or, routed orthogonally, more small steps. But each
  curve around a chain that is all in line may swing back once.
- A direct answer that is already straight gets extra room only to reach the middle of its boxes. Nothing
  may leave the line for it, and the picture may not get more bends.
- The other pictures are tried only below 40 nodes, to limit the time it takes. So the
  same choice can look different in a larger picture.

**Code.** `continuations` finds the edges that get the middle, `Hold` says what gives way, `is_better` picks the
picture.

**Tests.** `checkout_continues_straight`, `the_direct_answer`, `a_direct_answer`,
`each_direct_answer`, `random_choices`, `a_chain_keeps_the_line`, `random_chains`,
`a_straight_shortcut`, `golden_pictures`, `a_detour_keeps_the_ordinary_placement`,
`a_route_through_two_review_boxes`, `random_routes`, `an_orthogonal_answer`

### A bend goes when removing it costs nothing nearby

Two edges that arrive side by side, or leave as a pair, should look like a pair.

- **A box where two routes join may grow to span both**, so that each edge arrives
  straight. The box grows by up to a quarter. If it grew more, a short label would get
  a box that looks more important than it is. This is only for orthogonal routing, in
  a picture with no groups or notes, where nothing but a chain follows the join.
- **A branch may arrive up to 12 px off the middle of its box** to mirror its
  neighbour. It stays clear of the corners. This is only for a box that no edge leaves.
- **Otherwise, matching bends stay.** Two even bends look arranged, but one straight
  edge beside a bent one does not. [Network](../examples/network.svg), routed
  orthogonally, has such a pair. To run straight, the two edges from the load balancer
  would have to leave it 26 px apart, and its side has room for 21.

**Limits.** Each of these adjusts one join or one pair of branches. They do not change
box sizes or spacing elsewhere.

**Code.** `straighten_join`, `mirror_branch`

**Tests.** `a_join_with_room`, `checkout_mirrors_the_two_queue_branches`

### A label sits where its edge is easiest to follow

- **On an edge that leads back, the label is halfway along the straight stretch.** There
  it is away from the bends, and from other edges that cross near them.
- **On an answer, the label is beside the diamond**, so that the answers are read
  together.
- **Boxes come first.** The label of an edge that leads back moves after the boxes are
  placed, and only to where it fits. When we made room for it earlier, the main route
  got a bend.

**Limits.** A picture may get slightly larger for a clearer label. If another edge
crosses under the label's edge, that crossing stays where it is.

**Code.** `level_returns`, `return_middle`

**Tests.** `checkout_return_labels`, `an_answer_that_leads_back`

### The same meaning gives the same picture

`a -> b` and `b <-- a` say the same thing, so they draw the same picture. How an
arrow is written must not move a box.

**Limits.** This holds for an edge with one arrowhead and no other marker. Any other
edge keeps the order it is written in, so that a base class or an owner can come
first. That goes for class markers, for arrowheads at both ends and for none.

**Code.** `Edge::into_flow_edge` in [model.rs](../src/model.rs) turns the edge
around before the layout sees it. `untangle` has to count the last turn of a branch
that shares an arrowhead. Without that, two opposing lines once ran on top of each
other (seed 17 of the random graphs).

**Tests.** `writing_checkout_returns`, `reversing_an_arrow`, both in
[output.rs](../tests/output.rs)

## Tried and dropped

| Idea | Why not |
| --- | --- |
| Always run the direct route straight | With a longer detour, this can add more bends elsewhere than it removes, or make the picture much wider. With one more step in Checkout's review, routed orthogonally, it saved four bends and added ten. |
| Add a word to the format for the main route | The graph is enough in the examples we have. A writer can use `[accent]` for emphasis. |
| Give the extra room to any direct edge | A shortcut past one step then pushed the chain itself off the line. |
| Give the extra room to a box with a label on every edge out of it | The chain was pushed off the line here too, by data that is sent past a step, such as a write that goes around the cache. |
| Bend a straight edge that skips steps wherever more boxes line up | In Export, routed orthogonally, the store came into line and the client did not, and the edge between them got a bend. |
| Give the extra room without looking at the rest of the picture | One answer got straight, and the chain after it moved up a row. |
| Give the extra room to an answer that is already straight, whatever it costs | It moved other boxes out of line, or gave the detour more bends. |
| Let everything beside the main route give way at once, without first trying the picture where it does not | Some pictures that had the main route in line lost it. |
| Let an edge give way for a step that only has an edge that leads back beside it | Steps elsewhere in the chain got a bend. |
| Move the label of an edge that leads back while the boxes are placed | The main route got a bend. |

## Still open

- Routed curved, an edge that leads back and is straight, or nearly, can hold a box of the
  chain off the line.
- Routed orthogonally, the label of an edge that leads back is near its end, not halfway.
- Routed orthogonally, two mirrored routes into one arrowhead have last corners of
  different sizes.
- Routed curved, a direct answer can still bend where a third edge leaves the diamond.
  It can also bend beside an edge that leads back and is already straight.
- Routed curved, a direct answer is often a little off the line where an edge leads back from the box
  where the detour ends. In line, that edge would swing back once more, and we do not allow that.
- Where a direct answer gets the line, a detour with several boxes can get a small step between them.
- With `direction: down`, a detour can need more room across than the height of a box,
  even around a box of ordinary width such as "Manual review". Labels on the edges
  change the gaps, so the same choice may fit with labels and not without them.
- The direct answer is not always the usual one. Take a diamond "Valid?", where *no*
  goes straight to the end and *yes* goes through all the work. Then *no* gets the line.
- A new branch or a longer label can move boxes that have nothing to do with it.
- At 40 nodes, the layout stops trying to hold the main route or a chain in the middle. So one
  more node at the end of a picture can move a box at its start.
- Routed orthogonally, edges out of one box can cross each other. The
  [larger golden pictures](../golden/README.md#larger-pictures) show these two.
- We check geometry and compare pictures by eye. We have not measured how well
  readers follow them.

## Checking a decision again

Run its tests by name, such as `cargo test --lib the_direct_answer`, or
`cargo test --test output reversing_an_arrow` for those in output.rs. Then compare
pictures with both routings: [Checkout](../examples/checkout.svg) has a choice, a
detour, edges that lead back and paired branches. [Decision](../examples/decision.svg)
has a join. Try a chain with a single choice too, because a small picture has the
least room to spare.

Measurements belong in the pull request that made them. Those for Checkout,
Decision and Network are in
[the first version of this page](https://github.com/johannilsson/diagrams/blob/3299ca15274e190a5ad5b9c24c809c3d99a866c0/docs/flow-layout.md).

## Adding a decision

Put the decision under the principle it serves. Write a new principle only when none
fits. Say what the rule is and why, without the one diagram that led to it, and name
a test that holds the rule. If an idea did not work, put it in the table under
[Tried and dropped](#tried-and-dropped), with what went wrong.
