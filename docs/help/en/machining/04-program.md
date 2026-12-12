# Writing the program

Each operation is written as a program of G-code into a file of its own, for the controller of its setup.

## Writing an operation

![The contour of the block made: its row Contour 1 in the Work plan with the file button and the cross, its path standing round the top of the block.](img/machining-program.png)

1. Make the operation (**Cut contour**): it stands in the **Work plan** as **Contour 1**, **Contour 2**, in the order
   they are cut.
2. Press the file button of its row. The file chooser opens in the folder of the last file written, offering the name
   `01_Contour 1` with the extension of the controller.
3. Choose where to write it.

The program changes the cutter in, starts the spindle at the speed of the operation, cuts the path drawn in the view
and stops the spindle. It counts from the zero of the setup on its work offset (**Offset 1** is **G54**). The message
line says when the file is written.

## When it did not work

- **"The controller of the setup is not known to this program".** The setup names a controller this program does not
  have. Remove the setup from its row and make it again: a new setup is written for a controller the program knows.
- **The words of a refused path.** The path of the operation could not be computed: open the operation from its row
  and mend what the message at the tool says.
- **The message line says the file could not be written.** The folder is not writable or the disk is full: choose
  another folder.
