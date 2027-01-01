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
  room to run straight, so it keeps the line only where it fits. Otherwise the layout tries
  to have the chain leave and enter its boxes in the middle, with the edge that skips
  around it. It tries the same beside an edge that leads back.
- **A chain in line may cost some room.** The picture may grow by the height of a
  one-line box each way.
- **A bend is worth it only for a whole chain.** If the whole chain is then in line, the
  picture may have two more bends for the edge around it. An edge that skips a step may
  bend for that even if it was straight. No other straight edge bends for the chain.

**Limits.**

- The layout draws up to three pictures: the ordinary one, one with the direct edge in the
  middle, and one with the chain in the middle. It keeps the picture it has unless the
  next one is better.
- The next picture may not have more crossings, or more labels on lines. Nor may it
  have more curves that swing back or, routed orthogonally, more small steps. There is one
  exception: each curve around a chain that is all in line may add one that swings back.
- A direct answer that is already straight gets no extra room.
- The other pictures are tried only below 40 nodes, to limit the time it takes. So the
  same choice can look different in a larger picture.

**Code.** `continuations` finds the edges that get the middle, `is_better` picks the picture.

**Tests.** `checkout_continues_straight`, `the_direct_answer`, `a_direct_answer`,
`each_direct_answer`, `random_choices`, `a_chain_keeps_the_line`, `random_chains`,
`a_straight_shortcut`, `golden_pictures`, `a_detour_keeps_the_ordinary_placement`,
`a_route_through_two_review_boxes`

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
| Bend a straight edge that skips steps wherever more boxes line up | In Export, routed orthogonally, the archive came into line and the client did not, and the edge between them got a bend. |
| Give the extra room without looking at the rest of the picture | One answer got straight, and the chain after it moved up a row. |
| Give the extra room to an answer that is already straight | It only moved other boxes out of line. |
| Move the label of an edge that leads back while the boxes are placed | The main route got a bend. |
| Skip the picture with the chain in the middle where the picture with the direct edge already holds the chain there | It is safe: the layout would draw the same picture again. But few pictures have this, so all the sources together took about 1% less time. The layout also has to check that enough work is left to draw the same picture, which is hard to keep right for so little. |
| Skip that picture where it looks unlikely to be better | We tried two signs: an edge beside the chain is already straight, or each edge to hold is already in line. With both, the chain still won in some random pictures, and those would be worse. |
| Skip that picture where the edges that are in line leave no room for one more, or hold a side that the chain needs | The chain never won there in random pictures. But that was rare, and no example or golden picture had it, so it saved nothing. |
| Stop that picture early | Nearly all its time goes to placing the boxes. What makes it worse, such as another edge that bends, is known only after that. |

## Still open

- Routed orthogonally, a direct answer that shares its arrowhead with the detour still
  bends, onto the detour's line. This is the usual case, because two plain edges into
  one box share an arrowhead.
- Routed curved, an edge that skips a step holds the box where it ends about 10 px off the
  line, if it has an arrowhead of its own. It has one when it is dashed or in another tone.
- Routed curved, an edge that leads back can hold a box of the chain about 18 px off the
  line. We have seen this where that edge has only a small bend.
- A chain is not held in line where a third edge is on the same side of a box, or where an
  edge there has a text at its end or another marker.
- Routed orthogonally, the label of an edge that leads back can be far from halfway. Where
  the edge goes back over two steps, the label is near its end.
- Routed orthogonally, two mirrored routes into one arrowhead have last corners of
  different sizes.
- Routed curved, a direct answer can still bend where a third edge leaves the diamond.
  It can also bend beside an edge that leads back and is already straight.
- With `direction: down`, a detour can need more room across than the height of a box,
  even around a box of ordinary width such as "Manual review". Labels on the edges
  change the gaps, so the same choice may fit with labels and not without them.
- The direct answer is not always the usual one. Take a diamond "Valid?", where *no*
  goes straight to the end and *yes* goes through all the work. Then *no* gets the line.
- A new branch or a longer label can move boxes that have nothing to do with it.
- The [larger golden pictures](../golden/README.md#larger-pictures) show three more:
  - From 40 nodes up, the layout does not try to hold the main route or a chain in the
    middle. So one more node at the end of a picture can move a box at its start.
  - A main route can step 10 to 21 px to the side. We have seen this where the route enters
    a group. We have also seen it where an edge that leads back shares a box with the route.
  - Routed orthogonally, edges out of one box can cross each other.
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
