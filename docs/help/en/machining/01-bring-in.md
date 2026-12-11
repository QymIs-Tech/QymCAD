# Bringing a part in

The Machining works on its own copy of a part: what you bring in stays as it was brought in, even when the part
changes in the CAD, until you bring it in again.

## Bringing a part in

1. Turn the Machining on (**Settings -> Add-ons**) and press **Machining** on the path bar at the top.
2. Select the bodies of the parts to machine, in the view or in the tree.
3. Press **Bring part in** on the bar.

What was selected comes in at once, as one step: **Undo** takes it all out again. With nothing selected, the command
waits: click a body of a part in the view, and that one comes in; click the next one to bring it in too. Esc leaves.

The parts brought in are listed in the **Work plan** panel. They are saved with the project, so the machining opens
with them on another computer.

## When it did not work

- **"This body is already in the machining".** A body comes in once. To take a newer copy, bring it in again from
  its row in the **Work plan**.
- **"Select a body of a part".** What was clicked is no body of a part: a sketch, a datum or empty space.
- **"The body of the part is not built yet".** The part is still being rebuilt, or its rebuild failed: wait for it,
  or mend the part in the CAD, then bring it in.
- **"The part has no exact shape".** A body read from a mesh file (STL, OBJ) has no exact shape to machine.
