# Libraries of cutters, holders and materials

The window **Libraries** holds the cutters, the holders, the materials, the templates, the machines and the controllers
you choose from in the work. The built-in records are read only; your own copies are edited as you like. Open it with
**Open libraries** on the bar of the Machining. The command you have open stays open.

The tabs at the top choose what is shown: **Cutters**, **Holders**, **Materials**, **Templates**, **Machines**,
**Controllers**. On the tabs of records one bar of buttons stands over the table: **New library**, **Import…**,
**Export…**, **Take for the operation**, **Make my own copy**, **Delete**, **Write**, **Undo all edits**, **Delete
library**. A button that cannot be pressed now is grey; hold the pointer over it to read why. Click the head of a column
of the table to order the records by it, click it again to order them the other way.

## How to make your own cutter

![The window "Libraries" on its cutters: the libraries on the left, the table in the middle, the card of an own copy on the right, the tools of the project under it.](img/machining-libraries.png)

1. Open the tab **Cutters**. The libraries stand on the left, the cutters in the middle, the card of the chosen one on
   the right. **All libraries** at the top of the list shows the records of every library together.
2. Find one like yours: type its kind, its diameter, its maker or its article into the search.
3. Press **Make my own copy**. The copy goes into your library and opens for editing.
4. Type its name, its diameter, its flutes, its flute length, where the chips go. Under **Shank and length** and
   **Where it is bought** stands the rest: how far it stands out of the collet, the maker, the article, the link. Leave
   a size empty where the maker does not give it.
5. Press **Write**.

The cutter is at once in the list **Tool** on the bar of every operation that can cut with it.

At the top of the card the cutter is drawn in its holder: the flutes lit, the shank plain, the holder darker. The
drawing changes as the sizes are typed, and it is the tool the simulation shows and the check of the program meets.
With no stick-out told, only the flutes are drawn; with a stick-out and no holder, the cutter and its shank.

A **Face mill** is given its **Inserts**, its **Lead angle** and its **Deepest cut**. A facing takes any; a contour, a slot,
a pocket and flat areas only one whose lead angle is 90°.
A cut with it steps down no deeper than its inserts.

Under **Own feeds and speeds** a cutter keeps rates of its own, taken before those of the material of the stock. Press
**Add a preset**, choose in **For stock** the family of materials it is for, or **Any**, and type its **Speed** (how it
is given in **Speed given by**), the chip of a tooth (**Thinnest, mm** and **Thickest, mm**) and the **Plunge, share of
the feed**. An operation with this cutter takes the preset of the family of the material of its setup, else the one
for **Any**, else the numbers of the material; the one for **Any** serves a setup with no material too. A note says
when the rates come from the cutter's own preset. **Remove the preset** takes one away. Two presets for one stock are
refused: choose another stock for one of them.

## How to make, rename and delete a library

- **New library** makes an empty library of your own and chooses it. Type its name into **Library name** under the
  list and press Enter.
- **Delete library** deletes the library of your own chosen on the left, after a question. A built-in library cannot be
  deleted.

## How to bring a library in and give it to someone

- **Import…** asks for a library file (`.ron`) and puts it among your libraries. A file whose library you already have
  is refused: delete or rename yours first.
- **Export…** writes the file of the library chosen on the left into a folder you choose. Write your changes first:
  until then the button is grey.
- A library file put into your folder of libraries, edited or taken out of it with another program shows in the window
  at once, with no restart. The angles of a cutter in the file are in degrees.

## How to take a cutter for an operation

Open the window without closing the command of the operation, choose the cutter and press **Take for the operation**.
The cutter is chosen on the bar of the command. Write a cutter of your own you changed first: until then the button is
grey.

## How to replace a cutter in the whole project

Under the card of a cutter, in the list **Tools of the project**, stand the tools of this document. Press the button of
a tool: the cutter shown takes its place in every operation it cuts in, under the same number. Write a changed
cutter first. **Undo** brings the old one back. Where a tool cuts is said by the row **Cuts in** of its card in the panel **Tools**.

## Materials

On the tab **Materials** a record says how fast to cut and how thick a chip to take with each kind of cutter. The feeds
and the speed the operations offer are worked out from these numbers. Search by a name or a grade: **6061**, **MDF**.
A copy of a material is edited as a copy of a cutter is:

- **Speed** - a cutting speed, a share of the highest speed of the machine, or plain turns per minute;
- **Plunge, share of the feed** - how much slower the cutter goes down;
- **Class of cutter** and **Made of** - the cutter these numbers are for;
- **Diameter**, **Thinnest, mm** and **Thickest, mm** - the chip a tooth takes with a cutter of this diameter. A
  desktop machine is offered a chip nearer the thin one, a rigid machine the thickest;
- **Source of the numbers** - the catalogue or the page they come from.

**Add a diameter** adds a row of the chip at twice the diameter, **Remove this diameter** removes the row. **Add a
class of cutter** copies the last class for the next cutter the material has no numbers for; **Remove this class**
removes the class with all its numbers. The rows stand by rising diameter. Scroll a long card with the mouse wheel.

## Holders

On the tab **Holders** a record is the holder a cutter stands out of: its **Steps** from the nut up, each with its
**Height**, its **Diameter at the bottom** and its **Diameter at the top**. The built-in ones are the usual sizes of
the nuts of ER collets and of a BT30 chuck; measure your own holder and make your own copy of the nearest one. Type
the number of **Steps** to add or remove steps: a step added copies the top one.

To put a cutter in a holder, show the card of your own cutter on the tab **Cutters**: under it the list
**Holders of the libraries** holds every holder. Press the round button of one, then **Write**. The filled button
marks the holder the cutter stands in.

## Templates

On the tab **Templates** a record is a template of operations: what operations it makes, with which cutter, and on what
each of them finds its geometry. The name of a template of your own is changed: type it and press **Write**. The steps
are only read on the card; to change them, lay the template, edit the operations in the plan and keep them as a new
template. With the command **Apply template** open, the button **Take for the operation** chooses the template shown on
the command bar.

## When it did not work

- **The fields of the card cannot be edited.** The record is built in. Press **Make my own copy**.
- **The button "Take for the operation" is grey.** No command is open, the open one does not cut with such a cutter, or
  the changes of the card are not written. Open an operation, press **Write**.
- **The operation offers no feeds.** The material has no numbers for such a cutter, or the speeds of the machine are not
  known: the program says what is missing. Choose the material in the setup and the machine in **Choose machine**, or
  type the numbers.
- **Import refused the file.** You have a library with the same id already, or the file is not a library of this tab.
  The message names the file. Delete or rename your library, or open the tab the file belongs to.
- **An edit is gone after leaving the program.** It was not written. Press **Write**: until then the window says there
  are changes not written.
