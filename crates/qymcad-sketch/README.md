# qymcad-sketch

Layer: 8 workbenches

## Owns
The Sketch workbench: drawing curves, editing them, dimensioning and constraining them, inside an open sketch.
`SketchBench` is its `Workbench`: it claims the context while a sketch is open, in whatever component, and is never
offered on the path bar. It contributes the command rows of its bar (the arrow, the drawing and editing tools, the
insert, copy and cut of the Edit menu, the rows of the dimension tool and twelve constraint rows that take the one
constraint tool with a preset), its tools with their contracts (each also checked one level down and on a sketch of one
curve of every kind), two presses taken with nothing in hand (the drag of points, curves, texts, notes and spline
handles; the drag of the label of a dimension), the panel of the open sketch (name, plane, what it is built on and what
is built on it, the line of its degrees of freedom and what argues, the switch of the badges, the parameters, the stitch
of close points, then the list of constraints and dimensions, each deleted or made a reference from its row), the card
of a sketch picked and not open (head, freedom, Edit, Delete), the switches of the path bar (snap, the ties laid while
drawing, construction, "In context", the bodies shown, the other sketches shown) and of the panel (the badges shown),
its section of the settings and its help section. Over the sheet it lays the badges of the
constraints, the dimensions, the notes and the tangent handles of picked splines, each one value drawn and hit
(`SketchBadges`, `SketchDims`, `SketchNotes`, `SketchHandles`, and `SketchPointNumbers` while the settings ask for the
numbers of the points); it also gives the right-button menu over what is selected, the words a click with nothing in
hand says, and the line of freedom of the status bar. What a sketch was read to (its freedom, the standing of each
constraint, its lineage) is found once per revision, kept by the document's key and shared by the panel, the status line
and the badges. The tools stand in three groups, one module each: `draw` (point, line chain, rectangle, circle, arc,
polygon, slot, ellipse, spline, text and note, construction, with the snap they share and the box of the sizes of a
shape laid or reopened; an arc's box sets its centre and the angles of its ends too), `edit` (trim by click or fence,
extend, break, corner fillet and chamfer (a corner at a time, or every corner of a shape with "All corners" ticked), offset, mirror, delete, move, copy, rotate, the linear
and the circular pattern, the pattern along a path, copy and cut to the clipboard by a base point, insert) and `measure` (the dimension with its
arc-length and edge-distance modes and a body edge measured through its projection, the radius or diameter, the angle,
the twelve constraints, the projection of body edges or the face outline, the measure on the sheet). Every value an item
keeps has its "ref." in the box of the item reopened (the turn and the sides of a polygon, the sizes and the turn of an
ellipse, the height of a text, the numbers of a pattern): on, the value is locked and its name reads what the item
holds; it opens on where the value is named and holds no formula.

## Doors
- `SketchBench`, `SketchBench::new` - the workbench the program's list of built-in workbenches holds; `new` checks every code once and builds the rows, the tool groups, the menu, the switches and the settings rows, failing with a `KitFault` on a literal of the crate that is no code
- `Workbench::register` - hands the `Registrar` the tools and their contracts, the command rows, the panel of the open sketch, the switches of the path bar and the panel (snap, the ties laid while drawing, construction, In context, the bodies shown, the other sketches shown, the badges), the presses taken with nothing in hand, the help section and the settings section
- `Workbench::claims` - `Claim::Active` while a sketch is open, `Claim::No` otherwise
- `Workbench::outlines` - every other sketch shown only in hand while a sketch is open and "Show sketches" is off
- `Workbench::act` - the arrow's row puts the tool in hand down; construction turns the curves selected by taking its
  tool from the door the command was run from (a button, a key), or with none selected switches what is drawn next
- `Workbench::panel`, `Workbench::ui_event` - the panel of the open sketch and what its rows ask (rename, stitch, a dimension made a reference, a constraint deleted or selected, the switch of the badges, the parameters window); the same door answers the rows of the card of a closed sketch
- `Workbench::record_card` - the card of a sketch picked and not open, and the card of a free contour picked (its state, points and area, and its copies offset outwards or inwards by the offset of the settings)
- `Workbench::card` - an empty card: what the sketch shows besides its tools is its panel
- `Workbench::layouts` - the badges of the constraints, the dimensions (their captions led by the name and the formula of the value as the settings ask), the notes and the tangent handles of the picked splines of the open sketch, laid on its sheet, drawn and hit from one value each
- `SketchPrefs`, `SketchPrefs::of`, `PrefField`, `settings_rows` - the workbench's record of the settings: its rows with their factory values, and the record as the settings hold it now, read from what the host hands a workbench
- `Workbench::view_menu` - the right-button menu over what is selected in the open sketch: delete, construction, the curves lying along the one selected, a projection made ordinary, the arc length, the edge distance, nine constraints, select all
- `Workbench::press_takes` - whether a bare press on a thing of the open sketch is taken by the drag or moves the sheet
- `Workbench::picked_said` - what a click with nothing in hand says it selected
- `Workbench::status_words`, `Workbench::open_freedom` - the line of the degrees of freedom on the status bar, and the freedom the view draws the movable points by
- `Workbench::rest_bar`, `Workbench::bar_tells`, `Workbench::tool_hint` - the bar with nothing in hand (select), every bar telling how many things are selected, each tool saying its own hint on its plate
- `Workbench::id`, `Workbench::kind`, `Workbench::head`, `Workbench::section` - the code `sketch`, a CAD workbench (always on), its name, icon and help section, and no section of its own in the document file

## Must not
- depend on another workbench, on `qymcad-session`, on `qymcad-shell`, on egui, eframe or wgpu
- depend on `qymcad-words` or `qymcad-occt`: it returns `Phrase` values and reads the document only through the read views the tool contract hands it
- write the document: a tool, a row of the panel or an item of the menu asks for a change only through an `OpRequest`
- hold state of the document: what it keeps is what was read of a sketch, remembered by the document's key and read again for a new revision
- draw by itself: marks go out as an `OverlayList` or a `ViewLayout` for the viewport to draw
