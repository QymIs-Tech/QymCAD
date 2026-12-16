# qymcad-toolpath

Layer: 2 toolpath

## Owns
The language of a toolpath and the strategies that write it, before any controller is told. A `Move` is one move of a cutter in the frame of its setup - a rapid, a straight feed or an arc in the XY plane (a helix where Z changes along it) - with its `MoveKind` (rapid, cut, plunge, ramp, lead-in, lead-out, retract) and the `FeedRef` it runs at; a `Toolpath` is the moves of one operation and the `FeedTable` they name, written only by a `ToolpathWriter`, which refuses a fed move from an unknown place, an arc whose ends are off one circle and a whole turn in one move. A `Program` is the steps of one file - notes, tool changes, the spindle, the coolant, the feeds, dwells, moves and drilling cycles (`G81`, `G82` with a pause, `G83`, `G73` in their shape, spelt out once by `DrillCycle::spelt_out` for the post and for the drawing) - written only by a `ProgramWriter`, which refuses a cut with no tool or with the spindle stopped. The crate owns the rates a program names (`Feed` in mm/min, `SpindleSpeed` in turns per minute), the flat end mill, the twist drill and the tool number, the four heights of an operation with the one division of a depth into passes (`Heights::levels`), the step down and the leads, and the 2D profile (`ProfileJob::toolpath`): chains of exact plane curves, each with the side the cutter runs on (`SidedChain`), offset by the one offset of `qymcad-curve2`, cut outside, inside, on, left or right of them, climb or conventional, level by level, entered and left by straight or arc leads checked against the part; an end mill sinks to a level down a ramp of 3 degrees along the closed loop it cuts next, with no lead before it, a cutter that cuts at its point straight down at the end of its lead (`Entry`). It owns the drilling of holes (`DrillJob::cycles`): the holes ordered by the shortest way found - the nearest first, then passes of 2-opt - and cut into cycles of one level. Lines and arcs reach the post as lines and arcs. It owns the work offset of a setup (`WorkOffset`, from `G54`), kept by the CAM section and written by the post. It owns the cutters a library keeps (`CutterShape`: flat, ball, bull nose, V-bit, chamfer, drill, each checked by its rules, with its class of cutting data and the jobs it serves) and the one door of the feeds and speeds of a cutter in a material on a machine (`cutting_rates`): the spindle asked as a cutting speed, a share of the highest or as typed, the chip per tooth of the material at the diameter thickened for a narrow cut and thinned for a deep one, everything held by the machine and what was held said. It owns the work read back without a machine: the way every move goes (`Course`), the lowest a cutter of any tip passes over a point as it is swept along it (`Sweep3`), the material a block keeps after its cuts, a height a cell (`BlockLeft`), a body laid on the same cells to be held against a cut, and the programmed time of a path with the place of the cutter at any moment of it (`Clocked`).

## Doors
- `Move::new`, `Move::kind`, `Move::motion`, `Move::to`, `MoveKind`, `Motion`, `Motion::to`, `Motion::shape`, `Motion::feed`, `MotionShape`, `ArcTo`, `ArcTo::curve` - one move, what it does for the cut and how it goes; an arc move read as the exact plane arc it runs on
- `FeedRef`, `FeedTable`, `FeedTable::feed` - the feed a move names and the table it is read from
- `ToolpathWriter::new`, `ToolpathWriter::push`, `ToolpathWriter::at`, `ToolpathWriter::finish`, `Toolpath`, `Toolpath::feeds`, `Toolpath::moves`, `Toolpath::legs`, `Leg`, `Start` - the moves of one operation, written move by move with where the cutter stands, read back with where each move starts
- `PocketJob`, `PocketJob::toolpath`, `PocketRefusal` - THE 2D pocket: regions (each an outline less its islands), one after another, cleared level by
  level along rings of the region shrunk by the cutter's radius and every stepover (`Region::shrunk`), innermost first,
  entered down a ramp round the ring it begins at and passed from ring to ring across the floor it cleared; a stepover
  up to the radius clears every place the cutter reaches
- `DrillJob`, `DrillJob::cycles`, `HoleAt`, `shortest_order`, `way_length` - THE drilling of holes: the holes ordered by the shortest way found (the nearest first, then 2-opt), cut into cycles of one level; a cycle spelt out once for the post and for the drawing of its path
- `Toolpath::drawn`, `Leg::laid`, `DrawnRun`, `RunKind`, `RunKind::of` - THE drawing of a path: a move laid as points (an arc within a
  sag, its Z run along its turn, its ends the move's own), the path as runs of one kind of motion (rapid, cut, lead,
  plunge) joined end to end
- `Leg::course`, `Course`, `Course::at`, `Course::height`, `Course::length`, `Helix::new`, `Helix::at`, `Helix::height` - THE way a move goes: where the
  cutter stands a share along it and how long it is, read by the picture, the time, the simulation and a post that
  spells an arc out
- `Sweep3::new`, `Sweep3::upto`, `Sweep3::lowest_over`, `Sweep3::bounds`, `Sweep3::reaches_at`, `Reach` - a cutter swept along a move or a share
  of it, read exactly over one point of the plane: the lowest its bottom passes there
- `CutterShape::swept`, `CutterSwept`, `CutterSwept::over`, `CutterSwept::outline`, `Bottom` - a cutter as the stock sees it: its radius, how its
  bottom rises off the axis, and the outline it is drawn by
- `BlockLeft::whole`, `BlockAsk`, `BlockLeft::cut`, `BlockLeft::height`, `BlockLeft::tiles`, `BlockGrid`, `CellAt`, `HeightTile`, `CutDone`, `BlockRefusal` - THE
  material left of a block: a height a cell, its tiles shared by every copy a cut did not lower
- `BlockLeft::standing`, `BlockLeft::drawn_in`, `BlockLeft::with_cells_of`, `BlockLeft::met` - a body on the grid of a block read off its triangles,
  drawn in from its walls by how far the triangles stray, and how deep a cutter swept goes into it, nothing taken off
- `AxisFeeds` - how fast the axes of a machine go: its rapids, its fastest feed
- `Toolpath::clocked`, `DrillCycle::clocked`, `Clocked`, `Clocked::total`, `Clocked::starting`, `Clocked::at`, `Moment`, `Stretch`, `Spent` - a path
  against the clock: how long it takes and where the cutter stands at a time
- `ProgramWriter::new`, `ProgramWriter::note`, `ProgramWriter::tool_change`, `ProgramWriter::spindle`, `ProgramWriter::coolant`, `ProgramWriter::dwell`, `ProgramWriter::toolpath`, `ProgramWriter::drill`, `ProgramWriter::finish`, `Program`, `Program::steps`, `Step` - the steps of one file, written with the state of the machine held
- `ToolChange`, `Spindle`, `SpindleTurn`, `Coolant`, `Dwell`, `Dwell::new`, `Dwell::time`, `DrillCycle::new`, `DrillCycle::spec`, `DrillCycle::strokes`, `DrillCycle::spelt_out`, `DrillCycle::toolpath`, `CycleMove`, `DrillSpec`, `Peck`, `Peck::step`, `CycleReturn` - the steps of a program besides the moves
- `Feed::new`, `Feed::mm_per_min`, `SpindleSpeed::new`, `SpindleSpeed::rpm` - the rates a program names, above zero
- `FlatEndMill::new`, `FlatEndMillSize`, `FlatEndMill::diameter`, `FlatEndMill::radius`, `FlatEndMill::flutes`, `FlatEndMill::flute_length`, `FlatEndMill::reaches`, `TwistDrill::new`, `TwistDrillSize`, `TwistDrill::diameter`, `TwistDrill::tip_length`, `TwistDrill::flute_length`, `TwistDrill::reaches`, `ToolDiameter::new`, `ToolDiameter::length`, `ToolNumber::new`, `ToolNumber::get` - the cutter of a 2D strategy and whether its flutes reach a depth, the diameter a tool change carries and the number a controller knows a tool by
- `CutterShape` (`CutterShape::class`, `CutterShape::serves`, `CutterShape::diameter`, `CutterShape::cuts_at_centre`, `CutterShape::flutes`, `CutterShape::refused`, `CutterShape::flat_end_mill`, `CutterShape::twist_drill`), `RoundTipSize`, `BullNoseSize`, `ConeSize`, `DrillSize`, `CutterClass`, `CutterUse` - the cutters a library keeps: flat, ball, bull nose, V-bit, chamfer, drill, their sizes checked, their class of cutting data and the jobs they serve
- `cutting_rates`, `CuttingAsk`, `CuttingPlan`, `CuttingRemark`, `CuttingRefusal`, `MaterialCutting`, `CutterMaterial`, `SpindleIntent`, `ChipLoadPoint`, `MachineLimits`, `SpindleLimits`, `Engagement` - the one door of the feeds and speeds of a cutter in a material on a machine
- `ToolRecord`, `ToolRecord::refused`, `MaterialRecord`, `MaterialRecord::problem`, `MaterialFamily`, `RecordName`, `RecordName::shown`, `MaterialCutting::problem`, `MaterialProblem`, `SpindleIntent::sound` - the cutter and the material as a library and a document keep them, and their check; the name a record of a resource file is shown by
- `Heights::new`, `HeightsSpec`, `Heights::clearance`, `Heights::retract`, `Heights::top`, `Heights::bottom`, `Heights::depth`, `Heights::levels` - the four heights of an operation and THE division of its depth into passes
- `WorkOffset::new`, `WorkOffset::FIRST`, `WorkOffset::index`, `WorkOffset::whole` - the offset of the controller (`G54`, ...) that holds the zero of a setup, one value for the setup that keeps it and the post that writes it
- `StepDown::new`, `StepDown::length`, `Stepover::new`, `Stepover::fits`, `Stepover::length`, `LeadSize::new`, `LeadSize::length`, `Lead`, `Leads` - the step down and the leads of a pass, the stepover of a pocket
- `ProfileJob`, `ProfileJob::toolpath`, `SidedChain`, `Side`, `Direction`, `Entry` - THE 2D profile of chains of plane curves, and how its cutter gets down to a level
- `InputRefusal`, `MoveRefusal`, `ProgramRefusal`, `ProfileRefusal` - why a value, a move, a step or a profile was not taken; each says itself through `Said`

## Must not
- offset, intersect or lay a plane curve itself: a chain is offset by `qymcad_curve2::Contour::offset_joined`, the band the leads are checked against by `qymcad_curve2::Curve::offset`, a meeting is `qymcad_curve2::Curve::meet`, a distance `qymcad_curve2::Contour::distance_to`, every point of a curve `qymcad_curve2::Curve`
- write G-code or know a controller: the words `G0`..`G3`, `M3`, a comment mark, a line number are the post's
- hold words for the person: refusals say themselves through `Said`; a note and a tool's description are a `DisplayName`
- depend on the document, the kernel, egui, eframe, wgpu, `qymcad-words` or a crate of a higher layer
- start a thread or hold a global
