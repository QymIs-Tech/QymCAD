# Pattern of operations

A pattern cuts the operations you select again at copies: several parts on one sheet, the same pocket round a flange.
The copies are cut one after another with the same cutter; the program, the time and the simulation hold all of them.

![The tool Pattern in hand: three copies of the contour in a row, 45 mm apart along X, drawn before Enter.](img/machining-pattern.png)

## How to lay copies

1. In the **Work plan**, select the operations (Ctrl or Shift for several).
2. Press **Pattern** on the bar, or choose it in the menu of a row.
3. Choose on the command bar how the copies stand (see below) and type their values.
4. The path of every copy is drawn at once. Press Enter; **Undo** takes it back. Esc changes nothing.

The row of an operation cut at copies says how many: "Contour 1 (x3)".

## How the copies stand

- **In a row**: the **Count** and the **Step X** and **Step Y** from one copy to the next.
- **In a grid**: the same for a row, and the **Rows** with the **Row step X** and **Row step Y**.
- **Round a centre**: the **Count**, the **Angle** they spread over (360 for a whole turn) and the **Centre X** and
  **Centre Y**, measured from the zero of the setup. The centre may be clicked instead: the rim of a hole gives its
  centre, a straight edge its nearer end, a face the point under the pointer; the fields fill themselves.
- **At points of a sketch**: click points or circles of a sketch, or its row in the plan for all of them. The path stays
  where it is and stands for the first point; the others are moved as their points stand from the first.

## In what order they are cut

- **Each operation**: an operation is cut at all its copies, then the next one. The cutter is changed the least.
- **Whole parts**: all the operations at the first copy, then all at the second. Every part is finished before the next
  is begun; the cutters are changed at every copy. Select all the operations of the part at once: the order holds for
  operations at the same copies that stand one after another in the plan with no manual step between them. An operation
  that cuts **Only what is left** is cut at all the copies at once: whole parts are cut before it and after it.

By whole parts every operation of every copy is a file of its own - "Contour 1, copy 2"; run them by their numbers.

## To change it or take it off

When the points move in the CAD, the row of the operation says so: select it, press **Pattern** and Enter.

To cut the operations once again, select them, press **Pattern** and choose **Once**. **Pattern**
taken on operations that already have copies shows those copies, ready to be changed. Changing an operation itself
(double click) keeps its copies.

## When it did not work

- **"Copies at points stand in the axes of one setup"**: operations of two setups are selected. Lay each setup by
  itself.
- **"A contour with passes to the edge of the stock is cut once ..."**: those passes clear the stock where the other
  copies stand. Set **Side passes** of the contour to **One**, or clear the stock with an operation of its own.
- **"Copies of an operation: from 2 to ..."**: the count is 1, or a step and an angle are zero. Type a step or an
  angle of some size.
- **A copy goes past the table or the travels**: the program is refused, as for any path. Make the steps smaller or
  the count fewer.
- **The copies cut the clamps**: the simulation marks it. Move the clamps or change the steps.
