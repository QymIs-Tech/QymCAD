# Templates of operations

A template keeps operations of the plan with their cutters and their values, without the part they were made on: a
roughing pocket, its finish and the chamfer of its rim; the drilling and the tapping of the M8 holes. Lay it on the
next part and the same operations are made there in one step.

![The tool Apply template in hand: the template chosen in the bar, its contour laid round the top face of the part selected.](img/machining-template.png)

## How to keep operations as a template

1. In the **Work plan**, select the operations and the manual steps to keep (Ctrl or Shift for several), or a setup
   for all its rows.
2. Right-click and choose **Save as template**.

The template is written into your library **My templates** (the folder `cam/templates`), named by its first
operation. Each step remembers how it finds its geometry on another part:

- **drilling, boring and thread milling** of holes of one diameter find every hole of that diameter;
- **flat areas** found on the whole part find them again;
- **every other operation** takes the curves you select when the template is laid.

## How to lay a template on a part

1. Make the setup of the part and make it active.
2. Select the curves for the operations that take curves (a face, its edges or curves of a sketch), if the template
   has such operations.
3. Press **Apply template** on the bar, or choose it in the menu of the setup.
4. Choose the template on the command bar. The path of every step is drawn at once.
5. Press Enter. All rows are added as one step; **Undo** takes them back. Esc changes nothing.

## When it did not work

- **"Choose a template on the command bar"**: no template is chosen yet. Choose one in the group **Template**.
- **"Steps left out, nothing found for them"**: the part has no holes of that diameter, no flat areas, or no curves
  were selected. The other steps are laid; select the curves and lay the template again for the steps left out.
- **"No step of the template found its geometry"**: select the curves of the part before pressing Enter.
- **"A template holds one operation at least"**: select operations, not only manual steps, before **Save as
  template**.
- **The template is not in the list**: check that its file lies in the folder `cam/templates` of the program and
  reads; a file that does not read is said when the program starts.
