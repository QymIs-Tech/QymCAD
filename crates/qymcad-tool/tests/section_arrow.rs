//! The arrow of the section of the view drives the offset alone, by the amount dragged and with no snap: the frame
//! hands the host the millimetres moved since the last step of the drag ([`qymcad_tool::HandleMove`]), so a grab that
//! has not moved changes nothing and the offset follows the pointer in proportion. The plane laid by the offset is
//! checked against the released planes in `tests/section.rs`, a normal along X among them (no degenerate first axis).

use qymcad_help::ArticleId;
use qymcad_phrase::{MessageKey, key};
use qymcad_pick::PickScope;
use qymcad_tool::{
    ArticleRef, Code, Drives, HandleKind, HandleSnap, IconId, IconRef, SECTION_ARROW, SECTION_OFFSET, SectionOf, Tool,
    ToolHead, ToolId, ViewSection, WorkbenchId,
};

#[test]
fn the_arrow_of_the_section_drives_its_offset_by_the_amount_dragged_with_no_snap() {
    let section = ViewSection::of(SectionOf {
        id: ToolId { bench: WorkbenchId::new("part").expect("a bench"), tool: Code::new("section").expect("a code") },
        head: ToolHead {
            name: MessageKey::Builtin(key!("cmd-box")),
            icon: IconRef::Builtin(IconId::PartBox),
            help: ArticleRef::Builtin(ArticleId::new("part/box").expect("an article")),
        },
        scope: PickScope::InContext,
        rows: Vec::new(),
    });
    let spec = section.spec();
    assert_eq!(spec.handles.len(), 1, "the section has one handle, its arrow");
    let arrow = spec.handle(&SECTION_ARROW).expect("the arrow of the offset");
    assert_eq!(arrow.kind, HandleKind::Arrow, "the offset is dragged by an arrow");
    assert_eq!(arrow.drives, Drives::Field(SECTION_OFFSET), "the arrow drives the offset field");
    assert_eq!(arrow.snap, HandleSnap::Free, "the arrow follows the pointer as it is");
}
