//! HOW AN OPERATION GETS INTO THE MATERIAL, from the record to the path: the way down and the leads of a contour and of
//! the walls of a pocket reach the path they ask for; values the toolpath does not take are refused;
//! a file of before these were kept reads as it was cut.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{as_version, path_asked, set_up};
use qymcad_cam::{
    ContourRecord, OpEntry, OpLead, OpLeads, OperationDraft, OperationInput, OperationKind, OperationParts, PartPoint,
    PathOf, PathWork, RecordOp, SetupSide, operation_path, read_section, write_section,
};
use qymcad_math::{Angle, Length, Point3};
use qymcad_toolpath::{InnerCorners, MoveKind, Toolpath};

/// The contour of the shared part changed by `change`.
fn path_of(change: impl FnOnce(&mut ContourRecord)) -> PathOf {
    let held = set_up(1);
    let mut op = held.contour(0);
    let section = &held.section;
    let OperationKind::Contour(record) = &mut op.kind else { panic!("a contour") };
    record.heights.bottom.offset = Length::mm(-6.0);
    change(record);
    let setup = section.setup(op.setup).and_then(|setup| section.measured(setup).ok()).expect("measured");
    let parts = OperationParts::of(section, &op.kind);
    operation_path(
        OperationInput {
            kind: &op.kind,
            tool: &op.tool,
            setup,
            parts: &parts,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
            found: qymcad_cam::StockFound::AsSetup,
        },
        &|| false,
    )
    .expect("a path")
}

/// The moves of `path`.
fn moves(path: &PathOf) -> &Toolpath {
    let PathWork::Moves(toolpath) = &path.work else { panic!("moves") };
    toolpath
}

/// How many moves of `kind` `path` has.
fn count(path: &PathOf, kind: MoveKind) -> usize {
    moves(path).moves().iter().filter(|step| step.kind() == kind).count()
}

#[test]
fn the_way_down_and_the_leads_of_the_record_are_those_of_the_path() {
    let plain = path_of(|_| {});
    assert!(count(&plain, MoveKind::Ramp) > 0 && count(&plain, MoveKind::LeadIn) == 0, "down along the course");
    let plunged = path_of(|record| record.entry = OpEntry::Plunge);
    assert_eq!(count(&plunged, MoveKind::Ramp), 0, "a plunge goes down a slope");
    let helix = OpEntry::Helix { radius: Length::mm(2.0), slope: Angle::degrees(3.0) };
    let wound = path_of(|record| record.entry = helix);
    assert!(count(&wound, MoveKind::Ramp) > 0);
    assert_ne!(moves(&wound), moves(&plain));
    let led = path_of(|record| record.lead_in = OpLead::Straight { length: Length::mm(2.0) });
    assert!(count(&led, MoveKind::LeadIn) > 0, "no lead in");
    let bare = path_of(|record| record.lead_out = OpLead::Direct);
    assert_eq!(count(&bare, MoveKind::LeadOut), 0, "a lead out of none");
}

#[test]
fn a_value_the_toolpath_does_not_take_is_refused_before_the_operation_is_made() {
    let mm = Length::mm;
    let steep = OpEntry::Ramp { slope: Angle::degrees(80.0) };
    let changes: [fn(&mut ContourRecord); 3] = [
        |record| record.entry = OpEntry::Ramp { slope: Angle::degrees(80.0) },
        |record| record.lead_in = OpLead::Arc { radius: Length::mm(0.0) },
        |record| record.lead_out = OpLead::Straight { length: Length::mm(f64::NAN) },
    ];
    let held = set_up(1);
    for change in changes {
        let mut op = held.contour(0);
        let OperationKind::Contour(record) = &mut op.kind else { panic!("a contour") };
        change(record);
        assert!(op.kind.values_refused(&op.tool).is_some(), "{:?}", op.kind);
    }
    let op = held.contour(0);
    let curves = op.kind.curves()[0].clone();
    let slot = qymcad_cam::SlotRecord { entry: steep, ..qymcad_cam::SlotRecord::of(curves.clone(), &op.tool) };
    let pocket =
        qymcad_cam::PocketRecord { entry: steep, ..qymcad_cam::PocketRecord::of(vec![curves.clone()], &op.tool) };
    let face = qymcad_cam::FaceRecord {
        run_out: mm(-1.0),
        ..qymcad_cam::FaceRecord::of(qymcad_cam::FaceTo::Plane(curves), &op.tool)
    };
    for kind in [OperationKind::Slot(slot), OperationKind::Pocket(pocket), OperationKind::Face(face)] {
        assert!(kind.values_refused(&op.tool).is_some(), "{kind:?}");
    }
}

/// THE LEADS OF THE WALLS OF A POCKET are those of its record, kept by a file, left out of it where there are none, and
/// refused by their size before the operation is made.
#[test]
fn the_leads_of_a_pocket_are_cut_kept_by_a_file_and_refused_by_their_size() {
    let op = set_up(1).contour(0);
    let curves = op.kind.curves()[0].clone();
    let arc = OpLead::Arc { radius: Length::mm(1.0) };
    let of = |leads: OpLeads| {
        let pocket = qymcad_cam::PocketRecord { leads, ..qymcad_cam::PocketRecord::of(vec![curves.clone()], &op.tool) };
        OperationKind::Pocket(pocket)
    };
    let rows = [
        OpLeads::default(),
        OpLeads { lead_in: arc, lead_out: OpLead::Direct },
        OpLeads { lead_in: OpLead::Direct, lead_out: OpLead::Straight { length: Length::mm(1.5) } },
        OpLeads { lead_in: arc, lead_out: arc },
    ];
    for leads in rows {
        let mut held = set_up(1);
        held.add_row(RecordOp::AddOperation(Box::new(OperationDraft { kind: of(leads), ..held.contour(0) })));
        let laid = path_asked(&held, SetupSide::Top, &of(leads)).expect("a path");
        let count = |kind| moves(&laid).moves().iter().filter(|step| step.kind() == kind).count();
        assert_eq!(count(MoveKind::LeadOut) > 0, leads.lead_out != OpLead::Direct, "{leads:?}: led off");
        let bytes = write_section(&held.section).expect("written");
        assert_eq!(read_section(&bytes).expect("read"), held.section, "{leads:?}: what was kept comes back");
        let text = String::from_utf8(bytes).expect("text");
        assert_eq!(text.contains("lead_"), leads != OpLeads::default(), "{leads:?}: written with none, or not at all");
    }
    let nothing = OpLeads { lead_in: arc, lead_out: OpLead::Arc { radius: Length::mm(0.0) } };
    assert!(of(nothing).values_refused(&op.tool).is_some(), "a lead of no size is taken");
}

/// A FILE OF BEFORE THESE WERE KEPT is a contour cut as it was: down a slope along its course, the one lead it has the
/// way off it.
#[test]
fn a_file_of_before_these_were_kept_reads_as_a_contour_cut_as_it_was() {
    let mut held = set_up(1);
    let mut op = held.contour(0);
    let plain = {
        let mut held = set_up(1);
        let op = held.contour(0);
        held.add_row(RecordOp::AddOperation(Box::new(op)));
        held.section
    };
    let OperationKind::Contour(record) = &mut op.kind else { panic!("a contour") };
    record.lead_in = OpLead::Straight { length: Length::mm(2.5) };
    record.entry = OpEntry::Plunge;
    record.start = Some(PartPoint { part: record.curves[0].part, at: Point3 { x: 5.0, y: 0.0, z: 0.0 } });
    record.corners = InnerCorners::Relieved;
    held.add_row(RecordOp::AddOperation(Box::new(op)));
    let bytes = write_section(&held.section).expect("written");
    assert_eq!(read_section(&bytes).expect("read"), held.section, "what was kept comes back");
    let text = String::from_utf8(bytes).expect("text");
    let before = as_version(&text, &["lead_in", "entry", "start", "corners"], qymcad_cam::SECTION_VERSION);
    assert!(before.len() < text.len(), "nothing was taken out");
    assert_eq!(read_section(before.as_bytes()).expect("a file of before"), plain);
    let written = String::from_utf8(write_section(&plain).expect("written")).expect("text");
    for field in ["lead_in", "entry", "start:", "corners"] {
        assert!(!written.contains(field), "{field} of a contour that has none is written");
    }
    assert!(written.contains("leads:"), "the way off the course is written as it was");
}
