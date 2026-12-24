# qymcad-viewport

Layer: 9 UI (egui)

## Owns
The 3D area of the window: the only place a pointer and its keys over the view become typed events, and the place the
frame of the view is drawn. `viewport_frame` reads the toolkit's pointer, matches it against the mouse layout the
settings name and answers `ViewportEvent`s: a change of the camera (a turn about the point under where it began, a pan
that keeps the grabbed point under the pointer, a zoom held at the point under its anchor, the wheel, the look at a
point on a middle click), the hover when what is under the pointer changes, a click with its count, a drag of a handle
or of what a bare press takes (`Grips`), a window or crossing box with what it took, and the right-button menu; it never
changes the document, the selection or the tool in hand. `Picker` is the one question "what is under the pointer" for
the click, the hover, the menu and the box alike, asked of the one picker of `qymcad-pick` with the tool's wish: a
handle or a glyph laid over the view first, a place of the view when the wish takes one, on a sheet that snaps the
place the cursor snapped to. A click takes a handle only clicked first (`Picker::clicked_handle`), at its
tip; a handle that drags takes no click, and a press takes it before a handle only clicked. A drag counts from where
the button went down. `point_under` is the point of the model a turn, a pan, a zoom and a look hold. The frame is
drawn through the renderer contract (the processor's raster or the graphics card), read back and shown as a texture,
the grid of the sheet of an open sketch with its axes and origin the first kept list of the frame, under every line,
with the window painting the overlay marks the picture does not hold, the selection box being drawn (a window solid, a crossing dashed) and the view cube in the corner of the part of the view no panel lies over (`ViewportView::clear`) with
its triad of axes and home button, a click on a zone of the cube turning the view to it. The overlay producers are the
one source of what is drawn over the view: `SceneMarks` (datums, base planes, the sketches shown with construction
dashed, their texts and points), `hit_overlays` (what lights under the pointer), `picked_overlays` (what is selected and
the scene's look does not paint), `snap_overlays` (the mark of where the cursor snapped on a sheet, by the kind of the
snap) and `tool_overlays` (the inputs, the ghost, the faces the previewed node adds filled, the outline of the preview
body and the arrows of the first legs of a chamfer previewed, and the handles of the tool in hand), the handles laid once as `ToolHandles` and both drawn and hit from
that one value. `sheet_sketch` turns the sketch the
scene shows into what the pick and the snap of its sheet read, the edges of the bodies of its part included.

## Doors
- `viewport_frame`, `ViewportView`, `ViewLook`, `MovingPicture`, `ViewportHand`, `ViewportMemory`, `ViewportMemory::new`, `ViewportMemory::hover` - one frame of the area over the space a `Ui` has left: pointer in, `ViewportEvent`s out; what it is drawn and read from, what it holds by `&mut`, and what it keeps between frames (what is under the pointer)
- `OtherAsked`, `OtherStep` - "Select other": Alt with the wheel, or a step its keys asked, steps through the faces under the pointer; the face stepped to is the hover and the click
- `ViewportEvent`, `ClickAt`, `ClickCount`, `DragAt`, `DragPhase`, `BoxDone`, `MenuAt` - the outcomes of a frame: camera change, hover, click, drag, box, menu
- `Grips` - what a bare press of the left button on the sheet takes to drag, handed in by the program from the workbench worked in
- `Picker`, `Picker::hit`, `Under` - what is under the pointer and where the cursor snapped, answered together and asked once a frame of a place
- `SheetSnap` - how the cursor snaps on the sheet of the open sketch while a tool that takes a place of the sheet is in hand, or a drag moves points of it - the mark of the snap shown either way
- `face_at` - the point of the face the view shows under a point of the screen, none off the faces
- `point_under` - the point of the model a turn turns about, a pan grabs, a zoom holds and a middle click looks at
- `FrameCanvas`, `PictureCanvas`, `PictureCanvas::new`, `PictureCanvas::renderer_mut`, `PictureCanvas::shown_by`, `PictureTexture`, `ReadBack`, `OverlaysDrawn`, `Painted` - the frame drawn through the `Renderer` contract and shown as a texture, read back or handed over on the card; who draws the overlays of a frame
- `BakedLetters`, `BakedLetters::new` - the letters of the captions of a picture drawn off the window (a setup sheet), in the person's words, at the heights the window letters them with
- `carried_centre_lines` - the centre lines of the circles a drag or a turn carries, along the axes of the sheet wherever it has turned them
- `SceneMarks`, `SceneMarks::lay`, `MarksAsk`, `MarksView`, `BasePlanes`, `PointsJudged`, `Argue` - the lists of what stands, of the sketches, of the sketch open and of what a drag carries of it (`MarksAsk::carried`), each kept from frame to frame, the curves and the points a few to a list and laid again only where they changed (`KeptSheaves`): datums (a datum plane and a datum axis in the 3D view dashed over the bodies that hide it), base planes and shown sketches as overlays, the points of the sketch open alone (`MarksAsk::open`; a closed sketch shows its curves and texts) coloured by how defined they are and drawn at rest as the settings of the sketch ask (a lit curve dots its points)
- `painted_whole`, `held_painted` - the whole bodies and components among picks (and among those the tool in hand holds lit), asked hot of the scene's look instead of filled as overlays
- `shown_selected` - the sketches and datums selected whole, asked shown while they are, one hidden by its tick among them
- `picked_overlays`, `middle_marks`, `HitLight`, `edges_lit`, `faces_lit` - what is selected, in the colour of the selection, where the scene's own look does not paint it (a datum plane filled over the bodies in the colour of a plane, its outline in that of the selection), a line picked at its middle marked there; how a thing under the pointer lights, its curves at the sag of the view; edges and faces of a body lit by their names in a meaning given
- `tool_overlays`, `ToolLit`, `body_previewed`, `preview_outline` (the outline of the body previewed, kept while the body stands), `HeldLit`, `HeldLit::of`, `HeldLit::overlays`, `held_picks`, `items_of`, `ToolHandles`, `ToolHandles::lay`, `ToolHandles::moved`, `ToolHandles::handle`, `ToolHandles::clicked`, `ToolHandles::foot`, `TOOL_HANDLES` - the picks it holds lit as the selection is, the edges the refusal it stands at names lit in the colour of a refusal instead, and the faces too narrow for a radius it refused tinted so, what it takes beyond its picks (`Derived::taken`) in its own colour, the inputs, ghost, preview and handles of the tool in hand, and the ghost of a rounding the kernel refused - the ribbon of its radius along its edges - in the colour of a refusal; the handles laid once by the camera of the frame - the arrows of the first legs of a chamfer where its preview or its refusal lays each leg - a drag of one read as millimetres along an arrow or degrees about a ring, a ball only clicked and dragging nothing (the points of the box of a stock), a click of one with what it stands for, the foot an arrow is drawn from or the point of a ball (what a zoom about the box holds)
- `sheet_sketch`, `BodyEdges` - the sketch a sheet shows, as its pick and snap read it; the edges of the bodies laid on it only where `BodyEdges::Offered` (a tool in hand that takes an edge)
- `drawn_step` - the step of the grid a sheet is drawn with, mm: one cell of the grid seen, the scale the readout of the place names
- `cube_in` - where the cube of a view stands (none on a flat sheet): what the view clicks and paints, and what the box of a tool keeps off

## Must not
- change the document, the selection or the tool in hand: it answers events and the frame of the program routes them
- depend on a workbench, the session or the kernel
- choose a colour by name: a colour is a meaning (`OverlayRole`) mapped by the raster
- keep its own list of what is pickable: every pick goes through `qymcad-pick`
- hard-code a string shown to the person: words come from the catalogue
