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
the parts brought in before it, its bottom on the table. Parts unticked in the plan take no room: with every part
unticked, the new one lies where it stands in the CAD, as the first one did.

Parts selected in the view or in the tree of the CAD before you press **Bring part in** come in at once, with no window.

## A sheet from a sketch, with no body

A flat part - of plywood, plastic or sheet metal - need not be built as a body: a sketch with a closed contour is
enough. While a part has no body, its sketches that hold a closed contour stand under it in the window.

The row of a sketch shows the outlines the sheet is cut by; press it to see them large on the right.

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

## A relief, a scan or another mesh

A body of a mesh file (STL, OBJ, PLY) is brought in as it is, with no need to recognise it. It is cut by **Rough 3D**,
**Waterline**, **Parallel**, **Project** and **Pencil**. **Cut contour** and **Clear pocket** take only flat faces of
it, and a relief of one piece has none: draw the place to cut as a sketch.

The flat faces, pockets and round holes of a part kept as a mesh are found when it is brought in, and are selected as on
a solid. A relief or a scan has none: to drill it, place the centres of the holes as points of a sketch.

## Telling parts apart

Press a row to see the part on the right: its size and its picture from the CAD, which a hidden part has too. A part of
several bodies has a row for each body under it, and the bodies come in one by one.

The words after the name say how a part stands:

- **already brought in** - the part is in the **Work plan**, it cannot be ticked again.
- **changed in the CAD** - the part was brought in and has changed since. Press the round arrow on its row, or **Bring
  in again** on the right, to take it as it is now.
- **not built** - the part is empty or its rebuild failed: mend it in the CAD.
- **an open sheet, no volume** - a surface that does not close into a solid: close it or thicken it in the CAD.

The parts brought in are listed in the **Work plan** panel. They are saved with the project, so the machining opens
with them on another computer.

## Bringing a part in again

When a part changes in the CAD, its row says **changed in the CAD**. Press the round arrow on its row, **Bring in
again** on the right of the window, or the same entry in the menu of its row in the **Work plan**.

The part comes in as it is now, and every operation on it is moved onto the new copy and computed again: faces and
edges keep their names in the CAD, so a contour stays on its edges and a drilling on its holes even when the part
grew. It is one step: **Undo** brings back the old copy and the operations as they were.

An operation whose face, edge or hole is gone from the part stays on the old copy, its row says what is gone and its
program is not written. Open it by a double click, select what is missing and press Enter, or remove it.

A sheet from a sketch is drawn anew after it comes in: its operations say they lie on an old copy. Choose **Take the
contour again** or **Take the holes again** in the menu of each.

## Seeing what changed before bringing it in again

Select the part and press **Compare with the CAD** on the bar, or choose it in the menu of the row of the part. The part
as it is now appears beside its copy, to the right of everything on the table, lying the same way as the copy. Faces the
part lost are tinted red on the copy; faces it gained are tinted green on the part as it is now; faces that moved are
amber on both. The part shown beside is only to look at: a click passes through it. The bar says how many faces are new,
gone and moved, the volume and the size along X, Y and Z before and after, and how many operations will be carried over
and how many must be picked again. Press Enter to bring the part in again, Esc to leave all as it was.

## Laying a part where you want it

Each part brought in is laid on the table on its own. To move or turn one, select it and press **Lay part** on the bar
(or press it and click the part), or double-click its row in the Work plan; the menu of the row has **Lay part** too.
This works before the first setup as well. Two arrows and three rings stand in the
middle of the part, the arrows always along the X and Y of the table. The fields show where the part stands now: X and
Y of its middle, and its turn. Type where it should stand - 90 in the turn turns it to 90 degrees, however it was
turned - or drag an arrow to move it along X or Y, or the ring to turn it about its upright line. To lay the part on
another side - a cylinder on its side in a vice, say - type 90 in the turn about X or Y or drag its ring: the part
tips over and stays on the table at the height it lay. The turns about X and Y show how far the part lies tipped from
the way it stands in the CAD: 0 and 0 bring it back upright. To lay the part on one of its faces, click that flat face
while the part is selected: the part turns onto it, and the turns about X and Y are filled in. Click another face to lay
it on that one instead. For a face you cannot see, turn the view first. The part and its outline follow the handles at
once, before Enter. Press Enter to lay it there;
the tool stays on the part, its fields showing where it now stands. Enter with nothing changed leaves the part as it
is and adds no step to undo. Esc leaves it where it was. The operations of the part go with it.

- **"Missed: click a part on the table".** The click landed on nothing, or on a stock or a clamp: click the part
  itself.
- **"The part is moved or turned by what is no number".** A field holds a name or a formula that gives no number:
  type a number.
- **"The face is not flat. Select a flat face of a part."** A round face does not lie flat on the table: click a flat
  one, or type the turns.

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
- **"... of ... things this operation was picked on are gone from the part".** The face, the edge or the hole the
  operation was made on is no longer in the part. Open the operation, select what is missing and press Enter, or remove
  it.
- **"The part has not changed in the CAD since it was brought in".** There is nothing to bring in again.
- **"A sheet follows its sketch".** A sheet from a sketch has no faces to compare: bring it in again from its row.
