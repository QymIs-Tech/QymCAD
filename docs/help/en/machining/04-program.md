# Writing the programs

Each operation is written as a program of G-code into a file of its own, for the controller of the project. The window
**Programs** lists the programs of the project, says how each file stands in the folder of the programs, shows the text
of a file and writes them.

## Opening the window

![The contour of the block made: its row Contour 1 in the Work plan with its cutter and its time, its path standing round the top of the block.](img/machining-program.png)

- Press **Write programs** on the bar: the window opens on the program of the active setup.
- Or right-click the row of a setup or an operation in the **Work plan** and choose **Write the program**: the window
  opens on its program or its file.

On the left stand the programs, setup by setup, with their files under them: `01_Contour 1`, `02_Pocket 2`, numbered in
the order they are cut, with the extension of the controller. Suppressed operations are not written. A long program is
made in the background: the window says **The programs are being made...** until it is ready.

## The folder of the programs

1. Save the project: the folder is kept beside the project file, so the project opens with it on another computer.
2. Press **Choose folder** and choose the folder, for example `NC` next to the project. When no folder is chosen yet,
   the first **Write** asks for it.
3. **Open folder** shows it in the file manager.

## What each file says

| State | What it means |
| --- | --- |
| **Written** | The file in the folder holds what would be written now. |
| **Out of date** | The file differs: the operation, its cutter, the setup or the controller changed after it was written. Press **Write**. |
| **Changed outside the program** | The file was edited by hand, or another program wrote a file of its name. It is written over only after a question. |
| **Not written yet** | There is no file of its name in the folder. |
| **Cannot be written** | The file would not be written: click it to read why. |

Click a file: its text stands on the right with the count of its lines.

## Writing

- **Write**, beside a program chosen on the left, writes its files that are out of date or not written yet.
- **Write all** does it for every program.
- A program is written whole or not at all: one file refused writes no file of it, and the message line names the
  operation and says why. The other files of the folder are not touched.
- A program whose path strikes a clamp or a part (a mark on the row of the operation in the **Work plan**) is not
  written: the message line names the operations and says what strikes. Mend the path or move the clamp. To write it
  anyway, press **Write with clashes** beside the program.
- When a file to write was changed outside the program, a question names it. **Yes** writes over it; **Keep them, write
  the rest** leaves it as it is and writes the other files; **No** writes nothing.
- The program keeps a list of the files it wrote in the folder, the hidden file `.qymcad-written`. When the list
  cannot be saved, the message line says so, and the next write asks about those files: make the folder writable.

## A program of some operations

A setup is written whole until a program is made of it.

1. Select the setup on the left and press **Add program**.
2. Untick **The whole setup**, then tick the operations to write.
3. Type its **Name** and its **Number**: the first file gets this number (the O-word), the next ones count up from it.
   The number stays when rows of the plan are moved.
4. Press **Write**.

**Remove** removes the program; its operations go back to the program of the whole setup. Every change is one step of
**Undo**.

## The setup sheet

The setup sheet is a page for the person at the machine: everything needed to set the machine up and run the
programs without opening the project.

1. Right-click the row of the setup (**Setup 1**) in the **Work plan** and choose **Write the setup sheet**, or press
   **Write the setup sheet** beside a program of the setup in the window **Programs**.
2. The sheet is written into the folder of the programs as `Setup 1 - setup sheet.html`. While its paths or pictures
   are still being made, the bar **Setup sheet: 1 of 4 paths and pictures** stands over the **Work plan** and the sheet is
   written by itself as soon as they are ready: no second press. When a file of that name is there, the program asks
   before it replaces it. With no folder chosen yet, the folder is asked first: press again
   once it is chosen.
3. Open it in any web browser. To print it or keep it as PDF, use the browser's **Print**.

The sheet holds:

- what it is written for: the project, the machine and its controller, the work offset (**G54**), the programs - by
  their numbers, or by the names of their files where the controller writes no number - and the day it was written;
- the stock: its kind, its size, its material, and the side of the part cut;
- the work zero: where it stands on the stock;
- two pictures of the setup on its table, from the front corner and from above, its stock, its zero with the
  axes X, Y and Z and the offset that holds it, and its paths drawn;
- the operations in the order they are cut, each with its cutter, spindle speed, feed, plunge feed, lowest Z, coolant
  and time; the manual steps under the operation they come before;
- the tools in the order they are first used, each with how deep it reaches below the top of the stock, its
  stick-out, the operations that use it and how long it cuts;
- the estimated time: cutting, rapids and the tool changes. A change is counted by the **Time of one change** on the
  card of the machine; while it is empty, the sheet says how many changes there are and that their time is not counted.
  Manual steps are not counted.

## When the part changed in the CAD

The rows of an operation and of its setup are marked when the part changed in the CAD after it was brought in: rest the
pointer on the mark to read why. Right-click the row of the part and bring it in again, open the operation by a double
click, press Enter to take its contours, holes or curves from the new copy, and write the program. To cut the copy as it
was, press **Write the program of the copy as it was brought in** beside the program in the window, or choose it in the
menu of the row; **Write** and **Write all** do not write by an old copy and say so.

## What the program holds

The program changes the cutter in, starts the spindle at the speed of the operation, cuts the path drawn in the view
and stops the spindle. It counts from the zero of the setup on its work offset, the word beside the zero in the view
(**G54**). The message line says when the file is written. The words of the **Manual steps** before the operation
stand at the beginning of its program; those after the last operation of the setup, at the end of the program of that
operation.

**Coolant**, in the section **Coolant and spindle** under the tool of every operation (open it by its title), is
**Off**, **Flood** or **Mist**: the program turns it on before the cut and off after it. When the controller has no word
for the one chosen, the program is not written and the message says why.

**Spindle turns**, under it, is **M3** (clockwise) or **M4** (counter-clockwise), said whole when the pointer
rests on them; it starts clockwise, as a common right-hand cutter turns. Climb and conventional milling are told from
the turn chosen, and the program writes M3 or M4.
A drilling and **Find holes** offer no turn: a drill and a tap turn the way their flutes ask.

A new cutter is changed in by hand on most hobby machines, right over the part: on those controllers the cutter first
rises to the clearance height, then goes across to the cut. When the machine of the setup changes tools by hand (most
machines with no changer do), the program says before the change: **Change the tool to T1 by hand and touch it off for
Z**, and the setup sheet reminds to touch off every new tool: its length out of the collet is another each time.

An operation planned after a facing of the same setup starts its first pass at the faced top, not at the top of the
raw stock: it does not cut the air the facing took off. The clearance and the retract stay over the raw top.

## When it did not work

- **"The controller chosen is neither built in nor among your controller files".** Press **Choose machine** and choose
  another controller.
- **The words of a refused path, also read off the mark of the row.** The path of the operation could not be computed:
  open the operation from its row and mend what the message at the tool says.
- **"No program of the setup is written".** One operation of the program is refused; the message names it and says
  why. Mend it and press **Write** again.
- **"The paths are still being checked for clashes".** Wait a moment, then press **Write** again.
- **"The project is not saved yet".** The folder is kept beside the project file: save the project, then choose the
  folder.
- **"The folder of the programs must lie beside the project file".** Choose a folder near the project, at most eight
  folders up from it.
- **"The number O1005 is given twice".** Two programs overlap: give one of them another **Number**.
- **"Two files would be named ...".** Rename one of the operations in the **Work plan** (F2), or one of the programs.
- **"The program has no operation".** Tick an operation, or tick **The whole setup**.
- **"T1 is two different cutters".** A project of an older version may number two cutters alike, and the machine would
  cut with the wrong one. Give one of them another number on its card in the **Tools** panel.
- **"The setup has no operations to write".** Add an operation to the setup first.
- **The message line says the file could not be written.** The folder is not writable or the disk is full: choose
  another folder and press **Write all** again.
- **The bar "Setup sheet" went away and no sheet was written**: the path of an operation is not made - the message
  line and the row of the operation in the **Work plan** say why. Mend the operation and write the sheet again.
- **"The setup sheet of another setup is still being drawn"**: one sheet is drawn at a time. Wait until its bar
  goes away, then write this one.
- **"T1 stands out ... set it further out of the collet"** on the setup sheet: the cutter is set too short for the
  deepest cut. Set it further out of the collet, or give its real stick-out on its card in the **Tools** panel.
- **The stick-out of the setup sheet says "Not given"**: type the stick-out on the card of the tool in the **Tools**
  panel.
