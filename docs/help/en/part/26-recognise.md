# Recognise

Turns an imported mesh (STL, OBJ, 3MF and others) into a body you can work on: cut, drill, sketch on a
face. Click the mesh, choose what to get, **Enter**.

![The mesh of a block clicked with Recognise in hand: the bar counts the planes Enter builds, the box at the geometry holds the tolerance.](img/part-recognise.png)

## How

1. Press **Recognise** in the Part bar.
2. Click the mesh in the view. A double click on a "Mesh from a file" row opens the tool on it too.
3. Under **Operation** in the bar choose what to get: **Exact surfaces** or **As it is (a polyhedron)**. It is chosen
   once: a recognition reopened keeps its way.
4. **Part of the mesh** - **Whole**, or **By a plane**: click a plane, set the **Offset** by the number or the arrow and
   choose under **Recognise** the side **Below the plane** or **Above the plane**. **Enter** cuts the mesh and recognises
   that side; the other side stays a mesh. Before **Enter** the bar counts the surfaces of that side, the cut among them.
5. For **Exact surfaces**: **Tolerance** - at the mesh, as a number or a formula. 1 suits a mesh exported from a CAD; a coarser
   mesh (a scan, a remeshed one) needs more - 10 or 100. **Sharp edge** - the angle between neighbouring triangles
   above which their edge is a real edge of the body, 30° at first.
6. **Simplify** - in mm, how far the mesh may move from itself to become lighter. A large mesh (from 50 000
   triangles) gets the field filled by itself - a ten-thousandth of its size - and the bar warns that the
   body would be heavy without it. 0 leaves the mesh as it is.
7. Before **Enter** the bar counts what was found: planes, cylinders, cones, spheres, tori, helical and free
   forms, and what was not recognised. **Enter** applies; **Esc** cancels.

![The mesh of a block with a side of a plane chosen: the arrow at the cut and the offset of the plane beside it.](img/part-recognise-side.png)

## What comes out

- **Exact surfaces** - planes, cylinders, cones, spheres, tori, the helical faces of a thread, an auger and a spring, and smooth free forms are found on the mesh and the body is built of them. The wall of a hole becomes a cylinder, not dozens of flat strips; a thread's flank becomes one helical face, a spring's wire one face.
- **As it is (a polyhedron)** - every flat group of triangles becomes a face. Quick and always works, but round stays faceted.

## Good to know

- **The mesh is consumed.** The tree keeps a "Recognised body" node (with **As it is**, "Solid from a mesh") and the
  mesh leaves the screen.
  Undo brings it back in one step.
- **A part of the mesh is two rows in the tree** - "Split body" and the recognition on it, made and undone in one step.
  Move the plane in the row of the [split](part/13-split-body), change the tolerance in the row of the recognition.
- **The bar counts nothing for a side of a plane** - no plane is picked yet, or it does not cut the mesh: a base plane
  the part stands on runs along its edge. Set the **Offset**.
- **A click on anything but a mesh** picks nothing and says so at once.
- **What fits no surface stays as pieces of mesh inside the body.** If there are many, raise the
  tolerance or take **As it is**.
- **The body is slow and takes long to rebuild** - the mesh is too fine: every triangle became a face.
  Undo the recognition and recognise again with **Simplify** set - 0.01, say: there will be several
  times fewer triangles, and the shape moves no further than that.
- **Only a shell came out, not a body** - "Recognised shell - it did not close", the borders of the holes marked red:
  the mesh has holes or flipped triangles. Try a larger
  tolerance; if that does not help, **As it is** gives a polyhedron.
- **"A free form was found"** - a relief, a scan or a carving: it has no planes and cylinders, only thousands of pieces
  would come out. It needs no recognition: bring the mesh into the Machining as it is with **Bring part in**.
