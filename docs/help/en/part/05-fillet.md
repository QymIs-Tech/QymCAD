# Fillet

Key **F**.

![The radius grows: the fillet eats material while the overall size of the part stays the same.](img/part-fillet/)

## How to do it

1. Select edges — a click on an edge; a click on a face takes all its edges. Edges selected before the command are
   taken at once; you can also press **Fillet** first and click the edges.
2. Type the **Radius** into the field at the geometry, or drag the arrow standing out of the corner at the middle of
   the edge. The preview shows the surface of the fillet on the part before it is applied.
3. **Enter** applies, **Esc** cancels.

The box at the geometry appears once an edge is picked; the seldom options stand folded under **More options** in it -
press the title to open them.

**A different radius at the ends**: with the tool in hand, click a corner (a vertex) on a picked edge — a field **R at vertex**
appears at the corner, and an arrow out of the corner of the edge there: drag it to change that radius. The
radius varies along the edge from corner to corner.

**A radius at a point along an edge**: press **Add a point** in the bar above and click an edge where the point goes —
the point appears there (an edge not picked yet is picked with it); click on for more points, press **Add a point**
again to pick edges again. Each point has two fields: **Position along the edge** (0.5 is the middle; a smaller number
moves the point towards one end, a larger towards the other — the preview shows where it stands; or drag the arrow
standing at each point along the edge) and **R at point** (or drag the arrow standing out of the corner at the point),
which opens at the radius of the fillet. The radius goes from the corners through the points. A radius at a point is
never 0: to bring the fillet down to nothing, type 0 at a corner. Each point has a row **Point 1**, **Point 2**, ... in
the bar; its cross takes that point out, and the others keep where they stand. The cross of the slot clears every
point. A point is not offered
while **Radius per edge** is ticked.

**Transition** in the bar above, once a corner or a point has a radius of its own: **Smooth** (at the first take) goes
from one radius to the next with no kink, flat at each radius given; **Straight** goes evenly along the length, like
a cone.

**Radius per sets of edges**: tick **Radius per edge** in the bar above — the box at the geometry shows a row **Radius
of the edge: set 1** with its radius, holding the edges picked. Press **Add a set** under the rows to open a new set:
the edges picked from then on go into it, with a radius of their own. Press the caption of a set to pick into that set
again. Each set takes its radius; or drag the arrow out of the corner at the middle of an edge, which moves the radius
of that edge's set. Edges the fillet takes along a tangent chain go on at the radius of the picked edge they go on from.
Where three edges of different radii meet at a corner, they meet in one smooth patch. A picked face takes the radius of
its set on every edge of it. While **Radius per edge** is ticked, no corner is offered for a radius at a vertex.

**A point at a corner**: type 0 at a corner, and the fillet runs down to nothing there.

**Mode** in the bar above: **By radius** (at the first take) rounds as described so far; **By chord**,
**Two legs** and **Full round** follow.

**By chord**: instead of the radius, type the **Chord** — the width of the fillet across the edge,
from where it touches one face to where it touches the other. Where the angle between the faces changes along the
edge, the radius changes with it and the width stays the same. A different radius at the ends is not offered by chord.

To lay the chord unevenly, turn it: drag the ring that stands about the edge, or type **Tilt** in degrees. The chord
keeps its width; its end runs farther onto one face and nearer the edge on the other. An arrow at each edge points into
the face whose leg the tilt lengthens: click it to turn that edge the other way. A tilt of 0 is the even chord.

**Two legs**: the fillet touches the two faces of the edge at different distances from it. Type
**Leg 1** — how far it runs onto the first face — and **Leg 2** — how far onto the other; on a right-angled edge the
section is a quarter of an ellipse. An arrow stands at the middle of each edge, pointing into the face its first leg lies on: click it to swap
the legs of that edge, click it again to swap them back. A double-click on the node opens it with its legs and the
edges swapped.

**Full round**: click the top face of a rib - a flat face between two flat sides running the same way.
The fillet replaces that face by a rounding touching it and both sides; its radius is found from the faces (half the
width between parallel sides), so there is no radius field. Refused in words when the face clicked has no such two
sides.

**Profile** in the bar above — the curve across the fillet, between the same lines where it touches its faces:
**Circular** (at the first take) is the arc of the radius; **Conic** is a conic curve whose fullness is set by **Rho** —
0.5 is a parabola, smaller is flatter and closer to the edge's chamfer, larger is fuller and closer to the sharp corner;
**Curvature continuous** starts out bending exactly as each face bends, so the faces flow into the fillet with no
visible line of light. **Tangency weight** (1 as the tool first opens) says how far along the faces the curve runs
before it turns: more runs it further and turns it sharper in the middle, less turns it sooner. A weight the angle
between the faces cannot hold is refused before Enter. Where three or more fillets meet at a corner, the patch between
them is smooth, and a soft line of light may show there.

**Edges** in the bar above — which edges the fillet takes: **Picked** takes the edges and faces you click; **Every edge
of the body**, **The outer edges** (the corners that stick out: the fillet takes material off) and **The inner edges**
(the corners that go in: the fillet lays material on) take the edges of the body you click. These sets follow the part:
add a boss upstream and its edges join the fillet. Under a rule, tick **On the faces picked** and click faces: the rule
takes the edges of those faces only, of the kind it names, and the rounding ends at the border of those faces: it does
not run on along tangent edges, and **Along tangent edges** is hidden. Tick **On the features of the faces picked** and
click a face: the rule takes the edges of every face the feature that made it made (a boss, a pocket), and the set
follows the feature when it changes. One of the two is ticked at a time: while one is, the other is hidden. The tool
opens with the rule, the sizes and the ticks it was last applied with. A radius per edge, a radius at a corner and a
radius at a point are offered for picked edges only.

**Along tangent edges** in the bar above: ticked (at the first take), the edges that go on smoothly from a picked edge
are rounded with it — round one edge of a rounded rectangle and the whole rim is rounded. Untick it to round only the
edges you picked: the fillet ends where the next edge goes on smoothly.

**Set corners back** under **More options** in the box at the geometry: where three or more edges you round meet at a
corner, each fillet stops the **Corner setback** away from the corner and a smooth patch fills between them. Unticked,
the fillets meet as they roll there — a ball where the radii are equal. A setback the corners cannot take is refused
in words: set it longer than the largest radius or leg and shorter than the edges, or untick **Set corners back**.

A fillet holds on to the edge, not to its number: change the extrusion height or move a wall — the fillet stays on
the same edge.

**Keep surface** under **More options** in the box at the geometry: where the fillet would run off its face past an edge
(a lip narrower than the fillet, a step it runs over), unticked the whole fillet rolls along such edges if it builds so,
and keeps to the surface of its face if it does not; ticked it keeps to the surface of its face and is cut by the face
it runs into, which it cuts in turn; where it comes back onto its face further on, it goes on along it, and where the
lip steps deeper, the end of the deeper part is cut by the fillet too. Where, rolled along its edges with the tick off, the rounding
cannot close its end, it keeps to the surface there, and a warning on the node says so: tick **Keep surface**.

**Which end a share counts from**: an edge with a point along it, or every edge under **Span of the edge**, shows an
arrow at the end its shares count from, standing out of that end in line with the edge. Click it to count from the other
end: the points stay where they stand and their positions read the other way; the span shared by every edge moves to the
other end of that edge, while a span of the edge's own (**Span per edge**) stays where it stands.

**Span of the edge** under **More options** in the box at the geometry rounds each edge over a part of it only: **Start
of the span** and **End of the span** at the edge are per cent of its length, from 0 % (its very start) to 100 % (its
very end); at first 25 % and 75 %, the middle half. The rest of the edge stays sharp, and each end of the rounding
inside the edge is cut square by a flat face, an end at 0 % or 100 % running to the vertex; or drag the arrows standing
at the start and the end of the span along the edge. The end must lie past the start. Tick **Span per edge** to give
each edge picked a start and an end of its own at that edge. With points along the edge or radii at its vertices, the
radius changes along the whole edge as they set it, and the span takes the part of it that lies there: a point outside
the span still shapes the radius inside it.

Sets given the same radius are kept as one set. Reopened, the fillet shows one set for each radius, in the order the
radii first come; **Radius** in the bar is the radius of the first set.

## If it did not work

- **The radius is refused before Enter** — the program tries the fillet in advance, shows the rounding asked as a red
  ribbon along the edges that refused it - where the ribbon runs past a face, the radius does not fit - and writes at
  the field why it fails: the radius is more than the geometry allows. The analysis goes edge by edge: which one takes a
  radius no larger than so much, which one takes none. Make the radius smaller or drop that edge.
- **The node is yellow, some edges stayed sharp** — those edges could not be taken, the rest are rounded; the warning
  says how many. Open the node with a double-click and pick other edges or another radius.
- **By chord, refused: the faces meet smoothly** — somewhere along the edge its faces go on into each other, and no
  fillet there is that wide. Round that edge by the radius, or leave it out.
- **The node warns: the fillet runs out to nothing over a part of the end edge** — it could not end at its radius
  there. Check the result; a smaller radius usually ends cleanly.
- **Refused: edges take no radius, as their ends run into the smooth joint of an earlier fillet** - remove these
  edges from the selection, or round their neighbours first.
- **Refused: the span of each edge of the fillet ends where it starts or before it** - set the end past the start.
- **The edge belongs to another part** - step into the context of that part to round it.
- **Refused: the chord is turned further than the faces of an edge leave room for** — one of its legs would lie on
  nothing: lower the tilt.
- **Refused: one edge of the fillet is given a radius of its own twice** — a face and one of its edges are both picked:
  drop the edge, or the face.
- **Refused: edges that go on smoothly from one another are given different radii** — such a chain is rounded at one
  radius. Give its edges one radius, or round them in separate operations.
- **The geometry was not found**, with **The inner edges** or **The outer edges** chosen — the body has no edge of that
  kind: choose another rule in **Edges**, or pick the edges.
- Two neighbouring fillets cross — such edges are taken one at a time only. Round them in separate operations.

## Order matters

A fillet before a cut and the same fillet after it are different shapes. Fillets usually go last, once the main shape
is ready; draft goes before fillets.

## See also

- [Chamfer](part/06-chamfer) — the same edge, but a flat cut.
- [The timeline and rollback](general/03-timeline) — why fillets go at the end.
