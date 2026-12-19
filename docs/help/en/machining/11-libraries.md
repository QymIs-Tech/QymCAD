# Libraries of cutters, holders and materials

The window **Libraries** holds the cutters, the holders, the materials, the machines and the controllers you choose
from in the work. The built-in records are read only; your own copies are edited as you like. Open it with **Open
libraries** on the bar of the Machining. The command you have open stays open.

## How to make your own cutter

![The window "Libraries" on its cutters: the libraries on the left, the table in the middle, the card of an own copy on the right, the tools of the project under it.](img/machining-libraries.png)

1. Open the tab **Cutters**. The libraries stand on the left, the cutters in the middle, the card of the chosen one on
   the right.
2. Find one like yours: type its kind, its diameter, its maker or its article into the search.
3. Press **Make my own copy**. The copy goes into your library and opens for editing.
4. Type its name, its diameter, its flutes, its flute length, where the chips go. Under **Shank and length** and
   **Where it is bought** stands the rest: how far it stands out of the collet, the maker, the article, the link.
5. Press **Write**.

The cutter is at once in the list **Tool** on the bar of every operation that can cut with it.

## How to take a cutter for an operation

Open the window without closing the command of the operation, choose the cutter and press **Take for the operation**.
The cutter is chosen on the bar of the command. Write a cutter of your own you changed first: until then there is no
button.

## How to replace a cutter in the whole project

Under the card of a cutter, in the list **Tools of the project**, stand the tools of this document. Press the button of
a tool: the cutter shown takes its place in every operation it cuts in, under the same number. Write a changed
cutter first. **Undo** brings the old
one back. Where a tool cuts is said by the row **Cuts in** of its card in the panel **Tools**.

## Materials

On the tab **Materials** a record says how fast to cut and how thick a chip to take with each kind of cutter. The feeds
and the speed the operations offer are worked out from these numbers. Search by a name or a grade: **6061**, **MDF**.
A copy of a material is edited as a copy of a cutter is:

- **Speed** - a cutting speed, a share of the highest speed of the machine, or plain turns per minute;
- **Plunge, share of the feed** - how much slower the cutter goes down;
- **Chip at ...** - the thinnest and the thickest chip a tooth takes with a cutter of this diameter. A desktop machine
  is offered a chip nearer the thin one, a rigid machine the thickest;
- **Source of the numbers** - the catalogue or the page they come from.

## Holders

On the tab **Holders** a record is the holder a cutter stands out of: its **Steps** from the nut up, each with its
**Height**, its **Diameter at the bottom** and its **Diameter at the top**. The built-in ones are the usual sizes of
the nuts of ER collets and of a BT30 chuck; measure your own holder and make your own copy of the nearest one. Type
the number of **Steps** to add or remove steps: a step added copies the top one.

To put a cutter in a holder, show the card of your own cutter on the tab **Cutters**: under it the list
**Holders of the libraries** holds every holder. Press the round button of one, then **Write**. The filled button
marks the holder the cutter stands in.

## When it did not work

- **The fields of the card cannot be edited.** The record is built in. Press **Make my own copy**.
- **There is no button "Take for the operation".** No command is open, the open one does not cut with such a cutter, or
  the changes of the card are not written. Open an operation, press **Write**.
- **The operation offers no feeds.** The material has no numbers for such a cutter, or the speeds of the machine are not
  known: the program says what is missing. Choose the material in the setup and the machine in **Choose machine**, or
  type the numbers.
- **An edit is gone after leaving the program.** It was not written. Press **Write**: until then the window says there
  are changes not written.
