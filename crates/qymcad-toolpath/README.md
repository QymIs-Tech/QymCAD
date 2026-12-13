# qymcad-toolpath

Layer: 2 toolpath

## Owns
The language of a toolpath and the strategies that write it, before any controller is told. A `Move` is one move of a cutter in the frame of its setup - a rapid, a straight feed or an arc in the XY plane (a helix where Z changes along it) - with its `MoveKind` (rapid, cut, plunge, ramp, lead-in, lead-out, retract) and the `FeedRef` it runs at; a `Toolpath` is the moves of one operation and the `FeedTable` they name, written only by a `ToolpathWriter`, which refuses a fed move from an unknown place, an arc whose ends are off one circle and a whole turn in one move. A `Program` is the steps of one file - notes, tool changes, the spindle, the coolant, the feeds, dwells, moves and drilling cycles (`G81`, `G82` with a pause, `G83`, `G73` in their shape, spelt out once by `DrillCycle::spelt_out` for the post and for the drawing) - written only by a `ProgramWriter`, which refuses a cut with no tool or with the spindle stopped. The crate owns the rates a program names (`Feed` in mm/min, `SpindleSpeed` in turns per minute), the flat end mill, the twist drill and the tool number, the four heights of an operation with the one division of a depth into passes (`Heights::levels`), the step down and the leads, and the 2D profile (`ProfileJob::toolpath`): chains of exact plane curves offset by the one offset of `qymcad-curve2`, cut outside, inside, on, left or right of them, climb or conventional, level by level, entered and left by straight or arc leads checked against the part. It owns the drilling of holes (`DrillJob::cycles`): the holes ordered by the shortest way found - the nearest first, then passes of 2-opt - and cut into cycles of one level. Lines and arcs reach the post as lines and arcs. It owns the work offset of a setup (`WorkOffset`, from `G54`), kept by the CAM section and written by the post.

## Doors
- `Move::new`, `Move::kind`, `Move::motion`, `Move::to`, `MoveKind`, `Motion`, `Motion::to`, `Motion::shape`, `Motion::feed`, `MotionShape`, `ArcTo`, `ArcTo::curve` - one move, what it does for the cut and how it goes; an arc move read as the exact plane arc it runs on
- `FeedRef`, `FeedTable`, `FeedTable::feed` - the feed a move names and the table it is read from
- `ToolpathWriter::new`, `ToolpathWriter::push`, `ToolpathWriter::at`, `ToolpathWriter::finish`, `Toolpath`, `Toolpath::feeds`, `Toolpath::moves`, `Toolpath::legs`, `Leg`, `Start` - the moves of one operation, written move by move with where the cutter stands, read back with where each move starts
- `PocketJob`, `PocketJob::toolpath`, `PocketRefusal` - THE 2D pocket: a region (an outline less its islands) cleared level by
  level along rings of the region shrunk by the cutter's radius and every stepover (`Region::shrunk`), innermost first;
  a stepover up to the radius clears every place the cutter reaches
- `DrillJob`, `DrillJob::cycles`, `HoleAt`, `shortest_order`, `way_length` - THE drilling of holes: the holes ordered by the shortest way found (the nearest first, then 2-opt), cut into cycles of one level; a cycle spelt out once for the post and for the drawing of its path
- `Toolpath::drawn`, `Leg::laid`, `DrawnRun`, `RunKind`, `RunKind::of` - THE drawing of a path: a move laid as points (an arc within a
  sag, its Z run along its turn, its ends the move's own), the path as runs of one kind of motion (rapid, cut, lead,
  plunge) joined end to end
- `ProgramWriter::new`, `ProgramWriter::note`, `ProgramWriter::tool_change`, `ProgramWriter::spindle`, `ProgramWriter::coolant`, `ProgramWriter::dwell`, `ProgramWriter::toolpath`, `ProgramWriter::drill`, `ProgramWriter::finish`, `Program`, `Program::steps`, `Step` - the steps of one file, written with the state of the machine held
- `ToolChange`, `Spindle`, `SpindleTurn`, `Coolant`, `Dwell`, `Dwell::new`, `Dwell::time`, `DrillCycle::new`, `DrillCycle::spec`, `DrillCycle::strokes`, `DrillCycle::spelt_out`, `DrillCycle::toolpath`, `CycleMove`, `DrillSpec`, `Peck`, `Peck::step`, `CycleReturn` - the steps of a program besides the moves
- `Feed::new`, `Feed::mm_per_min`, `SpindleSpeed::new`, `SpindleSpeed::rpm` - the rates a program names, above zero
- `FlatEndMill::new`, `FlatEndMillSize`, `FlatEndMill::diameter`, `FlatEndMill::radius`, `FlatEndMill::flutes`, `FlatEndMill::flute_length`, `TwistDrill::new`, `TwistDrillSize`, `TwistDrill::diameter`, `TwistDrill::tip_length`, `TwistDrill::flute_length`, `ToolDiameter::new`, `ToolDiameter::length`, `ToolNumber::new`, `ToolNumber::get` - the cutter of a 2D strategy, the diameter a tool change carries and the number a controller knows a tool by
- `Heights::new`, `HeightsSpec`, `Heights::clearance`, `Heights::retract`, `Heights::top`, `Heights::bottom`, `Heights::depth`, `Heights::levels` - the four heights of an operation and THE division of its depth into passes
- `WorkOffset::new`, `WorkOffset::FIRST`, `WorkOffset::index`, `WorkOffset::whole` - the offset of the controller (`G54`, ...) that holds the zero of a setup, one value for the setup that keeps it and the post that writes it
- `StepDown::new`, `StepDown::length`, `Stepover::new`, `Stepover::fits`, `Stepover::length`, `LeadSize::new`, `LeadSize::length`, `Lead`, `Leads` - the step down and the leads of a pass, the stepover of a pocket
- `ProfileJob`, `ProfileJob::toolpath`, `Side`, `Direction` - THE 2D profile of chains of plane curves
- `InputRefusal`, `MoveRefusal`, `ProgramRefusal`, `ProfileRefusal` - why a value, a move, a step or a profile was not taken; each says itself through `Said`

## Must not
- offset, intersect or lay a plane curve itself: a chain is offset by `qymcad_curve2::Contour::offset_joined`, the band the leads are checked against by `qymcad_curve2::Curve::offset`, a meeting is `qymcad_curve2::Curve::meet`, a distance `qymcad_curve2::Contour::distance_to`, every point of a curve `qymcad_curve2::Curve`
- write G-code or know a controller: the words `G0`..`G3`, `M3`, a comment mark, a line number are the post's
- hold words for the person: refusals say themselves through `Said`; a note and a tool's description are a `DisplayName`
- depend on the document, the kernel, egui, eframe, wgpu, `qymcad-words` or a crate of a higher layer
- start a thread or hold a global
