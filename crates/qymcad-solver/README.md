# qymcad-solver

Layer: 2 solvers

## Owns
The constraint solvers of the program: one for sketches and one for assemblies. Neither knows a document type: a problem
is built by a translator elsewhere and carries opaque keys that come back in the answer unchanged. An answer is a
solution together with a verdict, and the solved geometry is reached only through the verdict, so a caller cannot apply
an answer without being told whether it holds. Freedom is judged by the rank of the constraint Jacobian. The same
request
gives the same bits on any number of threads, because every independent part is solved alone and the answers are put
together in the order of the parts. Besides the solves the crate answers what a sketch is: the freedom left, the
redundant and the contradictory constraints, the residual of each constraint, the freedom one constraint takes, what a
constraint measures where the points stand, where two curves touch and between which two points their least distance
runs (what a dimension is drawn between). For an assembly it owns the one table of joint kinds and their slots, the
freedom of every body of a group, and the side a joint lays its frames by when the bodies stand as they are. Both
solvers run on the Levenberg-Marquardt engine and the rank elimination of `qymcad-math`, and read curves through
`qymcad-curve2`.

## Doors
Sketch, solving:
- `sketch::solve` - THE SKETCH SOLVE DOOR: the points and circle radii placed so the constraints hold, part by part
  (called by the translator)
- `sketch::KeptLayout`, `KeptLayout::solve`, `KeptLayout::solve_touched`, `sketch::Touched` - the same solve of a problem solved again and again, keeping its split; told what a step touched, it poses the parts touched alone and answers the others from the last solve
  into parts for a problem of its shape and the answer of every part across problems of another shape: a part a change
  did not touch is answered from it
- `sketch::SketchProblem`, `PointKey`, `ConstraintKey`, `PointVar`, `RadiusVar`, `Fixedness` - the sketch as the solver
  sees it, with its opaque keys
- `sketch::SolverConstraint`, `KeyedConstraint`, `Role`, `CurveVar`, `LineKeys`, `ArcKeys`, `EllipseKeys`,
  `EllipseSpan`, `SplineVar`, `DistanceAxis`, `Rim`, `RimSide`, `Touch` - every constraint kind the solver holds and the
  curves it names
- `sketch::SolveRequest`, `Drag`, `SizeHold`, `Budget` - what a solve is asked: a drag, what a free circle keeps, the
  steps and the clock
- `sketch::SketchSolution`, `SketchResult`, `SolveVerdict`, `SolvedGeometry`, `Reading`, `ReadValue`, `PartReport`,
  `PartOutcome`, `PartOutcome::reads_residual`, `PartFailure`, `PartId`, `SketchRefusal` - the answer, reached through its
  verdict, part by part (a part a drag left untouched has no residual read)
- `sketch::part_holding`, `sketch::solve_part`, `PartPlaces`, `SketchSize`, `SketchSize::of` - one part of a sketch
  alone, solved as the whole solve would

Sketch, diagnosing and measuring:
- `sketch::diagnose`, `sketch::DiagnosisMemo`, `Diagnosis`, `Freedom`, `ConflictSet` - the freedom left, the free
  points and the free radii of circles (`Diagnosis::free_radii`), the redundant and the contradictory constraints at a solution, remembered part by part
- `sketch::diagnose_standing`, `sketch::checks_standing`, `sketch::conflicts_standing` - the same where the sketch
  stands; the checks without the conflicts, the conflicts alone
- `sketch::residuals`, `sketch::residuals_standing`, `ConstraintResidual` - the residual of each constraint
- `sketch::freedom_taken` - the freedom one constraint takes from its part
- `sketch::measure` - what a constraint measures where the points stand: a reference dimension's reading
- `sketch::touching_places`, `CurvePair`, `TouchPlaces` - where two curves touch, or would
- `sketch::distance_ends`, `CurvesApart`, `sketch::least_apart`, `SidesApart`, `DistanceSide`, `DistanceEnds` - the two
  ends of a least distance, from a curve of the sketch or a curve drawn apart from it
- `sketch::constraint_rows`, `sketch::constraint_rows_at`, `RunAt`, `ConstraintRows`, `Unknown` - the rows and Jacobian of the constraints where the sketch
  stands

Assembly:
- `assembly::solve` - THE ASSEMBLY SOLVE DOOR: bodies placed so their joints hold, group by group, a pulled body led
  (called by the rebuild)
- `assembly::AsmProblem`, `AsmRequest`, `Pull`, `BodyKey`, `MateKey`, `AsmBody`, `Anchoring`, `Anchor`,
  `RollKnowledge` - the assembly as the solver sees it, with its opaque keys
- `assembly::Mate`, `WidthMate`, `Relation`, `SlotRef`, `Drive`, `Amount`, `Amount::of`, `TurnUnit`, `Bounds`, `Limits`,
  `Tangency`, `Contact`, `Side` - joints, width mates and relations between slots (gear, rack, screw); an amount of a
  slot from a number, its turn in degrees or radians
- `assembly::AsmSolution`, `AsmResult`, `AsmVerdict`, `GroupReport`, `Violation`, `SlotReading`, `PullOutcome`,
  `AsmRefusal` - the answer, reached through its verdict, group by group
- `assembly::SolveSteps` - whether the run of a group's solve whose poses were kept settled within its steps
- `assembly::SolveStart` - whether a group's solve started from the poses its bodies stood at or from a guess, one
  pose not being a finite number
- `assembly::JointKind`, `JointKind::free_dof`, `JointKind::slot`, `JointKind::slot_frame`, `JointKind::frees`, `Slot`,
  `SlotIndex`, `AxisIndex`, `SlotMotion`, `SlotFrame` - THE ONE TABLE of joint kinds: the freedom each leaves and what
  each slot moves, a slider along the axis of its first anchor it is given
- `assembly::group_freedoms`, `BodyFreedom` - how many freedoms the joints leave every body of a group
- `assembly::nearest_side`, `WorldFrames` - the side of a joint nearest to how the bodies stand
- `assembly::joint_rows`, `JointRows`, `BodyUnknown`, `Motion` - the rows and Jacobian of the joints where the bodies
  stand

Every verdict and refusal (`SolveVerdict`, `PartFailure`, `SketchRefusal`, `AsmVerdict`, `PullOutcome`, `AsmRefusal`)
says itself through `Said`.

## Must not
- know a document, a record or an id: problems carry opaque keys
- take its threads from anywhere but the one `ThreadBudget` the request carries
- depend on egui, eframe, wgpu, `qymcad-words`, the kernel or a crate of a higher layer
- hand out solved geometry without its verdict
