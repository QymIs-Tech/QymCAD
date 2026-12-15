# Manual steps

A manual step is words for the machinist among the operations of a setup: turn the clamp, check the cutter, blow out the
chips. The machine does not run it; the program of an operation says it.

## Adding a step

![A manual step between two contours of the Work plan, reopened: its words in the field What to do, its setup on the bar.](img/machining-manual-step.png)

1. Make a setup (**Set up**).
2. Press **Manual step** on the bar and type **What to do**, one line of up to 200 characters.
3. With more than one setup, choose the **Setup** on the bar. The last one made is chosen first.
4. Press Enter. The step stands last in the **Work plan**, and the field is empty for the next one. Press Esc
   twice to leave the field and put the tool down.
5. Drag its row above or below an operation of the same setup to put it in its place.

Each is one step: **Undo** takes it back. Double-click the row to change the words or the setup; the cross of the row
takes the step out.

## Where the words are written

The program of the next operation of the setup says them at its beginning: **Before this: turn the clamp**. A step after
the last operation is said at the end of the program of that operation: **After this: ...**. A step has no file and no
number of its own: the operations and their files keep their numbers.

Most controllers read Latin letters alone, so the words in Russian, Ukrainian or Kazakh are written in Latin letters in
the program. A long step is broken into several lines where the controller limits the length of a line.

## When it did not work

- **"Set up a part first: a manual step stands in a setup."** Make a setup with **Set up**, then press **Manual step**
  again.
- **"The words of a manual step are too long".** Shorten them to 200 characters, or make two steps.
- **"Nothing to change: the plan already holds it so".** The step is open as it stands: change its words or its setup,
  or press Esc.
- **"The setup chosen for the manual step is gone".** It was removed while the tool was in hand: choose another
  **Setup** on the bar.
- **The words are in another program.** The step is said by the operations of its own setup: double-click its row and
  look at **Setup** on the bar.
- **The row does not move.** It was let go on a row of another setup. Drag it within its own setup, or double-click it
  and choose the other setup on the bar.
- **The words are not in the program.** Write the program again: a file written before the step was added does not
  change. Words of a setup with no operation are written nowhere: add an operation first.
