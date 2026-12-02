//! The mirror of a body: the body clicked (or selected before), then the plane by a click in the view - a base plane, a
//! datum plane or a flat face - and Enter. With the original on (the default) the image is united with the body; off,
//! the image stands alone. Features picked as rows of the tree (a hole, a boss) reflect what they did to the body in
//! place of the whole body, which keeps itself. The one job owned here: the mirror tool, its spec, hooks and contract.

use std::sync::Arc;

use qymcad_doc::{FeatureCode, FeatureKind, MirrorFeature, MirrorKeeps, Refusal};
use qymcad_math::{Box3, Point3};
use qymcad_phrase::key;
use qymcad_tool::{
    After, Aim, Back, BodiesOutcome, BoxKeyboard, Derived, Draft, Follow, HitAnswer, Lit, Made, ModeOutcome, OpKind,
    Pick, PressAnswer, PressKey, ProductKind, ReopenTarget, Reopens, Shown, SlotFill, SlotKey, SwitchCase, SwitchIs,
    SwitchKey, SwitchSpec, TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Upstream,
    UpstreamChange, Wanted, usual,
};

use super::copied::{Copied, CopiedSlots, body_of_features, copied, feature_hit, feature_rows, features_slot};
use super::{
    BUDGET, Built, Fixture, MIRROR, block, body_slot, body_value, command_spec, empty_click, from_origin, id,
    plane_value, start_with_body,
};
use crate::common::BLOCK;
use crate::common::{PartFault, builtin, flat_plane_hit, plane_seen, plane_slot, sketch_on};

/// The keys of the mirror's spec.
#[derive(Clone, Debug)]
struct Keys {
    /// The body reflected.
    body: SlotKey,
    /// The features reflected in place of the whole body.
    features: SlotKey,
    /// The plane it is reflected in.
    plane: SlotKey,
    /// Whether the image is united with the body.
    keep: SwitchKey,
    /// Whether the image is a new body beside the original, the original standing on.
    apart: SwitchKey,
}

impl Keys {
    /// The slots that say what the mirror copies.
    fn copied(&self) -> CopiedSlots<'_> {
        CopiedSlots { body: &self.body, features: &self.features }
    }
}

/// The mirror tool.
struct MirrorTool {
    spec: ToolSpec,
    keys: Keys,
}

impl MirrorTool {
    fn new() -> Result<MirrorTool, PartFault> {
        let keys = Keys {
            body: SlotKey::new("body")?,
            features: SlotKey::new("features")?,
            plane: SlotKey::new("plane")?,
            keep: SwitchKey::new("keep")?,
            apart: SwitchKey::new("apart")?,
        };
        let mut spec = command_spec(
            id(MIRROR)?,
            crate::commands::head_of(MIRROR)?,
            ProductKind::Operation(OpKind::Feature(FeatureCode::Mirror)),
        );
        spec.switches = vec![
            SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: keys.keep.clone(),
                word: builtin(key!("cmd-with-original")),
                default: Lit::On,
                shown: Shown::Always,
                hint: None,
            },
            SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: keys.apart.clone(),
                word: builtin(key!("cmd-as-new-body")),
                // the image a body of its own beside the original, as a pro-CAD mirrors a body into a new one
                default: Lit::On,
                shown: Shown::When(qymcad_tool::Condition::Switch(SwitchIs { key: keys.keep.clone(), is: Lit::On })),
                hint: None,
            },
        ];
        spec.slots = vec![
            body_slot(keys.body.clone(), key!("part-pick-body")),
            features_slot(keys.features.clone()),
            plane_slot(keys.plane.clone(), key!("msg-mirror-pick"), TakesBefore::Never),
        ];
        spec.reopens = vec![Reopens::Node(FeatureCode::Mirror)];
        Ok(MirrorTool { spec, keys })
    }
}

impl Tool for MirrorTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    // a command of the Part opens with the keyboard in its first field, once
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(body_of_features(start_with_body(&self.spec, start, read)?, self.keys.copied(), read))
    }

    /// A face that is not flat gives no plane to reflect in: it is refused in words at the click. A row of a feature
    /// clicked is put in or let go, the body of the part taken with it while none is held.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        if let Some(feature) = feature_hit(&answer, state, self.keys.copied(), read) {
            return feature;
        }
        if let Some(off) = crate::common::again_lets_go(&self.spec, state, pick, &self.keys.plane) {
            return off;
        }
        flat_plane_hit(answer, &self.keys.plane, read)
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// "Cancelled" said when Esc or Cancel puts it down, as the released command said; the plane picked named on the
    /// bar.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let naming = usual::SlotNaming { slot: self.keys.plane.clone(), words: key!("cmd-plane-is"), arg: "what" };
        let words = usual::named_readout(&read.doc, state, &naming).into_iter().collect();
        crate::common::command_words(self.spec(), state, Derived { words, ..Derived::default() })
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(&self.spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let Some(Copied { source, features }) = copied(state, self.keys.copied()) else {
            return Draft::Waiting(Wanted::Slot(self.keys.body.clone()));
        };
        let Some(plane) = inputs.items(&self.keys.plane).first().and_then(|value| plane_seen(value, read)) else {
            return Draft::Waiting(Wanted::Slot(self.keys.plane.clone()));
        };
        let keeps = match inputs.lit(&self.keys.keep) {
            Lit::Off => MirrorKeeps::Image,
            Lit::On => match inputs.lit(&self.keys.apart) {
                Lit::On => MirrorKeeps::Apart,
                Lit::Off => MirrorKeeps::Both,
            },
        };
        let kind = FeatureKind::Mirror(MirrorFeature { source, features, plane, keeps });
        crate::common::node_draft(inputs, read, kind)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, target, &read.doc)?;
        if let ReopenTarget::Node(node) = target
            && let Some(node) = read.doc.node(*node)
            && let FeatureKind::Mirror(mirror) = &node.kind
        {
            state.slots.insert(self.keys.body.clone(), SlotFill::of(vec![body_value(mirror.source)]));
            state.slots.insert(self.keys.features.clone(), SlotFill::of(feature_rows(&mirror.features)));
            if let Some(plane) = plane_value(&mirror.plane, || Some(mirror.source)) {
                state.slots.insert(self.keys.plane.clone(), SlotFill::of(vec![plane]));
            }
            let keep = match mirror.keeps {
                MirrorKeeps::Both | MirrorKeeps::Apart => Lit::On,
                MirrorKeeps::Image => Lit::Off,
            };
            let apart = if mirror.keeps == MirrorKeeps::Apart { Lit::On } else { Lit::Off };
            state.switches.insert(self.keys.keep.clone(), keep);
            state.switches.insert(self.keys.apart.clone(), apart);
        }
        Ok(state)
    }
}

/// The contract: the block reflected in its own right face. The image stands against the face and is united with the
/// body along it, so a block doubled is one block twice as long; a first dimension of 50 makes it 100 long. With the
/// original switched off the image alone is left.
fn contract(spec: &ToolSpec, keys: &Keys) -> Result<ToolContract, PartFault> {
    // by default the image is a new body beside the block: two bodies of 12000
    let apart = |each: f64| qymcad_tool::Outcome::Bodies(BodiesOutcome { count: 2, volume: 2.0 * each, largest: each });
    // united with the block, "As a new body" switched off: one body twice as long
    let doubled = block(24000.0, from_origin(Point3 { x: 80.0, y: 30.0, z: 10.0 }));
    // with the original switched off, the image alone stands beyond the face: the block once, 40 to 80 along X
    let image =
        block(12000.0, Box3::of_points([Point3 { x: 40.0, y: 0.0, z: 0.0 }, Point3 { x: 80.0, y: 30.0, z: 10.0 }]));
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: vec![
            SwitchCase {
                mode: None,
                switch: SwitchIs { key: keys.keep.clone(), is: Lit::Off },
                outcome: ModeOutcome::Builds(image),
            },
            SwitchCase {
                mode: None,
                switch: SwitchIs { key: keys.apart.clone(), is: Lit::Off },
                outcome: ModeOutcome::Builds(doubled),
            },
        ],
        tool: spec.id.clone(),
        fixture: Fixture::Block.of()?,
        picks: vec![Aim::Face(BLOCK.top()), Aim::Face(Point3 { x: 40.0, y: 15.0, z: 5.0 })],
        wrong: vec![empty_click()],
        typical: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: apart(12000.0),
        node: Some(FeatureCode::Mirror),
        undo: Some(builtin(key!("f-mirror"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: Some(Upstream { change: UpstreamChange::SketchDimension { to: 50.0 }, outcome: apart(15000.0) }),
        dependency: Some(sketch_on(BLOCK.top())?.making(apart(12000.0))),
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The mirror tool and its contract.
pub(super) fn built() -> Result<Built, PartFault> {
    let tool = MirrorTool::new()?;
    let contract = contract(&tool.spec, &tool.keys)?;
    Ok(Built { tool: Arc::new(tool), contract })
}
