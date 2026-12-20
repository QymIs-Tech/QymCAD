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

**Tangent chain** in the bar above opens with each face you click the roundings of its rim - the rounded rim of a
box with its top. The faces beyond the roundings stay walled.

## Order in the timeline

A shell goes **after** the main shape but **before** small fillets: then the fillets land on both the outer and the
inner edges.

**A wall and the fillets already on the body.** A wall at least as thick as the smallest rounding it goes into is
refused: the offset eats that rounding whole. A thinner wall follows the rounding outside; inside, the rounding is
built by what is left of the radius, and where that cannot be built, the inner edge stays sharp and a warning on the
node says how many edges did.

## If it did not work

- The thickness is not taken — in a narrow place such a wall does not exist: no material is left. Make the thickness
  smaller; the reason is written at the field.
- "A wall of ... is not thinner than the smallest rounding of the body" names the radius of that rounding. Use a wall
  thinner than that radius, or make the rounding larger.
- The node warns that inner edges stay sharp - the wall is thinner than a rounding it takes in, and the rest of the
  radius could not be built inside. Make the wall thicker than the rounding, or round those edges yourself.
- "A body made of ... shells cannot be shelled whole" - the body is already hollow or gathered from copies. Make
  the shell earlier, before a pattern, a mirror or another shell.
- A surface is refused: a shell is made of a solid body only.
- **The shell could not be built** says what the program could not do and, where it can tell, why: a face with a
  crease inside it, two faces meeting partly smoothly and partly at an angle along one edge, what is left after the
  openings not hanging together. Make the wall thinner, or make the shell earlier in the timeline, before the fillets.

For an even wall along a flat contour rather than over the whole body, see [offset](sketch/20-offset).
