# V-carving

V-carving cuts the regions of a sketch with a cone - a V-bit: each place goes as deep as the cone touches both sides
of the stroke there. A narrow stroke comes out shallow, a wide one deeper, and the corners of the letters rise to the
top in sharp ridges.

## Carving letters

![V-carve in hand on the block with a stroke of a sketch on its top, on its setup: the stroke taken, the dashed plunges of its path down into the block, the deepest depth, the cutter and the step down in the box.](img/machining-v-carve.png)

1. Draw closed outlines or a text on the part in the CAD: on a face, or on a plane of the part.
2. Make a setup of the part (**Set up**).
3. Press **V-carve** on the bar. Click a closed contour, a region or a text of the sketch. To take a whole sketch,
   open the part in the **Work plan** and click the row of the sketch.

The path is drawn at once. Type the **Deepest** depth in the box beside the curves (3 mm at first): the cone goes no
deeper. Where the stroke is wider than the cone at that depth, it is cleared as a flat floor at the deepest depth;
ridges no higher than 0.1 mm stay on the floor. Type the **Cutter diameter** (a V-bit of 6 mm at 60 deg at first) and
the **Step down** (the whole depth at first).

The feeds, the speed, the **Setup** and the **Tool** on the bar, Enter, Esc, a double click on the row in the **Work
plan** and **Take the contour again** work as in **Engrave**. Only cones are listed as tools: V-bits and chamfer mills.

## When it did not work

- **"A V-carving and a chamfer cut with a cone...".** A cutter of another kind is chosen on the bar: choose a V-bit, or
  **By the diameter typed**.
- **"Nothing to carve".** The curves taken do not close: select a closed contour, a region or a text.
- **"The floor wider than the cone would take more than ... rings".** The region is too wide for the cone: type a
  smaller depth, or clear the floor with a pocket of its own and carve the letters with V-carve.
- **"A depth of ... runs past the flutes".** The deepest depth is longer than the cone of the cutter: type a smaller
  depth, or choose a larger cutter.
- The other messages about the curves, the sketch and the setup are those of **Engrave**.
