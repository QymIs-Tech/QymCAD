//! HOW A POCKET TAKES ITS MATERIAL, from the record to the path and the file: by rings or adaptive, each laid by the
//! toolpath as asked, kept and read back as it was; rings, which a file of before says nothing of, are not written.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{chain, path_asked, set_up};
use qymcad_cam::{
    CamTool, OperationDraft, OperationKind, PathWork, PocketRecord, RecordOp, SetupSide, read_section, write_section,
};
use qymcad_toolpath::{ClearBy, Coolant};

#[test]
fn every_way_of_clearing_a_pocket_is_cut_as_asked_kept_and_read_back() {
    let mut paths = Vec::new();
    for clearing in [ClearBy::Rings, ClearBy::Adaptive] {
        let mut held = set_up(1);
        let mill = CamTool::fresh_end_mill();
        let mut record = PocketRecord::of(vec![chain(held.parts[0], 4)], &mill);
        record.clearing = clearing;
        let kind = OperationKind::Pocket(record);
        let path = path_asked(&held, SetupSide::Top, &kind).expect("a path");
        let PathWork::Moves(moves) = path.work else { panic!("{clearing:?}: the moves of a pocket") };
        assert!(!moves.moves().is_empty(), "{clearing:?}: no moves");
        paths.push(moves);
        let draft = OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: qymcad_cam::OpCopies::One,
            setup: held.setups[0],
            name: None,
            coolant: Coolant::Off,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
            tool: mill,
            kind,
        };
        held.add_row(RecordOp::AddOperation(Box::new(draft)));
        let bytes = write_section(&held.section).expect("written");
        assert_eq!(read_section(&bytes).expect("read"), held.section, "{clearing:?}: what was kept comes back");
        let text = String::from_utf8(bytes).expect("text");
        assert_eq!(text.contains("clearing"), clearing == ClearBy::Adaptive, "{clearing:?}: written as it should be");
    }
    assert_ne!(paths.first(), paths.last(), "adaptive is laid as rings are");
}
