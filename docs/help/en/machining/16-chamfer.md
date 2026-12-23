# Chamfer

A chamfer bevels the top edges of a part with a cone - a chamfer mill or a V-bit - to the width typed, outside the
outline or inside it.

## Chamfering an edge

![Chamfer in hand on the block on its setup: the top face taken, the path drawn along its edge, the chamfer width, the tip below the chamfer and the cutter diameter in the box.](img/machining-chamfer.png)

1. Make a setup of the part (**Set up**).
2. Press **Chamfer** on the bar. Click the top face of a part - its outline is taken -, or its top edges that close,
   or a closed contour of a sketch.
3. Click the arrow on the edge for the cutter to run on its other side; **Side** in the box chooses the same:
   **Inside** bevels the edge of a hole or a pocket, **Outside** the outer edge. The switch **Conventional** cuts
   against the turn of the cutter; off, with it (climb).

The path is drawn at once: one pass along the edge. Type the **Chamfer width** in the box (1 mm at first), the **Tip
below the chamfer** - how far the tip of the cone goes under the chamfer so that its edge comes out clean (0.5 mm at
first) - and the **Cutter diameter** (a chamfer mill of 6 mm at 90 deg at first). The depth of the pass and its
distance from the edge follow from the angle of the cutter.

The feeds, the speed, the **Setup** and the **Tool** on the bar, Enter, Esc, a double click on the row in the **Work
plan** and **Take the contour again** work as in **Cut contour**. Only cones are listed as tools.

## When it did not work

- **"A V-carving and a chamfer cut with a cone...".** A cutter of another kind is chosen on the bar: choose a chamfer
  mill, a V-bit, or **By the diameter typed**.
- **"A chamfer ... wide cuts nothing".** Type a width above zero.
- **"The tip cannot stay ... above the chamfer".** Type zero or more for the tip.
- **"A depth of ... runs past the flutes".** The chamfer with its tip is wider than the cone of the cutter: type a
  smaller width or tip, or choose a larger cutter.
- The other messages about the curves, the sketch and the setup are those of **Cut contour**.
