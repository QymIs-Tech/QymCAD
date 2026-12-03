# Stitch

Joins several surfaces into one. Click the sheets, set the tolerance if needed, press **Enter**.

![Two separate surfaces, one stitched out of them, and the same one thickened — that is what stitching is for.](img/part-stitch/)

## Why

A surface is rarely born whole: a patch here, a copied face there, a third piece in between. While
they are separate bodies you can neither work with them as one surface nor thicken them — thickening
would take each piece on its own and give a stack of plates instead of a lid.

## How

1. Press **Stitch**.
2. Click the sheets that will become one surface - at least two. Clicking again removes a sheet from the set.
3. **Enter** to apply, **Esc** to cancel.

## Worth knowing

- **Closed means a solid.** If the stitched surfaces surround a volume on all sides, the result is an
  ordinary solid rather than a shell.
- **Stitching joins surfaces, not solids.** Clicking a part selects nothing and says so right away,
  not after Enter.
- **The pieces are absorbed.** One surface is left on screen, not the surface plus its parts.
- **Nothing joined — the node turns red with the reason.** Sheets that do not touch are not stitched: move them
  edge to edge or raise the tolerance.
- **Tolerance** is how far apart edges may lie and still count as shared: 0.01 mm at first, at most 10 mm. Raise it
  only when you know the seam is imprecise.
- **A part with no solid** works too: a design of surfaces alone is stitched the same.
- "Stitching needs at least two surfaces" - pick another one. "The same body is picked twice" - pick a different one.
