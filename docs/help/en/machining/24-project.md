# Project: engraving on a surface

Project lays the curves of a sketch on the surface of a part from above and cuts them in: a text or a drawing follows a
curved part at the same depth everywhere, measured down along the cutter.

## Engraving on a curved part

![Project in hand on the part on its setup: the line of a sketch taken and its path on the surface, the depth under the surface and the step down in the box.](img/machining-project.png)

1. Draw the curves or the text in the CAD on a plane above the part, or on its top.
2. Make a setup of the part (**Set up**).
3. Press **Project** on the bar and click a curve, a contour or a text of the sketch.
4. Check the path and press Enter.

**Depth under the surface** is how deep the point goes below the part (0.5 mm at first), measured down along the cutter;
the **Step down** cuts it in several passes. What stands beside the part is not cut, and a message
says how long it is.

The feeds, the speed, the bar, Enter, Esc and **Take the contour again** after the sketch was changed work as in
**Engrave**.

## When it did not work

- **"No curve lies over the part".** Select curves that stand above the part, seen from the spindle.
- **"An engraving depth of ... cuts nothing".** Type a depth greater than zero.
