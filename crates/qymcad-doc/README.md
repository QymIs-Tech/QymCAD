# qymcad-doc

Layer: 3 document

## Owns
The document and the one door that changes it. `Document` holds what the person authored - sketches and their items,
the timeline of nodes and their operations, datums, global parameters, components, mate connectors, joints, mates,
relations, patterns of components, references into other parts, the embedded originals of imports, free contours,
colours from files, the names kept for bodies, the bytes add-ons keep, units - with every field private;
every record is read through a `DocView` that gives `&` references only. Every number a person can type is a `Value`
(a literal or a formula) stored in exactly one record field and addressed by one `ValueKey`; this crate checks, writes,
clears, names and renames values and parameters, rewrites every formula when a name moves, and evaluates every value in
dependency order against the specs a `SpecSource` declares. A mutable document exists only inside `History::run` or a
gesture, as an `Edit`: one run is one undo step, or a `Refusal` and no change; the history also owns undo and redo, the
sketch scope and the dirty key of each revision. Records list their references once (`Record::refs`, `Record::remap`),
and from that one list come the dependency index, the copy of a subtree of components (graft, library part) and the
renaming of ids and topological names on a copy. The crate also owns the table of topological names and the reference
to geometry as a query, the exact plane curves and contours a sketch's records stand for, the names records are shown
by, where a record stands in the tree and in the world, where a joint or a mate lives in an assembly, the one refusal
type of the program, the invariant check (`Document::audit`) and the file schema (`DocumentFile`) with its one checked
reader. Nothing derived lives here.

## Doors
- `Document`, `Document::new`, `Document::view`, `DocView` - the document and its read door: `&` getters for every store and record (`DocView::sketch`, `DocView::node`, `DocView::component`, `DocView::joint`, `DocView::param` and the rest), `DocView::doc` for the doors that take `&Document`
- `DocView::holds`, `DocView::sketch_of`, `DocView::standing_on`, `DocView::section` - whether a record exists; the sketch an item lives in; the joints and width mates standing on a connector; the bytes of an add-on's section
- `Timeline`, `Timeline::order`, `Timeline::in_order`, `Timeline::node`, `Timeline::position`, `Timeline::bar`, `Timeline::instance_of`, `Timeline::builds_body` - the nodes in building order, where the rollback bar stands, the node that makes a part a clone, whether a part holds a node making a body
- `Timeline::build_order`, `BuildOrder`, `BuildOrder::of`, `BuildOrder::holds`, `BodyPlace` - the order of building of the bodies: the node that makes a body, then its slot (the tree's rows, the name a body carries on, the earliest body a node consumed)
- `ComponentTree`, `ComponentTree::root`, `ComponentTree::get`, `ComponentTree::children`, `ComponentTree::ancestry`, `ComponentTree::depth`, `ComponentTree::within`, `Nest` - the components, the root assembly, the components standing in an assembly, a component's chain up to the root and how deep it stands, whether a component stands inside another
- `Store`, `Store::get`, `Store::contains`, `Store::iter`, `Store::ids`, `Store::len`, `Store::shares` - records of one kind by id
- `Store::written_since`, `Written` - what was written into a store since a store it was copied from: nothing, the ids, or not known (built afresh, written with no id, or copied from another)
- `Names`, `Names::key_of`, `Names::name_of`, `Names::all`, `Names::given` - the names given to values other than parameters
- `DocSettings`, `DocSettings::FACTORY`, `Units`, `DocMeta`, `CreatedAt` - the units and the properties the person writes
- `Sections`, `Sections::of`, `Sections::get`, `Sections::codes`, `Sections::put`, `Sections::remove` - the sections add-ons keep, bytes the document never reads
- `History::run`, `RunBody`, `RunResult`, `Settle` - the one way to write: one run is one undo step or a refusal; `Settle` is what the commit does to the draft after the body (evaluate, lay what counts drive, solve the touched sketches), supplied by a higher layer
- `History::new`, `History::from_loaded`, `History::from_state`, `UndoCap`, `UndoCap::FACTORY` - the history of a new document, of one read from a file, of a scratch started from another history's revision
- `History::head`, `History::shown`, `DocState`, `DocState::view`, `DocRev`, `DocRev::number` - the committed revision (what a save writes) and the one shown while a gesture is open
- `History::undo`, `History::redo`, `History::take_back`, `History::last_step`, `Step`, `StepId`, `UndoOutcome` - undo and redo; the last step taken back and forgotten; the step undo would reach
- `History::names`, `HistoryNames` - the names of the steps undo and redo reach, for the Edit menu
- `History::gesture_begin`, `History::gesture_update`, `History::gesture_follow`, `History::gesture_hold`, `History::gesture_finish`, `History::gesture_finish_after`, `History::gesture_cancel`, `GestureId`, `Gesture`, `Updated`, `HeldFrame`, `Committed` - a drag or a held edit as one step: frames applied to where it began or to the last frame, a frame whose working state the caller holds, finish or cancel
- `History::enter_sketch`, `History::leave_sketch`, `SketchEntered`, `Scope`, `SketchScope`, `ScopeTag` - the sketch scope: undo stops inside the sketch, its steps fold into one step on leaving
- `History::fill` - writes into the head what its rebuild found (the first name of a body) without a step of its own
- `History::ids`, `History::cap`, `History::set_cap`, `History::scope`, `History::gesture` - the id allocator a save writes, the undo cap, the scope undo walks in, the open gesture
- `Edit`, `Edit::view`, `Edit::base`, `Edit::new_id`, `Edit::name`, `Edit::rename`, `Edit::touched`, `DraftView`, `DraftView::as_view` - the write transaction: the draft read as it stands, the revision it started from, fresh ids, the step's name, the parts written so far
- `Edit::params`, `Edit::sketches`, `Edit::planes`, `Edit::points`, `Edit::axes`, `Edit::connectors`, `Edit::joints`, `Edit::mates`, `Edit::relations`, `Edit::comp_patterns`, `Edit::external_refs`, `Edit::sources`, `Edit::free_contours`, `StoreEdit`, `StoreEdit::over`, `StoreEdit::get`, `StoreEdit::insert`, `StoreEdit::get_mut`, `StoreEdit::remove`, `Stored`, `IdTaken` - the write guard of one store
- `Edit::colours`, `Edit::body_marks`, `Edit::sections`, `Edit::meta`, `Edit::names`, `Edit::settings`, `DocSettingsEdit`, `DocSettingsEdit::set_units` - the parts of a document that are not stores, to change
- `Edit::timeline`, `TimelineEdit`, `TimelineEdit::get`, `TimelineEdit::insert`, `TimelineEdit::replace_kind`, `TimelineEdit::set_state`, `TimelineEdit::set_part`, `TimelineEdit::set_name`, `TimelineEdit::remove`, `TimelineEdit::reorder`, `TimelineEdit::set_bar`, `TimelineEdit::hand_on`, `NodePlace` - nodes put in at the bar or after a node, edited in place, switched off, moved to another part, renamed, removed, reordered; the rollback bar moved; a body handed on to a node put in above the node that read it; a node of a part put in before the node that reads the part whole (its mirror, a clone)
- `check_reorder` - whether a node may move to a place, with the refusal `TimelineEdit::reorder` would answer, before Enter
- `Edit::components`, `ComponentEdit`, `ComponentEdit::tree`, `ComponentEdit::insert`, `ComponentEdit::set_name`, `ComponentEdit::set_kind`, `ComponentEdit::reparent`, `ComponentMove`, `ComponentEdit::set_order`, `ComponentEdit::set_placement`, `ComponentEdit::set_visibility`, `ComponentEdit::set_grounding`, `ComponentEdit::remove` - the write guard of the component tree
- `OpName`, `OpName::new`, `Touched`, `Touched::contains`, `Touched::kinds`, `StoreKind`, `StoreKind::ALL` - the name of an undo step as a phrase, never translated text; the parts of a document an edit wrote
- `Value`, `Value::literal`, `Value::formula`, `Value::typed`, `Value::input`, `ValueInput`, `ValueInput::of_text`, `ValueInput::number`, `ValueInput::number_for`, `ValueInput::units_fit`, `ValueInput::judged`, `ValueInput::is_plain_number` - a stored number as the person typed it: a literal or a formula; the input a typed text stands for, the number it gives, the number it gives a field (its units judged against the field's quantity) and that number judged against the field's spec as the evaluation judges it (a count from a formula is its nearest whole number); a component's placement is held as a file reads it back
- `ValueKey`, `DimensionValue`, `FeatureValue`, `FeatureField`, `DatumValue`, `DatumNumber`, `JointValue`, `SlotRole`, `ConnectorValue`, `ConnectorField`, `SketchItemValue`, `SketchItem`, `SketchItem::kind`, `SketchItemKind`, `PatternNumber`, `PatternField`, `CompPatternValue`, `CompPatternField`, `ArrayDirection`, `ArrayStep`, `VertexSlot` - the address of every stored value
- `JointSlot`, `JointSlot::ALL`, `JointSlot::place`, `JointSlot::at`, `Axis3`, `Axis3::ALL`, `Axis3::unit`, `Axis3::of`, `Axis3::with`, `Axis3::word`, `Axis3::along`, `Axis2` - the three slots of a joint and their place number; the world and sketch axes, a vector's component along a world axis read and set, the word of an axis, the world axis a direction lies along
- `check_value`, `check_values`, `ValueChange`, `ValueSet` - what a field asks on every keystroke: the number an input would give, or why it is refused; several inputs judged together in one pass
- `set_value` - the only writer of a value, taking `&mut Edit`
- `check_clear`, `clear_value` - a value whose place may stand empty left empty: a drive or limit of a joint slot, the turn of a polygon, a size or turn of an ellipse
- `reads_geometry`, `SketchRec::measured` - a place that reads the geometry where it stands empty (the turn of a polygon, the sizes and turn of an ellipse): emptied it stands as a reference, keeps its name, and the name reads what the points measure
- `check_name`, `check_free_name`, `name_value`, `NameValue` - a name given to a value; whether a name is free for a value not made yet
- `check_rename`, `rename`, `Renamed` - a name moved to a new spelling and every formula reading it rewritten
- `check_unname`, `unname` - a name taken off its value
- `check_add_param`, `add_param`, `remove_param` - global parameters added and removed
- `evaluate`, `Evaluation`, `Evaluation::number`, `Evaluation::number_of_name`, `Evaluation::values`, `Evaluation::faults`, `SpecSource` - every value worked out in dependency order, circles found, each number judged against the spec `SpecSource` declares (inside commit only)
- `ValueFault`, `ValueFault::refusal` - why a value has no number: the one list of value faults of the program
- `value_keys`, `KeyedValue`, `stored_value` - every stored value with its key; the value stored under one key
- `drivers`, `drivers_matching`, `DriverRow`, `DriverPath`, `DriverStep` - the named values a formula may read, for completion and the parameters table, and the rows matching what has been typed
- `Record::refs`, `Record::remap`, `Record::rename_topology`, `RefSet`, `RefSet::refs`, `RefSet::ids`, `RefSet::bodies`, `RefSet::names`, `RefSet::holds`, `RefTo`, `RefRole` - the references of a record, from which dependents, delete, clone and graft are built; ids and topological names moved onto a copy
- `Edit::hand_body_on`, `BodyChange` - every record reading a body reads another instead, through the writing twin of
  the walk over every record; what a node deleted alone hands its readers
- `each_record`, `RecordEntry`, `RecordEntry::id`, `RecordEntry::sketch`, `RecordEntry::refs` - every record of the document in one walk, the items inside sketches included
- `DependencyIndex`, `DependencyIndex::of`, `DependencyIndex::refs_of`, `DependencyIndex::dependents_of`, `DependencyIndex::readers_of_node`, `NameLinks` - who refers to whom, built once: the dependents of a record by id or through a topological name a node made, and what reads a node or the record it holds
- `node_holding`, `held_by` - the node holding a sketch, a datum or a pattern of components in the timeline; the record a node holds its place for
- `FeatureKind::refs`, `FeatureKind::code`, `FeatureCode`, `FeatureCode::ALL`, `FeatureCode::makes_body` - the references an operation holds; the kind of a node without its values; whether a node of a kind makes a body (a sketch, a datum and a pattern of components only hold a place)
- `Id`, `Id::raw`, `AnyId`, `raw_of`, `is_sketch_item`, `first_node` - typed ids, an id of any kind, its number, whether it names an item inside a sketch, the first node among the records a step made
- `IdAlloc`, `IdAlloc::past`, `IdAlloc::fresh`, `IdAlloc::stored_next` - the source of ids of one document, started past every id a loaded file holds
- `IdMap`, `IdMap::insert`, `IdMap::get`, `IdMove` - old ids to new ones, for clone, graft and paste
- `clone_subtree`, `Graft`, `Graft::root`, `graft`, `Grafted`, `Origin` - a subtree of components read out of a document and put into an assembly inside an edit, with fresh ids and the names its nodes make made again
- `subproject_of`, `Subproject` - a subtree as a document of its own with the topological names its records read: what a library part keeps
- `record_place`, `RecordPlace`, `value_record` - where a record stands in the tree and the path to it; the record a value lives in; `path_phrase` - that path as a phrase the catalogue says ("Part 1 -> Sketch 1"), the one way it is put in words; `changed_from` - the component a node is changed from where that is not its part (a mirror: the assembly its part is picked in)
- `world_of`, `world_by`, `component_world`, `ItemRef`, `Placements`, `Authored`, `Unplaced` - the world placement of an item, by the placements the person gave or by solved ones; `component_world` - of a component; `item_owner` - the component whose frame an item is in
- `part_of_body` - the part a body belongs to: the part of the node making it
- `joint_home`, `mate_home`, `joint_parts`, `mate_parts`, `joint_acts_in`, `mate_acts_in` - where a joint or a mate lives, which components it ties and which assembly context shows it
- `rules_in`, `AssemblyRule`, `AssemblyRule::id`, `AssemblyRule::made_at` - the joints, mates and relations an assembly shows, in the order they were made
- `display_name`, `display_name_arg`, `body_display_name`, `body_part_name`, `shown_name`, `Name`, `AutoName`, `NameKind` - the name of a record as shown: the person's text as typed, or a made name of a kind and an ordinal; a body said by the name of its part; `display_name_arg` - that name as a phrase argument
- `apart::taken`, `apart::apart_by`, `apart::apart`, `apart::component_repeats`, `apart::beside` - the records beside one in its scope (the components of its assembly, the sketches of its part), whose names it may not share; the typed names of the components a new one is told apart from; the one rule of a name told apart (the first number from 2 no name reads, in the words of the caller) and that rule for a name a document files (`"Bolt (2)"`); the components that repeat another and keep its name
- `joint_kind_name`, `relation_kind_name`, `mate_kind_name`, `feature_kind_name` - the words of a kind of joint, relation, mate or node, for names, steps and panels
- `BodyMarks`, `BodyMarks::of`, `BodyMarks::name`, `BodyMarks::bodies`, `BodyMarks::visibility`, `BodyMarks::set_name`, `BodyMarks::set_visibility`, `BodyMarks::forget_node` - the name and the own visibility tick kept for each body
- `TopoRef`, `TopoRef::one`, `TopoRef::picks`, `TopoRef::many`, `TopoRef::admit`, `Picked`, `PlaceHint`, `Cardinality`, `RefFault` - a reference to geometry and how many elements it expects; what resolving it found judged, or why it did not resolve
- `TopoQuery`, `TopoQuery::picked`, `TopoQuery::depth`, `TopoQuery::yields_edges`, `TopoQuery::is_pick_list`, `TopoQuery::each_id`, `TopoQuery::remap`, `TopoQuery::rename_topology`, `RoleFilter`, `TopoSource`, `ExtremeEnd`, `MAX_QUERY_DEPTH` - a reference as a query, from an exact pick to a described set
- `seen_at` - where an element was when it was picked, as a reference of the document keeps it
- `NameTable`, `NameTable::EMPTY`, `NameTable::intern`, `NameTable::land`, `NameTable::holding`, `NameTable::kind`, `NameTable::face_name`, `NameTable::edge_name`, `NameTable::vertex_name`, `NameTable::face_ids`, `NameTable::edge_ids`, `NameTable::vertex_ids`, `TopoKind`, `NameClash` - the table of topological names of a document: names filed as the kernel gives them, read back by id
- `NameTable::absorbed_face`, `NameTable::absorbed_target`, `NameTable::absorbed_target_among`, `NameTable::absorptions`, `NameTable::canonical_edge`, `NameTable::same_recipe`, `NameTable::other_piece` - where a name that gave way leads: absorbed, piece to whole, same recipe, the other piece
- `NameTable::audit`, `NameTable::misfiled`, `NameTable::dangling_absorptions` - the faults of the table and of the document's names against it
- `TopoMap`, `TopoMap::insert`, `TopoMap::get`, `NameMove` - old topological names to new ones, for a copy of a part
- `Id::key` - the key the kernel names the faces of a node, a curve or a sketch point after
- `SketchRec`, `SketchPlane`, `BasePlane`, `BasePlane::ALL`, `BasePlane::word`, `BasePlane::frame`, `BasePlane::across`, `SketchFrame`, `SketchFrame::points`, `SketchFrame::holds`, `FrameShift`, `SketchPointRec`, `SketchPointRec::drawn`, `PointMade` - a sketch, where it lies in 3D and its frame of four fixed points; a point, drawn or made for a dimension to stand on
- `SketchRec::curve`, `SketchRec::curve_as_laid`, `SketchRec::segment`, `SketchRec::point_at`, `SketchRec::geometry_curves`, `LaidCurves` - THE door from a stored curve to the exact plane curve it is, projections read as the last rebuild laid them; where a point of the sketch stands
- `SketchRec::contour_curves`, `SketchRec::contour_outline`, `SketchRec::contour_outline_cut`, `ContourRec::region_in`, `ContourRec::waits`, `SketchRec::mark_by_loops`, `RegionMark`, `RegionMark::of_all`, `RegionMark::among`, `RegionMark::apart` - the curves and the exact outline of a contour, the region it stands for, whether it waits for its region, and the mark that tells regions of one set of curves apart
- `SketchRec::lone_points`, `SketchRec::radius_of`, `SketchRec::radius_about`, `SketchRec::rounds_about` - the points no curve stands on and no dimension stands on by itself; the radius of a round curve, or of the first round curve about a centre; every circle and arc on a centre
- `SketchRec::figure_of` - the figure a record of the sketch is or belongs to: itself, the figure of a curve, the polygon whose circle a round dimension sizes
- `SketchRec::pattern_of` - the pattern or the mirror a record of the sketch is or belongs to: itself, the one a curve or a point is a copy of, or the one whose source it is
- `SketchRec::held_by_offset`, `SketchRec::held_copy_nodes`, `SketchRec::unseen_points` - whether an offset holds a curve as its copy, the inner nodes of the splines it holds, and every point the view neither dots nor numbers (those, the anchor and guides of the frame, and the points the dimensions stand on by themselves)
- `SketchRec::dimension_anchors`, `DimensionAnchors`, `SketchRec::ties_an_anchor` - the points made for a dimension from a middle or a quadrant and the ties holding them there: the dimension's own, shown as no dot and no badge, gone with the last dimension on them
- `EntityRec`, `EntityKind`, `EntityKind::points`, `EntityKind::round_centre`, `EntityUse`, `LinePoints`, `ArcPoints`, `Turning`, `Turning::winding`, `EllipseFrame`, `EllipseSpan`, `EllipseValues`, `SplineNode`, `SplineNode::tangents`, `SplineEnds` - the curves of a sketch and the points they stand on
- `ConstraintRec`, `ConstraintRec::dimension`, `ConstraintKind`, `ConstraintKind::each_point`, `ConstraintKind::ties_point`, `ConstraintKind::each_point_mut`, `ConstraintKind::each_curve_mut`, `ConstraintKind::dimension_kind`, `DimensionKind`, `Dimension`, `DimMode`, `DimLabel`, `CurveRef` - constraints and dimensions, the points and curves they tie, what a dimension measures
- `CurveSide`, `CurveSide::of`, `CurveSide::other`, `CurveSide::sign` - a side of a curve looking along it: the side an offset lies on, the side of its line a point measured from it stands on
- `FigureRec`, `FigureShape`, `PatternRec`, `PatternKind`, `MirrorAbout`, `PointImage` (a point of a copy of a pattern as the image of its source), `PatternNumbers`, `RowNumbers`, `pattern_maps` (the rigid map of every instance of a pattern by its numbers), `twin_in_source`, `TwinBy`, `TwinBy::of` (the tie of the source a tie of a copy stands for, the same or the one alike), `TextRec`, `NoteRec`, `ProjectionRec`, `ProjectionSource`, `OffsetRec`, `ContourRec`, `ContourClosure` - the other items of a sketch: figures, patterns and mirrors (`PatternKind::Mirror`), texts, notes, projections of body edges, offsets, contours
- `Node`, `NodeState`, `RollbackBar`, `BodyRef`, `BodySlot`, `BodySlot::OWN`, `FeatureKind`, `Combine`, `Target` - a node of the timeline, its operation, whether it is built, the body it reads and how its tool meets a body
- `PrismFeature`, `Extent`, `RevolveFeature`, `SweepFeature`, `LoftFeature`, `LoftFeature::in_order`, `LoftFeature::of_sections`, `LoftSection`, `FaceSection`, `PrimitiveFeature` - the operations that make a solid from a profile or from nothing; the profile of an extrusion or a sweep holds contours of a sketch and flat faces of bodies, and a section of a loft is a contour or a flat face, each at its place in order; an extrusion reaches a length, through all, up to a face of any body of the part or of a sheet, or up to a base or datum plane - toward it or on the side turned, at the first or the last crossing of a face
- `FilletFeature`, `ChamferFeature`, `LegOrder` (the faces of an edge told by the axes, or by the walk for a chamfer of a released file), `ShellFeature`, `DraftFeature`, `HoleFeature`, `ThreadFeature`, `AugerFeature`, `PushFaceFeature`, `RemoveFaceFeature`, `ThickenFeature` - the operations that change a body in place
- `MirrorFeature`, `LinearArrayFeature`, `CircularArrayFeature`, `BodyBooleanFeature`, `MoveFeature`, `PieceFeature`, `MirrorPartFeature`, `InstanceFeature` - the operations that copy, place or combine whole bodies; a linear or circular array copies its body whole or repeats the features it names
- `ImportFeature`, `MeshPieceFeature`, `MeshSolidFeature`, `MeshRecognisedFeature`, `SourceItem` - the operations that bring a body from a file or a mesh
- `FaceCopyFeature`, `OffsetSurfaceFeature`, `SurfaceReplaceFeature`, `PatchFeature`, `StitchFeature`, `TrimFeature`, `SplitFaceFeature`, `SplitBodyFeature`, `FeaturePlane`, `BodyAxis`, `AxisOnBody` - the operations on surfaces and the splits by a plane; a plane or an axis read from a body at every rebuild
- `PlaneRec`, `PlaneDef`, `PlaneOffset`, `OffsetBase`, `PointRec`, `PointDef`, `AxisRec`, `AxisDef`, `XyzValues`, `XyzValues::along` - datum planes, points and axes, by their definition
- `DatumRec`, `DatumRec::held_by`, `DatumRec::of`, `DatumRec::id`, `DatumRec::value`, `DatumRec::key`, `DatumRec::field_of`, `DatumValue::record` - the record of a datum: held by a node, named by an id, each of its numbers and their keys, and the datum a number belongs to
- `ParamRec` - a global parameter
- `ComponentRec`, `ComponentKind`, `Visibility`, `Grounding` - a part or an assembly, shown or hidden, grounded or free
- `ConnectorRec`, `ConnectorAnchor`, `ConnectorAnchor::shape`, `AnchorShape`, `ConnectorLife`, `ConnectorFacing`, `SecondaryAxis`, `AttachPoint` - a mate connector: a named frame on a component and what it stands on
- `JointRec`, `JointKind`, `JointSlots`, `JointSlots::get`, `JointSlots::get_mut`, `SlotRec`, `SlotRec::free`, `SlotLimits`, `JointSide`, `JointScope`, `JointHold`, `slide_default`, `slides_by_default` - a joint between two connectors and its three slots, and the axis a slider slides along unless another is chosen
- `MateRec`, `MateKind`, `WidthMate`, `TangentMate`, `TangentSurface` - mates that are not a joint between a pair of connectors
- `RelationRec`, `RelationKind`, `RelationKind::motions`, `RelationKind::joints`, `RelationKind::ratio_meaning`, `RelationSlot`, `RelationSense` - a relation between two joint slots
- `CompPatternRec`, `CompPatternLayout`, `CompPatternAxis`, `CompRows`, `CopiesMade` - a pattern of components
- `ExternalRefRec`, `ExternalSource`, `ExternalSource::body` - a reference from one component into another's geometry: a face a sketch stands on, or an edge an axis of a revolution or a circular pattern lies along
- `FreeContourRec`, `FreeContourRec::contour` - a contour standing outside every sketch and the exact contour its curves make
- `SourceRec`, `SideRec`, `Colours`, `FaceColour`, `TriangleColours`, `TriangleColours::new`, `TriangleColours::of_triangles`, `TriangleColours::of_triangle`, `TriangleColours::palette`, `MAX_PALETTE` - the embedded originals of imported files and the colours files gave to parts, faces and triangles
- `Colours::of_part`, `PART_COLOURS`, `part_turns`, `PartTurns`, `keep_colours_past_a_deletion` - the colour of a part (kept, else the colour of its turn among the parts), and the colours of their turns kept for the parts left when an edit takes a part away
- `Document::audit`, `Fault`, `FaultCode`, `FaultCode::ALL`, `FaultCode::key`, `FaultPlace`, `FaultFacts` - check every invariant of a document
- `Document::authored_key`, `DocKey`, `DocKey::bits`, `DocKey::from_bits`, `record_digest` - the dirty key, computed once per commit; the digest of one record
- `to_file`, `from_file`, `Loaded`, `Producer`, `DocumentFile`, `TimelineFile`, `ComponentsFile`, `SourceEntry`, `SideEntry` - the document <-> file schema; a file read back as a checked document
- `to_ron`, `from_ron` - the file schema <-> its text
- `LoadError`, `FieldPath`, `FieldPath::written`, `PathStep`, `PathStep::written`, `TextSpot` - why a file was refused, and where
- `Refusal`, `Refusal::said`, `Refusal::informed`, `Refusal::structure`, `Refusal::gone`, `Refusal::gone_whole`, `Refusal::of_name`, `Refusal::hint`, `RefusalCode`, `RefusalPlace`, `InputSlot`, `StructureRefusal` - the one refusal type of every operation of the program, and what it is about (`informed`: refused in the tone of information, telling what to do instead; `of_name`: a refusal of the name given with a value; `hint`: what it says under the pointer past its words, a taken name why two values cannot share one)
- `ValueRefusal`, `ValueRefusal::at`, `ValueRefusal::whole`, `ValueRefusal::placed`, `ValueRefusal::of_dimension`, `ValueRefusal::of_key` - a refusal of a typed value, placed at its key, its request or an input, in the words of the dimension that holds it; `NameHolder` - who holds a name a value cannot take: a value by where it lives, or another value of the same request

## Must not
- hold derived data (meshes, solved placements, rebuild errors, caches): that is `qymcad-rebuild`
- give a writable document outside `History::run` or a gesture
- decide the spec of a value: specs come through `SpecSource` from a higher layer
- write words for the person: `Refusal` and `Fault` say themselves through `Said`
- depend on egui, eframe, wgpu, `qymcad-words`, `qymcad-occt` or a crate of a higher layer
