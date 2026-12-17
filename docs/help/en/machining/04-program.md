# Writing the program

Each operation is written as a program of G-code into a file of its own, for the controller of its setup.

## Writing an operation

![The contour of the block made: its row Contour 1 in the Work plan with its cutter and its time, its path standing round the top of the block.](img/machining-program.png)

1. Make the operation (**Cut contour**): it stands in the **Work plan** as **Contour 1**, **Contour 2**, in the order
   they are cut.
2. Right-click its row and choose **Write the program**. The file chooser opens in the folder of the last file written, offering the name
   `01_Contour 1` with the extension of the controller.
3. Choose where to write it.

## Writing a whole setup

1. Press **Write programs** on the bar: the active setup is written. Or right-click the row of the setup you want
   (**Setup 1**) in the **Work plan** and choose **Write the program**. Suppressed operations are not written.
2. Choose a folder. The program of every operation of the setup is written into it, a file each, numbered in the order
   they are cut: `01_Contour 1`, `02_Pocket 2`.
3. When files of these names are in the folder already, the program asks once for all of them: **Yes** (Enter)
   replaces them, **No** (Esc) writes nothing. The other files of the folder are not touched.

## When the part changed in the CAD

The rows of an operation and of its setup are marked when the part changed in the CAD after it was brought in: rest the
pointer on the mark to read why. Right-click the row of the part and bring it in again, open the operation by a double click,
press Enter to take its contours, holes or curves from the new copy, and write the program. To cut the copy as it was,
choose **Write the program of the copy as it was brought in** in the menu of the row; the button
**Write programs** does not write by an old copy and says so.

## What the program holds

The program changes the cutter in, starts the spindle at the speed of the operation, cuts the path drawn in the view
and stops the spindle. It counts from the zero of the setup on its work offset, the word beside the zero in the view
(**G54**). The message line says when the file is written. The words of the **Manual steps** before the operation
stand at the beginning of its program; those after the last operation of the setup, at the end of the program of that
operation.

**Coolant**, under the spindle speed of every operation, is **Off**, **Flood** or **Mist**: the program turns it on before the cut and
off after it. When the controller has no word for the one chosen, the program is not written and the message says why.

A new cutter is changed in by hand on most hobby machines, right over the part: on those controllers the cutter first
rises to the clearance height, then goes across to the cut.

## When it did not work

- **"The controller of the setup is not known to this program".** The setup names a controller this program does not
  have. Delete the setup and make it again: a new setup is written for a controller the program knows.
- **The words of a refused path, also read off the mark of the row.** The path of the operation could not be computed:
  open the operation from its row and mend what the message at the tool says.
- **"No program of the setup is written".** One operation of the setup is refused; the message names it and says why.
  Mend it and write the setup again.
- **"T1 is two different cutters".** A project of an older version may number two cutters alike, and the machine would
  cut with the wrong one. Give one of them another number on its card in the **Tools** panel.
- **"The setup has no operations to write".** Add an operation to the setup first.
- **The message line says the file could not be written.** The folder is not writable or the disk is full: choose
  another folder. Of a whole setup the message says how many files were written before it: write the setup again.
