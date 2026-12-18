# qymcad-ops

Layer: 4 behaviour

## Owns
Every change of the document as a typed request, the one check of each and its write. `OpRequest` is one enum over the
requests of every workbench (document properties, values and parameters, sketches, part features and datums, the
timeline, the assembly, free contours, files landed, pastes, batches); the `Operation` trait gives each family its step
name, effect, cost, intent, check and write, and `run` is the body the session hands to the history. The field on every
keystroke, the pick, the preview, Apply and the rebuild ask the same check, so a value refused at one is refused at all
of them. Besides the requests the crate owns: where every range of a typed value is declared (`Specs` and the `*_spec`
functions); the settle after every edit (values evaluated, counts laid, touched sketches solved - a dimension typed
anew first with every point it does not size held still - again while a named measure moved); the translation of a
sketch into its solver problem and the solves, drags and readings of it (freedom,
standing of each constraint, what a dimension measures); what a tool shows before the click, worked out by the same
geometry the write lays (ghost lines and marks of drawing, corners, offsets, trims, breaks, extensions, and the ties a
drawing would lay); the reading of joints
(freedoms, slot axes, a drag of a jointed body, the sweep of a drive, limits reached, the snap of a dragged amount);
where a record of a component is seen in the world and where a datum plane offset from a base stands; the delete policy
of every record; the automatic names of what operations make; the requests a row of the tree makes; and the laying of
an edge and of the outline of a flat face of a body into a plane, read off the body as it is drawn. It reads the
derived geometry only through the `DerivedFacts` trait and asks the kernel and the solver only through `TrialProbe`.

## Doors
- `OpRequest`, `OpRequest::unnamed`, `OpRequest::solve_of`, `OpRequest::follows_last_frame`, `SolveOf`, `OpRequest::rows_during`, `RowsDuring` - the one request type: a panel, a tool, a menu or a hotkey changes the document only by handing one to the session
- `DocOp`, `MetaChange`, `SectionWrite` - the document's own properties, and the change of an add-on's section (its main bytes, the side files put and dropped)
- `ShapeOf`, `PlateAsk`, `ShapeCopy` - the copy of a shape as the kernel saved it, for an add-on that keeps its own copy: of a body, or of the plate a sketch bounds
- `PlateContours`, `plate_contours` - which closed contours of a sketch are the outlines of a plate and which its openings
- `ValueOp`, `NewParam`, `SetValue`, `GiveName`, `ParamDraft` - parameters, typed values and their names; the new row of the parameters table
- `TimelineOp`, `Reorder`, `NodeStateChange`, `RenameRec`, `RenameBody`, `DeleteNode`, `Cascade`, `SetFill`, `Rebind` - the timeline as a list: order, on/off, names, deletes, regions a profile takes, a reference accepted; a node deleted alone hands the body it read on to its reader and to the sketches seated on its faces
- `SketchOp`, `NewSketch`, `SketchSeat`, `ReplaceSeat`, `DrawShape`, `Shape`, `AddConstraint`, `AddDimension`, `DragPoints`, `PlacePoints`, `PointPlace`, `SketchItems`, `DeleteItems`, `TrimAt`, `BreakAt`, `ExtendCurve`, `CornerCut`, `CornerSet`, `CornerCrossing`, `OffsetItems`, `MirrorItems`, `TransformItems`, `SketchPattern`, `ProjectInto`, `Stitch` - the requests of the Sketch workbench
- `FeatureOp`, `NewFeature`, `ChangeFeature`, `NewDatum`, `ChangeDatum`, `DatumShape::read_on`, `MoveBody`, `PieceToPart`, `BodyLook`, `FaceRef`, `EdgeRef` - the requests of the Part workbench: nodes, datums, bodies
- `trial_place_of` - where the trial of a change of a node puts it: right below the node above it, as the check tries it
- `AssemblyOp`, `AssemblyOp::delete_rule`, `NewComponent`, `CloneComponent`, `DeleteComponent`, `Reparent`, `ReorderComponent`, `GroupInto`, `PlaceComponent`, `PlacementGoal`, `GoalOrigin`, `SetGrounding`, `SetVisibility`, `VisibilityTarget` (a component, or a neighbour around a part worked in context), `NewJoint`, `ChangeJoint`, `NewConnector`, `ChangeConnector`, `NewMate`, `ChangeMate`, `NewRelation`, `ChangeRelation`, `CompPatternSpec`, `MirrorPartSpec`, `NewExternalRef`, `PullMechanism` - the requests of the Assembly workbench (`CloneComponent`: a part once more, a new part repeating the original's body; a mirror or a pattern of a sub-assembly repeats every part with a body inside it, and follows it on every run after - parts, joints, mates, connectors and patterns, the image standing where the plane puts it - its insides edited in the source; the copies of a pattern of a source the person named take its name numbered from 2, "Fender 2"; a part mirrored as a part of its own (`CopiesMade::Parts`) copies the source's features and reflects its body at their end; a goal's origin at the coordinates typed, turned about the gizmo's point, or moved by the arrows and turned about the point they carried, `GoalOrigin::AtTurnedAbout`)
- `FreeContourOp` - copies, moves, turns, offsets and combinations of the free contours of a document
- `LandOp`, `LandImport`, `LandDrawing`, `RescaleImport`, `GraftPart`, `PasteOp`, `PasteSketch`, `PasteGeometry`, `PasteComponents`, `PasteFeature`, `GeomClip`, `GeomClip::of` - a file read by the formats, a library part or the clipboard put into the document; a copy pasted into what it copies lands beside it
- `ClipRequest`, `GeomPick`, `clip_refusal` - a copy or a cut as typed data and its one check
- `Batch`, `BatchStep`, `StepDoes`, `OnMade`, `MadeRecord` - several requests as one change, one undo step, checked as one; later steps standing on what earlier ones made
- `NamedRequest`, `NamedValue`, `NameTaken`, `ValueField`, `MadeNumber`, `value_key_of` - a request with names given to its values (one number, or every number one value laid: the first named, the rest reading it) and names taken away from them in the same step, and the key of a number of a record by its field
- `Operation`, `Operation::refusal`, `Operation::apply`, `OpEffect`, `Cost`, `OpIntent` - the contract of a family of requests: may it run, its write (which asks the check first), its effect, cost and intent
- `run`, `Applied`, `Applied::in_place`, `Applied::made`, `Applied::absorb` - the check and the write of a request inside an open edit, and the records it made and removed, a later step of the same apply added to them
- `CheckCtx`, `CheckCtx::evaluation`, `CheckCtx::revision`, `ApplyCtx`, `ApplyCtx::check_on`, `ContextPath`, `ContextPath::to_component` - what a check and a write read besides the records: the context worked in (and the path that steps into a component anywhere), the facts, the trials
- `OpDoor`, `OpDoor::check`, `OpDoor::preview`, `Preview`, `PreviewBody` (the trial's body, the faces the node adds, where the part it lands in stands, the first legs of a chamfer, and the borders of its faces chained once; shared by the check and every frame), `RefusedPreview`, `RefusedPreview::of`, `Ghost`, `Ribbon`, `RibbonSection`, `LegArrows` (a refusal, the ghost of a rounding the kernel refused - the ribbon of its radius along each edge named - and the arrows of the first legs of a chamfer it refused, where the part stands), `ClipDoor`, `NothingHeld` - what a tool asks of the session without holding it: the check, the preview, the clipboard
- `DerivedFacts::body_outline` - the convex outline of a body seen from above in the world, what a stock round a body turned on a table is measured by
- `DerivedFacts::body_recipe` - the recipe key of the node that left a body, as 128 bits: what tells a copy of a body kept by an add-on from its source
- `DerivedFacts`, `NothingDerived`, `BodyFacts`, `FaceFacts`, `EdgeFacts`, `FacePlace`, `EdgeAt` (a point of an edge at a share of its length, `DerivedFacts::edge_at`), `DerivedFacts::edge_out` (the way out of the corner of an edge's two faces at a share of it), `DerivedFacts::edge_vertices`, `EdgeVertices` (the vertices at the ends of an edge as its body walks it), `DerivedFacts::solved_world` (the world placement the last solve composed), `DerivedFacts::vertex_at` (a vertex of a body in the world), `DerivedFacts::edges_on_face` (the edges on a face as its body was last built), `DerivedFacts::shown_bodies`, `ShownBody` (every body the parts show with its part, read in one pass), `DerivedFacts::standing_body` (the body shown now for one a later node took over), `DerivedFacts::drawn_shape`, `DerivedFacts::body_drawn`, `ShapeDrawn` (the drawing of a copy an add-on keeps, and of a body of the CAD as a copy taken of it now would be drawn, read off the last rebuild with no kernel; from the one seat the view draws from), `DerivedFacts::derived`, `Derive`, `DeriveAsk`, `Keeps` (how long it is kept), `DerivedAnswer` (a value an add-on derives off the window's thread under its own key, computed once by a job: the path of an operation at rest, the run of a setup), `DerivedFacts::stands_in` (the body a node was last built on where a piece it reads is gone), `DatumAt`, `ProjectedEdge`, `ClashFacts`, `BlendChainAsk`, `ChainFacts`, `RuleState`, `PullAsk`, `PullFacts` - the facts of the derived geometry an operation or a tool reads (the edges a blend takes along its chain among them)
- `TrialProbe`, `TrialAnswer`, `SolveAnswer`, `ReadAnswer` - the trials a check may ask: would a body operation or a node land, the solve and the reading of a sketch problem, the problem of a sketch (`TrialProbe::sketch_problem`)
- `solve_sketch_on`, `drag_sketch_on`, `read_sketch_on`, `drag_request`, `SketchReadings`, `SketchReadings::read`, `SketchReadings::solve`, `SketchReadings::read_anew`, `SketchReadings::problem`, `SketchReading` - a sketch problem solved, dragged or read on the thread budget, readings remembered by problem and counted when read anew, the problem of a sketch patched from the one built last
- `OpsSettle::forgetting` - the settle that keeps nothing from run to run: every sketch solved, its problem built and its contours found from nothing, the whole path a check compares the kept memories of the settle with
- `OpsSettle`, `OpsSettle::new`, `OpsSettle::reading`, `OpsSettle::following`, `OpsSettle::frame_reading`, `OpsSettle::solve_threads`, `SettleReading` - what the commit does after an edit: evaluate values, lay what counts drive, solve the touched sketches, again while a named measure of their points (the turn of a polygon left to the geometry) moved
- `DragHold`, `DragHold::begin`, `DragHold::frame`, `FrameCtx`, `after_frames` - the frames of a drag of sketch points as one edit, and the contours kept after it
- `Specs`, `FieldTable`, `FieldDecl`, `field_spec`, `kind_field_spec`, `kind_holds`, `param_spec`, `dimension_spec`, `datum_spec`, `datum_label`, `placement_spec`, `connector_spec`, `relation_spec`, `joint_spec`, `comp_pattern_spec`, `sketch_item_spec`, `sketch_size_spec`, `SketchSize` - the limits of every typed value, also before the record exists
- `joint_freedom`, `slot_motion`, `slot_axis`, `SlotAxis`, `slot_frees`, `slot_holds`, `slot_takes`, `free_slot`, `frees_as` - how many freedoms a joint kind leaves, what each slot moves along or about (a slider along the axis chosen for it), which slots are freedoms, which hold a value and which roles of value a slot takes
- `value_checked` - the checks of a value written, and its number: the slot takes it, it reads within its field, a plain drive stands within its limits; the value op, a batch, the window's field judge and a plugin's check read it
- `slot_index`, `joint_slot`, `solver_kind` - the one map between the document's joint slots and kinds and the solver's
- `hand_slots`, `HandAsk`, `HandSlot`, `drag_slot`, `dragged_drive`, `drive_within`, `DragDriveAsk`, `DrivenSlot`, `reading_in_units` - a drag of a body a joint places, turned into the drive of a slot, held within its limits
- `stay_where_solved` - every component written where the last solve left it, the pull of the step that lets a drive or a relation go
- `drag_lead`, `Grab`, `DragLead` - what a drag of a body leads in an assembly context, read from the records alone
- `drive_sweep`, `SweepAsk`, `DriveSweep` - the range a drive is swept over when a slot's motion is played
- `limits_reached`, `LimitReached`, `LimitEnd` - the slots of a joint standing at one of their limits
- `DragSnap`, `DragSnap::amount`, `DragSteps` - the snap of an amount dragged by the hand to the grid or the turn step
- `as_built_hold`, `WorldFrames` - the arrangement of the two ends of a joint held as built
- `side_between` - the side a joint aligned between two world frames meets on, the rule the operation writes and a tool shows before Enter
- `side_reanchored`, `SideSeen`, `Reanchored` - the side a joint meets on with one end anchored anew, its connector's facing, offsets and turn kept, as the operation decides it
- `side_in_effect`, `side_choice` - the side a joint stands on (decided, else the one the last solve laid it on), and
  the solver's side as a side a joint holds
- `level_in`, `LevelAsk` - the component of an assembly a joint, a mate or a grounding joins at; `component_worked_in` - the component at the end of the context path, the root at the root; `assembly_worked_in` - that component when it is an assembly; `assembly_at` - a component when it is an assembly, else the assembly holding it; `owner_at_level` - the component a body is selected as in the assembly worked in, by the component it stands for; `part_under` - the part whose body an anchor of a connector stands on; `on_still_geometry` - the refusal of a joint end on a part a joint moves inside its owner, at the click and in the solve; `context_candidates` - the components of other assemblies that may be brought into the context of a part
- `seen_in_parent`, `placed_toward` - where a component stands in its parent, and where the numbers of its gizmo (turns, and its origin given or carried by the turn) put it
- `mirror_image`, `MirrorImage` - where a part mirrored through a plane stands and how its shape is reflected
- `GROUP_FEWEST` - the fewest parts a group mate holds
- `frozen_by_break` - how many readers a break of an external reference freezes: sketches seated on a datum plane, axes turned onto a datum axis, nodes building from a sketch of another component taken onto a copy of it in their part (a datum of an assembly standing on it is left red, not frozen)
- `ties_of` - the references that tie a component to a part outside it (a sketch read is none: the body is carried onto it), what a move of it by hand asks about ("Unlink?"); a component deleted freezes the readers of its geometry in other components first
- `faces_read` - the faces of bodies an extrusion, a sweep or a loft takes or runs up to, which it may read on another part through an external reference: the one list of faces the rebuild reads; the check and the references read it with the tool body of a boolean beside it
- `recorded_world` - where a record stands in the world by the places the document holds, not as the last solve placed it
- `flat_edge` - an edge of a body laid into a plane: exact as a line or a circle about the normal, a spline within the
  sag of the mesh otherwise; `line_named` - the line of an edge by its name; `edges_on`, `lines_on` - the one rule of which edges lie on a face (those the kernel lists
  with the face on a side); `flat_edge_named`, `BodyDrawn` - an edge of a body drawn laid by its name; `face_outline` (exact edges, not the triangle border `qymcad_mesh` lays), `FaceDrawn`, `FaceLaidOn` - the outline of a flat face laid in a plane as the
  region of its edges (outer loop and holes, each curve tagged with its edge), read off the body as it is drawn, so a
  body of the rebuild and a copy drawn from its bytes are read alike
- `sketch_spots`, `SketchSpots`, `SketchSpot` - THE places of holes picks of one sketch make: a lone point its place, a whole circle drawn its centre and diameter, the sketch picked whole every lone point (`SketchRec::lone_points`) and every circle drawn of it; each place once, a point at a circle standing for the circle; refused with `RunsRefused` (`RunsRefused::NotASpot` for a curve of another kind, a text or a contour)
- `sketch_runs`, `RunsAsk`, `RegionRuns`, `sketch_picked` (the sketch a pick is of), `SketchRead`, `SketchRuns`, `SketchRun`, `RunsRefused`, `run_of_curve` - THE curves of a sketch as the CAD reads them now, in runs: a curve picked its run of curves end to end (`run_of_curve`, the one rule of a curve clicked), a contour its outer loop or that with the loops of what stands inside it (`RegionRuns`), a text the loops of its letters, every curve as laid, with where the plane of the sketch stands in the world
- `holes_along`, `HolesAsk`, `HolesFound`, `HolesFound::by_diameter`, `HoleGroup`, `RoundHole`, `HoleEnd`, `HoleMouth`, `HoleStep`, `LeftHole`, `LeftOut` - THE round holes of a body drawn along a way: cylindrical faces along it with the material outside, the halves of one wall one hole, a wall going round no more than half a turn (a notch, the end of a slot, the rounded corner of a pocket) and a bore with a flat in it none, the diameter off the kernel's circle of the rim, the mouth (plain, through a countersink, on the floor of a wider step, that step marked over it) and the end (through, flat floor, the point of a drill) read off the faces beyond the rims; the round faces left out with why (tilted, opening only below)
- `seen_world`, `seen_pick`, `seen_face`, `seen_line` - where a record of a component is seen in the world (solved, else typed), a picked element as a reference keeps it (its name and place, and the one-element reference of it), and where a line of a sketch is seen in the world; `seen_pattern_line`, `seen_body_axis` - the line an axis of a pattern of components stands on now (a fixed line, a datum axis, a line of a sketch, an edge, a round face or two vertices of a body), what the mirror and the clones of a sub-assembly lay their patterns by
- `offset_plane`, `OffsetFrom`, `OffsetBy`, `OffsetLaid` - where a datum plane offset and tilted from a base stands
- `datum_base_refusal`, `DatumBase`, `DatumOn` - whether picked body geometry can carry a datum
- `datum_where_it_stands` - the change of a datum to numbers at the place the last rebuild gave it, in its part: the answer "a plane here" to a datum whose support is gone
- `sketch_problem`, `dimension_measure`, `held_points` - the one translation of a sketch into its solver problem, what a dimension of a kind measures, and the points no solve moves (its frame, what a projection or an offset lays, a fixed point)
- `solved_copy`, `CopyRead` - a sketch as its constraints place it, the record untouched: what the rebuild builds the nodes reading a sketch from; nothing at once for a sketch its settle left standing solved
- `SolvedMarks`, `OpsSettle::solved_marks` - the sketches the settles left standing solved, shared with the rebuild
- `sketch_standings`, `SketchStandings`, `ConstraintStandings`, `ConstraintStandings::of`, `ConstraintStanding`, `sketch_freedom`, `SketchFreedom`, `FreedomAnswer`, `as_reference`, `AsReference` - the standing of every constraint, the freedom of a sketch, whether a dimension can be made a reference
- `repeated_pins`, `RepeatedPins` - the points of a sketch pinned more than once
- `shape_refusal`, `tie_held`, `dimension_laid_as`, `dimension_standing`, `dimension_misfit` - what a sketch tool asks before Apply: may this shape be drawn, does the sketch hold this tie already, how a new dimension would be laid
- `least_distance`, `curve_distance_places`, `SketchApart` - the least distance between two points or curves of a sketch and where it is measured
- `farther_end`, `LineFrom` - the end of a line a distance from a straight is measured at
- `tangency`, `TouchPair`, `Tangency` - the constraints that make two curves of a sketch touch
- `corner_pairs`, `CornerPairs`, `CornerPairs::passed_over`, `CornerPair` - the corners a set of picked curves makes, paired in pick order
- `curves_ending_at`, `ends_of`, `EndIds`, `EndIds::has` - the sides of a corner at a point: the curves of the sketch ending there, a construction line left out; the ends of a curve in the order it runs, and whether a point is one of them
- `corner_limit`, `CornerLimit` - the largest size a set of corners takes
- `reference_point` - the point a reference place of a sketch holds already
- `stitched_points` - how many points a stitch within a distance would make one, the ends of curves by the origin made one with it, counted with the numbers and the solver given as the stitch takes its pairs: only those after which a sketch that solved still solves
- `trail_crosses` - whether a fence trail crosses a curve of a sketch
- `step_cuts` - how many curves a step of a fence trail crosses (the step given as a segment): the pieces it cuts there, told as "Segments trimmed: n"
- `follows_body`, `curve_follows_body`, `carries`, `carried_with`, `holds_still` - whether a sketch point or curve follows its body, whether a drag of it carries a shape, the points it carries, and whether no solve moves a point (the frame, a layer, a pin)
- `deleted_said` - the phrase said once a delete of sketch items is done
- `shape_lines`, `corner_lines`, `offset_lines`, `offset_side`, `trim_lines`, `extend_lines`, `SheetLine`, `SheetLine::of_curve`, `text_place`, `text_lines` - the ghost lines a sketch tool draws before the click, laid by the write's own geometry; where a text is written and its outlines laid there (the one read of a text's place, for the scene, the contours of letters and the ghosts)
- `break_marks`, `extend_marks`, `SheetMark`, `MarkKind` - the marks of where a break cuts and where an extension pulls and lands
- `draw_ties`, `TieMark`, `TieKind` - the ties a drawing would lay, with where each badge stands
- `rename_request`, `rename_item_request`, `ShownName` (a rename carries the window's names of the records beside it, and one that reads as them is refused), `delete_request`, `built_on`, `drop_request`, `TreeDrop`, `DropZone`, `visibility_request`, `reseat_request`, `seat_on`, `sketch_paste_request`, `SketchLanding` - the requests of a row of the tree: rename, delete of records (a datum plane, axis or point by the node that holds it) and of a piece of a split (and what goes with it), drop, show or hide, move a sketch to another plane, the seat a sketch of a part takes on a plane, paste a sketch (onto a plane picked at the paste)

## Must not
- depend on egui, eframe, wgpu, `qymcad-words`, the session or the kernel implementation
- write words for the person: a refusal is a `Refusal` carrying a `Phrase`
- change the document outside `run`, the body the session hands to the history
- hold a second check of an input: a tool, a preview and the write ask `Operation::refusal`
- spawn threads: work that waits goes through `qymcad-threads`
