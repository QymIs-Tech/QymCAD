# Thicken

Press **Thicken**, click a face, type the **Thickness** at the geometry or drag its arrow, **Enter**. The face
grows a **plate of the given thickness**; the part stays one body.

![A plate of 10 mm grown from the top face of the block.](img/part-thicken.png)

## How it differs from a shell

A shell hollows out an existing body. Thicken takes a **surface** and grows material along it — over
the whole face at once, following its shape, curved faces included.

## Where it is used

- To grow a gasket or a cover plate along a face of a complex shape.
- To make a skin along a contour.
- To add a local boss under a thread or a fastener.

## A surface instead of a part

Click a **sheet** (a patch, a copied face) and the whole surface is thickened at once into a plate. When the part has a
solid body, the plate is welded into it - a sheet copied off a part returns into it - and the sheet is absorbed. When
the part has no solid yet, the plate stands as a body of its own.

This is how the design layer returns to the timeline: **patch, thicken**. A surface can be neither combined with a part
nor printed; a solid can.

## If it did not work

- The thickness is not taken - it must not be zero. A positive thickness grows the plate out of the face, a negative
  one into it. The field refuses zero in words.
- "The operation added no material" - the plate went into the body and added nothing. Check the thickness and its
  side.
- "The face cannot be made a plate of this thickness" - use a smaller thickness.
- "The plate did not join the body" - check that the face touches the body and the thickness goes the right way.
