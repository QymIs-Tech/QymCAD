# Move a body

**Move** in the bar of the body moves a body of the part - any body: a piece of a split, of a cut through the body, or
the body itself.

![A body of the part where its move put it.](img/part-move-body.png)

## How to do it

1. Click the body, or press **Move** and click it. Arrows and rings stand at the middle of the body.
2. Drag an arrow or a ring - the body moves or turns with it, snapped to the steps of the path bar while **Snap** is on.
   Or type the shift along **X**, **Y**, **Z** and the turn about each axis into the fields at the gizmo. Click an
   arrow or a ring to type its one number: it is added to the move the body already has. Zero in it is refused.
3. The body goes with the gizmo as you type. **Enter** keeps it, **Esc** (until the gizmo goes) puts it back. A move
   with every number at zero changes nothing and adds no node.

**Create a copy** in the bar above: the body stays where it is, and a copy of it moves - a body of the part of its
own. With every number at zero the copy stands in place of the body.

The move is a node of the timeline. Double-click its row to change its numbers; what is built after it follows.

## A mesh

An imported mesh (STL, OBJ, 3MF) moves the same way, and it need not be recognised for that: after **Enter** it is still
a mesh, in its new place. **Create a copy** stands another mesh beside it. A mesh moved can be
[recognised](part/26-recognise) or [split](part/13-split-body) later.

![The mesh of a block moved 50 mm along X: the arrows and the rings on it, the values beside it.](img/part-move-mesh.png)

This is how a scan or a model that came in far from the origin is put in place: move the mesh before recognising it, and
the base planes pass where a cut and the sketches need them.

## If it did not work

- **The part has no body** — make a body first, with an extrusion or a primitive.
- A drag on the body turns the view; a click stands the gizmo. To select a face for another command, press that
  command after the click: the face stays selected.

## See also

- [Split body](part/13-split-body) — the pieces a body is cut into.
