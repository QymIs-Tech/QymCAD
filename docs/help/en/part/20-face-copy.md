# Face copy

Takes a face off a body as a **separate surface**. The body itself stays put: a copy is a copy, not
"cut a piece off the part".

![The block; its top copied off and the block moved down from the copy, so it shows as a surface of its own; the copy handed back in place of the top, the block grown up to it.](img/part-face-copy/)

## Why

This is the bridge from the parametric part into the design layer. The surface can be reshaped on its
own and then handed back to the body with "replace face". While it lives apart, everything further
down the timeline keeps rebuilding as usual.

## How

1. Press **Face copy**.
2. Click faces of the body - you can pick several; a second click lets a face go. The faces are of one body: a
   face of another body is refused.
3. **Enter** - the surface is made, and the timeline gets its row; **Esc** - cancel. A double click on the row
   reopens it.

## Worth knowing

- **Many faces at once**: right-click a face -> **Expand the selection** -> **All faces of this operation** - the
  faces of the boss or the pocket go into the tool in hand. The faces picked follow the base when it changes.
- **A surface has no volume**: it is a sheet, not a solid. It is not listed among the bodies of the part; the row of
  the operation stands for it.
- **The source body does not disappear**: the copy stands beside it, the part stays as it was.
