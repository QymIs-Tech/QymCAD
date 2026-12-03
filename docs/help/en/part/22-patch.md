# Patch

Spans a surface across the picked edges. This is the first design-layer shape **that was not on the
body before**: copying a face only repeats what exists, while a patch closes an opening.

![Patch step by step: the opening, the picked boundary edges, the spanned surface.](img/part-patch/)

## How

1. Press **Patch**.
2. Click the edges that define the boundary: one closed edge (the rim of a hole) or a chain of several. Edges
   highlight as they do in Fillet;
   clicking a face takes all of its edges at once.
3. **Enter** — the surface appears; **Esc** — cancel.

![What it is for: an open box, a patch, thickness, union — a closed part.](img/part-surface-flow/)

## Worth knowing

- **Smooth or by position.** Chosen in the list on the top bar. "By position" simply butts the surface against
  the edges — the seam shows both to the eye and to the hand. "Smooth" brings it in tangent to the
  neighbouring faces, leaving no seam: this is how fairings, housing transitions and rounded blends
  are made. An edge has two neighbouring faces and tangency goes to one of them — the LARGER one is
  taken: what should continue is the surface that defines the shape, not a narrow rim strip.
- **The body stays as it was.** The patch lives beside it as a separate surface. To make it part of
  the part, use **Replace face**.
- **The edges picked follow the base**: the patch rebuilds on them when the base changes.
- **The edges must close.** Enter is refused while they do not: "The edges do not close: pick edges that run all the
  way round the opening, or one ring".
- **If it will not span, you get an honest refusal**: "No surface could be spanned across these edges". The node
  turns red and says so; no surface is invented. A double click on the row reopens it.
