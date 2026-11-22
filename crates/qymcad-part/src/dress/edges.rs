//! The tools that work the edges of a body: the fillet (edges, the edges of faces, radii at vertices) and the chamfer
//! (one setback, two, or a setback and an angle, measured from a reference face).

use std::f64::consts::PI;

use qymcad_doc::{
    Cardinality, ChamferFeature, ChamferReference, ChamferSize, EdgeReach, FaceOfPair, FeatureCode, FeatureField,
    FeatureKind, FilletCorner, FilletFeature, LegOrder, Refusal, RefusalPlace, TopoKind, TopoQuery, TopoRef,
    VertexRadius, VertexSlot,
};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{Hit, WantKind};
use qymcad_tool::{
    Aim, ChoiceKey, Condition, Derived, FieldCase, FieldEntry, FieldKey, FieldOrigin, FieldValue, FixtureCase,
    HitAnswer, IconId, ItemCase, ItemField, Lit, Memo, ModeCase, ModeIs, ModeKey, ModeOutcome, Need, OpField, Outcome,
    PerItemField, Pick, PressAnswer, PressKey, RefusalCase, RefusalKind, Shown, SlotFill, SlotKey, SlotValue,
    SwitchCase, SwitchIs, SwitchKey, Takes, ToolRead, ToolSpec, ToolState, Wanted, Within, WorkbenchId, usual,
};

use super::kit::{
    self, BLOCK, Basis, BlockSize, Dressed, Dressing, FieldDraft, MANY, Recipe, Size, SlotDraft, SpecBase, WIDER,
    cylinder,
};
use super::{CHAMFER, FILLET};
use crate::common::{PartFault, element_of, tool_id};
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::builtin;

/// The key of the fillet's radius: what a contract laying a fillet downstream types its radius into.
pub(super) const RADIUS: &str = "radius";
/// The radius a fillet opens with, and its typical value on the block.
const FILLET_RADIUS: f64 = 2.0;
/// A radius the kernel cannot lay on the block 10 high and 30 deep: wider than the faces beside the edge.
const FILLET_TOO_WIDE: f64 = 12.0;
/// A radius at the left end of the top front edge the kernel cannot run to 2 at its right end: the released kernel
/// built the fillet running from 12 and from 20 to 2 (11481.6 and 10727.4 mm^3) and refused it from 30 and from 45
/// (`fillet_at_vertices`: "the kernel could not round these edges with the radii given at their vertices"; stand
/// `bench-old` `fillet_wide`).
const FILLET_VARIED_TOO_WIDE: f64 = 30.0;
/// The setback a chamfer opens with.
const CHAMFER_LEG: f64 = 1.5;
/// The angle a chamfer by a setback and an angle opens with: the same cut as two equal setbacks.
const CHAMFER_ANGLE: f64 = 45.0;

/// The switch of a rounding and a bevel that takes the edges tangent to an edge picked along with it.
const TANGENT: &str = "tangent";
/// The switch of a rounding whose corners stand back from their vertices.
const SETBACK_CORNERS: &str = "setback-corners";
/// The field of how far a corner stands back.
const SETBACK: &str = "setback";
/// How far a corner stands back as the switch is ticked: past the end of the ball of [`FILLET_RADIUS`], which the
/// kernel does not build nearer.
const CORNER_SETBACK: f64 = 3.0;

/// THE SWITCH "ALONG TANGENT EDGES", ticked as a fresh take opens: ticked, the chain of edges tangent to an edge
/// picked is blended; unticked, the edges picked only, the blend stopping where its neighbour is tangent and not
/// picked.
fn along_tangent(key: &SwitchKey) -> qymcad_tool::SwitchSpec {
    let mut spec = kit::switch(key, key!("cmd-along-tangent"));
    spec.hint = Some(builtin(key!("cmd-along-tangent-hint")));
    spec.default = Lit::On;
    spec
}

/// How far a blend reaches, by the switch "Along tangent edges".
fn reach_of(lit: Lit) -> EdgeReach {
    match lit {
        Lit::On => EdgeReach::TangentChain,
        Lit::Off => EdgeReach::PickedOnly,
    }
}

/// The switch "Set corners back" of a fillet reopened.
fn set_back(corner: &FilletCorner) -> Lit {
    match corner {
        FilletCorner::Setback { .. } => Lit::On,
        FilletCorner::Ball => Lit::Off,
    }
}

/// The switch "Along tangent edges" of a blend reopened.
fn lit_of(reach: EdgeReach) -> Lit {
    match reach {
        EdgeReach::TangentChain => Lit::On,
        EdgeReach::PickedOnly => Lit::Off,
    }
}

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

/// The fillet: edges picked (or faces, every edge of which is rounded and keeps up as the face gains edges), one
/// radius; each vertex picked gets a radius of its own, the field's number until one is typed at that vertex.
struct Fillet {
    spec: ToolSpec,
    edges: SlotKey,
    vertices: SlotKey,
    radius: FieldKey,
    at_vertex: FieldKey,
    tangent: SwitchKey,
    corners: SwitchKey,
    setback: FieldKey,
}

impl Fillet {
    fn new(bench: &WorkbenchId) -> Result<Fillet, PartFault> {
        let edges = SlotKey::new("edges")?;
        let vertices = SlotKey::new("vertices")?;
        let radius = FieldKey::new(RADIUS)?;
        let at_vertex = FieldKey::new("vertex-radius")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, FILLET)?,
            name: key!("cmd-fillet"),
            icon: IconId::PartFillet,
            help: "part/05-fillet",
            node: FeatureCode::Fillet,
            by: edges.clone(),
        })?;
        spec.slots = vec![
            kit::slot(SlotDraft {
                key: edges.clone(),
                ask: key!("hint-body-edges"),
                readout: key!("cmd-taken-edges"),
                kinds: vec![WantKind::SharpEdge, WantKind::Face],
                takes: MANY,
                need: Need::Required,
                shown: Shown::Always,
            }),
            kit::slot(SlotDraft {
                key: vertices.clone(),
                ask: key!("msg-click-vertex"),
                readout: key!("opt-selected-n"),
                kinds: vec![WantKind::AnyVertex],
                takes: MANY,
                need: Need::Optional,
                // a corner is offered only once an edge is picked: a variable radius is set on the set being rounded,
                // so a corner clicked with no edge picked takes the edge there
                shown: Shown::When(Condition::Filled(edges.clone())),
            }),
        ];
        let mut per_vertex = kit::field(FieldDraft {
            key: at_vertex.clone(),
            caption: key!("f-radius-at-vertex"),
            kind: FeatureCode::Fillet,
            field: FeatureField::VertexRadius(VertexSlot { index: 0 }),
            default: FILLET_RADIUS,
            at: vertices.clone(),
            shown: Shown::When(Condition::Filled(vertices.clone())),
        });
        // One number for every vertex, each vertex given its own when one is typed at it: the radius of the k-th
        // vertex is the node's value VertexRadius(k), whose range is the first's.
        per_vertex.value = FieldValue::PerItem(PerItemField {
            slot: vertices.clone(),
            value: OpField::Feature {
                kind: FeatureCode::Fillet,
                field: FeatureField::VertexRadius(VertexSlot { index: 0 }),
            },
        });
        spec.fields = vec![
            kit::field(FieldDraft {
                key: radius.clone(),
                caption: key!("f-radius"),
                kind: FeatureCode::Fillet,
                field: FeatureField::Radius,
                default: FILLET_RADIUS,
                at: edges.clone(),
                shown: Shown::Always,
            }),
            per_vertex,
        ];
        let tangent = SwitchKey::new(TANGENT)?;
        let corners = SwitchKey::new(SETBACK_CORNERS)?;
        let setback = FieldKey::new(SETBACK)?;
        spec.fields.push(kit::field(FieldDraft {
            key: setback.clone(),
            caption: key!("f-corner-setback"),
            kind: FeatureCode::Fillet,
            field: FeatureField::Distance,
            default: CORNER_SETBACK,
            at: edges.clone(),
            shown: Shown::When(Condition::Switch(SwitchIs { key: corners.clone(), is: Lit::On })),
        }));
        let mut standing = kit::switch(&corners, key!("cmd-corner-setback"));
        standing.hint = Some(builtin(key!("cmd-corner-setback-hint")));
        spec.switches = vec![along_tangent(&tangent), standing];
        Ok(Fillet { spec, edges, vertices, radius, at_vertex, tangent, corners, setback })
    }
}

impl Recipe for Fillet {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        Derived { words: edges_said(state, &self.edges).into_iter().collect(), ..Derived::default() }
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let edges = kit::edges_or_faces(inputs, &self.edges, read)?;
        let source = edges.source;
        let mut at_vertices = Vec::new();
        for (item, value) in (0u32..).zip(inputs.items(&self.vertices)) {
            let Some(vertex) =
                kit::picks_of(std::slice::from_ref(value), TopoKind::Vertex, source, read).first().copied()
            else {
                continue;
            };
            let radius =
                inputs.item_value(&self.at_vertex, item).ok_or_else(|| Wanted::Field(self.at_vertex.clone()))?;
            at_vertices.push(VertexRadius { vertex: TopoRef::one(vertex), radius });
        }
        Ok(FeatureKind::Fillet(FilletFeature {
            source,
            edges: TopoRef { query: edges.query, expect: Cardinality::AtLeastOne },
            radius: kit::value(inputs, &self.radius)?,
            at_vertices,
            reach: reach_of(inputs.lit(&self.tangent)),
            corner: match inputs.lit(&self.corners) {
                Lit::On => FilletCorner::Setback { distance: kit::value(inputs, &self.setback)? },
                Lit::Off => FilletCorner::Ball,
            },
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Fillet(fillet) = kind else { return };
        kit::put_edges_or_faces(state, &self.edges, fillet.source, &fillet.edges.query);
        kit::set_switch(state, &self.tangent, lit_of(fillet.reach));
        kit::set_switch(state, &self.corners, set_back(&fillet.corner));
        // The field holds the first vertex's radius (read with its name by the reopen); every other vertex is given
        // its own number back, so a vertex typed apart stays apart.
        for (item, vertex) in (0u32..).zip(&fillet.at_vertices) {
            crate::common::put_ref(state, &self.vertices, fillet.source, &vertex.vertex, TopoKind::Vertex);
            if item > 0 {
                let entry = FieldEntry::of_input(vertex.radius.input(), FieldOrigin::Reopened);
                state.per_item.insert(ItemField { field: self.at_vertex.clone(), item }, entry);
            }
        }
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        kit::fill_on_one_body(&self.spec, state, pick)
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Fillet {
    fn beside(&self, _state: &ToolState, hit: &Hit) -> Option<Refusal> {
        edge_of_another_part(hit)
    }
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
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let info = |key| qymcad_notice::Notice { tone: qymcad_phrase::Tone::Info, phrase: Phrase::new(key) };
        let mut derived = Derived { words: edges_said(state, &self.edges).into_iter().collect(), ..Derived::default() };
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

/// The top front edge of the block, where the contracts click.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// The right end of the top front edge: the vertex the fillet's contract gives a radius of its own.
const FRONT_RIGHT: Point3 = Point3 { x: 40.0, y: 0.0, z: 10.0 };
/// The radius the fillet's contract gives the vertex at [`FRONT_RIGHT`] apart.
const AT_VERTEX: f64 = 3.0;
/// How far the volume of a fillet whose radius runs from one end of its edge to the other may be from the sum of its
/// sections, mm^3: the kernel carries the radius along the edge as a linear law and rolls a ball of that radius, whose
/// section across the edge leans by the slope of the law (1 in 40 here, 0.06 % of the rounding's 54 mm^3), and the
/// rest is the kernel's own approximation of the blend.
const VARIED_WITHIN: f64 = 1.0;
/// The share of the square of a radius a rounding of a right-angled edge takes across it: r^2 - pi r^2 / 4.
const ROUNDING_SHARE: f64 = 1.0 - PI / 4.0;
/// Where the area a rounding of a right-angled edge takes stands from the corner along each face, per radius: the
/// centroid of the square less its quarter disc, (10 - 3 pi) / (3 (4 - pi)).
const ROUNDING_CENTROID: f64 = (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI));

/// The block with its top front edge rounded to `r`: the quarter of a square of the edge's length taken off, less the
/// quarter disc; one face more, three edges more.
fn filleted(size: BlockSize, r: f64) -> Outcome {
    let volume = size.width * size.depth * size.height - size.width * r * r * ROUNDING_SHARE;
    kit::in_block(Size { volume, faces: 7, edges: 15 }, size)
}

/// The radii at the two ends of the rounded edge, the left end first.
#[derive(Clone, Copy, Debug)]
struct Ends {
    left: f64,
    right: f64,
}

/// The block with its top front edge rounded from `ends.left` at its left end to `ends.right` at its right, the radius
/// running linearly along it: the share of the square taken across the edge integrated along it, width (1 - pi/4)
/// (a^2 + a b + b^2) / 3; the faces and edges of a constant rounding, within [`VARIED_WITHIN`].
fn varied(ends: Ends) -> Outcome {
    let Ends { left: a, right: b } = ends;
    let taken = BLOCK.width * ROUNDING_SHARE * (a * a + a * b + b * b) / 3.0;
    let volume = BLOCK.volume() - taken;
    let body = kit::in_block(Size { volume, faces: 7, edges: 15 }, BLOCK);
    Outcome::Within(Box::new(Within { outcome: body, within: VARIED_WITHIN }))
}

/// The cylinder of the fixture with the rim of its top rounded to `r`: the area the rounding takes across the rim
/// swept round the axis at the radius of its centroid (Pappus), 2 pi (R - c r) (1 - pi/4) r^2.
fn rim_filleted(r: f64) -> Outcome {
    let swept = 2.0 * PI * (cylinder::RADIUS - ROUNDING_CENTROID * r);
    cylinder::at_height(cylinder::volume() - swept * ROUNDING_SHARE * r * r)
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

/// The block made wider by the change upstream.
const WIDE: BlockSize = BlockSize { width: WIDER, depth: BLOCK.depth, height: BLOCK.height };

/// The radius the contracts type into a fillet reopened.
const FILLET_REOPENED: f64 = 3.0;
/// The setback the contracts type into a chamfer reopened.
const CHAMFER_REOPENED: f64 = 2.0;

/// The fillet and its contract: the top front edge of the block and the vertex at its right end clicked. The radius
/// runs from the field's number at the left end, which no vertex was clicked at, to the vertex's own number at the
/// right; both 2 on a fresh take, so the edge is rounded to 2 along. The vertex given 3 apart makes a rounding running
/// from 2 to 3, and the field reopened at 3 one running from 3 to 2. On the cylinder the rim of its top is rounded.
pub(super) fn fillet(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Fillet::new(bench)?;
    let changed = varied(Ends { left: FILLET_REOPENED, right: FILLET_RADIUS });
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Edge(TOP_FRONT), Aim::Vertex(FRONT_RIGHT)],
        result: filleted(BLOCK, FILLET_RADIUS),
        wider: filleted(WIDE, FILLET_RADIUS),
        followed: kit::followed(&changed),
        node: FeatureCode::Fillet,
        undo: key!("f-fillet"),
    })?;
    contract.reopened = vec![FieldCase { field: recipe.radius.clone(), typical: FILLET_REOPENED, outcome: changed }];
    contract.typical = vec![
        FieldCase { field: recipe.radius.clone(), typical: FILLET_RADIUS, outcome: filleted(BLOCK, FILLET_RADIUS) },
        FieldCase { field: recipe.at_vertex.clone(), typical: FILLET_RADIUS, outcome: filleted(BLOCK, FILLET_RADIUS) },
        // one edge has no corner of three: a setback typed rounds it alike
        FieldCase { field: recipe.setback.clone(), typical: CORNER_SETBACK, outcome: filleted(BLOCK, FILLET_RADIUS) },
    ];
    contract.items = vec![ItemCase {
        at: ItemField { field: recipe.at_vertex.clone(), item: 0 },
        typical: AT_VERTEX,
        outcome: varied(Ends { left: FILLET_RADIUS, right: AT_VERTEX }),
    }];
    contract.fixtures = vec![FixtureCase {
        fixture: kit::cylinder_fixture()?,
        picks: vec![Aim::Edge(cylinder::TOP_RIM)],
        outcome: ModeOutcome::Builds(rim_filleted(FILLET_RADIUS)),
        mode: None,
    }];
    // the top front edge of the block has no tangent edge running on from it: the edges picked only round it alike;
    // nor a corner of three roundings, so its corners set back round it alike - the switch is tried here, the corner
    // set back is checked by the kernel's probe `a_corner_set_back_stops_each_rounding_at_its_distance`
    contract.switches = vec![
        SwitchCase {
            switch: SwitchIs { key: recipe.tangent.clone(), is: Lit::Off },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        SwitchCase {
            switch: SwitchIs { key: recipe.corners.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
    ];
    // the vertex at the right end is clicked and holds 2: the radius typed runs to it
    contract.kernel_refusal =
        Some(RefusalCase { field: recipe.radius.clone(), value: FILLET_VARIED_TOO_WIDE, refused: RefusalKind::Kernel });
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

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
    ];
    contract.modes = [&recipe.symmetric, &recipe.two, &recipe.angled]
        .into_iter()
        .map(|choice| ModeCase {
            mode: ModeIs { group: recipe.size.clone(), choice: choice.clone() },
            outcome: ModeOutcome::Builds(cut.clone()),
        })
        .collect();
    // a click on a corner of the body takes the edge nearest it, as the released chamfer took it (`pick_edge_3d`:
    // only the fillet ranks a corner over an edge), so a corner is no wrong pick of the chamfer
    contract.fixtures = vec![FixtureCase {
        fixture: kit::cylinder_fixture()?,
        picks: vec![Aim::Edge(cylinder::TOP_RIM)],
        outcome: ModeOutcome::Builds(rim_chamfered(CHAMFER_LEG)),
        mode: None,
    }];
    contract.kernel_refusal =
        Some(RefusalCase { field: recipe.leg.clone(), value: FILLET_TOO_WIDE, refused: RefusalKind::Kernel });
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// The edges the slot `slot` names, every face held turned into the edges it has now
/// ([`qymcad_ops::DerivedFacts::names_now`]): a list of edges that does not follow a face gaining or losing edges, as
/// the released asymmetric chamfer was laid on the edges a face click gave (`apply_edge_cmd`: `add_chamfer_ex` with the
/// list). A face whose edges cannot be read yet stays a face.
///
/// # Errors
///
/// As [`kit::edges_or_faces`].
fn edges_of_the_moment(
    inputs: usual::Inputs<'_>,
    slot: &SlotKey,
    read: &ToolRead<'_>,
) -> Result<kit::EdgesOrFaces, Wanted> {
    let named = kit::edges_or_faces(inputs, slot, read)?;
    let held = inputs.items(slot);
    let faces = kit::picks_of(held, TopoKind::Face, named.source, read);
    if faces.is_empty() {
        return Ok(named);
    }
    let of_faces = TopoRef {
        query: TopoQuery::Adjacent { faces: Box::new(TopoQuery::Picks(faces)) },
        expect: Cardinality::AtLeastOne,
    };
    let Some(around) = read.facts.names_now(named.source, &of_faces) else { return Ok(named) };
    let mut edges = kit::picks_of(held, TopoKind::Edge, named.source, read);
    for name in around {
        if !edges.iter().any(|edge| edge.name == name) {
            edges.push(qymcad_ops::seen_pick(read.doc, read.facts, named.source, name));
        }
    }
    Ok(kit::EdgesOrFaces { source: named.source, query: TopoRef::picks(edges).query })
}

/// An edge of a part beside the one worked in, clicked with the fillet or the chamfer in hand, refused as the released
/// command refused it: "The edge belongs to another part - step into its context" (`apply_edge_cmd`:
/// `msg-edge-other-part`). The released refusal came at Apply; here the click is refused, nothing taken.
fn edge_of_another_part(hit: &Hit) -> Option<Refusal> {
    matches!(hit, Hit::Edge { .. }).then(|| crate::common::refused(key!("msg-edge-other-part"), RefusalPlace::Whole))
}

/// THE EDGES OF A ROUNDING READ AS RECORDED: a face picked takes every edge of it, the set following the part, and the
/// slot says so in words, as the released readout did ("All edges of this face - the set follows the part",
/// `expand-described`), not a count that is a snapshot of today; edges picked one by one are counted.
fn edges_said(state: &ToolState, slot: &SlotKey) -> Option<qymcad_tool::OptionWords> {
    let face = state.values(slot).iter().any(
        |value| matches!(value, SlotValue::Item(picked) if picked.sub.is_some_and(|sub| sub.kind() == TopoKind::Face)),
    );
    let what = Arg::Phrase(Box::new(Phrase::new(key!("expand-face-edges"))));
    face.then(|| usual::slot_said(state, slot, Phrase::new(key!("expand-described")).with("what", what))).flatten()
}
