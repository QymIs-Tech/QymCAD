# Writing the program

Each operation is written as a program of G-code into a file of its own, for the controller of its setup.

## Writing an operation

![The contour of the block made: its row Contour 1 in the Work plan with the file button and the cross, its path standing round the top of the block.](img/machining-program.png)

1. Make the operation (**Cut contour**): it stands in the **Work plan** as **Contour 1**, **Contour 2**, in the order
   they are cut.
2. Press the file button of its row. The file chooser opens in the folder of the last file written, offering the name
   `01_Contour 1` with the extension of the controller.
3. Choose where to write it.

## Writing a whole setup

1. Press the file button of the row of the setup (**Setup 1**) in the **Work plan**.
2. Choose a folder. The program of every operation of the setup is written into it, a file each, numbered in the order
   they are cut: `01_Contour 1`, `02_Pocket 2`.
3. When files of these names are in the folder already, the program asks once for all of them: **Yes** (Enter)
   replaces them, **No** (Esc) writes nothing. The other files of the folder are not touched.

## What the program holds

The program changes the cutter in, starts the spindle at the speed of the operation, cuts the path drawn in the view
and stops the spindle. It counts from the zero of the setup on its work offset (**Offset 1** is **G54**). The message
line says when the file is written. The words of the **Manual steps** before the operation stand at the beginning of
its program; those after the last operation of the setup, at the end of the program of that operation.

## When it did not work

- **"The controller of the setup is not known to this program".** The setup names a controller this program does not
  have. Remove the setup from its row and make it again: a new setup is written for a controller the program knows.
- **The words of a refused path.** The path of the operation could not be computed: open the operation from its row
  and mend what the message at the tool says.
- **"No program of the setup is written".** One operation of the setup is refused; the message names it and says why.
  Mend it and write the setup again.
- **"The setup has no operations to write".** Add an operation to the setup first.
- **The message line says the file could not be written.** The folder is not writable or the disk is full: choose
  another folder. Of a whole setup the message says how many files were written before it: write the setup again.
