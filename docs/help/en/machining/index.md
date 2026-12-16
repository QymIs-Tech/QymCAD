# Machining: an overview

The Machining is the workbench of the work of a part on a machine tool.

## Turning it on

The Machining is an add-on and is off until you turn it on: open **Settings**, the page **Add-ons**, and tick
**Machining**. Its page appears under **Add-ons** at once, with no restart; untick it to turn it off. What you set on
its page is kept for the next time you turn it on.

## Where to start

The buttons of the bar stand in the order of the work: **Bring part in**, **Set up**, the operations, **Simulate**,
**Write programs**. While there is no operation, the **Work plan** panel leads through the same steps: it says what is
done and gives the buttons of the next step. A button pressed too early is pale: rest the pointer on it or press it to
read what is missing. The tick **Names of the groups on the bar** in the settings of the panels shows the names of the
groups of the buttons.

## The Work plan panel

The **Work plan** panel lists the setups and their operations in the order they are cut. It stands in the window
while you work in the Machining. On the page of the Machining, tick the panel to show it and untick it to hide it;
shown, it can be moved in the window like any other. Drag the row of an operation above or below another of its
setup to change the order they are cut in; **Undo** takes it back. An operation is not carried into another setup.
Words for the machinist stand among the operations as **Manual steps** and are dragged alike.

## The Tools panel

The **Tools** panel lists the tools of the document by their numbers: **T1 Flat end mill 6 mm, 2 flutes**. An
operation puts in the tool it cuts with; choose it on the bar of the next operation to cut with it again. Unfold the
card under the list to read the cutter of a tool, what it is made of and where it came from. Type the **T number** on
the card to number the tool as its place in the changer of your machine: every operation that cuts with it follows.

- The cross of a row takes the tool out. A tool an operation cuts with stays: choose another tool for that operation
  first.
- A tool copied from a library bears a button on its row: press it to copy its cutter again as the library holds it
  now, for every operation that cuts with it. Your own libraries of cutters are read from the folder **cam/tools** of
  your program folder when the program starts.

## When it did not work

- **The tick does not stay.** The settings file could not be written: the message line says where and why.
- **"An operation cuts with this tool".** Choose another tool on the bar of that operation, then take the tool out.
- **"Another cutter of the table is T1...".** One number is one cutter: type a free number.
- **"The library this tool came from, or its cutter, is no longer on the shelf".** Put the file of the library back
  in the folder **cam/tools** and start the program again.
