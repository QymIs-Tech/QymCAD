# Bringing a part in

The Machining works on its own copy of a part: what you bring in stays as it was brought in, even when the part
changes in the CAD, until you bring it in again.

## Bringing parts in

![The window "Bring parts in" over an assembly of three parts: Part 2 is already brought in, Part 1 is ticked, Part 3 is shown on the right with its picture and its size.](img/machining-bring-in.png)

1. Turn the Machining on (**Settings -> Add-ons**) and press **Machining** on the path bar at the top.
2. Press **Bring part in** on the bar. A window opens with the project as a tree: assemblies, the parts in them, the
   picture and the size of each.
3. Tick the parts to machine. The tick of an assembly ticks every part in it, and pressed again clears them.
4. Press **Bring in**. All the ticked parts come in as one step: **Undo** takes them all out again.

For a single part it is quicker to double-click its row, or to drag the row onto the view and let go there. An assembly
comes in the same way: a double click on it brings in every part in it at once. The window
stays open for the next part; Esc or the cross closes it.

A part lies on the table where it stood in the CAD. One that would stand in another part, or far from it, is laid beside
the parts brought in before it, its bottom on the table.

Parts selected in the view or in the tree of the CAD before you press **Bring part in** come in at once, with no window.

## A sheet from a sketch, with no body

A flat part - of plywood, plastic or sheet metal - need not be built as a body: a sketch with a closed contour is
enough. While a part has no body, its sketches that hold a closed contour stand under it in the window.

1. Tick the sketch, or press its row. **Sheet thickness** appears under the list of what is ticked: 3 mm at first.
2. Type the thickness of your material and press **Bring in**.

A sheet lies on the table: the outer contour is its edge, the contours inside are openings. The top of the sheet lies in
the plane of the sketch. A text does not cut through the sheet: engrave it (**Engrave**). The stock of a setup is taken
as thick as the sheet, a contour goes through the whole thickness at first, and a pocket halfway.

To change the thickness, open the window, press the row of the sketch and type another: the sheet is brought in again.
A cut that went through it still does; the other depths stay as they were.
Sketches selected before you press **Bring part in** open the window ticked already, so that you give the thickness.

## Finding a part by its name

Type a share of the name in the **Find a part** field: the parts whose name holds it stay, under the assemblies they
stand in, capitals or not. Esc in the field clears it. A part you ticked stays ticked even while the search does not
show it.

## Telling parts apart

Press a row to see the part on the right: its size and its picture from the CAD, which a hidden part has too. A part of
several bodies has a row for each body under it, and the bodies come in one by one.

The words after the name say how a part stands:

- **already brought in** - the part is in the **Work plan**, it cannot be ticked again.
- **changed in the CAD** - the part was brought in and has changed since. Press the round arrow on its row, or **Bring
  in again** on the right, to take it as it is now.
- **not built** - the part is empty or its rebuild failed: mend it in the CAD.
- **a mesh, no exact shape** - a body read from a mesh file (STL, OBJ) has no exact shape to machine.
- **an open sheet, no volume** - a surface that does not close into a solid: close it or thicken it in the CAD.

The parts brought in are listed in the **Work plan** panel. They are saved with the project, so the machining opens
with them on another computer.

## When it did not work

- **"Nothing found — try another word".** No part has a name holding what you typed: check the spelling or type fewer
  letters.
- **A sketch is not in the window.** No contour of it is closed, or its part has a body already: close the contour, or
  bring the body in.
- **"Tick a part to bring in".** Nothing is ticked, and the row shown on the right brings nothing in: tick a part.
- **The name of a part and how it stands, such as "Part 2: already brought in".** The double click or the drag brought
  nothing in for that reason: what to do is said above, under "Telling parts apart".
- **The window opens although parts were selected.** All of them are brought in already, or have no exact shape: the
  words on their rows say which.
