//! THE PATTERN OF COMPONENTS BUILT WITH ITS CONTRACT: the tool and the cases its contract checks it by - the numbers,
//! the axes of a linear pattern, the clones switch, the part picked before, a curve of a sketch clicked as the axis.

use qymcad_doc::{Axis3, FeatureCode};
use qymcad_phrase::key;
use qymcad_tool::{Aim, FieldCase, FieldKey, Lit, ModeCase, ModeIs, ModeOutcome, Outcome, SwitchCase, SwitchIs};

use super::super::kit::{
    Basis, Built, Counts, FIRST_TOP, Follows, Held, contract, elsewhere, hidden_skipped, key_of, parts,
};
use super::{COUNT, PITCH, Pattern};
use crate::common::{KitFault, builtin};

/// The parts of the assembly after a pattern of `instances`.
fn instances(instances: u32) -> Outcome {
    parts(&Counts { parts: instances, grounded: 0, joints: 0, assemblies: 0 })
}

/// The contract of the pattern: the block of the fixture picked before the tool; three instances 30 mm apart along X;
/// the circular layout makes six about Z; a second direction of two makes a grid of six. The numbers of the second and
/// third directions and of the circular layout are hidden on a fresh take: their switch and mode cases check them. On
/// the block with nothing picked before, a click on it takes the part to copy and makes the same three.
pub(super) fn built() -> Result<Built, KitFault> {
    let tool = Pattern::new()?;
    let keys = &tool.keys;
    let case = |field: &FieldKey, typical: f64, made: u32| FieldCase {
        field: field.clone(),
        typical,
        outcome: instances(made),
    };
    let contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "block-in-assembly",
        picks: vec![Aim::Face(FIRST_TOP)],
        wrong: Vec::new(),
        typical: vec![case(&keys.first.count, COUNT, 3), case(&keys.first.pitch, PITCH, 3)],
        reopened: Vec::new(),
        modes: vec![
            // the three copies along Y or along Z instead of X: three copies still
            ModeCase {
                mode: ModeIs { group: keys.first.axis.clone(), choice: key_of(Axis3::Y)? },
                outcome: ModeOutcome::Builds(instances(3)),
            },
            ModeCase {
                mode: ModeIs { group: keys.first.axis.clone(), choice: key_of(Axis3::Z)? },
                outcome: ModeOutcome::Builds(instances(3)),
            },
            // "Edge" with no edge picked waits for it, in the words of what it takes, as the pattern of bodies does
            ModeCase {
                mode: ModeIs {
                    group: keys.first.axis.clone(),
                    choice: qymcad_tool::ChoiceKey::of(qymcad_tool::kit::AXIS_ALONG_EDGE),
                },
                outcome: ModeOutcome::Refuses(qymcad_tool::RefusalKind::Said(builtin(key!("part-array-pick-edge")))),
            },
        ],
        switches: vec![
            SwitchCase {
                mode: None,
                switch: SwitchIs { key: keys.two.clone(), is: Lit::On },
                outcome: ModeOutcome::Builds(instances(6)),
            },
            // the copies parts of their own: three parts still
            SwitchCase {
                mode: None,
                switch: SwitchIs { key: keys.clones.clone(), is: Lit::Off },
                outcome: ModeOutcome::Builds(instances(3)),
            },
        ],
        skips: hidden_skipped(),
        result: instances(3),
        node: Some(FeatureCode::CompPattern),
        undo: Some(key!("f-comp-array")),
        // the part selected before the command is taken at once: no click, three copies
        fixtures: vec![elsewhere("block-in-assembly-picked", Vec::new(), instances(3))?],
        sequences: Vec::new(),
        follows: Follows::default(),
    })?;
    // a sketch of one curve stands in a part, which holds no assembly to copy a part in: the command says so
    let curves = qymcad_tool::CurveKind::ALL
        .into_iter()
        .map(|curve| qymcad_tool::CurveCase {
            curve,
            picks: Vec::new(),
            outcome: ModeOutcome::Refuses(qymcad_tool::RefusalKind::Said(builtin(key!("cmd-needs-assembly")))),
        })
        .collect();
    let contract = qymcad_tool::ToolContract { curves, ..contract };
    Ok(Built { tool: Held::tool(tool), contract })
}
