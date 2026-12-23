# Machines and controllers

A controller describes how your machine reads G-code: its words, the format of its numbers, the beginning and the end of
a program. A machine is the travel of its axes, its table, the speeds of its spindle and the controller that drives it.
Both are text files. In the window **Libraries**, on the tabs **Machines** and **Controllers**, you read them, make
your own copy and edit it, and see at once what the program becomes.

## How to make your own controller

![The tab "Controllers" of the window "Libraries": the list on the left, the fields of an own copy of a controller in the middle, the program of a contour written by it on the right.](img/machining-kits.png)

1. Add at least one operation to the **Work plan**: it shows what every edit changes.
2. Press **Open libraries** on the bar of the Machining and choose the tab **Controllers**.
3. Choose on the left the controller most like yours.
4. Press **Make my own copy**. The copy appears in the list and its fields can be edited. The built-in file does not
   change.
5. Change the fields: its **Name**, the **Extension of the file**, the **Line numbers**, the decimals of the numbers,
   how **Arcs** are written, the **First move after a tool change**, the words of the coolant, the **Comments**. The
   program of the operation stands on the right at once as the controller now writes it. Choose another operation on the
   left, in the list **Operation of the sample**. The word of a coolant left empty means the controller has none; the
   longest line left empty means no limit.
6. Press **Write**.
7. Press **Choose machine** on the bar, choose your controller and press Enter.

Tick **Text of the file** over the fields to see and edit the whole file: the beginning and the end of a program, the
tool change, the drilling cycles, the work offsets. The comments of the file stay whichever way it is edited.

### The drilling cycles of a controller

In the section `cycles` of the file, `native` lists the cycles the controller drills by itself. Each line names the kind
and the word: `(kind: Peck, code: "G83")`. A controller that calls its cycles with values in brackets has the line
`written: Calls`, and the whole call stands in `code`:

    (kind: Drill, code: "MCALL CYCLE81({cycle.back},{cycle.retract},0,{cycle.bottom})"),

The program puts the numbers in place of the braces: `{cycle.back}` - the level of the return, `{cycle.retract}` - the
level the feed begins at, `{cycle.bottom}` - the bottom, `{cycle.first}` - the bottom of the first peck,
`{cycle.dwell}` - the pause, `{cycle.pitch}` - the pitch of a tap in millimetres, `{cycle.feed}` and `{cycle.speed}` -
the feed and the speed. The line `otherwise` says what becomes of a cycle that is not on the list:
`Expand` writes it as separate moves, `Refuse` refuses the program. A tap that is not on the list is always refused.

## How to make your own machine

![The tab "Machines" of the window "Libraries": an own copy of a router, the fields of its card in the middle, the program of a contour on the right.](img/machining-machine-card.png)

1. On the tab **Machines** choose the machine most like yours and press **Make my own copy**.
2. Type its numbers into the fields of the card: **How far the axes travel**, the **Table**, the slowest and the fastest
   speed of the **Spindle**, the **Spindle nose over the holder** (the diameter and the height of the body of the
   spindle over the nut of the collet), the rapids and the fastest feeds, the **Frame** and the **Tool change** with the
   **Time of one change** - the setup sheet counts the changes of the cutter by it - and
   **Where the numbers come from**. A field left empty is a number not known. The numbers of one group are known
   together: a number typed into a group not known goes into each of its fields, then type the others; a field of it
   emptied makes the whole group not known.
3. Press **Write**, then **Choose machine**, choose yours and press Enter. After that a program that does not fit the
   travels of the machine is not written, and the message says why.

A field of a size, a speed or a rate takes only a number above zero. A number the machine cannot have with the others -
the slowest speed above the fastest - is refused in words, and the card keeps what it held. What the card has no field
for is changed in the text, shown by the tick **Text of the file** over the fields: the line `controller`, the id of the
controller as the line `id` of its file says it, and a nose of the spindle of several steps or a cone. A spindle
turned by a dial of steps shows its steps on the card and is changed in the text too.

The nose of the spindle over the holder is checked against the part and the clamps, and the simulation draws the
cutter with its holder and the nose whole. A nose that is one cylinder is typed into the card; a nose of steps is given
in the text - steps from the face of the spindle up, in millimetres:

    spindle_nose: Steps(steps: [(height_mm: 40.0, bottom_mm: 80.0, top_mm: 80.0)]),

Without this line the nose is not known and not checked, and nothing is drawn over the holder in the simulation.

The typical machines ("Desktop router 3018 (typical)", "Hobby router (typical)", "Workshop router (typical)",
"Bench-top mill (typical)", "Machining centre (typical)") carry a nose of one cylinder typical of their kind: check it
against your spindle on the card of your copy of the machine. The machines of makers and those of any size tell no
nose: type it into the card of your copy of the machine.

## What the buttons do

- **Write** puts the text into the file of your folder. Until then the list says **not written** beside the file.
- **Undo all edits** puts back the text as the file holds it. Ctrl+Z takes back a single edit.
- **Delete** removes the file from your folder; the program asks first: Enter for yes, Esc for no. It cannot be brought
  back.

You may close the window and open it again: edits not written stay. They do not stay once you leave the program, so
press **Write**.

## A project does not change by itself

A project with a machine chosen keeps its own copy of the machine and the controller, so an old project is written as it
was before. To take the changes, open **Choose machine** and press Enter. A project with only a controller chosen takes
them at once.

## When it did not work

- **"The controller file cannot be read, line 12, column 5: ..."** The line is marked in the text. The message says
  which word is not there and which may be, or what is missing. While the text cannot be read it is not written, and the
  program before the last edits stays on the right.
- **"This file is known by the id ..."** The line `id` was changed in the text. Put it back; for another id, make a
  copy.
- **The file is not on the bar of "Choose machine".** Its id is not made of small Latin letters, digits and dashes. Make
  a copy: its id fits.
- **A file you put into the folder yourself is not in the list.** It could not be read: the program named it and said
  why. Correct it in a text editor and save it: the list takes it at once.
