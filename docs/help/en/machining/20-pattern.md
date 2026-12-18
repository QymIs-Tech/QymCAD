# Pattern of operations

A pattern cuts the operations you select again at copies: several parts on one sheet, the same pocket round a flange.
The copies are cut one after another with the same cutter; the program, the time and the simulation hold all of them.

![The tool Pattern in hand: three copies of the contour in a row, 45 mm apart along X, drawn before Enter.](img/machining-pattern.png)

## How to lay copies

1. In the **Work plan**, select the operations (Ctrl or Shift for several).
2. Press **Pattern** on the bar, or choose it in the menu of a row.
3. Choose on the command bar how the copies stand (see below) and type their values.
4. The path of every copy is drawn at once. Press Enter; **Undo** takes it back. Esc changes nothing.

## How the copies stand

- **In a row**: the **Count** and the **Step X** and **Step Y** from one copy to the next.
- **In a grid**: the same for a row, and the **Rows** with the **Row step X** and **Row step Y**.
- **Round a centre**: the **Count**, the **Angle** they spread over (360 for a whole turn) and the **Centre X** and
  **Centre Y**, measured from the zero of the setup.

To cut the operations once again, select them, press **Pattern** and choose **Once**. Changing an operation itself
(double click) keeps its copies.

## When it did not work

- **"Copies of an operation: from 2 to ..."**: the count is 1, or a step and an angle are zero. Type a step or an
  angle of some size.
- **A copy goes past the table or the travels**: the program is refused, as for any path. Make the steps smaller or
  the count fewer.
- **The copies cut the clamps**: the simulation marks it. Move the clamps or change the steps.
