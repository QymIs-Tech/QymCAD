# Split body

Click a plane, a datum or the cutting face, set the offset at the geometry, press Enter. The body
**falls apart into separate bodies**.

![A block cut in two by a plane 5 below its top: two bodies, the seam running round the block.](img/part-split-body.png)

## When you need it

- The part does not fit the machine or the printer — it is cut and joined later.
- A housing is split into halves at the parting line.
- Only a portion of the part is needed.

## What happens to the timeline

The original body becomes consumed: it is no longer shown, and the pieces stand in its place. Delete
the split and the body comes back whole, because the recipe is intact.

## The offset

The **Offset** moves the cutting plane away from the picked support, so you can cut not only along a plane but "five
millimetres from it" - and that stays parametric. A face of the body itself cuts nothing at offset 0 - it is the
body's own boundary: type an offset, and the split waits for it.

## Why split a finished body

- A **parting line**: a housing printed or cast in two halves.
- Different materials or different machining for parts of one shape.
- Cutting off stock, leaving the blank and the part as separate bodies.

## What you get

Both pieces stay in the document as **independent bodies** of one part — rows of the **Bodies** list in the part's
tree. They can be hidden one at a time, exported separately, each given its own continuation in the timeline, and
moved into a part of its own with the right button -> **Make a part**: a box asks the **Name of the new part**
(offered as the name of the part and "piece"), and the new part stands beside this one in the assembly. Only a piece a
split or a cut left can become a part: the only body of a part is refused. The original body becomes consumed - it
is no longer shown and does not go into exports.

A piece deleted after the split stays deleted when the split is edited.

## The cutting plane

A base plane, a datum or a flat face of the body; a curved face is refused ("The face is not flat"). With a base or a
datum plane, also click the body to split ("Pick a part first"). The offset is a number and takes a formula — so the parting line can
follow a dimension of the part instead of staying put.

## A mesh

An imported mesh (STL, OBJ, 3MF) is cut the same way: click the plane and the body and set the offset. The cut is shown
before **Enter**. Two meshes come out, each closed at the cut. Either of them can then be
[recognised](part/26-recognise) while the other stays a mesh: of a large intricate part only the piece you need, a
base with holes for one, is turned into exact surfaces.

Where the mesh is open at the plane the cut stays open, and the row of the split warns of it.

## Do not confuse it with “split faces”

[Split faces](part/14-split-face) cuts only the surface and does not divide the body: it stays one,
there are simply more faces.
