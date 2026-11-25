//! The section of the view in an assembly: the one section tool of the view ([`ViewSection`]) under the Assembly's id
//! and icon, its plane picked on any part seen or from the planes of the tree, and its contract. The one job owned
//! here: the Assembly's registration of the section and its contract.

use std::sync::Arc;

use qymcad_phrase::key;
use qymcad_pick::PickScope;
use qymcad_tool::{
    Aim, FieldCase, FieldKey, IconId, Outcome, RefusalKind, SECTION_OFFSET, SECTION_TILT_FIRST, SECTION_TILT_SECOND,
    SectionOf, Tool, ViewSection,
};

use super::kit::{Basis, Built, FIRST_TOP, Follows, contract, elsewhere, head, one_tool};
use crate::common::{KitFault, ToolGroup, bench, builtin, tool_id};

/// The section of the view.
pub(crate) const TOOL: &str = "section";

/// The contract of the section: the top face of the block cuts the view, as the XY plane does; the document is as it
/// was, whatever the offset and the tilts; the XY plane of the world, picked from the tree of an empty assembly, cuts
/// it alike.
fn built() -> Result<Built, KitFault> {
    let tool = ViewSection::of(SectionOf {
        id: tool_id(&bench()?, TOOL)?,
        head: head(key!("sec-btn"), IconId::AssemblySection, "general/09-viewport")?,
        scope: PickScope::AnyVisible,
        rows: vec![qymcad_tool::RowKind::Plane],
    });
    let case = |field: &FieldKey| FieldCase { field: field.clone(), typical: 5.0, outcome: Outcome::Unchanged };
    let mut contract = contract(Basis {
        tool: tool.spec().id.clone(),
        fixture: "block-in-assembly",
        picks: vec![Aim::Face(FIRST_TOP)],
        wrong: Vec::new(),
        typical: vec![case(&SECTION_OFFSET), case(&SECTION_TILT_FIRST), case(&SECTION_TILT_SECOND)],
        reopened: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        skips: Vec::new(),
        result: Outcome::Unchanged,
        node: None,
        undo: None,
        // the XY plane of the world picked from the tree, as a click on the plane in the view picks it
        fixtures: vec![elsewhere("empty-assembly", vec![Aim::Row(builtin(key!("plane-xy")))], Outcome::Unchanged)?],
        sequences: Vec::new(),
        follows: Follows::default(),
    })?;
    // a click past every plane is refused in the released words of the section's miss (`section_pick_click`)
    for wrong in &mut contract.wrong {
        wrong.refused = RefusalKind::Said(builtin(key!("vp-miss-plane-datum-face")));
    }
    Ok(Built { tool: Arc::new(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}
