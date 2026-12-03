# External references: top-down design

A sketch of one part can stand on a face of another. The parts then share an **external reference**: the sketch
follows the face wherever it goes.

![The second part stepped into, the first shown beside it in context: its faces can be clicked by a sketch or an extrusion of the second.](img/assembly-external-refs.png)

This is how top-down design works: the housing comes first, and the bracket, the lid and the gasket take their sizes
from it. Retyping those sizes by hand means keeping a second copy of one value and one day editing only one of them.

## How to make one

1. Step into the part you are building (double-click it in the tree).
2. Turn on **In context** in the path bar: the neighbouring parts show as ghosts.
3. Press **New sketch** (key K) and click a face of the neighbouring part — as you would your own.

The sketch stands on that face, and the reference is recorded by itself. Everything built on the sketch follows the
neighbour: move or edit the housing, and the bracket rebuilds.

A sketch drawn in the assembly, or in a neighbouring part, can be extruded into your part as well: step into the part,
press **Extrude** and click the contour of that sketch. The reference to the sketch is recorded the same way, and the
body follows the sketch.

## How to see and break it

Select the part in the tree: the properties on the right list, under **External references**, the faces, edges,
vertices, bodies and sketches of the neighbours it reads. The button with a cross beside a row is **Break the link**: the geometry freezes
in place as a snapshot and stops following the neighbour. A sketch of a neighbour is copied into the part, where it
stood, and what was built from it is built from the copy. Do this when the part goes into production and must no
longer change after the housing.

## If it did not work

* The neighbours are not shown — **In context** is off.
* The sketch does not follow the neighbour — the link was broken: the row is gone from the part's **External
  references**. Build the sketch on the face again.
* The part is red and says the reference to a sketch was removed — click the contour of the sketch again in the
  operation, or draw the sketch in the part itself.
* Do not make rings: if the housing takes its sizes from the bracket and the bracket from the housing, the pair does
  not rebuild. Keep the design one way — from the leading part to the following one.
