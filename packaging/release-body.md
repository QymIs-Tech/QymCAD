<!-- The page for the NEXT release is written here, before the tag is made: what was added, what was
     fixed, what changed. Short lines, one thought each. The changelog link below is generated. -->

A new version: the CAD is mended and faster on large models, and a first look at the CNC (CAM) workbench is in.

## CAD

**Added**

* **Sketch: the tool "Scale"** - the curves picked or a whole drawing, about a point, with their dimensions.

**Changed**

* **Large sketches and imported drawings** are dragged, turned and edited much faster.
* **Large STEP, DXF and mesh files** come in faster, do not hold the window, and an import can be stopped.
* **A mesh** can be moved and split by a plane without recognising it, and a part of it recognised alone.
* **A datum plane** is shifted along itself too, and is seen inside a body.
* **Extrusion along a face:** the walls stand straight or normal to the face.
* **The document format is schema 4:** older projects are brought up to it on opening; a project saved by this version
  does not open in 0.2.0.

**Fixed**

* Projects of 0.1.1 that were refused as broken open.
* A contour is no longer lost when a dimension of its sketch changes.
* Trims and fillets of a sketch keep its constraints, and a fillet by its chord comes out exact.
* **Text in a sketch is drawn as its font draws it:** exact curves of the letters, their holes and overlaps filled right.
* A cut through a text takes its letters whole.
* Imported drawings of splines close into their contours and are extruded whole.
* A recognised mesh is a closed body with smooth borders, and a smooth wall is one face.
* An extrusion along a face stays on the side the sketch sees.
* Shells build in places where they were refused.
* The program has its icon on Windows and macOS.

## CNC (CAM): the Machining workbench

**In development. Its programs may contain errors:** check every program in a simulator and dry on the machine, with no
stock, before it is run. The author is not liable for a broken tool, a damaged machine, a spoiled part, injuries or any
other harm.

It is off until you tick **Machining** in **Settings -> Add-ons**.

* **Parts:** bodies, sketches, sheets, meshes and reliefs, several on one table.
* **Setups:** stock, zero, clamps, a part turned over, the rest of the setup before.
* **2D:** facing, contour, pocket (also adaptive), slot, flat areas, engraving, V-carving, chamfer.
* **Holes:** drilling, boring, reaming, tapping, thread milling.
* **3D:** roughing, waterline, parallel, projection, pencil.
* **Simulation:** the stock is cut before your eyes; a cut into the part and a clash are told.
* **Libraries** of cutters, holders, materials and machines, with feeds and speeds; your own are added there.
* **Programs** for GRBL, grblHAL, LinuxCNC, PathPilot, Fanuc, Mach3, Mach4, Haas and Sinumerik, checked against the
  limits of the machine.
* **A setup sheet** with pictures, templates of operations and patterns.
