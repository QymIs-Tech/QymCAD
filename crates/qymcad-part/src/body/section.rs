//! The section of the view in the Part: the one section tool of the view ([`ViewSection`]) under the Part's id and
//! icon, its plane picked in the part worked in or from the planes of the tree, and its contract. The one job owned
//! here: the Part's registration of the section and its contract.

use std::sync::Arc;

use qymcad_phrase::key;
use qymcad_pick::PickScope;
use qymcad_tool::{
    Aim, FieldCase, FieldKey, IconId, Outcome, RefusalKind, RowKind, SECTION_OFFSET, SECTION_TILT_FIRST,
    SECTION_TILT_SECOND, SectionOf, ToolContract, ViewSection, WrongAim,
};

use super::{Built, Fixture, SECTION, VIEW_BUDGET, head, id};
use crate::common::BLOCK;
use crate::common::{NOWHERE, PartFault, builtin};

/// The contract: the top face of the block clicked as the plane; every value and the flip leave the document
/// untouched.
fn contract(tool: &ViewSection) -> Result<ToolContract, PartFault> {
    let case =
        |field: &FieldKey, typical: f64| FieldCase { field: field.clone(), typical, outcome: Outcome::Unchanged };
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: qymcad_tool::Tool::spec(tool).id.clone(),
        fixture: Fixture::Block.of()?,
        picks: vec![Aim::Face(BLOCK.top())],
        // a click past every plane is refused in the released words of the section's miss (`section_pick_click`)
        wrong: vec![WrongAim {
            aim: Aim::Space(NOWHERE),
            refused: RefusalKind::Said(builtin(key!("vp-miss-plane-datum-face"))),
        }],
        typical: vec![case(&SECTION_OFFSET, -5.0), case(&SECTION_TILT_FIRST, 30.0), case(&SECTION_TILT_SECOND, -30.0)],
        words: Vec::new(),
        modes: Vec::new(),
        result: Outcome::Unchanged,
        node: None,
        undo: None,
        undo_steps: 0,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: VIEW_BUDGET,
        skips: Vec::new(),
    })
}

/// The section tool and its contract.
pub(super) fn built() -> Result<Built, PartFault> {
    let tool = ViewSection::of(SectionOf {
        id: id(SECTION)?,
        head: head(key!("sec-btn"), IconId::PartSection, "general/09-viewport")?,
        scope: PickScope::InContext,
        rows: vec![RowKind::Plane],
    });
    let contract = contract(&tool)?;
    Ok(Built { tool: Arc::new(tool), contract })
}
