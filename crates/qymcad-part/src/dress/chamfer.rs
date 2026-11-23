//! The chamfer of the edges of a body: one setback, two, or a setback and an angle, measured from a reference face, and
//! its contract.

use std::f64::consts::PI;

use qymcad_doc::{
    Cardinality, ChamferCorner, ChamferFeature, ChamferReference, ChamferSize, FaceOfPair, FeatureCode, FeatureField,
    FeatureKind, LegOrder, Refusal, TopoKind, TopoRef,
};
use qymcad_math::Point3;
use qymcad_phrase::{Phrase, key};
use qymcad_pick::{Hit, WantKind};
use qymcad_tool::{
    Aim, ChoiceKey, Condition, Derived, FieldCase, FieldKey, FixtureCase, HitAnswer, IconId, Lit, Memo, ModeCase,
    ModeIs, ModeKey, ModeOutcome, Need, Outcome, Pick, PressAnswer, PressKey, RefusalCase, RefusalKind, Shown,
    SlotFill, SlotKey, SwitchCase, SwitchIs, SwitchKey, Takes, ToolRead, ToolSpec, ToolState, Wanted, WorkbenchId,
    usual,
};

use super::CHAMFER;
use super::kit::{
    self, BLOCK, Basis, BlockSize, Dressed, Dressing, FieldDraft, MANY, Recipe, Size, SlotDraft, SpecBase, cylinder,
};
use crate::common::{PartFault, element_of, tool_id};
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::builtin;

use super::edges::{
    FILLET_TOO_WIDE, TANGENT, TOP_FRONT, WIDE, along_tangent, edge_of_another_part, edges_of_the_moment, edges_said,
    lit_of, reach_of,
};

/// The setback a chamfer opens with.
const CHAMFER_LEG: f64 = 1.5;
/// The angle a chamfer by a setback and an angle opens with: the same cut as two equal setbacks.
const CHAMFER_ANGLE: f64 = 45.0;
/// How far a blended corner opens standing back from its vertex: twice the opening leg, clear of the reach of the
/// bevels (a corner standing back no farther than a bevel reaches is refused).
const CORNER_SETBACK: f64 = 3.0;

/// The switch of a two-sized chamfer that measures its first size on the other face of each edge's pair, shown while
/// the sizes are not equal.
fn side_switch(key: &SwitchKey, asymmetric: &Shown) -> qymcad_tool::SwitchSpec {
    let mut spec = kit::switch(key, key!("cmd-side-btn"));
    spec.hint = Some(builtin(key!("cmd-swap-ref-face")));
    spec.shown = asymmetric.clone();
    spec
}

/// The slot of the edges a chamfer bevels (or faces, every edge of which is bevelled).
fn bevelled_slot(edges: &SlotKey) -> qymcad_tool::SlotSpec {
    kit::slot(SlotDraft {
        key: edges.clone(),
        ask: key!("hint-body-edges"),
        readout: key!("cmd-taken-edges"),
        kinds: vec![WantKind::SharpEdge, WantKind::Face],
        takes: MANY,
        need: Need::Required,
        shown: Shown::Always,
    })
}

/// The slot of the face a two-sized chamfer measures its first size on, offered off the symmetric chamfer only.
fn reference_slot(reference: &SlotKey, asymmetric: &Shown) -> qymcad_tool::SlotSpec {
    kit::slot(SlotDraft {
        key: reference.clone(),
        ask: key!("hint-body-face"),
        readout: key!("cmd-taken-faces"),
        kinds: vec![WantKind::Face],
        takes: Takes::One,
        need: Need::Optional,
        shown: asymmetric.clone(),
    })
}

/// The chamfer: edges picked, sized by one setback, two, or a setback and an angle; the first size measured on the
/// reference face picked, else on the face of each pair the swap chooses.
struct Chamfer {
    spec: ToolSpec,
    edges: SlotKey,
    reference: SlotKey,
    size: ModeKey,
    symmetric: ChoiceKey,
    two: ChoiceKey,
    angled: ChoiceKey,
    swap: SwitchKey,
    leg: FieldKey,
    leg2: FieldKey,
    angle: FieldKey,
    to_reference: PressKey,
    tangent: SwitchKey,
    corner: Corner,
    setback: FieldKey,
}

/// The group "Corner" of a chamfer: how its bevels meet at a corner of three - a flat patch, mitre lines, or a smooth
/// patch with each bevel standing back.
struct Corner {
    group: ModeKey,
    flat: ChoiceKey,
    mitre: ChoiceKey,
    blend: ChoiceKey,
}

impl Corner {
    fn new() -> Result<Corner, PartFault> {
        Ok(Corner {
            group: ModeKey::new("corner")?,
            flat: ChoiceKey::new("flat")?,
            mitre: ChoiceKey::new("mitre")?,
            blend: ChoiceKey::new("blend")?,
        })
    }

    /// The group as the bar offers it.
    fn mode(&self) -> qymcad_tool::ModeGroup {
        kit::captioned(
            key!("cmd-chamfer-corner"),
            kit::modes(
                &self.group,
                &self.flat,
                vec![
                    kit::choice(&self.flat, builtin(key!("cmd-corner-flat"))),
                    kit::choice(&self.mitre, builtin(key!("cmd-corner-mitre"))),
                    kit::choice(&self.blend, builtin(key!("cmd-corner-blend"))),
                ],
            ),
        )
    }

    /// The corner the bar asks, the setback of a blended one read from `setback`.
    fn corner_of(&self, inputs: usual::Inputs<'_>, setback: &FieldKey) -> Result<ChamferCorner, Wanted> {
        Ok(if kit::chosen(inputs, &self.group, &self.mitre) {
            ChamferCorner::Mitre
        } else if kit::chosen(inputs, &self.group, &self.blend) {
            ChamferCorner::Blend { setback: kit::value(inputs, setback)? }
        } else {
            ChamferCorner::Flat
        })
    }

    /// The choice of a corner reopened.
    fn choice_of(&self, corner: &ChamferCorner) -> &ChoiceKey {
        match corner {
            ChamferCorner::Flat => &self.flat,
            ChamferCorner::Mitre => &self.mitre,
            ChamferCorner::Blend { .. } => &self.blend,
        }
    }
}

/// The chamfer's own record while the next click goes to the reference face.
const REFERENCE_NEXT: u8 = 1;

/// The chamfer's own record after the reference face held was clicked again and let go.
const REFERENCE_LET_GO: u8 = 2;

impl Chamfer {
    fn new(bench: &WorkbenchId) -> Result<Chamfer, PartFault> {
        let edges = SlotKey::new("edges")?;
        let reference = SlotKey::new("reference")?;
        let size = ModeKey::new("size")?;
        let symmetric = ChoiceKey::new("symmetric")?;
        let two = ChoiceKey::new("two-distances")?;
        let angled = ChoiceKey::new("distance-angle")?;
        let swap = SwitchKey::new("swap")?;
        let leg = FieldKey::new("leg")?;
        let leg2 = FieldKey::new("leg2")?;
        let angle = FieldKey::new("angle")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, CHAMFER)?,
            name: key!("cmd-chamfer"),
            icon: IconId::PartChamfer,
            help: "part/06-chamfer",
            node: FeatureCode::Chamfer,
            by: edges.clone(),
        })?;
        spec.modes = vec![kit::captioned(
            key!("cmd-mode"),
            kit::modes(
                &size,
                &symmetric,
                vec![
                    kit::choice(&symmetric, builtin(key!("cmd-symmetric"))),
                    kit::choice(&two, builtin(key!("cmd-two-distances"))),
                    kit::choice(&angled, builtin(key!("cmd-leg-angle"))),
                ],
            ),
        )];
        // the side, the reference face and its pick are offered off the symmetric chamfer only, as released
        let asymmetric = Shown::When(Condition::Not(Box::new(Condition::Mode(ModeIs {
            group: size.clone(),
            choice: symmetric.clone(),
        }))));
        let tangent = SwitchKey::new(TANGENT)?;
        let corner = Corner::new()?;
        spec.modes.push(corner.mode());
        let setback = FieldKey::new("setback")?;
        spec.switches = vec![side_switch(&swap, &asymmetric), along_tangent(&tangent)];
        spec.slots = vec![bevelled_slot(&edges), reference_slot(&reference, &asymmetric)];
        spec.fields = vec![
            kit::field(FieldDraft {
                key: leg.clone(),
                caption: key!("f-leg"),
                kind: FeatureCode::Chamfer,
                field: FeatureField::ChamferDistance,
                default: CHAMFER_LEG,
                at: edges.clone(),
                shown: Shown::Always,
            }),
            kit::field(FieldDraft {
                key: leg2.clone(),
                caption: key!("cmd-leg2"),
                kind: FeatureCode::Chamfer,
                field: FeatureField::ChamferSecond,
                default: CHAMFER_LEG,
                at: edges.clone(),
                shown: kit::when_mode(&size, &two),
            }),
            kit::field(FieldDraft {
                key: angle.clone(),
                caption: key!("f-angle"),
                kind: FeatureCode::Chamfer,
                field: FeatureField::ChamferSecond,
                default: CHAMFER_ANGLE,
                at: edges.clone(),
                shown: kit::when_mode(&size, &angled),
            }),
            kit::field(FieldDraft {
                key: setback.clone(),
                caption: key!("f-corner-setback"),
                kind: FeatureCode::Chamfer,
                field: FeatureField::Distance,
                default: CORNER_SETBACK,
                at: edges.clone(),
                shown: kit::when_mode(&corner.group, &corner.blend),
            }),
        ];
        // "Reference face" sends the next click to the reference face, as the released pick of the bar did
        // (`take_reference_face`); a click on a face otherwise takes the face's edges
        let to_reference = PressKey::new("reference-face")?;
        let mut pressing = kit::press(&to_reference, key!("cmd-ref-face"));
        pressing.shown = asymmetric;
        spec.presses = vec![pressing];
        Ok(Chamfer {
            spec,
            edges,
            reference,
            size,
            symmetric,
            two,
            angled,
            swap,
            leg,
            leg2,
            angle,
            to_reference,
            tangent,
            corner,
            setback,
        })
    }
}

impl Recipe for Chamfer {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        // the asymmetric chamfers are laid on the edges a face has now, as released; the symmetric one keeps the face
        let asymmetric = kit::chosen(inputs, &self.size, &self.two) || kit::chosen(inputs, &self.size, &self.angled);
        let edges = if asymmetric {
            edges_of_the_moment(inputs, &self.edges, read)?
        } else {
            kit::edges_or_faces(inputs, &self.edges, read)?
        };
        let first = kit::value(inputs, &self.leg)?;
        let size = if kit::chosen(inputs, &self.size, &self.two) {
            ChamferSize::TwoDistances { first, second: kit::value(inputs, &self.leg2)? }
        } else if kit::chosen(inputs, &self.size, &self.angled) {
            ChamferSize::DistanceAngle { distance: first, angle: kit::value(inputs, &self.angle)? }
        } else {
            ChamferSize::Symmetric { distance: first }
        };
        let face = kit::picks_of(inputs.items(&self.reference), TopoKind::Face, edges.source, read).first().copied();
        let otherwise = match inputs.lit(&self.swap) {
            Lit::On => FaceOfPair::Second,
            Lit::Off => FaceOfPair::First,
        };
        Ok(FeatureKind::Chamfer(ChamferFeature {
            source: edges.source,
            edges: TopoRef { query: edges.query, expect: Cardinality::AtLeastOne },
            size,
            // a chamfer drawn or edited here is laid by the axes, a chamfer of a released file reopened too: its
            // preview shows the legs as they will lie before Enter
            reference: ChamferReference { face: face.map(TopoRef::one), otherwise, order: LegOrder::Axes },
            reach: reach_of(inputs.lit(&self.tangent)),
            corner: self.corner.corner_of(inputs, &self.setback)?,
            edge_sizes: Vec::new(),
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Chamfer(chamfer) = kind else { return };
        kit::put_edges_or_faces(state, &self.edges, chamfer.source, &chamfer.edges.query);
        if let Some(face) = &chamfer.reference.face {
            crate::common::put_ref(state, &self.reference, chamfer.source, face, TopoKind::Face);
        }
        let choice = match chamfer.size {
            ChamferSize::Symmetric { .. } => &self.symmetric,
            ChamferSize::TwoDistances { .. } => &self.two,
            ChamferSize::DistanceAngle { .. } => &self.angled,
        };
        kit::set_mode(state, &self.size, choice);
        let swapped = match chamfer.reference.otherwise {
            FaceOfPair::First => Lit::Off,
            FaceOfPair::Second => Lit::On,
        };
        kit::set_switch(state, &self.swap, swapped);
        kit::set_switch(state, &self.tangent, lit_of(chamfer.reach));
        kit::set_mode(state, &self.corner.group, self.corner.choice_of(&chamfer.corner));
    }

    /// While "Reference face" sent the next click there, a face clicked is the reference face - the one held clicked
    /// again is let go - and the press lets go; any other click goes where its kind
    /// goes.
    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        let answer = kit::fill_on_one_body(&self.spec, state, pick);
        if state.memo.bytes() != [REFERENCE_NEXT] {
            return answer;
        }
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
        if !element_of(&put.value).is_some_and(|e| e.sub.kind() == TopoKind::Face) {
            return answer;
        }
        let value = put.value;
        let again = state.values(&self.reference).contains(&value);
        let mut next = state.clone();
        next.slots.insert(self.reference.clone(), SlotFill { values: if again { Vec::new() } else { vec![value] } });
        next.memo = if again { Memo::of(vec![REFERENCE_LET_GO]) } else { Memo::empty() };
        HitAnswer::Replace(Box::new(next))
    }

    /// What the click on the reference face said, once, on the status line, as the released `take_reference_face`
    /// said it: the face set, or let go; and off the symmetric chamfer, on the plate, that the asymmetry applies to the
    /// edges selected; the edges of a face picked read as recorded ([`edges_said`]).
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let info = |key| qymcad_notice::Notice { tone: qymcad_phrase::Tone::Info, phrase: Phrase::new(key) };
        let mut derived = Derived {
            words: edges_said(state, &self.edges).into_iter().collect(),
            taken: super::taken::chain_taken(state, &self.edges, &self.tangent, read),
            ..Derived::default()
        };
        if state.choice(&self.size) != Some(&self.symmetric) {
            derived.says.push(info(key!("cmd-asym-note")));
        }
        let key = if !state.values(&self.reference).is_empty() {
            key!("vp-chamfer-ref-set")
        } else if state.memo.bytes() == [REFERENCE_LET_GO] {
            key!("vp-chamfer-ref-cleared")
        } else {
            return derived;
        };
        Derived { said_once: Some(info(key)), ..derived }
    }

    /// "Reference face" sends the next click to the reference face; pressed again it takes that back.
    fn pressed(&self, state: &ToolState, press: &PressKey) -> PressAnswer {
        kit::toggled_on_press(state, press, kit::Toggle { button: &self.to_reference, armed: REFERENCE_NEXT })
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Chamfer {
    fn beside(&self, _state: &ToolState, hit: &Hit) -> Option<Refusal> {
        edge_of_another_part(hit)
    }
}

/// The cylinder of the fixture with the rim of its top chamfered by `d`: the triangle d^2 / 2 swept round the axis at
/// the radius of its centroid, d / 3 in from the side (Pappus).
fn rim_chamfered(d: f64) -> Outcome {
    let swept = 2.0 * PI * (cylinder::RADIUS - d / 3.0);
    cylinder::at_height(cylinder::volume() - swept * d * d / 2.0)
}

/// The block with its top front edge cut by a chamfer of equal setbacks `d`: the triangle d^2 / 2 along the edge.
fn chamfered(size: BlockSize, d: f64) -> Outcome {
    let volume = size.width * size.depth * size.height - size.width * d * d / 2.0;
    kit::in_block(Size { volume, faces: 7, edges: 15 }, size)
}

/// The middles of the three edges of the block at its corner (40, 0, 10): the top front, the top right, the front
/// right.
const AT_THE_CORNER: [Point3; 3] =
    [Point3 { x: 20.0, y: 0.0, z: 10.0 }, Point3 { x: 40.0, y: 15.0, z: 10.0 }, Point3 { x: 40.0, y: 0.0, z: 5.0 }];

/// The block with the three edges at its corner bevelled 1.5, mitred: the three prisms d^2 / 2 along 40, 30 and 10,
/// less their overlap at the corner, 0.75 d^3.
const CORNER_MITRED: f64 = 12000.0 - 1.125 * 80.0 + 0.75 * 3.375;
/// The same, the corner flat: the mitre less the tetrahedron of the patch, d^3 / 12.
const CORNER_FLAT: f64 = CORNER_MITRED - 3.375 / 12.0;
/// The same, the corner blended standing back 3: measured on the kernel's build (a stand of the block, 11910.297304).
const CORNER_BLENDED: f64 = 11_910.297_304;
/// How far the blended corner may stand off its measure: the patch is laid by an approximation.
const CORNER_BLEND_WITHIN: f64 = 1e-3;

/// A corner chosen for the block and the body it cuts.
struct CornerRow<'a> {
    choice: &'a ChoiceKey,
    outcome: Outcome,
}

/// A body the corner of the block was cut to: its volume, faces and edges.
struct CornerCut {
    volume: f64,
    faces: u32,
    edges: u32,
}

/// The block with its corner cut to `cut`.
fn cornered(cut: &CornerCut) -> Outcome {
    kit::in_block(Size { volume: cut.volume, faces: cut.faces, edges: cut.edges }, BLOCK)
}

/// The block with its corner blended to `cut`, within the stray of the patch.
fn blended(cut: &CornerCut) -> Outcome {
    Outcome::Within(Box::new(qymcad_tool::Within { outcome: cornered(cut), within: CORNER_BLEND_WITHIN }))
}

/// The setback the contracts type into a chamfer reopened.
const CHAMFER_REOPENED: f64 = 2.0;

/// The chamfer and its contract: its three sizes start at the same cut, so each makes the same body of the clicks.
pub(super) fn chamfer(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Chamfer::new(bench)?;
    let cut = chamfered(BLOCK, CHAMFER_LEG);
    let changed = chamfered(BLOCK, CHAMFER_REOPENED);
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Edge(TOP_FRONT)],
        result: cut.clone(),
        wider: chamfered(WIDE, CHAMFER_LEG),
        followed: kit::followed(&changed),
        node: FeatureCode::Chamfer,
        undo: key!("f-chamfer"),
    })?;
    contract.reopened = vec![FieldCase { field: recipe.leg.clone(), typical: CHAMFER_REOPENED, outcome: changed }];
    // The swap chooses the face the first setback is measured on; two equal setbacks cut the same either way.
    // The edges picked only cut the top front edge alike: no tangent edge runs on from it.
    contract.switches = vec![
        SwitchCase {
            switch: SwitchIs { key: recipe.swap.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(cut.clone()),
        },
        SwitchCase {
            switch: SwitchIs { key: recipe.tangent.clone(), is: Lit::Off },
            outcome: ModeOutcome::Builds(cut.clone()),
        },
    ];
    contract.typical = vec![
        FieldCase { field: recipe.leg.clone(), typical: CHAMFER_LEG, outcome: cut.clone() },
        FieldCase { field: recipe.leg2.clone(), typical: CHAMFER_LEG, outcome: cut.clone() },
        FieldCase { field: recipe.angle.clone(), typical: CHAMFER_ANGLE, outcome: cut.clone() },
        // one edge has no corner of three: blended it is cut alike
        FieldCase { field: recipe.setback.clone(), typical: CORNER_SETBACK, outcome: cut.clone() },
    ];
    // one edge has no corner of three: mitred or blended it is cut alike; the corner of three below tells them apart
    let mode = |group: &ModeKey, choice: &ChoiceKey| ModeIs { group: group.clone(), choice: choice.clone() };
    contract.modes = [&recipe.symmetric, &recipe.two, &recipe.angled]
        .map(|choice| mode(&recipe.size, choice))
        .into_iter()
        .chain([&recipe.corner.flat, &recipe.corner.mitre, &recipe.corner.blend].map(|c| mode(&recipe.corner.group, c)))
        .map(|mode| ModeCase { mode, outcome: ModeOutcome::Builds(cut.clone()) })
        .collect();
    // a click on a corner of the body takes the edge nearest it, as the released chamfer took it (`pick_edge_3d`:
    // only the fillet ranks a corner over an edge), so a corner is no wrong pick of the chamfer
    let mut fixtures = vec![FixtureCase {
        fixture: kit::cylinder_fixture()?,
        picks: vec![Aim::Edge(cylinder::TOP_RIM)],
        outcome: ModeOutcome::Builds(rim_chamfered(CHAMFER_LEG)),
        mode: None,
    }];
    // the three edges at the corner (40, 0, 10) of the block: flat, mitred and blended corners cut three bodies
    let rows = [
        CornerRow {
            choice: &recipe.corner.flat,
            outcome: cornered(&CornerCut { volume: CORNER_FLAT, faces: 10, edges: 21 }),
        },
        CornerRow {
            choice: &recipe.corner.mitre,
            outcome: cornered(&CornerCut { volume: CORNER_MITRED, faces: 9, edges: 21 }),
        },
        CornerRow {
            choice: &recipe.corner.blend,
            outcome: blended(&CornerCut { volume: CORNER_BLENDED, faces: 10, edges: 24 }),
        },
    ];
    for row in rows {
        fixtures.push(FixtureCase {
            fixture: kit::block_fixture()?,
            picks: AT_THE_CORNER.iter().map(|at| Aim::Edge(*at)).collect(),
            outcome: ModeOutcome::Builds(row.outcome),
            mode: Some(mode(&recipe.corner.group, row.choice)),
        });
    }
    contract.fixtures = fixtures;
    contract.kernel_refusal =
        Some(RefusalCase { field: recipe.leg.clone(), value: FILLET_TOO_WIDE, refused: RefusalKind::Kernel });
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}
