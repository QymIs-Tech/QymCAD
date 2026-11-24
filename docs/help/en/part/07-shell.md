# Shell

Key **H**.

![The shell took out the material inside, leaving walls of 2 mm; the top face was picked to be open.](img/part-shell.png)

The body becomes hollow: the material inside is removed, the walls get the given thickness, and the faces you pick
disappear — the hollow opens through them.

## How to do it

1. Press **Shell** and click the faces to **open** (one or several).
2. Type the **Thickness** at the geometry; in the bar above — where the wall goes: **Inwards**, **Outwards** or
   **Centred** (half each way).
3. **Enter** applies, **Esc** cancels.

**Tangent chain** in the bar above opens with each face you click the faces that run on smoothly from it - the
rounded rim of a box with its top.

## Order in the timeline

A shell goes **after** the main shape but **before** small fillets: then the fillets land on both the outer and the
inner edges.

**A wall thicker than a fillet or a chamfer.** Where the wall is thicker than a fillet's radius on the side the wall
goes, the wall cannot follow the fillet: the edge meets sharp on that side and keeps its fillet on the other. A chamfer
of 45° vanishes on that side once its leg is under some 0.6 of the wall. A chamfer vanishing this way on a body that
has curved faces too may still be refused. Thinner walls follow fillets and chamfers on both sides.

## If it did not work

- The thickness is not taken — in a narrow place such a wall does not exist: no material is left. Make the thickness
  smaller; the reason is written at the field.
- **A wall thicker than the rounding** names the radius of the rounding the wall goes into - a convex fillet for a wall
  inward, a concave one outward. Make the wall thinner than that radius, or make the rounding larger.
- **The shell could not be built** says what the program could not do and, where it can tell, why: a face with a
  crease inside it, two faces meeting partly smoothly and partly at an angle along one edge, what is left after the
  openings not hanging together. Make the wall thinner, or make the shell earlier in the timeline, before the fillets.

For an even wall along a flat contour rather than over the whole body, see [offset](sketch/20-offset).
