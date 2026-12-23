# Machining: an overview

The Machining is the workbench of the work of a part on a machine tool.

## Turning it on

The Machining is an add-on and is off until you turn it on: open **Settings**, the page **Add-ons**, and tick
**Machining**. Its page appears under **Add-ons** at once, with no restart; untick it to turn it off. What you set on
its page is kept for the next time you turn it on.

## Where to start

The buttons of the bar stand in the order of the work: **Choose machine**, **Bring part in**, **Set up**, the
operations, **Simulate**, **Write programs**. While there is no operation, the **Work plan** panel leads through the
same steps: it says what is done and gives the buttons of the next step. A button pressed too early is pale: rest the
pointer on it or press it to read what is missing. The tick **Names of the groups on the bar** in the settings of the
panels shows the names of the groups of the buttons.

## The Work plan panel

The **Work plan** panel lists the setups and their operations in the order they are cut. It stands in the window
while you work in the Machining. On the page of the Machining, tick the panel to show it and untick it to hide it;
shown, it can be moved in the window like any other.

![The Work plan: a setup with two contours and a manual step, the cutter, the time and the state in the rows; the menu of a row is open.](img/machining-plan.png)

The row of an operation shows its cutter, its time and its state: the path is ready, ready with a warning, is being
computed, could not be made, or the operation is suppressed. Rest the pointer on the mark to read more. Words for the
machinist stand among the operations as **Manual steps**.

The rows stand in two folders, as in the tree of the model: **Parts** - the parts brought in, each over its sketches;
**Setups** - the setups, each over its operations.

Untick a part to hide its copy in the view; a setup to hide its stock, its zero and its paths; an operation to hide its
path; tick it again to show it. Each tick hides only its own: a setup unticked leaves its parts in the view. The tick
of a folder ticks or unticks every row in it. The tick changes only the
view: the operations and the programs stay as they are, and the file does not keep it.

- **The order.** Drag a row above or below another. To put it in another setup, let it go among the rows of that setup
  or on the row of the setup itself. Setups are put in order the same way: drag the row of a setup above or below
  another, and its operations go with it. A setup cannot stand before the one whose rest it takes.
- **Several rows at once.** Click them holding Ctrl or Shift: they are moved, suppressed and deleted together.

Right-click a row for its menu:

- **Edit** opens the operation again, as a double click does;
- **Rename** (F2) changes the name in the row itself;
- **Duplicate** (Ctrl+D) puts a copy after it;
- **Move to another setup** moves what is selected;
- **Suppress** keeps the operation in the plan but does not cut, simulate or write it; **Enable (clear the
  suppression)** puts it back to work;
- **Simulate from here** opens the simulation at the start of this operation;
- **Write the program** writes its file;
- **Save as template** keeps the rows selected as a template to lay on another part
  ([Templates of operations](machining/19-templates));
- **Pattern** cuts the operations selected again at copies ([Pattern of operations](machining/20-pattern));
- **Delete** (the Delete key) takes the row out.

**Undo** takes back each of these. The menu of a setup also has **Make active**, **Suppress all** and **Simulate**.

## A part of a free shape

A part of a free shape is cut in three goes: roughed, finished, cleaned along its corners.

- [Rough 3D](machining/21-rough-3d) - layer by layer down to the shape of the part, with stock left on it.
- [Waterline](machining/22-waterline) - the steep walls finished.
- [Parallel](machining/23-parallel) - the gentle places finished, the rows laid by the height of the ridge.
- [Project: engraving on a surface](machining/24-project) - a drawing or a text cut into a curved surface.
- [Pencil](machining/25-pencil) - the inner corners a large cutter did not reach.

## The Tools panel

The **Tools** panel lists the tools of the document by their numbers, one row a tool: **T1 Flat end mill 6 mm, 2
flutes**. An operation puts in the tool it cuts with; choose it on the bar of the next operation to cut with it again.
Click the row to unfold the card of the tool: its cutter, what it is made of, where it came from and which operations
cut with it. Type the **T number** on the card to number the tool as its place in the changer of your machine: every
operation that cuts with it follows.

- **Take out of the table** on the card takes the tool out. A tool an operation cuts with stays: choose another tool
  for that operation first.
- A tool copied from a library has **Update from the library** on its card: press it to copy its cutter again as the
  library holds it now, for every operation that cuts with it. Your own cutters are made in the window **Libraries**
  (**Open libraries** on the bar).

## When it did not work

- **The tick does not stay.** The settings file could not be written: the message line says where and why.
- **"An operation cuts with this tool".** Choose another tool on the bar of that operation, then take the tool out.
- **"Another cutter of the table is T1...".** One number is one cutter: type a free number.
- **"The library this tool came from, or its cutter, is no longer on the shelf".** Put the file of the library back
  in the folder **cam/tools** and start the program again.
