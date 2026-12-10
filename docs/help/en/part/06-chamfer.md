# Chamfer

Key **C**.

![A chamfer cuts an edge with a plane — unlike a fillet, the surface stays flat.](img/part-chamfer.png)

## How to do it

1. Select edges — a click on an edge; a click on a face takes all its edges. What is selected before the command is
   taken at once.
2. The way is in the bar above: **Symmetric** (one **Leg**), **Two distances** (**Leg** and **Leg 2**), **Leg and angle**. For the
   asymmetric ways **Reference face** says from which face the first leg is measured.
3. The values go into the fields at the geometry; the preview shows the cut before it is applied. With **Symmetric**,
   drag the arrow standing out of the corner at the middle of the first edge to change the **Leg**. **Enter** applies,
   **Esc** cancels.

The first take opens with a leg of 1.5 mm and an angle of 45°; after that, with the sizes last applied.

The box at the geometry appears once an edge is picked; **Keep surface** stands folded under **More options** in it -
press the title to open it.

**Which face the first leg goes on** (two distances, leg and angle): **Side** in the bar above puts the first leg of
every edge on the other face. **Reference face**, then a click on a face: the edges on that face measure from it, and
**Side** turns the rest. The preview shows the bevels as they will lie, with an arrow at the middle of each edge into
the face its first leg lies on: click the arrow to put that edge's first leg on the other face, click it again to set
it back. The arrows stay when the chamfer is refused, so an edge can be flipped until it fits. **Reference face** is
under **More options**.

**Edges** in the bar above works as for a fillet: **Picked** takes the edges and faces you click; **Every edge of the
body**, **The outer edges** and **The inner edges** take the edges of the body you click, and the set follows the part;
with **On the faces picked** ticked, the edges of the faces you click only, the chamfer ending at their border; with
**On the features of the faces picked**, the edges of every face of the features that made them. The tool opens with the
rule, the sizes and the ticks it was last applied with. A size per edge is offered for picked edges only.

**Along tangent edges** in the bar above works as for a fillet: ticked, the edges that go on smoothly from a picked edge
are cut with it; unticked, only the picked edges, the chamfer ending square at their ends.

**A size per sets of edges**: tick **Size per edge** in the bar above — the box at the geometry shows a row **Leg of the
edge: set 1** with the number of its edges, its leg (and in the asymmetric ways its second leg or its angle), holding the edges picked. Press
**Add a set** under the rows to open a new set: the edges picked from then on go into it, with a size of their own;
press the caption of a set to pick into it again. Edges the chamfer takes along a tangent chain go on at the size of the
picked edge they go on from. A picked face takes the size of its set on every edge of it.

**Keep surface** under **More options** in the box at the geometry: where the chamfer would run off its face past an
edge (a lip narrower than the chamfer, a step it runs over), unticked the whole chamfer rolls along such edges if it
builds so, and keeps to the surface of its face if it does not; ticked it keeps to the surface of its face and is cut by
the face it runs into, which it cuts in turn; where it comes back onto its face further on, it goes on along it, and
where the lip steps deeper, the end of the deeper part is cut by the chamfer too. Where, rolled along its edges with the tick
off, the chamfer cannot close its end, it keeps to the surface there, and a warning on the node says so: tick **Keep
surface**.

**Span of the edge** under **More options** bevels each edge over a part of it only: **Start of
the span** and **End of the span** at the edge are per cent of its length, from 0 % (its very start) to 100 % (its very
end); at first 25 % and 75 %, the middle half. The rest of the edge stays sharp, and each end of the bevel inside the edge
is cut square by a flat face, an end at 0 % or 100 % running to the vertex; or drag the arrows at the start and the end
of the span along the edge. The end must lie past the start. Tick **Span per edge** to give each edge picked a start and
an end of its own. Each edge shows an arrow at the end its span counts from, standing out of that end in line with the
edge: click it to count from the other end - the span shared by every edge moves to the other end of that edge, a span
of the edge's own stays where it stands.

## How it differs from a fillet

A chamfer cuts the corner with a plane, a fillet with an arc: a chamfer on an edge eases a part in and removes a burr,
a fillet lowers stress concentration. On a hole a chamfer is a countersink; if the hole was made with
[Hole](part/08-hole), set the countersink in it instead.

**Corner** in the bar above says how bevels meet where chamfered edges meet at a corner:

- **Flat** — a small flat patch across the corner.
- **Mitre** — the bevels run on until they cut one another, with no patch: at two or more edges. Straight edges and arcs
  of round faces are mitred alike. At an inner corner, where two of the three edges there go one way and the third the
  other, the third keeps its length and the others end on its bevel; this holds when only two of them are chamfered,
  as at the foot of an inside corner.
- **Blend** — where three bevels meet, each stops **Corner setback** from the corner, and a smooth patch joins them.
  The setback is 3 mm at first. Set it longer than the legs - with a leg and an angle, longer than the leg the angle makes on the other face
  too - and shorter than the edges at the corner.

## If it did not work

- **The geometry was not found**, with **The inner edges** or **The outer edges** chosen — the body has no edge of
  that kind: choose another rule in **Edges**, or pick the edges.
- The leg is refused before **Enter** — it is more than the neighbouring face allows; the reason is written at the
  field.
- The node is yellow, some edges stayed sharp — those edges could not be taken, the rest are cut. Open the node with a
  double-click and pick other edges or another leg.
- The angle is refused — at that angle the chamfer does not reach the other face of the edge. Make the angle smaller
  than the one shown.
- **Refused: one edge of the chamfer is flipped twice** — flip it once: open the chamfer and click the arrow of that
  edge until it lies as you want.
- **Refused: one edge of the chamfer is in two sets of a size of their own** - keep it in one set.
- **Refused: an edge given a size of its own is not among the edges of the chamfer** - pick it for the chamfer, or take
  its size away.
- The reference face is refused — it does not border the chamfered edges. Pick a face beside an edge, or clear the
  reference face.
- A mitre is refused — at that corner an edge is neither straight nor an arc round the axis of its faces, a
  face where a bevel ends is not flat, the one edge going the other way is an arc, or the edges go both ways other
  than two and one. Choose another Corner, or chamfer those edges apart.
- Edges that go on smoothly from one another are given different sizes — such a chain is cut at one size. Give its
  edges one size, or chamfer them in separate operations.
- A mitre of edges of their own sizes is refused at a corner of three — choose the Flat or the Blend corner.
- A blended corner is refused — the setback is no longer than a leg, or longer than an edge at the corner. Set a
  setback between them, or choose the Flat corner.

## See also

- [Fillet](part/05-fillet) — the same edge, but by a radius.
