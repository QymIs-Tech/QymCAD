# qymcad-cam

Layer: 4 modules

## Owns
The data of the Machining: what the CAM keeps of a document and the pure check and write of every change of it. A
`CamSection` holds the parts brought in, each a copy of a shape of the CAD (`ImportedPart`): where it came from
(`PartSource`: the component and the body, or the sheet a sketch cuts with its thickness, `SheetSource`), the name of its part when it came, its `Fingerprint` (the recipe key of the
node that left the body and the digest of its exact shape), how many times it was brought in and where its part stood in
the world of the CAD when it last came, its copy laid there or beside the parts before it (`ImportedPart::laid_by`),
and its convex outlines: seen from above, which a stock turned on the table is measured by, and along its own axes
(`OwnOutlines`), which a round bar is measured by however the copy lies. The person lays one copy
again on its own (`imported.rs`: `ImportedPart::laid` by a `Lay` - tipped over onto another side about X or Y and
left resting on the table at the height it lay, moved along the table and turned about the upright line through
`ImportedPart::middle`, a point of the copy that stays on it however it turns; `ImportedPart::laid_drawn` rests and
measures a copy tipped over by its points as drawn, `LayAsk::drawn`, where the outline alone holds it by a prism), and
how far it was turned and tipped
(`ImportedPart::turned`, `ImportedPart::tipped`) is kept, so a part brought in again is laid as far again; a part turned
in the CAD is a change to bring in, one not turned is none.
Its invariants - one part per source in the CAD (`SourceOf`: a body, a sketch), ids
never given twice, one side file per copy named by `copy_name` - are held by `apply`, the one door that changes a
section. An operation (`CamOp`: bring bodies in as one step, bring one in again, take one out, lay one again) is checked and applied
purely and gives the change of the add-on's section of the document (its main bytes and the side files it puts and
drops), so the Machining runs it as one undo step. `drift` tells a part changed in the CAD from one only rebuilt, from
its fingerprint and what is seen of its source now. The main bytes of the section carry a version of their own
(`SECTION_VERSION`), so a change of the CAM's data never raises the schema of the document. A part keeps how far its
copy reaches where it is laid (`PartExtent`, measured when it is brought in). A `Setup` machines parts of the section:
its stock (`Stock`: the box of its parts grown by `Margins` - one on the sides, one over the top, one under the
bottom -, a box of its own sizes the parts stand in (`FixedBox`), a round bar standing up or lying along X or Y
round the outline of the parts, about their middle where it is wide enough there (`RoundBar`), a body of the CAD brought in as a copy the setup does not machine (`BodyStock`),
or what a setup before it leaves (`RestStock`); each laid in the axes of the setup as a box and a form, `StockForm`),
where its zero stands (`ZeroAt`: one of the 27 points of the box of its stock, `BoxPoint`, or a point picked on a part
and kept in the frame of its copy, `PartPoint`), its `WorkOffset` and where on the table it lies (`TablePlace`: from
the middle of the table, and a turn about its Z). The machine and the controller the programs are written for are the
project's, one for every setup (`CamSection::project_kit`, chosen by `RecordOp::ChooseKit`): a `SetupKit`, a controller
of the shelf by its id (`Unbound`) or a copy of the machine and of its controller kept in two side files of the section
(`Copied`, named by `kit_name` and the time the copy was taken) - written from the bytes asked (`KitAsk`, `KitBytes`)
and taken again only when the bytes differ. A setup of an older project may hold a kit of its own, by which it is
written (`CamSection::kit_in` says whose it is, `KitHeld`) until a machine is chosen for the project; the first setup
of a project with no kit brings the one worked with (`SetupAsk`). A setup cuts its parts from
their top, from their bottom (the parts turned over about X) or from the side a flat face of a part turns from, that
face set down on the table (`SetupSide`, `FaceDown`): the measure of a setup carries its axes
(`SetupLaid::frame`), and every path, hole and height is read in them (`SetupLaid::in_setup`, `SetupLaid::stock_top`).
`CamSection::measured` is the one measure of its stock and zero. A `CamOperation` belongs to a setup, names the tool it
cuts with in the table of tools of the section (`CamTool`: its number, a `qymcad_toolpath::ToolRecord` and where it came
from, `ToolOrigin`; two of one number and one cutter are one, `CamTool::same`; one number is one cutter, the number of
another refused and a cutter asked under it given the next free one, `CamSection::numbered`) and keeps what it was asked with, its coolant and the turn of its spindle among it (`CamOperation::turn`, `OperationInput::turn`); it is
asked as an `OperationDraft` with its tool whole, which the operation that adds it finds in the table or puts in. A
section of version 3 or 4, whose operations held their own cutters, is read with every cutter folded into the table,
numbers kept, two cutters of one number among them (`CamSection::number_shared`): the curves an operation runs along are one record whatever they
were picked on (`CurvesTaken`: their plane in the frame of the part, their runs, and the copy or the sketch they came
from, `CurvesFrom`; chains and islands of an older file are read into it). The 2D contour (`ContourRecord`) runs along
such takings, one part or several, all at one level of the setup, a hole taken with its outline cut on the other side
and first, a run of a sketch that does not close beside it, on its left or its right; it keeps its side, heights from their references, step, rates and
direction (`qymcad_toolpath::Direction`), how the radius of the cutter is told to the controller along its walls
(`qymcad_toolpath::Compensation`: in the computer, in the control, by the wear, by the wear turned round), how the
cutter goes from one level of a loop to the next (`qymcad_toolpath::Between`: up and down again, or on round it), the
stock left on the walls, what a finishing pass takes, how far under the bottom it cuts (`OpHeights::deeper`), the tabs that hold the part (`OpTabs`), and how the cutter gets in and out: its way down (`OpEntry`), its lead-in and its lead-out (`OpLead`), the place it begins at, in the frame of the copy picked on (`PartPoint`), what is done at inner corners; a pocket and a slot keep their way down too, a pocket and flat areas the leads of the loops along their walls (`OpLeads`), and a pocket, a slot, flat areas, an engraving and a facing how they go from level to level
(`PocketRecord::between`, `SlotRecord::between`, `FlatsRecord::between`, `EngraveRecord::between`,
`FaceRecord::between`); the 2D pocket (`PocketRecord`) one taking, the regions its
loops bound by how deep they stand in each other (`CurvesTaken::regions`), its heights, step down, stepover, how it clears (`qymcad_toolpath::ClearBy`, rings unwritten), stock left, direction and whether it goes round the windows of the face (`WindowsIn`);
the facing (`FaceRecord`) one taking, what it goes down to (`FaceTo`: the outline of the face whose level it goes down to, or the
top of a part with no level face, `CamSection::top_refs`, how high a part stands in a setup `CamSection::part_levels`;
a template keeps it as `GeometryRule::TopOfPart` and lays it on the top of the part laid on, `OpGeometry::TopOf`) - what it takes off is the whole top of the
stock of its setup - its heights, step down, stepover, rates and the way its rows run;
the drilling (`DrillRecord`) the holes taken off a copy or at points and circles of a sketch on the part (`HolesTaken`,
`HolesFrom`, each `HoleTaken` its walls, mouth, way down, diameter, depth and end; the holes of a sketch told changed by
their print, `holes_print`), the bottom (`DrillBottom`: the hole's, a width at the top, a depth under the mouth), the cycle - by the depth of a hole at first, one stroke to three diameters and pecks past
them (`DrillCycleKind::by_tool`) - the heights, the retract plane over the top of the stock, a hole deeper than the
flutes of its drill refused, the rates and the return; the engraving (`EngraveRecord`) one taking
cut along by the centre of the cutter, its runs open or closed; the slot (`SlotRecord`) the same with an end mill, as wide as the cutter or cleared wider by the 2D pocket, level by level; the V-carving (`OperationKind::VCarve`) the regions the curves of an engraving close, cut by a cone each place as deep as its stroke is wide; the boring (`BoreRecord`) and the thread milling (`ThreadRecord`) holes of a copy gone round on a helix, the whole hole or its wall alone, the thread of a size, a pitch and a hand in passes; the chamfer (`ChamferRecord`) the top edges of a part bevelled by a cone in one pass, its depth and its distance off the edges from the width, the offset of the point and the angle; its values are checked by the makers of `qymcad-toolpath`. An
operation is made on the copy its part holds now; one kept from a copy before stays, stale, until it is changed. The
rows of the plan keep the order the work is done in (`PlanRow`): the operations, and between them manual steps
(`ManualStep`: a setup and words for the machinist, `StepWords`, one line of at most 200 characters), under one counter
of ids. A manual step is said by the program of the operation it stands before, past the last operation of its setup by
that operation (`CamSection::steps_around`). A row is worked or left out (`RowUse`): one left out is kept in the plan and
neither drawn, timed nor written (`CamSection::worked`, `CamSection::worked_in`). A setup and an operation may carry a
name of the person's; a file of no name and no row left out is written as before either could be. A row let go on a row
of another setup goes into that setup when the setup holds its part. The setups are worked in an order of their own
(`CamSection::setups`): one carried before or after another takes that place, its rows with it, and none may take the
rest of one worked after it (`CamSection::setups_before`). Making, changing and removing a setup and an operation are operations of
the section too, through the same `apply`; a setup removed takes its rows of the plan, a part a setup machines is not
taken out. The path of an operation is computed from its record, its setup and the parts it cuts (`OperationParts`;
`operation_path`, by its kind), never kept: curves not level in the setup or of an earlier copy are refused. Every
refusal is a `CamRefusal` said in words. The work of a setup is run without a machine (`simulate`): its operations in
the order of the plan, each cutting what the ones before it left of the stock, with where the cutter stands and what is
left at any time, how long the work takes, the flights through material, the cuts into a part, the mills fed
straight down into material, the shank over the flutes and the holder in the material, and any piece of the tool in a
clamp named with their operation (`SimEventKind`); a run starts from the stock of its setup as its kind lays it - a
body as the seat of drawings has it, or the rest a setup before left, run first the same way (`StockStart`,
`RestBefore`); an operation whose path is refused is left out with its reason. What happens between two
operations, each a program of its own, is neither timed nor checked.
An operation may be cut again at copies (`OpCopies`): in a row, a grid or round a centre in the XY of its setup, by the
numbers of a pattern of the CAD (`qymcad_doc::PatternNumbers`); its path at every copy is the path of one moved to each
(`laid_path`), the one path the preview, the view, the time, the simulation and the program read. What of the tool
strikes what on the path of one operation is told before any simulation (`path_clashes`): the holder and the shank
against the parts of its setup, every piece of the tool against its clamps. A setup holds clamps (`Fixture`: a strap,
a jaw of a vise, a block, a bolt or the copy of a body brought in, `FixtureShape`), each where it stands from the middle
of the stock, on the table, on the top of the stock, on a face at a height over the table or, a body, where it is drawn (`FixtureAt`, `FixtureStands`), laid in the axes of the setup by
one door for the check of a path, the simulation and the view (`fixtures_laid`). The programs of the section
(`NcProgram`) are named sets of operations of one setup, one file an operation, numbered from the first number of the
program (`ProgramNumber`), written into one folder kept relative to the project file (`ProgramsFolder`); a setup of no
program is written whole as one (`CamSection::program_plans`). The operations of a setup are put in the order of their
cutters, every rule of the work kept - a facing first, a roughing before a finishing, a spot before a drill, a smaller
drill before a larger - and a manual step left where it stands (`CamSection::tool_order`). The setup sheet of a setup
is made as data (`CamSection::sheet`): its stock and material, its zero and offset, its operations in the order they
are cut with tool, rates, depths and times, its tools in the order first used with the stick-out they need, and the
sums of the times with the changes of the cutter, each as long as the machine says. An operation is told apart from what it was taken on (`OpGeometry`, `OperationKind::blanked`,
`OperationKind::taking`), so a template of operations (`OpTemplate`) - operations and manual steps with their cutters,
values and the rule each finds its geometry by (`GeometryRule`) - is kept as a record of a library of the person's
(`TemplateLibrary`, read and written by the one reader of `qymcad-tooling`) and laid on new geometry as rows of the plan
(`RowDraft`, `RecordOp::AddRows`). Two steps applied one after the other are one step (`Applied::then`).
A cut over the surface of parts (`SurfaceRecord`) is one record for five ways (`SurfaceWay`): the parts whole, the heights,
the tolerance, what is left, the rates, and the values its way alone reads. Its path (`surface_path`) is computed over the
meshes of its parts (`PartMesh`), given to it drawn as finely as half its tolerance (`SurfaceRecord::facets`), and refused
over a part not meshed or meshed too coarsely. What it leaves uncut is told beside the path (`Uncut`).

## Doors
- `CamId`, `CamId::raw`, `CamId::of_raw`, `PartRecord`, `SetupRecord`, `OperationRecord` - the id of a part, a setup or an operation, given once by the section
- `CamSection`, `CamSection::parts`, `CamSection::part`, `CamSection::part_of`, `CamSection::next`, `PartEntry`, `ImportedPart`, `ImportedPart::middle`, `ImportedPart::laid`, `ImportedPart::laid_drawn`, `ImportedPart::tip_to`, `ImportedPart::turned_in_cad`, `OwnOutlines`, `OwnOutlines::of`, `Lay`, `Lay::is_still`, `PartCopyId`, `PartSource`, `ShapeSource`, `SourceOf`, `copy_name` - the section's data and the name of the side file of a copy
- `SheetSource`, `SheetSource::new`, `SheetSource::print`, `SheetSource::THICKNESS`, `SheetSource::FIRST` - a sheet cut by a sketch: its thickness in range, its print told with no kernel
- `PartExtent` - how far a part's copy reaches where it is laid
- `Setup`, `Setup::of`, `Setup::kit`, `Setup::first_controller`, `TablePlace`, `TablePlace::MOST`, `TablePlace::turn`, `SetupKit`, `SetupSide`, `SetupSide::PLAIN`, `SetupSide::turn`, `FaceDown`, `FaceDown::new`, `FaceAsk`, `XAlong`, `FaceDown::part`, `FaceDown::normal`, `FaceDown::x`, `SetupLaid::in_setup`, `SetupLaid::stock_top`, `SetupKit::controller`, `SetupKit::machine`, `KitCopy`, `SetupAsk`, `SetupCopyAsk` (`RecordOp::DuplicateSetup`: a setup copied with its rows), `SetupId`, `SetupEntry`, `CamSection::setups`, `CamSection::setups_before`, `CamSection::setup`, `CamSection::setups_of` - a setup and its values; the side it cuts from: the top or the bottom (`SetupSide::PLAIN`), or a flat face of a part set down on the table, its X as near the world's as the face lets or along a way picked (`XAlong`)
- `Stock`, `Stock::DEFAULT`, `Stock::margins`, `Margins`, `MarginsAsked`, `Margins::new`, `Margins::DEFAULT`, `Margins::MOST`, `Margins::side`, `Margins::top`, `Margins::bottom`, `FixedBox`, `FixedBox::new`, `FixedBox::MOST`, `FixedBox::sizes`, `FixedBox::parts_at`, `BoxSizes`, `PartsAt`, `RoundBar`, `RoundBar::new`, `RoundBar::axis`, `RoundBar::sizes`, `BarAxis`, `BarAxis::ALL`, `BarAxis::across`, `BarAxis::size_in`, `BarSize`, `BarSizes`, `BarOwn`, `BarEnds`, `BodyStock`, `RestStock`, `StockForm`, `StockFault` - the stock of a setup: the parts grown by margins, a box of its own sizes, a round bar, a body of the CAD, the rest of a setup before; its box and its form in the axes of the setup
- `ZeroAt`, `ZeroAt::DEFAULT`, `BoxPoint`, `BoxPoint::DEFAULT`, `BoxPoint::all`, `BoxPoint::on`, `Along`, `Along::ALL`, `PartPoint` - the work zero of a setup: one of the 27 points of the box of its stock, or a point picked on a part, kept in the frame of its copy (the place a contour begins is one too)
- `CamSection::project_kit`, `CamSection::kit`, `CamSection::kit_in`, `KitHeld`, `KitHome`, `KitAsk` (`RecordOp::ChooseKit`), `KitBytes`, `ResourceText`, `KitPart`, `kit_name` - the machine and the controller of the project, or a setup's own in an older one, and the side files their copies are kept in
- `CamSection::active_setup`, `CamSection::setup_for`, `SetupFor`, `RecordOp::ActivateSetup` - the setup new work goes into: the one made active, else the last made; for the parts of an operation the active one when it machines them, else their only one, else none or several; a setup made active as one step, a setup just made the active one
- `CamSection::measured`, `SetupLaid`, `SetupLaid::on_table`, `SetupLaid::table` - THE measure of a setup: the box of its stock in its own axes (`SetupLaid::block`) and on the table, the point of its zero, and where the table stands in the world under its parts
- `CamSection::measured_before`, `Before`, `SetupLaid::faced_to`, `SetupLaid::left_top` - the setup as an operation standing at its place in the plan finds it: its top faced down to the floor of the worked facings above it; a cut starts there, its clearance and retract stay over the raw stock
- `OpZero`, `OpZero::face`, `TouchFace`, `TouchFace::taken`, `ZeroIn`, `CamOperation::zero_in`, `OperationDraft::zero_in`, `CamSection::measured_to_cut`, `CamSection::touched_off`, `TouchOff`, `TouchFault`, `CamSection::touch_doubted`, `CamSection::touches_doubted`, `Doubted`, `TouchDoubt`, `ZeroHeight` - where the tool of an operation is touched off for its Z zero: as its setup says (`Setup::zero_height`), at the zero as set, on the faced floor or on a face picked; the setup its path is computed in, its zero moved onto the level touched; what the operator does for it, setting the zero back after an operation that moved it included, as the programs of a setup share one work offset; and a face that may not be bare yet or is cut away
- `CamSection::setups_found`, `SetupFound` - the setup as every operation of the plan finds it and as its program reads it, in one walk: for whoever asks of many operations at once
- `CamOperation`, `CamOperation::asked_with`, `CamOperation::taken`, `CamOperation::parts`, `TakenFrom`, `TakenFrom::of_other_copy`, `OperationKind::cut`, `CutView`, `CutView::under`, `OperationKind::tool`, `ToolValues`, `OperationKind::stale`, `OperationKind`, `OperationId`, `OperationEntry`, `ContourRecord`, `ContourRecord::of`, `ContourRecord::job_values`, `ContourRecord::leads`, `PocketRecord`, `PocketRecord::of`, `PocketRecord::job_values`, `PocketRecord::stepover`, `PocketRecord::usual_stepover`, `WindowsIn`, `JobValues`, `FaceRecord`, `FaceRecord::of`, `FaceTo`, `FaceTo::part`, `FaceTo::taken`, `FaceTo::curves`, `FaceTo::curves_mut`, `CamSection::top_refs`, `CamSection::part_levels`, `PartLevels`, `FaceRecord::job_values`, `FaceRecord::stepover`, `FaceRecord::usual_stepover`, `OpTabs`, `OpTabs::DEFAULT`, `ContourSide`, `OpHeights`, `OpHeights::DEFAULT`, `OpHeights::deeper`, `FeedHeight` (where a cut feeds down from, its retract unwritten), `OperationKind::top`, `OperationKind::top_mut`, `OperationKind::feed_height`, `OperationKind::feed_height_mut`, `HeightAt`, `HeightFrom`, `HeightRefs`, `HeightRefs::level`, `HeightRefs::depth`, `HeightRefs::at_depth`, `CamSection::height_refs`, `OpRates`, `OpRates::DEFAULT`, `OpRates::ENGRAVER`, `OpEntry`, `OpEntry::entry`, `OpLead`, `OpLead::lead`, `OpLeads`, `OpLeads::leads`, `PartPoint`, `CamSection::operations`, `CamSection::operation`, `CamSection::operation_entry`, `CamSection::operations_of` - an operation of a setup and the values it was asked with
- `StockMaterial`, `LibraryRecord`, `offered_rates`, `RatesAsk`, `RatesOffered`, `RateBy`, `CutRatesBy`, `DrillRatesBy`, `OperationKind::offers_rates`, `Applied::rated` - the material of a setup, kept whole with the record of the library it is; THE rates offered to an operation by the cutter's own preset for the stock, else its material, by its cutter and machine, each rate marked typed or offered, the offered ones worked out again in the step that changes the material, the machine or the cutter
- `PlanRow`, `PlanRow::setup`, `PlanRow::operation`, `PlanRow::manual`, `RowEntry`, `RowEntry::operation`, `ManualStep`, `StepWords`, `StepWords::new`, `StepWords::as_str`, `StepsAround`, `CamSection::rows`, `CamSection::row`, `CamSection::steps_around` - a row of the plan, an operation or a manual step, and the steps the program of an operation says
- `RowUse`, `RowsUseAsk` (`RecordOp::UseRows`), `CamSection::worked`, `CamSection::worked_in` - whether a row is worked, and THE operations that are: what is drawn, timed, simulated and written
- `CamTool`, `CamTool::fresh_end_mill`, `CamTool::fresh_engraver`, `CamTool::fresh_v_bit`, `CamTool::fresh_chamfer`, `CamTool::fresh_drill`, `CamTool::end_mill`, `CamTool::drill`, `CamTool::same`, `CamTool::with_diameter`, `CamTool::typed`, `CamTool::fresh_drill_of`, `CamTool::diameter`, `CamTool::radius`, `CamTool::step_down` (half the cutter, at most its flutes: the step down of a fresh cut), `CamTool::tool_number`, `CamTool::mill`, `CamTool::level_width`, `CamTool::hole_cutter`, `CamTool::thread_mill`, `CamTool::fresh_counterbore`, `CamTool::fresh_countersink`, `CamTool::fresh_thread_mill`, `ToolOrigin`, `TableTool`, `CamToolId`, `ToolKind`, `CamSection::tools`, `CamSection::tool`, `CamSection::next_tool_number`, `CamSection::numbered`, `CamSection::holder_of`, `CamSection::number_shared`, `CamTool::from_library`, `ToolChangeAsk` (`RecordOp::ChangeTool`, `RecordOp::RemoveTool`, `Made::Tool`), `OperationDraft`, `OperationDraft::operation`, `CamSection::draft`, `OperationKind::taken`, `OperationKind::parts`, `OperationKind::cutter_use` - the table of tools of the section and an operation asked with its tool whole
- `CamOp`, `RecordOp` (`AddRows` (`RowDraft`) - several operations and manual steps as one step; `ChangeCopies` (`CopiesAsk`) - an operation cut again at copies; `AddManual`, `ChangeManual` - a manual step; `RemoveRows` - rows of the plan taken out as one step; `MoveOperation`, `MoveSetup`, `CarryRows` - a row or a setup carried to a place of the plan, rows put last into a setup; `DuplicateRow` - a row copied after itself; `Rename` - a setup or an operation named; `OrderByTools` - the operations of a setup put in the order of their cutters; `AddFixture`, `ChangeFixture`, `RemoveFixtures` - a clamp; `AddProgram`, `ChangeProgram`, `RemoveProgram`, `ChooseFolder` - a program and the folder of programs), `ManualChangeAsk`, `MoveAsk`, `RowPlace`, `RowsCarryAsk`, `RenameAsk`, `Renamed`, `ImportAsk` (the parts left out of the view take no room), `ReimportAsk`, `RemoveAsk`, `LayAsk` (`CamOp::Lay` - one copy laid again), `SetupChangeAsk`, `OperationChangeAsk`, `Bring`, `CopyHeld`, `check`, `apply`, `Applied`, `Applied::then` (two steps as one), `Made` - the operations of the section, checked and applied purely into a change of the add-on's section; a copy not taken yet is judged by its sources and not applied
- `operation_path` (given up once its asker says so), `OperationInput`, `OperationParts`, `OperationParts::of`, `OperationParts::part`, `OperationParts::parts`, `OperationKind::values_refused`, `PathWork`, `PathOf::drawn`, `Uncut` (what of its work a path leaves uncut, said beside it: rooms a roughing cutter does not get into, a drawing past its part) - THE path and the values of any operation, by its kind
- `contour_path`, `PathInput`, `pocket_path`, `PocketInput`, `PathOf` - the path of a contour and of a pocket: its curves, of one part or several, carried from the frames of their parts into the XY plane of its setup (a taking of a contour standing in the window of another cut before it), the heights resolved against the stock, the curves and the zero, the 2D profile or the 2D pocket of `qymcad-toolpath` run; read through `operation_path`
- `DrillRecord`, `DrillRecord::of`, `DrillRecord::holes_refused`, `DrillRecord::values`, `DrillValues`, `HolesTaken`, `HoleTaken`, `HoleEndKept`, `HoleMouthKept`, `DrillCycleKind`, `DrillCycleKind::by_tool`, `DeepHole`, `HolesTaken::deepest`, `HolesTaken::taken`, `HolesTaken::sketch`, `HolesFrom`, `holes_print`, `OperationKind::holes`, `OperationKind::holes_mut`, `DrillHeights`, `DrillBottom`, `DrillRates`, `DrillRates::DEFAULT`, `CycleBack`, `drill_cycles`, `DrillInput`, `DrillCycles` - the drilling and its cycles: the holes carried into the setup, checked down its Z, ordered and cut into cycles by `qymcad-toolpath`
- `BoreRecord`, `BoreRecord::of`, `BoreRecord::job_values`, `ThreadRecord`, `ThreadRecord::of`, `ThreadRecord::values`, `ThreadValues`, `ThreadKept`, `ThreadKept::for_hole`, `HelicalHeights`, `HelicalHeights::DEFAULT`, `OperationKind::holes` (`OperationKind::Bore`, `OperationKind::Thread`) - the boring and the thread milling: holes gone round on a helix by an end mill or a thread mill, carried into the setup and cut by `qymcad-toolpath`
- `EngraveRecord`, `EngraveRecord::of`, `EngraveRecord::job_values`, `FIRST_DEPTH` - the engraving: curves cut along at a depth below them
- `EngraveRecord::carving`, `EngraveRecord::carve_values`, `FIRST_CARVE_DEPTH` (`OperationKind::VCarve`) - the V-carving: the regions the curves close cut by a cone, each place as deep as its stroke is wide, its bottom the deepest allowed
- `ChamferRecord`, `ChamferRecord::of`, `ChamferRecord::cut`, `ChamferRecord::run`, `ChamferRun`, `ChamferRecord::job_values`, `FIRST_CHAMFER`, `FIRST_TIP_OFFSET` (`OperationKind::Chamfer`) - the chamfer: the top edges of a part bevelled by a cone, outside or inside their outlines
- `FlatsRecord`, `FlatsRecord::of`, `FlatTaken`, `FlatsOf`, `FlatPasses`, `flats_unreached` - the flat areas: level faces of parts, each with what stands over its level, cleared each at its own height by the flat areas of `qymcad-toolpath`, and how many of them the cutter does not get over
- `CamSection::side_of` - the side of its parts a setup cuts from
- `SlotRecord`, `SlotRecord::of`, `SlotRecord::job_values` - the slot: curves cut along by an end mill down to a depth
- `CurvesTaken`, `CurvesTaken::contours`, `CurvesTaken::regions`, `CurvesTaken::taken`, `CurvesTaken::as_of`, `CurvesTaken::sketch`, `CurvesTaken::outlines_part`, `CurvesFrom`, `CopyTaken`, `CopyPick`, `CurveRun`, `SketchSource`, `SketchPick`, `SketchPick::of`, `SketchPick::id`, `runs_print`, `OperationKind::curves`, `OperationKind::curves_mut`, `CamSection::lies_on_old_copy` - THE curves an operation runs along as they were taken, off a copy or a sketch: their runs, the regions they bound, and whether they lie on an earlier copy
- `CamSection::lets_go_before`, `AskedAt`, `CamSection::cut_loose`, `CutLoose` - the operation of a plan that cuts a piece out, with no tab left, before another is cut in it: for an operation asked, and for the whole plan at once
- `OpCopies`, `OpCopies::is_one`, `OpCopies::maps`, `OpCopies::count`, `OpCopies::refused`, `CopiesAsk` (`RecordOp::ChangeCopies`), `laid_path` - an operation cut again at copies in a row, a grid or round a centre by the numbers of a pattern of the CAD, and THE path of an operation at every copy
- `path_clashes`, `ClashAsk`, `ClashGrounds`, `ClashGrounds::of`, `ClashGrounds::fixtures`, `GroundsAsk`, `PathClash`, `ClashKind`, `ClashKind::ALL` - the moves of the path of one operation that go wrong whatever the order of the plan: the holder, the shank or the nose of the spindle into a part, any piece of the tool into a clamp
- `Fixture`, `Fixture::refused`, `Fixture::kept_refused`, `Fixture::frame`, `FixtureShape`, `FixtureShape::mesh`, `FixtureShape::boxes`, `FixtureBox`, `FixtureBoxOf`, `CopyLaid`, `CamSection::copy_stands_by`, `BlockSize`, `StrapSize`, `BoltSize`, `FixtureAt`, `FixtureStands`, `FixtureStands::ALL`, `FixtureId`, `FixtureRecord`, `FixtureEntry`, `FixtureChangeAsk`, `FixtureRefusal`, `CamSection::fixtures`, `CamSection::fixture`, `CamSection::fixtures_of`, `CamSection::fixture_refused`, `fixtures_laid`, `FixturesAsk`, `FixturesLaid` - the clamps of a setup, their check, and their triangles laid in its axes for the check of a path, the simulation and the view
- `NcProgram`, `ProgramId`, `ProgramRecord`, `ProgramOps`, `ProgramNumber`, `ProgramNumber::new`, `ProgramNumber::get`, `ProgramNumber::at`, `ProgramNumber::after`, `ProgramNumber::LAST`, `ProgramsFolder`, `ProgramsFolder::parse`, `ProgramsFolder::under`, `ProgramsFolder::beside`, `FolderChosen`, `ProgramUnread`, `ProgramChangeAsk`, `ProgramEntry`, `CamSection::programs`, `CamSection::program`, `CamSection::programs_of`, `CamSection::programs_folder`, `CamSection::next_program_number`, `CamSection::program_plans`, `ProgramPlan`, `ProgramOf`, `ProgramFile` - the programs of the section, the folder they are written into beside the project, and THE programs as they are written: which file holds which operation under which number
- `CamSection::tool_order`, `CamSection::tool_changes`, `ToolOrderMade` - the order of the operations of a setup by their cutters, every rule of the work kept, and the changes of the cutter before and after
- `CamSection::sheet`, `SheetAsk`, `SheetPath`, `SetupSheet`, `SheetStock`, `SheetZero`, `SheetOperation`, `SheetTool`, `StandsOut`, `CutHeights`, `SheetLengths`, `SheetTimes`, `SheetTimes::total`, `SheetChanges`, `SheetChanges::seconds`, `SetupSheet::cycle` - THE setup sheet of a setup as data, each operation timed by the clock of its path, each change of the cutter as long as the machine says
- `OpGeometry`, `GeometryMisfit`, `OperationKind::geometry`, `OperationKind::blanked`, `OperationKind::is_blank`, `OperationKind::taking`, `OperationKind::finds_its_own`, `CurvesTaken::blank`, `HolesTaken::blank`, `HolesTaken::one_diameter`, `Diameters`, `Diameters::same` (THE rule of two round things of one diameter) - an operation told apart from what it was taken on, and given new geometry with its values kept
- `OpTemplate`, `OpTemplate::of_rows`, `OpTemplate::problem`, `OpTemplate::laid`, `OpTemplate::name`, `OpTemplate::steps`, `TemplateStep`, `TemplateOperation`, `GeometryRule`, `TemplateDrafts`, `TemplateProblem`, `TemplateLibrary`, `RowDraft` - a template of operations: made of rows of the plan, its law, a record of a library of the person's, and the rows it lays on new geometry
- `with_nose` - the tool under the nose of the spindle of its machine, the one way a run and the check of a path put it there
- `simulate`, `SimAsk`, `SimAsk::stopped` (whether the run is wanted no more, asked before every move: `CamRefusal::Stopped`), `SimParts` (the parts its cuts are held against: a cut past their surface is `SimEventKind::Gouge`), `SimOperation`, `Simulation`, `Simulation::total`, `Simulation::runs`, `SimRun`, `Simulation::events`, `SimEvent`, `SimEventKind`, `SimEventKind::ALL` (the shank, the holder and the nose of the spindle in the material, the cutter, a rapid, the shank, the holder or the nose in a clamp among them; `SimAsk::nose` the nose of the machine), `StockStart`, `RestBefore` (the stock a run starts from: a body drawn, the rest of a setup before - read from another side with the pockets it cut kept as air under the top), `Simulation::left_out`, `SimLeftOut`, `Simulation::event_at`, `Simulation::gouged` (a cell of the stock cut into a part), `Simulation::stepped`, `SimStep` (the move or the operation next to a time, on or back), `Simulation::cutter_at`, `CutterAt`, `Simulation::stock_at`, `StockAt`, `StockAt::time`, `StockAt::left` - THE work of a setup run without a machine: what is left of the stock and where the cutter stands at any time
- `PathOf::clocked` - the path of an operation against the clock
- `Fingerprint`, `Drift`, `Seen`, `drift` - whether a part changed in the CAD since it was copied, or was only rebuilt
- `read_section`, `write_section`, `SECTION_VERSION` - the main bytes of the section, with their own version
- `CamRefusal` - why, in words
- `SurfaceRecord`, `SurfaceRecord::of`, `SurfaceRecord::facets`, `SurfaceRecord::step_over`, `SurfaceWay`, `RoughWay`, `WaterlineWay`, `ParallelWay`, `ProjectWay`, `PencilWay`, `SurfaceStep`, `SlopeSpan` - a cut over the surface of parts as the document keeps it, a fresh one of every way with a cutter, how finely its parts are meshed, how near its passes lie
- `surface_path`, `SurfaceInput`, `SurfaceCut`, `PartMesh`, `OperationParts::meshed`, `SurfaceFault`, `CamSection::surface_refs` - its path over the meshes of its parts by the strategy of its way, what it is refused for, and what its heights are measured from

## Must not
- depend on the kernel, the session, a workbench or the interface: the shape bytes come in as values, the refusals go
  out as phrases
- change a section other than through `apply`
- compute the path of an operation anywhere but `operation_path` (`contour_path` for a contour, `pocket_path` for a pocket, `face_path` for a facing, `surface_path` for a cut over a surface; `laid_path` for its copies), or offset a curve itself
- raise the schema of the document: the section's own version moves instead
