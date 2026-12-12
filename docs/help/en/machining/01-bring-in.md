# Bringing a part in

The Machining works on its own copy of a part: what you bring in stays as it was brought in, even when the part
changes in the CAD, until you bring it in again.

## Bringing a part in

1. Turn the Machining on (**Settings -> Add-ons**) and press **Machining** on the path bar at the top.
2. Select the bodies of the parts to machine, in the view or in the tree.
3. Press **Bring part in** on the bar.

What was selected comes in at once, as one step: **Undo** takes it all out again. With nothing selected, the command
waits: click a body of a part in the view, and that one comes in; click the next one to bring it in too. Esc leaves.

## Finding a part by its name

![The Machining with nothing brought in yet, "Bring part in" in hand: "2" typed in the Part name field leaves Part 2 alone under it.](img/machining-bring-in.png)

A small part of a large assembly is hard to find by eye. While the command waits, start typing the name of the part in
the **Part name** field: only the names of the parts not brought in yet that hold what you typed stay under the field,
capitals or not. Press the name you want, or type it whole as the list writes it, and press Enter: the part comes in.
When several parts have that name, all of them come in.

The parts brought in are listed in the **Work plan** panel. They are saved with the project, so the machining opens
with them on another computer.

## When it did not work

- **"This body is already in the machining".** A body comes in once. To take a newer copy, bring it in again from
  its row in the **Work plan**.
- **Nothing under the field.** No part has a name holding what you typed, or every part of that name is already
  brought in (it is in the **Work plan**): check the spelling or type fewer letters.
- **"Select a body of a part".** What was clicked is no body of a part: a sketch, a datum or empty space.
- **"The body of the part is not built yet".** The part is still being rebuilt, or its rebuild failed: wait for it,
  or mend the part in the CAD, then bring it in.
- **"The part has no exact shape".** A body read from a mesh file (STL, OBJ) has no exact shape to machine.
