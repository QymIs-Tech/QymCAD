# Documents, templates and keeping your work safe

## Getting started

On the first start the **Cube** sample opens — a part with a sketch and an extrusion: a double-click on it in the tree
shows how it is built. After that the program opens with the start screen: **New part**, **New assembly**,
**Open…**, the recent files, **First lesson**, **Help**, **Help on the website**, **Keyboard shortcuts** and the **Parts
library**. **New part** makes a document with a part and takes you into it. **New assembly** makes an empty assembly:
a part is added to it with the **New part** button (key **N**). The start screen is also in **Windows -> Start
screen**; whether it shows at the start, and whether the last project reopens, is set in **Settings -> Files and
work**. The first start of a new version opens no project by itself and says so: open the last one from the recent
files.

## Saving and opening

**File -> Save** (Ctrl+S), **Save as…** (Ctrl+Shift+S), **Open project…**. The file keeps both the building steps and the finished
geometry: a large project opens at once, with no recomputing. If the document has unsaved edits, the program asks
whether to save them before opening another one or making a new one.

A name typed without `.qcad` gets it: `bracket` is saved as `bracket.qcad`, and an export gets the extension of
its format the same way. If a file of that full name is there already, nothing is written over and the program says
so: choose that file by its full name to write over it, or type another name.

## Document properties

![Document properties: they travel with the file.](img/doc-props.png)

**File -> Document properties…**: the **Title**, **Author**, **Version** and **Comment** travel with the file — whoever opens it sees
whose it is. The creation date is set once, on the first save. The window also shows how many components and bodies the
document holds, the path of the file and the build of the program that saved it. How finely bodies are drawn is chosen in the settings
(**Body mesh density**), not in the document.

## Templates

**File -> Save as a template** turns the current document into a blank: properties, datums, prepared
sketches. It asks the **Template name** and keeps the template in the settings folder. **File -> New from a template** makes a new document from it. The new document does not remember the
template's path: the first "Save" asks where to put it, and the template is left untouched.

## Autosave

Every so often the program quietly writes a copy - beside the project as `<name>.autosave.qcad`, or in the autosave
folder of the settings for a document never saved; an ordinary "Save" deletes it. If the program ended unexpectedly,
the next start shows the window **Unsaved work found** with where the work is: **Open** goes on with it, **Discard**
throws it away. The same window comes up when a file is opened whose copy is newer than the file. The interval is set
in the settings (**Autosave every**); zero turns it off.

## Files of an older version

A project saved by an earlier version of the program opens and is brought to the present file format; the program
says so, and what of the old file could not come over. Saving writes it in the new format. A file made by a newer
version is refused in words, with the format it has and the formats this version reads: open it in that version.

## Recent files

**File -> Recent** and the start screen. Paths that are no longer on the disk are dropped from the list; **Clear the
list** removes them all.

## Undo

**Ctrl+Z** and **Ctrl+Y** (or Ctrl+Shift+Z), with the step's name in the **Edit** menu. The depth of the history is
**Undo steps** in the settings: more steps means more memory, a snapshot of a large assembly weighs tens of
megabytes.
