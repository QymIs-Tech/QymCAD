//! TEMPLATES OF OPERATIONS: an operation of every kind with its geometry taken out holds none and keeps its values,
//! given its own geometry back it is the operation it was, and given geometry of another shape or count it is refused;
//! a template made of the rows of a plan and laid back on their geometry is the same rows, added in one step that a
//! second step takes out again; a step that finds nothing is left out and named; the law of a template refuses by
//! table, at its maker and at the door of its library; a library of templates written and read back is the same.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use std::cell::Cell;

use common::{SetUp, chain, of_every_kind, set_up};
use qymcad_cam::{
    CamOp, CamRefusal, CamSection, CamTool, ContourRecord, ContourSide, CurvesTaken, CycleBack, DrillBottom,
    DrillCycleKind, DrillHeights, DrillRates, DrillRatesBy, DrillRecord, FaceRecord, FaceTo, FlatsRecord,
    GeometryMisfit, GeometryRule, HolesTaken, LibraryRecord, Made, ManualStep, OpGeometry, OpTemplate, OperationDraft,
    OperationId, OperationKind, PlanRow, PocketRecord, RecordOp, RowDraft, SlotRecord, StepWords, SurfaceWay,
    TemplateLibrary, TemplateOperation, TemplateProblem, TemplateStep, apply, built_in_templates, check, read_section,
};
use qymcad_home::{Resource, ResourceId};
use qymcad_math::Length;
use qymcad_phrase::Said;
use qymcad_tooling::{LibraryEntry, LibraryProblem, ToolLibrary, built_in_tool_libraries};
use qymcad_toolpath::{Coolant, RecordName};

/// The most steps a template holds, as its law says it (`MOST_STEPS` of `src/template.rs`).
const MOST_STEPS: usize = 200;

/// An operation of every kind on the first part of `held`: those of [`of_every_kind`], a facing down to a face and one
/// down to the top of the part, and a slot.
fn every_kind(held: &SetUp) -> Vec<OperationDraft> {
    let mill = CamTool::fresh_end_mill();
    let mut drafts = of_every_kind(held.parts[0], held.setups[0]);
    let draft = |kind| OperationDraft {
        zero: qymcad_cam::OpZero::AsSetup,
        copies: qymcad_cam::OpCopies::One,
        setup: held.setups[0],
        name: None,
        coolant: Coolant::Off,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        tool: mill.clone(),
        kind,
    };
    drafts.push(draft(OperationKind::Face(FaceRecord::of(FaceTo::Plane(chain(held.parts[0], 4)), &mill))));
    drafts.push(draft(OperationKind::Face(FaceRecord::of(FaceTo::TopOf(held.parts[0]), &mill))));
    drafts.push(draft(OperationKind::Slot(SlotRecord::of(chain(held.parts[0], 4), &mill))));
    drafts
}

/// The shape of the geometry a kind takes, by a match with no catch-all: a kind added breaks the build here until
/// the table says what it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Takes {
    /// Curves, any number of takings.
    SeveralCurves,
    /// Curves, exactly one taking.
    OneCurves,
    /// Flat areas.
    Areas,
    /// Holes.
    Holes,
    /// Parts, whole.
    Parts,
}

/// What `kind` takes.
fn takes(kind: &OperationKind) -> Takes {
    match kind {
        OperationKind::Contour(_) | OperationKind::Pocket(_) | OperationKind::Chamfer(_) => Takes::SeveralCurves,
        OperationKind::Face(_) | OperationKind::Slot(_) | OperationKind::Engrave(_) | OperationKind::VCarve(_) => {
            Takes::OneCurves
        }
        OperationKind::Flats(_) => Takes::Areas,
        OperationKind::Drill(_) | OperationKind::Bore(_) | OperationKind::Thread(_) => Takes::Holes,
        OperationKind::Surface(surface) => match surface.way {
            SurfaceWay::Project(_) => Takes::OneCurves,
            SurfaceWay::Rough(_) | SurfaceWay::Waterline(_) | SurfaceWay::Parallel(_) | SurfaceWay::Pencil(_) => {
                Takes::Parts
            }
        },
    }
}

/// Whether `geometry` holds nothing of a part: no curve, no area, no hole.
fn holds_nothing(geometry: &OpGeometry) -> bool {
    match geometry {
        OpGeometry::Curves(curves) => curves.iter().all(|taken| taken.runs.is_empty()),
        OpGeometry::Areas(areas) => areas.is_empty(),
        OpGeometry::Holes(holes) => holes.holes.is_empty(),
        OpGeometry::TopOf(_) => false,
        OpGeometry::Parts(parts) => parts.is_empty(),
    }
}

/// The template the text of `steps` reads as, named "Plate": what a file of a library holds, checked by no one yet.
fn template_of(steps: &[TemplateStep]) -> OpTemplate {
    let name = ron::to_string(&RecordName::Typed("Plate".to_owned())).expect("a name written");
    let steps = ron::to_string(steps).expect("steps written");
    ron::from_str(&format!("(name: {name}, steps: {steps})")).expect("a template read")
}

/// A step of a template: `kind` blanked, cut with `tool`, its geometry picked.
fn step_of(kind: &OperationKind, tool: CamTool) -> TemplateStep {
    TemplateStep::Operation(Box::new(TemplateOperation {
        zero: qymcad_cam::OpZero::AsSetup,
        name: None,
        tool,
        kind: kind.blanked(),
        coolant: Coolant::Off,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        takes: GeometryRule::Picked,
    }))
}

/// A manual step of a template.
fn words_step() -> TemplateStep {
    TemplateStep::Manual(StepWords::new("turn the clamp").expect("words"))
}

/// A plan of an operation of every kind of [`of_every_kind`] with a manual step among them, added as one step.
struct Planned {
    /// The section.
    section: CamSection,
    /// The rows added, in their order.
    ids: Vec<OperationId>,
    /// The setup they stand in.
    setup: qymcad_cam::SetupId,
}

/// The rows of [`Planned`].
fn planned() -> Planned {
    let held = set_up(1);
    let words = StepWords::new("turn the clamp").expect("words");
    let mut drafts = of_every_kind(held.parts[0], held.setups[0]);
    // every other operation turns its spindle counter-clockwise: a template and a library keep the turn
    for draft in drafts.iter_mut().skip(1).step_by(2) {
        draft.turn = qymcad_toolpath::SpindleTurn::CounterClockwise;
    }
    let mut rows: Vec<RowDraft> = drafts.into_iter().map(RowDraft::from).collect();
    rows.insert(3, RowDraft::Manual(ManualStep { setup: held.setups[0], words }));
    let applied = apply(&held.section, &CamOp::Record(RecordOp::AddRows(rows))).expect("the rows added");
    let Made::Operations(ids) = applied.made else { panic!("rows made") };
    Planned { section: applied.section, ids, setup: held.setups[0] }
}

/// The rows `ids` of `section` as rows to be added again: each operation as its draft, each manual step as it is.
fn drafts_of(section: &CamSection, ids: &[OperationId]) -> Vec<RowDraft> {
    let rows = section.rows().filter(|entry| ids.contains(&entry.id));
    rows.map(|entry| match entry.row {
        PlanRow::Operation(op) => RowDraft::from(section.draft(op).expect("the draft of an operation held")),
        PlanRow::Manual(step) => RowDraft::Manual(step.clone()),
    })
    .collect()
}

#[test]
fn every_kind_blanked_holds_no_geometry_keeps_its_values_and_takes_its_own_geometry_back() {
    let held = set_up(1);
    for draft in every_kind(&held) {
        let what = format!("{:?}", draft.kind);
        let blank = draft.kind.blanked();
        assert!(!draft.kind.is_blank(), "{what}: an operation on a part reads as blank");
        assert!(blank.is_blank(), "{what}: blanked is not blank");
        assert!(holds_nothing(&blank.geometry()), "{what}: blanked still holds {:?}", blank.geometry());
        assert_eq!(blank.blanked(), blank, "{what}: blanked twice is not blanked once");
        assert_eq!(takes(&blank), takes(&draft.kind), "{what}: blanked became another kind");
        assert_eq!(blank.values_refused(&draft.tool), draft.kind.values_refused(&draft.tool), "{what}: its values");
        assert_eq!(blank.taking(draft.kind.geometry()), Ok(draft.kind.clone()), "{what}: its geometry given back");
        assert_eq!(draft.kind.taking(draft.kind.geometry()), Ok(draft.kind.clone()), "{what}: its geometry again");
    }
}

#[test]
fn geometry_of_another_shape_or_a_count_a_kind_does_not_take_is_refused_for_every_kind() {
    let held = set_up(1);
    let one = || chain(held.parts[0], 4);
    let curves = |count: usize| OpGeometry::Curves((0..count).map(|_| one()).collect());
    let holes = || OpGeometry::Holes(HolesTaken::blank());
    let areas = || OpGeometry::Areas(vec![common::flat(one())]);
    for draft in every_kind(&held) {
        let what = format!("{:?}", draft.kind);
        let blank = draft.kind.blanked();
        let misfit = |geometry: OpGeometry| blank.taking(geometry).err();
        let other = Some(GeometryMisfit::OtherShape);
        // the top of a part is taken by a facing alone, down to a face or to a top alike
        let top = misfit(OpGeometry::TopOf(held.parts[0]));
        assert_eq!(top, if matches!(draft.kind, OperationKind::Face(_)) { None } else { other }, "{what}: a top");
        // whole parts are taken by a cut over their surface alone
        let whole = misfit(OpGeometry::Parts(vec![held.parts[0]]));
        assert_eq!(whole, if takes(&draft.kind) == Takes::Parts { None } else { other }, "{what}: whole parts");
        match takes(&draft.kind) {
            Takes::SeveralCurves => {
                assert_eq!(misfit(holes()), other, "{what}");
                assert_eq!(misfit(areas()), other, "{what}");
                assert_eq!(misfit(curves(2)), None, "{what}: two takings");
                assert_eq!(misfit(curves(0)), None, "{what}: no taking");
            }
            Takes::OneCurves => {
                assert_eq!(misfit(holes()), other, "{what}");
                assert_eq!(misfit(areas()), other, "{what}");
                assert_eq!(misfit(curves(0)), Some(GeometryMisfit::NotOne { given: 0 }), "{what}");
                assert_eq!(misfit(curves(2)), Some(GeometryMisfit::NotOne { given: 2 }), "{what}");
                assert_eq!(misfit(curves(1)), None, "{what}: one taking");
            }
            Takes::Areas => {
                assert_eq!(misfit(holes()), other, "{what}");
                assert_eq!(misfit(curves(1)), other, "{what}");
                assert_eq!(misfit(areas()), None, "{what}: areas");
            }
            Takes::Holes => {
                assert_eq!(misfit(curves(1)), other, "{what}");
                assert_eq!(misfit(areas()), other, "{what}");
                assert_eq!(misfit(holes()), None, "{what}: holes");
            }
            Takes::Parts => {
                assert_eq!(misfit(curves(1)), other, "{what}");
                assert_eq!(misfit(areas()), other, "{what}");
                assert_eq!(misfit(holes()), other, "{what}");
            }
        }
    }
}

#[test]
fn a_template_of_the_rows_of_a_plan_laid_back_on_their_geometry_adds_the_same_rows_in_one_step() {
    let Planned { section, ids, setup } = planned();
    let template = OpTemplate::of_rows(&section, &ids, RecordName::Typed("Plate".to_owned())).expect("a template");
    assert_eq!(template.problem(), None);
    assert_eq!(template.steps().len(), ids.len(), "a step for every row");
    // the rule each step finds its geometry by: holes of one diameter by it, flat areas of the whole part anew
    for (step, id) in template.steps().iter().zip(&ids) {
        let Some(op) = section.operation(*id) else {
            assert!(matches!(step, TemplateStep::Manual(_)), "{id:?}: a manual step kept as another step");
            continue;
        };
        let TemplateStep::Operation(kept) = step else { panic!("{id:?}: an operation kept as a manual step") };
        assert!(kept.kind.is_blank(), "{id:?}: a step holds geometry");
        let rule = match &op.kind {
            OperationKind::Surface(surface) if surface.way.curves().is_none() => GeometryRule::WholeParts,
            OperationKind::Drill(_) | OperationKind::Thread(_) => GeometryRule::HolesOf { diameter: Length::mm(5.0) },
            OperationKind::Bore(_) => GeometryRule::HolesOf { diameter: Length::mm(20.0) },
            OperationKind::Flats(_) => GeometryRule::FoundFlats,
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Face(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Surface(_)
            | OperationKind::Chamfer(_) => GeometryRule::Picked,
        };
        assert_eq!(kept.takes, rule, "{:?}", op.kind);
        assert_eq!(Some(&kept.tool), section.tool(op.tool), "{id:?}: the cutter kept whole");
    }
    // laid with the geometry of the rows it was made of, in the order of its steps
    let geometries: Vec<OpGeometry> =
        ids.iter().filter_map(|id| section.operation(*id)).map(|op| op.kind.geometry()).collect();
    let next = Cell::new(0);
    let found = |step: &TemplateOperation| {
        let at = next.get();
        next.set(at + 1);
        geometries.get(at).and_then(|geometry| step.kind.taking(geometry.clone()).ok())
    };
    let laid = template.laid(setup, &found);
    assert_eq!(laid.missed, Vec::<usize>::new());
    assert_eq!(laid.rows, drafts_of(&section, &ids), "the rows laid are not the rows the template was made of");
    // added as one step: as many rows, the same records, the cutters found in the table
    let added = apply(&section, &CamOp::Record(RecordOp::AddRows(laid.rows))).expect("the template laid");
    let Made::Operations(again) = added.made.clone() else { panic!("rows made") };
    assert_eq!(again.len(), ids.len());
    assert_eq!(drafts_of(&added.section, &again), drafts_of(&section, &ids));
    assert_eq!(added.section.tools().count(), section.tools().count(), "a cutter of the table put in twice");
    assert_eq!(read_section(&added.change.main).as_ref(), Ok(&added.section), "the change is not the section after");
    // taken out again by one step: the plan as it was
    let removed = apply(&added.section, &CamOp::Record(RecordOp::RemoveRows(again))).expect("the rows taken out");
    let plan = |of: &CamSection| of.rows().map(|entry| entry.row.clone()).collect::<Vec<PlanRow>>();
    let order = |of: &CamSection| of.rows().map(|entry| entry.id).collect::<Vec<OperationId>>();
    assert_eq!(plan(&removed.section), plan(&section));
    assert_eq!(order(&removed.section), order(&section));
}

#[test]
fn a_facing_down_to_the_top_of_a_part_is_kept_in_a_template_as_such_and_laid_down_to_the_top_of_the_part_laid_on() {
    let mut held = set_up(2);
    let mill = CamTool::fresh_end_mill();
    for at in 0..2 {
        let kind = OperationKind::Face(FaceRecord::of(FaceTo::TopOf(held.parts[at]), &mill));
        let draft = OperationDraft { kind, ..held.contour(at) };
        held.add_row(RecordOp::AddOperation(Box::new(draft)));
    }
    let ids: Vec<OperationId> = held.section.rows().map(|entry| entry.id).collect();
    let template = OpTemplate::of_rows(&held.section, &ids, RecordName::Typed("Plate".to_owned())).expect("a template");
    for (step, id) in template.steps().iter().zip(&ids) {
        let TemplateStep::Operation(kept) = step else { panic!("{id:?}: an operation kept as a manual step") };
        assert_eq!(kept.takes, GeometryRule::TopOfPart, "{id:?}");
        assert!(kept.kind.is_blank(), "{id:?}: a step holds its part");
        // laid on another part, it goes down to the top of that part, its values as they were
        let other = held.parts[1];
        let laid = kept.kind.taking(OpGeometry::TopOf(other)).expect("laid");
        let op = held.section.operation(*id).expect("the row");
        let OperationKind::Face(record) = &op.kind else { panic!("{id:?}: not a facing") };
        let asked = OperationKind::Face(FaceRecord { to: FaceTo::TopOf(other), ..record.clone() });
        assert_eq!(laid, asked, "{id:?}");
    }
}

#[test]
fn a_step_that_finds_no_geometry_is_left_out_and_named_and_the_manual_steps_stay() {
    let Planned { section, ids, setup } = planned();
    let template = OpTemplate::of_rows(&section, &ids, RecordName::Typed("Plate".to_owned())).expect("a template");
    let laid = template.laid(setup, &|_| None);
    let operations: Vec<usize> = template
        .steps()
        .iter()
        .enumerate()
        .filter(|(_, step)| matches!(step, TemplateStep::Operation(_)))
        .map(|(at, _)| at + 1)
        .collect();
    assert_eq!(laid.missed, operations, "every operation step is named, from 1");
    let manual: Vec<RowDraft> =
        drafts_of(&section, &ids).into_iter().filter(|row| matches!(row, RowDraft::Manual(_))).collect();
    assert_eq!(laid.rows, manual);
    // only manual steps laid: refused nothing, they are rows like any other
    assert_eq!(check(&section, &CamOp::Record(RecordOp::AddRows(laid.rows))), None);
}

#[test]
fn rows_added_as_none_or_with_one_refused_are_refused_whole_as_that_row_alone() {
    let mut held = set_up(1);
    let words = StepWords::new("turn the clamp").expect("words");
    held.add_row(RecordOp::AddManual(ManualStep { setup: held.setups[0], words: words.clone() }));
    let add = |rows: Vec<RowDraft>| check(&held.section, &CamOp::Record(RecordOp::AddRows(rows)));
    assert_eq!(add(Vec::new()), Some(CamRefusal::NothingToAdd));
    // a contour cut with a drill: refused as an operation added alone is
    let bad = OperationDraft { tool: CamTool::fresh_drill(Length::mm(5.0)), ..held.contour(0) };
    let alone = check(&held.section, &CamOp::Record(RecordOp::AddOperation(Box::new(bad.clone()))));
    assert!(alone.is_some(), "a contour cut with a drill is taken");
    let good = RowDraft::from(held.contour(0));
    let step = RowDraft::Manual(ManualStep { setup: held.setups[0], words });
    let bad = RowDraft::from(bad);
    let asked = [vec![bad.clone()], vec![good.clone(), bad.clone()], vec![step, good, bad]];
    for rows in asked {
        assert_eq!(add(rows), alone);
    }
}

/// A law of a template broken, and the problem said of it.
struct Broken {
    /// What is broken.
    what: &'static str,
    /// The template.
    template: OpTemplate,
    /// The problem.
    problem: TemplateProblem,
}

#[test]
fn the_law_of_a_template_refuses_by_table_and_its_library_refuses_the_same_in_words() {
    let held = set_up(1);
    let mill = CamTool::fresh_end_mill();
    let contour = held.contour(0).kind;
    let OperationKind::Contour(record) = &contour else { panic!("a contour") };
    let sunk = OperationKind::Contour(ContourRecord { step_down: Length::mm(-1.0), ..record.clone() });
    let with_geometry = TemplateStep::Operation(Box::new(TemplateOperation {
        zero: qymcad_cam::OpZero::AsSetup,
        name: None,
        tool: mill.clone(),
        kind: contour.clone(),
        coolant: Coolant::Off,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        takes: GeometryRule::Picked,
    }));
    let good = || step_of(&contour, mill.clone());
    let many = |count: usize| {
        let mut steps = vec![good()];
        steps.extend((1..count).map(|_| words_step()));
        template_of(&steps)
    };
    // the law holds at its edge
    assert_eq!(many(MOST_STEPS).problem(), None, "{MOST_STEPS} steps");
    assert_eq!(template_of(&[words_step(), good()]).problem(), None);
    let broken = [
        Broken { what: "no step", template: template_of(&[]), problem: TemplateProblem::NoOperation },
        Broken { what: "manual only", template: template_of(&[words_step()]), problem: TemplateProblem::NoOperation },
        Broken { what: "too many", template: many(MOST_STEPS + 1), problem: TemplateProblem::TooMany { most: 200 } },
        Broken {
            what: "geometry",
            template: template_of(&[words_step(), with_geometry]),
            problem: TemplateProblem::HoldsGeometry { step: 2 },
        },
        Broken {
            what: "a contour cut with a drill",
            template: template_of(&[words_step(), step_of(&contour, CamTool::fresh_drill(Length::mm(5.0)))]),
            problem: TemplateProblem::Step { step: 2, refusal: CamRefusal::ToolNotFit },
        },
    ];
    let library = TemplateLibrary::new(ResourceId::declared("my-templates"), RecordName::Typed("Mine".to_owned()));
    for case in broken {
        assert_eq!(case.template.problem(), Some(case.problem.clone()), "{}", case.what);
        let entry = LibraryEntry { key: "bad".to_owned(), record: case.template.clone() };
        let refused = LibraryProblem::Record { key: "bad".to_owned(), why: case.problem.phrase() };
        assert_eq!(library.with(entry).err(), Some(refused.clone()), "{}: put in a library", case.what);
        let text = ron::to_string(&case.template).expect("a template written");
        let row = format!("(key: \"bad\", template: {text})");
        let file = format!("(format: 1, id: \"my-templates\", name: Typed(\"Mine\"), templates: [{row}])");
        assert_eq!(TemplateLibrary::parse(file.as_bytes()).err(), Some(refused), "{}: read from a file", case.what);
    }
    // a value the toolpath does not take, at the step it stands at
    let refused = template_of(&[words_step(), good(), step_of(&sunk, mill)]).problem();
    assert!(
        matches!(refused, Some(TemplateProblem::Step { step: 3, refusal: CamRefusal::Value { .. } })),
        "a step down below zero: {refused:?}"
    );
    // rows of no operation make none
    let Planned { section, ids, .. } = planned();
    let name = || RecordName::Typed("Plate".to_owned());
    let manual: Vec<OperationId> = ids.iter().copied().filter(|id| section.operation(*id).is_none()).collect();
    assert_eq!(OpTemplate::of_rows(&section, &manual, name()).err(), Some(TemplateProblem::NoOperation));
    assert_eq!(OpTemplate::of_rows(&section, &[], name()).err(), Some(TemplateProblem::NoOperation));
}

#[test]
fn a_library_of_templates_written_and_read_back_is_the_same_library_and_writes_the_same_text() {
    let Planned { section, ids, .. } = planned();
    let whole = OpTemplate::of_rows(&section, &ids, RecordName::Typed("Plate".to_owned())).expect("a template");
    let half = OpTemplate::of_rows(&section, &ids[..ids.len() / 2], RecordName::Described).expect("a template");
    let library = TemplateLibrary::new(ResourceId::declared("my-templates"), RecordName::Typed("Mine".to_owned()))
        .with(LibraryEntry { key: "plate".to_owned(), record: whole.clone() })
        .and_then(|library| library.with(LibraryEntry { key: "half".to_owned(), record: half }))
        .expect("two templates put in");
    let text = library.written().expect("the library written");
    let read = TemplateLibrary::parse(text.as_bytes()).expect("the library read back");
    let counter = |library: &TemplateLibrary| {
        let steps = library.record("plate").map(|entry| entry.record.steps().to_vec()).unwrap_or_default();
        let counter = |step: &&TemplateStep| match step {
            TemplateStep::Operation(op) => op.turn == qymcad_toolpath::SpindleTurn::CounterClockwise,
            TemplateStep::Manual(_) => false,
        };
        steps.iter().filter(counter).count()
    };
    assert!(counter(&library) > 0, "GUARD: the template holds a spindle turned counter-clockwise");
    assert_eq!(counter(&read), counter(&library), "the turn of the spindle is not read back");
    assert_eq!(read, library);
    assert_eq!(read.written().expect("written again"), text, "written twice, two texts");
    assert_eq!(read.record("plate").map(|entry| &entry.record), Some(&whole));
    // a template put again under its key takes its place, not a second one
    let again = read.with(LibraryEntry { key: "plate".to_owned(), record: whole }).expect("put again");
    assert_eq!(again, read);
}

/// The library of cutters the starting templates cut with.
const CUTTERS: &str = "router-start";

/// The cutter `key` of the built-in library of cutters, numbered `number` in the table it is put into.
fn cutter(number: u32, key: &str) -> CamTool {
    let built_in = built_in_tool_libraries();
    let library = ToolLibrary::read(built_in[0].bytes.clone()).expect("the built-in cutters read");
    assert_eq!(library.id().as_str(), CUTTERS, "GUARD: the library of the starting cutters");
    let entry = library.record(key).unwrap_or_else(|| panic!("no built-in cutter `{key}`"));
    let from = LibraryRecord { library: library.id().clone(), key: key.to_owned() };
    CamTool::from_library(number, entry.record.clone(), from)
}

/// A step that cuts `kind` with `tool` on what `takes` finds.
fn finds(kind: &OperationKind, tool: &CamTool, takes: GeometryRule) -> TemplateStep {
    let kind = kind.blanked();
    let turn = qymcad_toolpath::SpindleTurn::Clockwise;
    let zero = qymcad_cam::OpZero::AsSetup;
    let op = TemplateOperation { name: None, tool: tool.clone(), kind, coolant: Coolant::Off, turn, zero, takes };
    TemplateStep::Operation(Box::new(op))
}

/// The contour along `side` of what is picked, `left` mm left on its walls.
fn contour_step(side: ContourSide, left: f64) -> TemplateStep {
    let mill = cutter(1, "flat-6-2f");
    let mut contour = ContourRecord::of(vec![CurvesTaken::blank()], &mill);
    contour.side = side;
    contour.stock_to_leave = Length::mm(left);
    finds(&OperationKind::Contour(contour), &mill, GeometryRule::Picked)
}

/// A drilling of a starting template: its cutter, how it goes down, where it stops, its feed and its speed.
struct Down {
    tool: CamTool,
    cycle: DrillCycleKind,
    bottom: DrillBottom,
    feed: f64,
    spindle: f64,
}

/// A thread of a starting template: its nominal diameter, its pitch, the hole it is tapped in, the cutters of the hole
/// and of the thread.
struct Thread {
    nominal: f64,
    pitch: f64,
    hole: f64,
    drill: &'static str,
    tap: &'static str,
}

/// The four drillings of `thread`: a spot 4 mm wide, the drill in pecks of its diameter, a countersink 0.4 mm wider
/// than the thread, the tap at 300 turns a minute.
fn thread_steps(thread: &Thread) -> Vec<TemplateStep> {
    let hole = Length::mm(thread.hole);
    let past = DrillBottom::TipThrough { past: Length::mm(1.0) };
    let mouth = |across: f64| DrillBottom::AcrossMouth { across: Length::mm(across) };
    let down = |tool, cycle, bottom, feed, spindle| Down { tool, cycle, bottom, feed, spindle };
    let downs = [
        down(cutter(1, "spot-6-90"), DrillCycleKind::Drill, mouth(4.0), 150.0, 3000.0),
        down(cutter(2, thread.drill), DrillCycleKind::Peck { step: hole }, past, 200.0, 2000.0),
        down(cutter(3, "countersink-10-90"), DrillCycleKind::Drill, mouth(thread.nominal + 0.4), 100.0, 1000.0),
        down(cutter(4, thread.tap), DrillCycleKind::Tap, past, 300.0 * thread.pitch, 300.0),
    ];
    let step = |down: Down| {
        let Down { tool, cycle, bottom, feed, spindle } = down;
        let record = DrillRecord {
            holes: HolesTaken::blank(),
            cycle,
            heights: DrillHeights { clearance: Length::mm(10.0), feed_above: Length::mm(2.0), bottom },
            rates: DrillRates { feed, spindle, by: DrillRatesBy::OFFERED },
            back: CycleBack::Clearance,
        };
        finds(&OperationKind::Drill(record), &tool, GeometryRule::HolesOf { diameter: hole })
    };
    downs.into_iter().map(step).collect()
}

/// THE STARTING SET AS THE MAKERS OF THE RECORDS MAKE IT: what `templates/start.ron` must hold.
fn starting_set() -> TemplateLibrary {
    let mill = cutter(1, "flat-6-2f");
    let blank = || vec![CurvesTaken::blank()];
    let to_size = |side| contour_step(side, 0.0);
    let facing = FaceRecord::of(FaceTo::Plane(CurvesTaken::blank()), &mill);
    let pocket = PocketRecord { stock_to_leave: Length::mm(0.3), ..PocketRecord::of(blank(), &mill) };
    let flats = OperationKind::Flats(FlatsRecord::of(Vec::new(), &mill));
    let m6 = Thread { nominal: 6.0, pitch: 1.0, hole: 5.0, drill: "drill-5", tap: "tap-m6" };
    let m8 = Thread { nominal: 8.0, pitch: 1.25, hole: 6.8, drill: "drill-6-8", tap: "tap-m8" };
    let entry = |key: &str, steps: Vec<TemplateStep>| {
        let name = RecordName::Catalogue(format!("cam-template-{key}"));
        let record = OpTemplate::new(name, steps).unwrap_or_else(|why| panic!("{key}: {why:?}"));
        LibraryEntry { key: key.to_owned(), record }
    };
    let templates = [
        entry(
            "face-contour",
            vec![
                finds(&OperationKind::Face(facing), &mill, GeometryRule::TopOfPart),
                contour_step(ContourSide::Outside, 0.3),
                to_size(ContourSide::Outside),
            ],
        ),
        entry(
            "pocket-finish",
            vec![finds(&OperationKind::Pocket(pocket), &mill, GeometryRule::Picked), to_size(ContourSide::Inside)],
        ),
        entry("flats-outline", vec![finds(&flats, &mill, GeometryRule::FoundFlats), to_size(ContourSide::Outside)]),
        entry("thread-m6", thread_steps(&m6)),
        entry("thread-m8", thread_steps(&m8)),
    ];
    let name = RecordName::Catalogue("cam-lib-templates-start".to_owned());
    let empty = TemplateLibrary::new(ResourceId::declared("templates-start"), name);
    templates.into_iter().fold(empty, |library, entry| library.with(entry).expect("the template put in"))
}

/// THE BAKED STARTING SET IS WHAT THE MAKERS OF THE RECORDS MAKE: every template read, holding its law, its cutters
/// those of the built-in library, its names said in the catalogue. Where it differs, the file the makers make is
/// printed whole, to be put in its place.
#[test]
fn the_built_in_templates_are_what_the_makers_of_the_records_make_and_every_name_of_them_is_said() {
    let built_in = built_in_templates();
    assert_eq!(built_in.len(), 1, "one built-in library of templates");
    let want = starting_set();
    let text = want.written().expect("the starting set written");
    let read = TemplateLibrary::read(built_in[0].bytes.clone());
    let read = read.unwrap_or_else(|why| panic!("the baked templates do not read: {why:?}; the makers make\n{text}"));
    assert_eq!(read, want, "the makers make\n{text}");
    let shown = |name: qymcad_phrase::DisplayName| matches!(name, qymcad_phrase::DisplayName::Made(_));
    assert!(shown(read.shown()), "the name of the library is not of the catalogue");
    for entry in read.records() {
        let name = qymcad_tooling::Shelvable::shown(&entry.record, &entry.key);
        assert!(shown(name), "{}: the name is not of the catalogue", entry.key);
    }
}
