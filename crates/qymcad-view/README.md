# qymcad-view

Layer: 5 view

## Owns
The camera, the sheet and everything that moves them. `Camera` owns all the projection math of the 3D view: where a
model point lands on screen and how deep it lies, the ray of sight under a screen point, the point at a depth along it,
the one back-face rule, the reversed depth number, the near plane and the uniforms the graphics card projects with, so
the pick, the CPU raster, the graphics card and the highlight fills cannot disagree. `Sheet` is the flat view of a
sketch: sheet points to the screen and back, lifted into space by the sketch's plane, and the camera that sees it square
on. `ViewState` is the view of one document window with its one door for changes (`CameraChange`): orbit, tilt, pan,
zoom holding a point within limits taken from where the view was framed, fit with a margin (on a sheet at a scale no
larger than a cap), the timed turn to a standard view or onto a plane, the move of the centre to a point, resize and the
projection switch; it keeps the views put aside while a sketch or another view is entered, spreads a turn over time with
easing, and remembers whether the model was framed yet. The crate owns the named table of standard views (six faces,
twelve edges, eight corners, the home view among them) with their directions and caption keys, the 26 zones of the view
cube with its layout on screen and the zone under the pointer, the table of every mouse layout (gesture -> action, with
the wheel, the latches and the clicks the layout defines), the reading of a frame's pointer against it for the 3D view
and for a sheet, the zoom steps a frame asks for and the one rule of where a zoom holds still. Screen coordinates are
the crate's own `ScreenPoint`, `ScreenVec` and `ScreenRect`, logical points with y down. A function that projects,
unprojects, moves the camera or reads the mouse as navigation comes here.

## Doors
- `Camera`, `Orbit`, `Orbit::basis`, `Orbit::towards_eye`, `Basis`, `Projection`, `Camera::basis` - the camera of the 3D view: its angles, centre, scale, projection, viewport and the frame of the level its angles are read in, and its own three directions in the world
- `Camera::seat_in` - the camera seated in the frame of another level: a part stepped into is seen as at its zero
- `Camera::in_level` - the camera read in the frame of its level, the same picture: the floor of the view is drawn through it
- `Camera::on_placed` - the camera that shows a thing unmoved as this one shows it placed: a thing drawn placed keeps
  its lists
- `Camera::project`, `Projected` - THE projection: where a model point lands on screen and how deep it lies
- `Camera::points_per_mm`, `Camera::screen_arrow`, `ArrowAt`, `ScreenArrow` - THE arrow of a constant size on the
  screen at a point of the world, foreshortened as it turns to the eye and not laid along the sight: the handles of a
  tool, the zero of a setup; the scale of the screen at the depth of a point
- `Camera::lens`, `Lens`, `Lens::project`, `Lens::facing_triangle`, `Lens::depth_ndc`, `Lens::forward`, `Lens::eye` - the camera worked out once for projecting many points (a mesh, the overlays): the same projection, depth number and back-face rule
- `Lens::box_on_screen`, `Lens::px_per_mm_at` - the rectangle of the screen a box lies in (none for one about the eye),
  and how many points a millimetre takes at the depth of a point: whether a thing is seen, and how large
- `Camera::ray`, `Ray`, `Ray::at`, `Camera::on_ray_at_depth` - the ray of sight under a screen point, and the point at a depth along it
- `Camera::facing_triangle`, `Facing` - THE back-face rule the pick, the CPU raster and the graphics card all follow
- `Camera::depth_ndc`, `Camera::near`, `Camera::eye`, `Camera::inv_d_eye` - the reversed depth number, the near plane, where the eye stands and its inverse distance
- `scene_extent`, `SceneExtent` - what the scene occupies, from its box, for the depth range
- `Camera::uniforms`, `CameraUniforms`, `GpuVec4`, `GpuLens`, `GpuDepth` - the numbers the graphics card projects with, made from the same math
- `Sheet`, `Sheet::project`, `Sheet::unproject`, `Sheet::lift`, `Sheet::screen_way`, `SheetTurn` - the flat view of a sketch: sheet points to the screen, back, and lifted into space; a direction of the sketch on the screen; the view turned by quarters about the sketch's zero (`CameraChange::TurnSheet`), the coordinates kept
- `Sheet::camera` - the camera that sees a sketch's sheet square on, so one renderer draws the flat view
- `ViewState`, `ViewState::new`, `View`, `View::px_per_mm`, `ViewState::camera` - the view of one document window: the 3D view or a sheet, and its camera; `ViewArea::clear` the part of the viewport no panel covers, where a fit frames the scene, the picture moved with its middle
- `ViewState::apply`, `CameraChange`, `Applied`, `OrbitCentre`, `ZoomHold`, `ZoomSteps` - THE door for every change of the camera or the sheet, and what it did (a lens reaches the 3D views kept aside too)
- `ViewState::tick`, `Repaint`, `Turning`, `TURN_TIME` - a turn spread over time, eased in and out, and whether the window repaints
- `ViewState::enter`, `ViewState::leave`, `KeepReason`, `KeptView` - a view put aside for another and returned to: a component stepped into, a sketch opened, a tool's flat view, another section of the program worked in
- `FirstFraming`, `ViewState::ask_whole` - whether the 3D view of a document has framed its model yet, a sketch entered ending it, and the whole asked for by the person, framed by the next frame that shows it
- `SPACE_MARGIN`, `SHEET_MARGIN`, `SHEET_OPEN_SCALE` - the margins of a fit and the scale an empty sketch opens at,
  the most a sketch entered is framed at
- `zoom_anchor`, `ZoomPlaces` - THE rule of where a zoom holds still: the edited part while a command is open, else the cursor or the middle
- `projection_of` - the projection a camera takes from the settings
- `StandardView`, `StandardView::FACES`, `StandardView::HOME_IS`, `StandardView::direction`, `StandardView::key`, `CubeEdge`, `CubeEdge::ALL`, `Octant`, `Octant::ALL` - the named table of standard views, their directions and the catalogue key of their names
- `orbit_of`, `orbit_towards` - the angles of a standard view, and of an eye on any direction
- `viewcube_zones`, `ViewCubeZone`, `ZoneKind`, `Caption` - the 26 zones of the view cube, each mapped to its standard view, with the captions of its faces
- `CubeLayout::of`, `CubeLayout`, `CubeLayout::project`, `CubeLayout::home_button`, `ViewCubeZone::depth`, `ViewCubeZone::middle`, `ViewCubeZone::faces_eye` - where the cube stands and how it is turned, its home button, the drawing order, where a click on a zone lands and which zones face the eye
- `viewcube_zone_at` - the front zone of the cube under the pointer
- `nav_table`, `NavTable`, `NavRow`, `NavAction`, `Gesture`, `Press`, `Start`, `Wheel`, `Sideways`, `MiddleClick`, `BareClick`, `Latch` - THE table of mouse layouts: which gesture does what to the view
- `Button`, `ButtonSet`, `ButtonSet::of`, `ButtonSet::has`, `ButtonSet::is_empty`, `ButtonSet::len`, `ButtonSet::NONE`, `Modifier`, `ModSet`, `ModSet::of`, `ModSet::has`, `ModSet::NONE` - the buttons and modifiers a gesture is matched by, exactly
- `nav_action`, `PointerInput`, `Drag`, `Over`, `Began` - THE navigation of the 3D view this frame by the layout's table alone
- `GestureState`, `GestureState::action`, `GestureState::pivot_or`, `GestureState::grip_or` - a gesture in progress: the latches applied, the pivot of a turn and the grip of a pan held
- `sheet_action`, `sheet_rows` - the navigation of a sketch's sheet: the moves and zooms that leave the left button to the sketch
- `zoom_steps`, `GestureZoom` - how much the pointer asks to zoom this frame, the wheel and a zoom gesture together
- `ScreenPoint`, `ScreenPoint::moved`, `ScreenPoint::since`, `ScreenPoint::distance` - a point of the screen, logical points with y down
- `ScreenVec`, `ScreenVec::ZERO`, `ScreenVec::length` - a displacement on the screen: a pointer movement
- `ScreenRect`, `ScreenRect::at`, `ScreenRect::centre`, `ScreenRect::width`, `ScreenRect::height`, `ScreenRect::contains`, `ScreenRect::overlaps` - a rectangle of the screen: the viewport of a view, and whether two of them share some of the screen
- `Scale`, `Scale::px_per_mm`, `Depth`, `Depth::CENTRE` - points per millimetre, and how deep a point lies along the line of sight
- `CubeLayout::bounds` - the rectangle of the screen the cube and its home button take, whatever way the cube is turned

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- hold the document: the scene's extent and the point under the pointer come in as values
- change the camera outside `ViewState::apply`
- hold a second projection or back-face rule: other crates call `Camera`
- write words for the person: captions are `Phrase` values
