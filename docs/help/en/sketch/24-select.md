# Selecting in a sketch

The arrow - the "Select" button or the **S** key; Esc from any tool also brings the arrow back. With the arrow in hand a
click selects geometry instead of drawing.

![A rectangle with its bottom side selected: the side and its ends are lit.](img/sketch-select.png)

## How to select

- **A click** on a line, an arc, a circle or a point selects it and lets the previous selection go.
- **Shift + click** adds to the selection; a second click on something selected lets it go.
- **A box from left to right** selects what lies wholly inside the box.
- **A box from right to left** selects everything the box touches. With **Shift** a box adds to the selection.
- **A click on empty space** or **Esc** clears the selection.

## What to do with the selection

The editing tools and the constraints take what is selected: Delete removes it, a constraint button ties it,
"Construction" turns it into layout, and the mirror, the offset and the patterns work on it.

**Dragging with the mouse.** Several curves selected (**Ctrl+A** takes the whole sketch) go together, whatever place of
them you take - a line, a corner or a centre. With one curve selected, or nothing, a point is led by itself: a line is
stretched by its end. The sketch follows its constraints and dimensions.

## Lines lying over each other

A rectangle drawn against another lays its side over the neighbour's: two lines lie where one is seen. A click takes
one of them. To take the one you mean, right-click it and open **Curves lying here** - it lists every line of that
place with its number, the rectangle it is a side of, and its length. A click on a row selects it.

The same right-button menu holds **Delete**, **Construction / normal (X)**, **Select all (Ctrl+A)**, the
**Constraint** submenu, **Edit mirror** or **Edit pattern** on a reflection or a copy, **Arc length dimension** and **Tangent dimension (edge to
edge)**, and **Make ordinary geometry** on a projected curve.
Dragging with the arrow also moves texts, notes, the tangent handles of a spline and the labels of dimensions.

## If it does not select

- **The neighbour is hit.** Zoom in with the mouse wheel.
- **The selection goes at a click.** Hold Shift to add rather than replace.
- **The wrong one of two lines lying over each other is selected.** Right button -> **Curves lying here**, pick the
  one you mean.
