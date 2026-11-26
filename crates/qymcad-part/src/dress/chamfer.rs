//! The chamfer of the edges of a body: one setback, two, or a setback and an angle, measured from a reference face, and
//! its contract.

use qymcad_doc::{
    Cardinality, ChamferCorner, ChamferFeature, ChamferReference, ChamferSize, EdgeOwnChamfer, EdgeSlot, FaceOfPair,
    FeatureCode, FeatureField, FeatureKind, LegOrder, NameId, Picked, Refusal, TopoKind, TopoQuery, TopoRef,
    ValueInput,
};
use qymcad_phrase::{Phrase, key};
use qymcad_pick::{Hit, WantKind};
use qymcad_tool::{
    ChoiceKey, Condition, Derived, FieldDefault, FieldKey, FieldSet, HandleKey, HitAnswer, IconId, Lit, Memo, ModeIs,
    ModeKey, Need, Pick, PressAnswer, PressKey, Shown, SlotFill, SlotKey, SwitchKey, Takes, ToolRead, ToolSpec,
    ToolState, Wanted, WorkbenchId, usual,
};

use super::CHAMFER;
use super::kit::{self, FieldDraft, Recipe, SlotDraft, SpecBase};
use super::per_item::{
    InSet, ItemRead, PerItemDraft, SetsLaid, by_description, groups_apart, groups_of, item_values, lay_sets_described,
    per_item_field, put_set_numbers, sets_of_equal,
};
use super::rule::{Rule, edges_slot};
use crate::common::{PartFault, element_of, tool_id};
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::builtin;

use super::edges::{
    KEEP_SURFACE, TANGENT, along_tangent, edge_of_another_part, edges_of_the_moment, keep_surface, lit_of, overflow_of,
    surface_kept,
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

/// The button "Reference face", offered off the symmetric chamfer only: it sends the next click to the reference face,
/// as the released pick of the bar did (`take_reference_face`); a click on a face otherwise takes the face's edges.
fn reference_press(press: &PressKey, asymmetric: &Shown) -> qymcad_tool::PressSpec {
    let mut pressing = kit::press(press, key!("cmd-ref-face"));
    pressing.shown = asymmetric.clone();
    pressing
}

/// The chamfer's own record while the clicks go to the edges turned.
const TURN_NEXT: u8 = 3;

/// The chamfer: edges picked or taken by rule ([`Rule`]), sized by one setback, two, or a setback and an angle; the
/// first size measured on the reference face picked, else on the face of each pair the swap chooses.
struct Chamfer {
    /// The arrow of the leg of a symmetric chamfer, dragged to change it.
    leg_arrow: HandleKey,
    spec: ToolSpec,
    /// The rule the edges are taken by.
    rule: Rule,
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
    /// The edges turned one by one.
    turning: Turning,
    tangent: SwitchKey,
    surface: SwitchKey,
    corner: Corner,
    setback: FieldKey,
    per_edge: SwitchKey,
    own: OwnSize,
}

/// The handles and the box of a chamfer: the arrow of the first leg of each edge, clicked to flip it, the arrow of the
/// leg `leg` dragged to change it (its key given back), and the surface kept past an edge, seldom asked, folded in the
/// box, so the bar keeps to what every chamfer asks.
fn lay_box(
    spec: &mut ToolSpec,
    turning: &Turning,
    surface: &SwitchKey,
    leg: &FieldKey,
) -> Result<HandleKey, PartFault> {
    let leg_arrow = HandleKey::new(LEG_ARROW)?;
    spec.handles.push(turning.handle());
    spec.handles.push(qymcad_tool::HandleSpec::of_command(
        &leg_arrow,
        qymcad_tool::HandleKind::Arrow,
        qymcad_tool::Drives::Field(leg.clone()),
    ));
    spec.layout = kit::folded_options(&[surface]);
    Ok(leg_arrow)
}

/// The arrow of the leg of a chamfer.
const LEG_ARROW: &str = "leg-arrow";

/// THE ARROW OF THE LEG OF A SYMMETRIC CHAMFER: out of the corner at the middle of the first edge picked, along the
/// bisector of its faces; the middle of a bevel of the leg L across a square corner stands L / sqrt 2 in along it,
/// so a millimetre dragged is taken as sqrt 2 of the leg: the bevel's middle moves as far as the pointer. None off the
/// symmetric chamfer, whose first leg lies on a face the kernel chooses.
fn leg_arrow_place(chamfer: &Chamfer, state: &ToolState, read: &ToolRead<'_>) -> Option<qymcad_tool::HandlePlace> {
    if state.choice(&chamfer.size) != Some(&chamfer.symmetric) {
        return None;
    }
    let first = state.values(&chamfer.edges).iter().find_map(element_of)?.sub;
    let out = super::edges::corner_out(read, first, MIDDLE)?;
    Some(qymcad_tool::HandlePlace {
        handle: chamfer.leg_arrow.clone(),
        at: out.at,
        dir: out.out,
        rate: qymcad_tool::HandleRate::Scaled { per: std::f64::consts::SQRT_2 },
        item: qymcad_tool::HandleItem::Whole,
    })
}

/// The share of an edge the arrow of the leg stands at: its middle.
const MIDDLE: f64 = 0.5;

/// Shown off the symmetric chamfer only: the side, the reference face and its pick, as released.
fn off_symmetric(size: &ModeKey, symmetric: &ChoiceKey) -> Shown {
    Shown::When(Condition::Not(Box::new(Condition::Mode(ModeIs { group: size.clone(), choice: symmetric.clone() }))))
}

/// The switch of a chamfer whose picked edges each take a size of their own.
const PER_EDGE: &str = "size-per-edge";

/// The fields of the size of each edge of a chamfer given a size of its own: its leg, and its second leg or its angle
/// in the form that has one; each opens at the chamfer's own, as it stands (`derive`).
struct OwnSize {
    leg: FieldKey,
    leg2: FieldKey,
    angle: FieldKey,
}

impl OwnSize {
    fn new() -> Result<OwnSize, PartFault> {
        Ok(OwnSize {
            leg: FieldKey::new("edge-leg")?,
            leg2: FieldKey::new("edge-leg2")?,
            angle: FieldKey::new("edge-angle")?,
        })
    }

    /// The fields at each edge picked, shown while `on` holds - "Size per edge" ticked on edges picked: the leg always,
    /// the second leg and the angle in their forms.
    fn fields(&self, edges: &SlotKey, on: &Condition, forms: &Forms<'_>) -> Vec<qymcad_tool::FieldSpec> {
        let in_form = |choice: &ChoiceKey| {
            Condition::All(vec![
                on.clone(),
                Condition::Mode(ModeIs { group: forms.size.clone(), choice: choice.clone() }),
            ])
        };
        let draft = |key: &FieldKey, caption, first, shown| PerItemDraft {
            grouping: qymcad_tool::Grouping::BySet,
            key: key.clone(),
            caption,
            kind: FeatureCode::Chamfer,
            first,
            slot: edges.clone(),
            shown,
            default: FieldDefault::Derived,
        };
        let slot = EdgeSlot { index: 0 };
        vec![
            per_item_field(draft(&self.leg, key!("f-leg-of-edge"), FeatureField::OwnChamferDistance(slot), on.clone())),
            per_item_field(draft(
                &self.leg2,
                key!("f-second-leg-of-edge"),
                FeatureField::OwnChamferSecond(slot),
                in_form(forms.two),
            )),
            per_item_field(draft(
                &self.angle,
                key!("f-angle-of-edge"),
                FeatureField::OwnChamferSecond(slot),
                in_form(forms.angled),
            )),
        ]
    }
}

/// The form of a chamfer's size: one leg, two legs, or a leg and an angle.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Leg,
    TwoLegs,
    LegAndAngle,
}

/// The group of the forms of a chamfer's size and its forms: one leg, and the two that have a second number.
struct Forms<'a> {
    size: &'a ModeKey,
    symmetric: &'a ChoiceKey,
    two: &'a ChoiceKey,
    angled: &'a ChoiceKey,
}

/// The group "Mode" of a chamfer: one leg, two legs, or a leg and an angle, one leg as a fresh take opens.
fn size_modes(forms: &Forms<'_>) -> qymcad_tool::ModeGroup {
    kit::captioned(
        key!("cmd-mode"),
        kit::modes(
            forms.size,
            forms.symmetric,
            vec![
                kit::choice(forms.symmetric, builtin(key!("cmd-symmetric"))),
                kit::choice(forms.two, builtin(key!("cmd-two-distances"))),
                kit::choice(forms.angled, builtin(key!("cmd-leg-angle"))),
            ],
        ),
    )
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

/// The switch "Size per edge" `key`, shown under the edges picked only: a size per edge is a law of edges picked one by
/// one.
fn per_edge_switch(key: &SwitchKey, rule: &Rule) -> qymcad_tool::SwitchSpec {
    let mut each = kit::switch(key, key!("cmd-size-per-edge"));
    each.hint = Some(builtin(key!("cmd-size-per-edge-hint")));
    each.shown = Shown::When(rule.by_picks());
    each
}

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
        let forms = Forms { size: &size, symmetric: &symmetric, two: &two, angled: &angled };
        let rule = Rule::new()?;
        spec.modes = vec![rule.mode(), size_modes(&forms)];
        // the side, the reference face and its pick are offered off the symmetric chamfer only, as released
        let asymmetric = off_symmetric(&size, &symmetric);
        let tangent = SwitchKey::new(TANGENT)?;
        let surface = SwitchKey::new(KEEP_SURFACE)?;
        let corner = Corner::new()?;
        spec.modes.push(corner.mode());
        let setback = FieldKey::new("setback")?;
        let per_edge = SwitchKey::new(PER_EDGE)?;
        let each = per_edge_switch(&per_edge, &rule);
        spec.switches = vec![side_switch(&swap, &asymmetric), along_tangent(&tangent), keep_surface(&surface), each];
        spec.switches.extend(rule.switches());
        rule.hide_tangent(&mut spec.switches, &tangent);
        let turning = Turning::new()?;
        spec.slots = vec![edges_slot(&edges), reference_slot(&reference, &asymmetric), turning.slot(&asymmetric)];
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
        let own = OwnSize::new()?;
        spec.fields.extend(own.fields(&edges, &rule.on_picks(kit::when_on(&per_edge)), &forms));
        let to_reference = PressKey::new("reference-face")?;
        spec.presses = vec![reference_press(&to_reference, &asymmetric), turning.press(&asymmetric)];
        kit::keeping(&mut spec, &[&leg, &leg2, &angle, &setback]);
        Ok(Chamfer {
            // laid before the spec moves in
            leg_arrow: lay_box(&mut spec, &turning, &surface, &leg)?,
            spec,
            rule,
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
            turning,
            tangent,
            surface,
            corner,
            setback,
            per_edge,
            own,
        })
    }

    /// The form the chamfer's size is in, as its mode says.
    fn form(&self, inputs: usual::Inputs<'_>) -> Form {
        if kit::chosen(inputs, &self.size, &self.two) {
            Form::TwoLegs
        } else if kit::chosen(inputs, &self.size, &self.angled) {
            Form::LegAndAngle
        } else {
            Form::Leg
        }
    }

    /// The picks of `kind` of the edges slot with the size of each, in the chamfer's form.
    fn sized_picks(&self, at: SizedAt<'_, '_>, kind: TopoKind) -> Result<Vec<SizedPick>, Wanted> {
        let SizedAt { inputs, read, source, form } = at;
        let read_of = |field| {
            let at = ItemRead { slot: &self.edges, field, kind, by: qymcad_tool::Grouping::BySet };
            item_values(inputs, read, source, &at)
        };
        let legs = read_of(&self.own.leg)?;
        let second = match form {
            Form::Leg => None,
            Form::TwoLegs => Some(&self.own.leg2),
            Form::LegAndAngle => Some(&self.own.angle),
        };
        let seconds = match second {
            Some(field) => read_of(field)?,
            None => Vec::new(),
        };
        legs.into_iter()
            .zip(0_usize..)
            .map(|(leg, k)| {
                let other = || {
                    seconds
                        .get(k)
                        .map(|s| s.value.clone())
                        .ok_or_else(|| Wanted::Field(second.cloned().unwrap_or_else(|| self.own.leg.clone())))
                };
                let size = match form {
                    Form::Leg => ChamferSize::Symmetric { distance: leg.value },
                    Form::TwoLegs => ChamferSize::TwoDistances { first: leg.value, second: other()? },
                    Form::LegAndAngle => ChamferSize::DistanceAngle { distance: leg.value, angle: other()? },
                };
                Ok(SizedPick { pick: leg.pick, size, set: leg.number })
            })
            .collect()
    }

    /// THE SETS OF THE EDGES PICKED, where "Size per edge" is ticked: one set an edge, its size in the fields at it. A
    /// face picked gives its size to its edges: as a set of its edges, the edges picked apart taken away, in the
    /// one-leg form, which keeps the face; in a form of two numbers, which lays the edges a face has now and is
    /// reopened with those edges, to each of them. Edges given one size are joined into one set (`sets_of_equal`), and
    /// the reopen gives each value the size of the set naming it.
    fn own_sizes(
        &self,
        inputs: usual::Inputs<'_>,
        read: &ToolRead<'_>,
        source: qymcad_doc::BodyRef,
    ) -> Result<Vec<EdgeOwnChamfer>, Wanted> {
        if inputs.lit(&self.per_edge) == Lit::Off || !self.rule.picks_now(inputs) {
            return Ok(Vec::new());
        }
        let form = self.form(inputs);
        let at = SizedAt { inputs, read, source, form };
        let edges = self.sized_picks(at, TopoKind::Edge)?;
        let faces = self.sized_picks(at, TopoKind::Face)?;
        let one = |pick: &SizedPick| EdgeOwnChamfer { edge: TopoRef::one(pick.pick), size: pick.size.clone() };
        if form != Form::Leg {
            let each = self.edges_of_the_moment(at, SizedPicks { edges: &edges, faces: &faces });
            // a set the menu of a pick filled is recorded by its description, so it follows the part
            let each = by_description(each, inputs, &self.edges, |set| &mut set.edge);
            return Ok(sets_of_equal(each, |a, b| a.size == b.size, |set| &mut set.edge));
        }
        let apart = TopoQuery::Picks(edges.iter().map(|e| e.pick).collect());
        let of_face = |face: &SizedPick| EdgeOwnChamfer {
            edge: TopoRef {
                query: TopoQuery::Minus {
                    from: Box::new(TopoQuery::Adjacent { faces: Box::new(TopoQuery::Pick(face.pick)) }),
                    take: Box::new(apart.clone()),
                },
                expect: Cardinality::AtLeastOne,
            },
            size: face.size.clone(),
        };
        // the records in the order of the sets of the box, so the first is the first set - the field's
        let mut numbered: Vec<InSet<EdgeOwnChamfer>> = edges
            .iter()
            .map(|pick| InSet { set: pick.set, record: one(pick) })
            .chain(faces.iter().map(|face| InSet { set: face.set, record: of_face(face) }))
            .collect();
        numbered.sort_by_key(|one| one.set);
        let each = numbered.into_iter().map(|one| one.record).collect();
        let each = by_description(each, inputs, &self.edges, |set| &mut set.edge);
        // edges given one size are one set of the node, its edges picked
        Ok(sets_of_equal(each, |a, b| a.size == b.size, |set| &mut set.edge))
    }

    /// The edges of the moment of a chamfer of two numbers, each once at its size: an edge picked at its own, an edge
    /// of a face picked at the face's.
    fn edges_of_the_moment(&self, at: SizedAt<'_, '_>, picks: SizedPicks<'_>) -> Vec<EdgeOwnChamfer> {
        let SizedPicks { edges, faces } = picks;
        let of_face = |face: &SizedPick| {
            let edges = TopoRef {
                query: TopoQuery::Adjacent { faces: Box::new(TopoQuery::Pick(face.pick)) },
                expect: Cardinality::AtLeastOne,
            };
            at.read.facts.names_now(at.source, &edges).unwrap_or_default()
        };
        let face_edges: Vec<Vec<NameId>> = faces.iter().map(of_face).collect();
        let mut numbered: Vec<InSet<EdgeOwnChamfer>> = kit::edges_now(at.inputs.items(&self.edges), at.source, at.read)
            .into_iter()
            .filter_map(|now| {
                let own = edges.iter().find(|e| e.pick.name == now.name);
                let of_face = || {
                    let mut found = None;
                    for (face, names) in faces.iter().zip(&face_edges) {
                        if names.contains(&now.name) {
                            found = Some(face);
                            break;
                        }
                    }
                    found
                };
                let sized = own.or_else(of_face)?;
                Some(InSet {
                    set: sized.set,
                    record: EdgeOwnChamfer { edge: TopoRef::one(now), size: sized.size.clone() },
                })
            })
            .collect();
        // in the order of the sets of the box, so the first record is the first set - the field's
        numbered.sort_by_key(|one| one.set);
        numbered.into_iter().map(|one| one.record).collect()
    }
}

/// One number of each set of a chamfer's own sizes (`number`) given back to the per-item field `field`, the sets laid
/// once for every number of a size ([`Laid`]).
fn put_sizes(
    state: &mut ToolState,
    field: &FieldKey,
    sizes: &[EdgeOwnChamfer],
    laid: &Laid,
    number: impl Fn(&ChamferSize) -> qymcad_doc::Value,
) {
    let values: Vec<qymcad_doc::Value> = sizes.iter().map(|own| number(&own.size)).collect();
    let numbers: Vec<&qymcad_doc::Value> = values.iter().collect();
    put_set_numbers(state, field, &laid.groups, &numbers, &laid.holding);
}

/// The sets of a chamfer's own sizes laid back on a reopen: the box set of each record, by its whole size, and the
/// sets that hold a value.
struct Laid {
    groups: Vec<u32>,
    holding: Vec<u32>,
}

/// The picks of a chamfer of two numbers, each with its size: the edges picked and the faces picked.
#[derive(Clone, Copy)]
struct SizedPicks<'a> {
    edges: &'a [SizedPick],
    faces: &'a [SizedPick],
}

/// Where the sizes of the picks of a chamfer are read: its inputs, the document, the body and the form of its size.
#[derive(Clone, Copy)]
struct SizedAt<'i, 'r> {
    inputs: usual::Inputs<'i>,
    read: &'r ToolRead<'r>,
    source: qymcad_doc::BodyRef,
    form: Form,
}

/// A pick of the edges slot of a chamfer and the size in the fields at it.
struct SizedPick {
    pick: Picked,
    size: ChamferSize,
    /// The set of the box it stands in.
    set: u32,
}

impl Chamfer {
    /// The edges bevelled: an asymmetric chamfer of edges picked is laid on the edges a face has now, as released; a
    /// symmetric one keeps the face, and a rule over the body keeps its description whatever the form.
    fn bevelled(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<kit::EdgesOrFaces, Wanted> {
        let asymmetric = kit::chosen(inputs, &self.size, &self.two) || kit::chosen(inputs, &self.size, &self.angled);
        if asymmetric && self.rule.picks_now(inputs) {
            edges_of_the_moment(inputs, &self.edges, read)
        } else {
            self.rule.edges(inputs, &self.edges, read)
        }
    }
}

impl Recipe for Chamfer {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let edges = self.bevelled(inputs, read)?;
        let first = kit::value(inputs, &self.leg)?;
        let size = if kit::chosen(inputs, &self.size, &self.two) {
            ChamferSize::TwoDistances { first, second: kit::value(inputs, &self.leg2)? }
        } else if kit::chosen(inputs, &self.size, &self.angled) {
            ChamferSize::DistanceAngle { distance: first, angle: kit::value(inputs, &self.angle)? }
        } else {
            ChamferSize::Symmetric { distance: first }
        };
        let face = kit::picks_of(inputs.items(&self.reference), TopoKind::Face, edges.source, read).first().copied();
        // a symmetric chamfer has no first leg: the slot of the flips is hidden, and nothing of it is recorded
        let turned = match size {
            ChamferSize::Symmetric { .. } => Vec::new(),
            ChamferSize::TwoDistances { .. } | ChamferSize::DistanceAngle { .. } => {
                kit::picks_of(inputs.items(&self.turning.slot), TopoKind::Edge, edges.source, read)
                    .into_iter()
                    .map(TopoRef::one)
                    .collect()
            }
        };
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
            reference: ChamferReference { face: face.map(TopoRef::one), otherwise, order: LegOrder::Axes, turned },
            reach: self.rule.reach(inputs, &self.tangent),
            corner: self.corner.corner_of(inputs, &self.setback)?,
            overflow: overflow_of(inputs.lit(&self.surface)),
            edge_sizes: self.own_sizes(inputs, read, edges.source)?,
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Chamfer(chamfer) = kind else { return };
        self.rule.read_back(state, &self.edges, chamfer.source, &chamfer.edges.query);
        if let Some(face) = &chamfer.reference.face {
            crate::common::put_ref(state, &self.reference, chamfer.source, face, TopoKind::Face);
        }
        for edge in &chamfer.reference.turned {
            crate::common::put_ref(state, &self.turning.slot, chamfer.source, edge, TopoKind::Edge);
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
        kit::set_switch(state, &self.surface, surface_kept(chamfer.overflow));
        kit::set_mode(state, &self.corner.group, self.corner.choice_of(&chamfer.corner));
        kit::set_switch(state, &self.per_edge, if chamfer.edge_sizes.is_empty() { Lit::Off } else { Lit::On });
        // the sets laid once, by the whole size of each record: one number alike does not join two sets
        let records: Vec<&TopoRef> = chamfer.edge_sizes.iter().map(|own| &own.edge).collect();
        let all: Vec<&ChamferSize> = chamfer.edge_sizes.iter().map(|own| &own.size).collect();
        let groups = groups_apart(&records, groups_of(&all));
        let holding = lay_sets_described(
            state,
            &self.edges,
            SetsLaid { records: &records, groups: &groups, source: chamfer.source },
        );
        let laid = Laid { groups, holding };
        put_sizes(state, &self.own.leg, &chamfer.edge_sizes, &laid, |size| match size {
            ChamferSize::Symmetric { distance }
            | ChamferSize::TwoDistances { first: distance, .. }
            | ChamferSize::DistanceAngle { distance, .. } => distance.clone(),
        });
        // the second number of each set: a set of one leg gives its leg there too
        let second = match chamfer.size {
            ChamferSize::DistanceAngle { .. } => &self.own.angle,
            ChamferSize::TwoDistances { .. } | ChamferSize::Symmetric { .. } => &self.own.leg2,
        };
        put_sizes(state, second, &chamfer.edge_sizes, &laid, |size| match size {
            ChamferSize::TwoDistances { second, .. } | ChamferSize::DistanceAngle { angle: second, .. } => {
                second.clone()
            }
            ChamferSize::Symmetric { distance } => distance.clone(),
        });
    }

    /// While "Reference face" sent the next click there, a face clicked is the reference face - the one held clicked
    /// again is let go - and the press lets go; any other click goes where its kind
    /// goes.
    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        let answer = kit::fill_on_one_body(&self.spec, state, pick);
        if state.memo.bytes() == [TURN_NEXT] {
            return self.turning.hit(state, answer);
        }
        if state.memo.bytes() != [REFERENCE_NEXT] {
            return self.turning.let_go(state, answer);
        }
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
        if !element_of(&put.value).is_some_and(|e| e.sub.kind() == TopoKind::Face) {
            return answer;
        }
        let value = put.value;
        let again = state.values(&self.reference).contains(&value);
        let mut next = state.clone();
        next.slots.insert(self.reference.clone(), SlotFill::of(if again { Vec::new() } else { vec![value] }));
        next.memo = if again { Memo::of(vec![REFERENCE_LET_GO]) } else { Memo::empty() };
        HitAnswer::Replace(Box::new(next))
    }

    /// What the click on the reference face said, once, on the status line, as the released `take_reference_face`
    /// said it: the face set, or let go; and off the symmetric chamfer, on the plate, that the asymmetry applies to the
    /// edges selected; the edges taken, by rule or picked, read as recorded ([`Rule::said`]).
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let info = |key| qymcad_notice::Notice { tone: qymcad_phrase::Tone::Info, phrase: Phrase::new(key) };
        // the size of each edge opens at the chamfer's, as it stands
        let at = |field: &FieldKey, own: &FieldKey, opens: f64| FieldSet {
            field: own.clone(),
            input: state.input(field).cloned().unwrap_or(ValueInput::Literal(opens)),
        };
        let mut derived = Derived {
            words: self.rule.said(state, &self.edges).into_iter().collect(),
            taken: self.rule.lit(state, &self.edges, &self.tangent, read),
            defaults: vec![
                at(&self.leg, &self.own.leg, CHAMFER_LEG),
                at(&self.leg2, &self.own.leg2, CHAMFER_LEG),
                at(&self.angle, &self.own.angle, CHAMFER_ANGLE),
            ],
            handles: leg_arrow_place(self, state, read).into_iter().collect(),
            ..Derived::default()
        };
        if state.choice(&self.size) != Some(&self.symmetric) {
            derived.says.push(info(key!("cmd-asym-note")));
        }
        if state.memo.bytes() == [TURN_NEXT] {
            derived.says.push(info(key!("vp-chamfer-turn-armed")));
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
        let reference =
            kit::toggled_on_press(state, press, kit::Toggle { button: &self.to_reference, armed: REFERENCE_NEXT });
        if matches!(reference, PressAnswer::Pass) {
            kit::toggled_on_press(state, press, kit::Toggle { button: &self.turning.press, armed: TURN_NEXT })
        } else {
            reference
        }
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    /// The arrow of the first leg of an edge clicked flips that edge ([`Turning::clicked`]).
    fn handle_clicked(&self, state: &ToolState, click: &qymcad_tool::HandleClick) -> Option<ToolState> {
        self.turning.clicked(state, &self.edges, click)
    }
}

impl FrameHooks for Chamfer {
    fn beside(&self, _state: &ToolState, hit: &Hit) -> Option<Refusal> {
        edge_of_another_part(hit)
    }

    fn chose(&self, state: &ToolState, mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        self.rule.chose(state, mode, &self.edges)
    }
}

mod contract;
mod turning;

use turning::Turning;

pub(super) use contract::chamfer;
