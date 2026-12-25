//! Recognition of a mesh: a mesh body turned into a body of exact surfaces (planes, cylinders, cones, spheres and tori
//! found on it), or as it is into a solid of flat faces. A heavy mesh says so before Enter and is offered its
//! simplification; the surfaces found on it at the tolerance typed are counted by kind before Enter. A part of a mesh
//! is recognised as two nodes of one change: the split of the mesh by a plane, and the recognition of the side chosen.

use qymcad_doc::{
    BodySlot, FeatureCode, FeatureField, FeatureKind, InputSlot, MeshRecognisedFeature, MeshSolidFeature, RefusalPlace,
    SplitBodyFeature, ValueInput,
};
use qymcad_kernel_port::PieceCount;
use qymcad_math::{Angle, Length, Point3, Relative};
use qymcad_meshfit::RecogniseSettings;
use qymcad_notice::Notice;
use qymcad_ops::{
    Batch, BatchStep, BodyMade, FeatureOp, KindFacts, KindsAsk, MeshPart, NewFeature, OnMadeBody, OpRequest, PlaneHalf,
    PlaneSide, StepDoes, StepIndex,
};
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    Aim, BodiesOutcome, ChoiceKey, Condition, ContractPoint, Derived, Draft, EditingKind, FieldCase, FieldDefault,
    FieldKey, FieldSet, FixtureCase, FixtureSetup, HitAnswer, IconId, ModeCase, ModeGroup, ModeIs, ModeKey,
    ModeOutcome, Need, OpKind, Outcome, Pick, Product, ProductKind, ProductSet, RefusalKind, Reopens, Shown, Skip,
    SkipWhy, SlotKey, SlotValue, Takes, ToolRead, ToolSpec, ToolState, Wanted, WorkbenchId, WrongAim, usual,
};

use super::RECOGNISE;
use super::kit::{self, BLOCK, Basis, Dressed, Dressing, FieldDraft, Recipe, SlotDraft, SpecBase};
use super::splits::PlaneCut;
use crate::common::{PartFault, tool_id};
use qymcad_tool::kit::builtin;

/// The factor on the distance a corner may lie from its surface on a fresh take: 1 for a mesh from an exact model.
const TOLERANCE: f64 = 1.0;
/// The angle between neighbouring triangles above which their edge is sharp, deg.
const SHARP: f64 = 30.0;
/// The deviation the mesh is made lighter within on a fresh take of a light mesh: none, every triangle kept.
const SIMPLIFY: f64 = 0.0;
/// From how many triangles a mesh makes a heavy body: every triangle is a face of the body as it is, and a body of
/// hundreds of thousands of faces rebuilds for minutes after every operation (measured on a 178 032-triangle mesh).
const HEAVY_MESH: u32 = 50_000;
/// The share of the mesh's size a heavy mesh is offered to be simplified within: a ten-thousandth, within what an
/// export from a CAD holds its surface to.
const OFFER_SHARE: f64 = 1e-4;
/// The least simplification offered, mm.
const OFFER_FLOOR: f64 = 1e-3;
/// The tolerance factor the contracts type into a recognition reopened: a block's mesh is the same six planes at
/// twice the distance.
const TOLERANCE_REOPENED: f64 = 2.0;

/// Recognition.
struct Recognise {
    spec: ToolSpec,
    mesh: SlotKey,
    way: ModeKey,
    exact: ChoiceKey,
    as_is: ChoiceKey,
    part: PartOf,
    cut: PlaneCut,
    tolerance: FieldKey,
    sharp: FieldKey,
    simplify: FieldKey,
}

/// WHICH PART OF THE MESH IS RECOGNISED: the whole of it, or one side of a plane - each a choice of its drop-down.
struct PartOf {
    group: ModeKey,
    whole: ChoiceKey,
    by_plane: ChoiceKey,
    side: ModeKey,
    below: ChoiceKey,
    above: ChoiceKey,
}

impl PartOf {
    fn new() -> Result<PartOf, PartFault> {
        Ok(PartOf {
            group: ModeKey::new("part")?,
            whole: ChoiceKey::new("whole")?,
            by_plane: ChoiceKey::new("by-plane")?,
            side: ModeKey::new("side")?,
            below: ChoiceKey::new("below")?,
            above: ChoiceKey::new("above")?,
        })
    }

    /// A side is recognised only anew: a recognition reopened stands on the side it was made on, and its plane is
    /// changed in the split above it.
    fn when_by_plane(&self) -> Condition {
        Condition::All(vec![Condition::Editing(EditingKind::New), crate::common::mode_is(&self.group, &self.by_plane)])
    }

    /// The two drop-downs: the part, and the side of the plane.
    fn groups(&self) -> Vec<ModeGroup> {
        let part = kit::captioned(
            key!("cmd-recognise-part"),
            kit::modes(
                &self.group,
                &self.whole,
                vec![
                    kit::choice(&self.whole, builtin(key!("cmd-recognise-whole"))),
                    kit::choice(&self.by_plane, builtin(key!("cmd-recognise-by-plane"))),
                ],
            ),
        );
        let side = kit::captioned(
            key!("cmd-recognise-side"),
            kit::modes(
                &self.side,
                &self.below,
                vec![
                    kit::choice(&self.below, builtin(key!("cmd-recognise-below"))),
                    kit::choice(&self.above, builtin(key!("cmd-recognise-above"))),
                ],
            ),
        );
        vec![
            ModeGroup { shown: Shown::When(Condition::Editing(EditingKind::New)), ..part },
            ModeGroup { shown: Shown::When(self.when_by_plane()), ..side },
        ]
    }

    /// Whether the tool in `state` makes a recognition of a side of a plane.
    fn by_plane(&self, state: &ToolState) -> bool {
        Shown::When(self.when_by_plane()).holds(state)
    }
}

impl Recognise {
    fn new(bench: &WorkbenchId) -> Result<Recognise, PartFault> {
        let mesh = SlotKey::new("mesh")?;
        let way = ModeKey::new("way")?;
        let exact = ChoiceKey::new("exact")?;
        let as_is = ChoiceKey::new("as-is")?;
        let part = PartOf::new()?;
        let cut = PlaneCut::new()?;
        let tolerance = FieldKey::new("tolerance")?;
        let sharp = FieldKey::new("sharp")?;
        let simplify = FieldKey::new("simplify")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, RECOGNISE)?,
            name: key!("f-recognise"),
            icon: IconId::PartRecognise,
            help: "part/26-recognise",
            node: FeatureCode::MeshRecognised,
            by: mesh.clone(),
        })?;
        spec.reopens.push(Reopens::Node(FeatureCode::MeshSolid));
        // The tool makes a recognised body or, as it is, a solid of the triangles: a node of either kind, a draft at a
        // time. Reported behaviour: "As it is" was refused on every mesh as a product the tool does not declare.
        let made = |code| ProductKind::Operation(OpKind::Feature(code));
        let kinds = ProductSet::of(vec![
            made(FeatureCode::MeshRecognised),
            made(FeatureCode::MeshSolid),
            // a part of the mesh: the split comes first in the change, and a change is known by its first step
            made(FeatureCode::SplitBody),
        ])
        .map_err(PartFault::from)?;
        spec.product = ProductKind::Several(kinds);
        // A piece of a mesh file, double clicked, opens the recognition of its body: a mesh piece has no numbers of
        // its own to edit, and recognising it is what is done with one.
        spec.reopens.push(Reopens::Node(FeatureCode::MeshPiece));
        // what comes out of the mesh is chosen only when it is recognised anew: the released bar left the choice out
        // of a recognition reopened (`recognise_opts`, `cmd.edit`)
        let mut way_group = kit::captioned(
            key!("cmd-operation"),
            kit::modes(
                &way,
                &exact,
                vec![
                    kit::choice(&exact, builtin(key!("cmd-recognise-exact"))),
                    kit::choice(&as_is, builtin(key!("cmd-recognise-asis"))),
                ],
            ),
        );
        way_group.shown = Shown::When(Condition::Editing(EditingKind::New));
        spec.modes = vec![way_group];
        spec.modes.extend(part.groups());
        let by_plane = Shown::When(part.when_by_plane());
        let mesh_slot = kit::slot(SlotDraft {
            key: mesh.clone(),
            ask: key!("hint-recognise"),
            readout: key!("opt-selected-n"),
            kinds: vec![WantKind::Body],
            takes: Takes::One,
            need: Need::Required,
            shown: Shown::Always,
        });
        spec.slots = vec![mesh_slot, cut.slot_spec(key!("hint-cut-plane"), by_plane.clone())];
        spec.handles = vec![cut.arrow_spec()];
        let by_surfaces = kit::when_mode(&way, &exact);
        let number = |key: &FieldKey, caption, field, default, shown| {
            kit::field(FieldDraft {
                key: key.clone(),
                caption,
                kind: FeatureCode::MeshRecognised,
                field,
                default,
                at: mesh.clone(),
                shown,
            })
        };
        spec.fields = vec![
            number(
                &tolerance,
                key!("f-recognise-tol"),
                FeatureField::RecogniseTolerance,
                TOLERANCE,
                by_surfaces.clone(),
            ),
            number(&sharp, key!("f-recognise-sharp"), FeatureField::SharpAngle, SHARP, by_surfaces),
            number(&simplify, key!("f-recognise-simplify"), FeatureField::Simplify, SIMPLIFY, Shown::Always),
        ];
        // The simplification opens on what the mesh picked is offered ([`offered`]): none for a light one. None of the
        // three is named: tolerances of a recognition drive nothing, and the released box gave them no driver.
        for field in &mut spec.fields {
            if field.key == simplify {
                field.default = FieldDefault::Derived;
            }
            field.naming = qymcad_tool::Naming::Plain;
        }
        spec.fields.push(cut.field_spec(FeatureCode::SplitBody, by_plane));
        Ok(Recognise { spec, mesh, way, exact, as_is, part, cut, tolerance, sharp, simplify })
    }
}

impl Recipe for Recognise {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// It works on a mesh: taken in a part with no body too, as the released one opened.
    fn without_body(&self) -> Option<Key> {
        None
    }

    fn build(&self, inputs: usual::Inputs<'_>, _read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let source = kit::body_in(inputs, &self.mesh)?;
        let simplify = kit::value(inputs, &self.simplify)?;
        if kit::chosen(inputs, &self.way, &self.as_is) {
            return Ok(FeatureKind::MeshSolid(MeshSolidFeature { source, simplify }));
        }
        Ok(FeatureKind::MeshRecognised(MeshRecognisedFeature {
            source,
            tolerance: kit::value(inputs, &self.tolerance)?,
            sharp: kit::value(inputs, &self.sharp)?,
            simplify,
        }))
    }

    /// A side of a plane is two nodes of one change: the mesh split, and the side chosen recognised. The count of
    /// pieces is the split's to fill, as the split's own tool leaves it.
    fn drafted(&self, kind: FeatureKind, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Draft, Wanted> {
        let anew = matches!(inputs.editing(), qymcad_tool::Editing::New);
        if !anew || !kit::chosen(inputs, &self.part.group, &self.part.by_plane) {
            return Ok(crate::common::node_draft(inputs, read, kind));
        }
        let source = kit::body_in(inputs, &self.mesh)?;
        let split = FeatureKind::SplitBody(SplitBodyFeature {
            source,
            plane: self.cut.picked(inputs, read)?.plane,
            offset: self.cut.shift(inputs)?,
            pieces: PieceCount::default(),
        });
        let above = kit::chosen(inputs, &self.part.side, &self.part.above);
        let at = crate::common::new_at(read);
        let new = |spec| NewFeature { spec, part: at.part, place: at.place };
        let by = |code: &qymcad_tool::Code| Some(InputSlot { code: code.clone() });
        let steps = vec![
            BatchStep {
                at: by(self.cut.slot().code()),
                does: StepDoes::Request(OpRequest::Feature(FeatureOp::Create(Box::new(new(split))))),
            },
            BatchStep {
                at: by(self.mesh.code()),
                does: StepDoes::OnMadeBody(Box::new(OnMadeBody {
                    create: new(kind),
                    instead_of: source,
                    step: StepIndex { index: 0 },
                    slot: if above { BodySlot { index: 1 } } else { BodySlot::OWN },
                })),
            },
        ];
        Ok(Draft::Ready(Product::Operation(Box::new(OpRequest::Batch(Batch { steps })))))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        if let FeatureKind::MeshRecognised(recognised) = kind {
            crate::common::put_body(state, &self.mesh, recognised.source);
            kit::set_mode(state, &self.way, &self.exact);
        } else if let FeatureKind::MeshSolid(solid) = kind {
            crate::common::put_body(state, &self.mesh, solid.source);
            kit::set_mode(state, &self.way, &self.as_is);
        } else if let FeatureKind::MeshPiece(_) = kind
            && let qymcad_tool::Editing::Node(node) = state.editing
        {
            // The piece's own body is the mesh recognised; the recognition is a node of its own after it, so the tool
            // makes one rather than changing the piece.
            crate::common::put_body(state, &self.mesh, qymcad_doc::BodyRef { node, slot: BodySlot::OWN });
            kit::set_mode(state, &self.way, &self.exact);
            state.editing = qymcad_tool::Editing::New;
        }
    }

    /// A body that is no mesh is refused in words: this tool works on a mesh. With the mesh held and a plane asked, a
    /// flat face of any body gives the plane.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let exact = kit::pick_body(pick)
            .and_then(|body| read.facts.body_facts(body))
            .is_some_and(|facts| matches!(facts.made, BodyMade::Exact(_)));
        let for_plane = self.part.by_plane(state) && !state.values(&self.mesh).is_empty();
        if exact && !for_plane {
            return HitAnswer::Refuse(crate::common::refused(key!("msg-recognise-only-mesh"), RefusalPlace::Whole));
        }
        crate::common::flat_plane_hit(usual::fill_by_wants(&self.spec, state, pick), self.cut.slot(), read)
    }

    /// A heavy mesh says how many triangles it has and is offered its simplification; a light one opens on none.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let mut derived = Derived::default();
        let by_plane = self.part.by_plane(state);
        if by_plane {
            derived.handles.extend(self.cut.arrow_place(state, read));
        }
        let Some(body) = state.values(&self.mesh).iter().find_map(SlotValue::body) else { return derived };
        let facts = read.facts.body_facts(body);
        let triangles = facts.map_or(0, |facts| facts.mesh.triangles);
        let heavy = triangles >= HEAVY_MESH;
        if heavy {
            let phrase = Phrase::new(key!("recognise-heavy")).with("n", Arg::count(triangles));
            derived.says.push(Notice { tone: Tone::Warning, phrase });
        }
        let size = facts.map_or(0.0, |facts| facts.bounds.diagonal());
        let number = if heavy { offered(size) } else { SIMPLIFY };
        derived.defaults.push(FieldSet { field: self.simplify.clone(), input: ValueInput::Literal(number) });
        // what is found stands on the bar while the body is to be made of surfaces: as it is, none is looked for. The
        // side of a plane is counted as the split leaves it, and nothing is before the plane is picked
        let of = if by_plane { self.side_of(state, read) } else { Some(MeshPart::Whole) };
        if let Some(of) = of.filter(|_| state.choice(&self.way) == Some(&self.exact)) {
            // counted at the simplification just offered: the host puts it in the field after this answer, and read off
            // the field the count began at the next change of the tool
            let mut stands = state.clone();
            usual::put_derived_defaults(&self.spec, &mut stands, &derived);
            derived.bar_says = self.kinds_found(&stands, Counted { body, of }, read);
        }
        derived
    }
}

/// What a recognition in hand is counted of.
#[derive(Clone, Copy)]
struct Counted {
    body: qymcad_doc::BodyRef,
    of: MeshPart,
}

impl Recognise {
    /// The side of the plane chosen; `None` before a plane is held.
    fn side_of(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<MeshPart> {
        let above = state.choice(&self.part.side) == Some(&self.part.above);
        let half = if above { PlaneHalf::Above } else { PlaneHalf::Below };
        Some(MeshPart::Side(PlaneSide { plane: self.cut.laid(state, read)?, half }))
    }

    /// What the mesh is found to be at the tolerance and the sharp angle typed, before Enter: how many regions of each
    /// kind of surface, counted off the window's thread by the session ([`qymcad_ops::DerivedFacts::surface_kinds`]),
    /// or that the count runs. Nothing while a field waits or the count found nothing.
    fn kinds_found(&self, state: &ToolState, counted: Counted, read: &ToolRead<'_>) -> Vec<Phrase> {
        let number = |field| usual::field_number(state, field, read);
        let (Some(tolerance), Some(sharp), Some(simplify)) =
            (number(&self.tolerance), number(&self.sharp), number(&self.simplify))
        else {
            return Vec::new();
        };
        // the count reads the mesh the node recognises, made lighter within the simplification and held to that
        // distance at least, and recognises it as Enter does, in rounds with the kernel (see the count job of the
        // session)
        let settings = RecogniseSettings {
            tolerance_factor: Relative::of(tolerance),
            sharp: Angle::degrees(sharp),
            within: Length::mm(simplify.max(0.0)),
        };
        match read.facts.surface_kinds(KindsAsk { body: counted.body, settings, of: counted.of }) {
            KindFacts::Counted(counts) => [
                Found { key: key!("recognise-planes"), count: counts.plane },
                Found { key: key!("recognise-cylinders"), count: counts.cylinder },
                Found { key: key!("recognise-cones"), count: counts.cone },
                Found { key: key!("recognise-spheres"), count: counts.sphere },
                Found { key: key!("recognise-tori"), count: counts.torus },
                Found { key: key!("recognise-none"), count: counts.mesh },
                Found { key: key!("recognise-free"), count: counts.free },
                Found { key: key!("recognise-helices"), count: counts.helix.saturating_add(counts.coil) },
            ]
            .into_iter()
            .filter(|found| found.count > 0)
            .map(|found| Phrase::new(found.key).with("n", Arg::count(found.count)))
            .collect(),
            KindFacts::Counting => vec![Phrase::new(key!("recognise-counting"))],
            KindFacts::Refused(reason) => vec![qymcad_phrase::Said::phrase(&reason)],
            KindFacts::NotCounted | KindFacts::NotDerived => Vec::new(),
        }
    }
}

/// How many regions of one kind of surface were found, and the words that say it.
struct Found {
    key: Key,
    count: u32,
}

/// The simplification a heavy mesh of `size` across (the diagonal of the mesh's own box) is offered: [`OFFER_SHARE`] of
/// it, at least [`OFFER_FLOOR`], rounded to one figure so the field reads as a number a person would type. The person
/// sees it and changes it or sets it back to zero.
fn offered(size: f64) -> f64 {
    let raw = (size * OFFER_SHARE).max(OFFER_FLOOR);
    let unit = 10f64.powf(raw.log10().floor());
    (raw / unit).round() * unit
}

/// A point of the ground beside the block's right front corner, on the side of the eye: a click there meets nothing.
const BESIDE_ON_THE_GROUND: Point3 = Point3 { x: 50.0, y: -10.0, z: 0.0 };

/// Recognition and its contract on the fixture `mesh-of-block`: the mesh of the block 40 x 30 x 10 from the origin
/// brought from a file. The mesh clicked and Enter - by exact surfaces the box it came from, six faces and twelve
/// edges; as it is, one body of the same volume. Nothing upstream of the mesh is changed by a tool: it has no sketch,
/// and its part is moved by its component in an assembly, not by a node of the Part.
pub(super) fn recognise(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Recognise::new(bench)?;
    let exact = kit::plain(BLOCK);
    let volume = BLOCK.volume();
    let as_is = Outcome::Bodies(BodiesOutcome { count: 1, volume, largest: volume });
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "mesh-of-block",
        picks: vec![Aim::Face(BLOCK.top())],
        result: exact.clone(),
        wider: exact.clone(),
        followed: kit::followed(&exact),
        node: FeatureCode::MeshRecognised,
        undo: key!("f-recognise"),
    })?;
    contract.upstream = None;
    contract.skips.push(Skip { point: ContractPoint::Upstream, why: SkipWhy::BroughtFromFile });
    // the three fields are tolerances: a block's mesh is the same six planes at every value typed
    contract.skips.push(Skip { point: ContractPoint::Preview, why: SkipWhy::TolerancesOnly });
    // the shift of the plane is shown for a side of a plane alone, which takes a click on the plane beside the ordinary
    // one: typed there by the probe of a side of a mesh (`part_mesh_side`)
    contract.skips.push(Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault });
    // the view of the mesh brought in is framed close about it, the usual empty point above the fixtures lies outside
    // it: the empty click goes on the ground beside the block's right front corner, on the side of the eye, its line
    // of sight going on under the ground
    contract.wrong = vec![WrongAim { aim: Aim::Space(BESIDE_ON_THE_GROUND), refused: RefusalKind::Missed }];
    contract.reopened =
        vec![FieldCase { field: recipe.tolerance.clone(), typical: TOLERANCE_REOPENED, outcome: exact.clone() }];
    contract.budget.apply = kit::LONG_APPLY;
    contract.typical = vec![
        FieldCase { field: recipe.tolerance.clone(), typical: TOLERANCE, outcome: exact.clone() },
        FieldCase { field: recipe.sharp.clone(), typical: SHARP, outcome: exact.clone() },
        FieldCase { field: recipe.simplify.clone(), typical: SIMPLIFY, outcome: exact.clone() },
    ];
    // cut by the plane its bottom lies on, a block has no two sides; the shift of the plane is typed there
    contract.fixtures = vec![FixtureCase {
        fixture: contract.fixture.clone(),
        picks: vec![Aim::Face(BLOCK.top()), Aim::Row(builtin(key!("plane-xy")))],
        mode: Some(ModeIs { group: recipe.part.group.clone(), choice: recipe.part.by_plane.clone() }),
        outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("mesh-split-plane-misses")))),
        setup: FixtureSetup { sweeps: vec![recipe.cut.field().clone()], ..FixtureSetup::default() },
    }];
    contract.modes = vec![
        ModeCase {
            mode: ModeIs { group: recipe.way.clone(), choice: recipe.exact.clone() },
            outcome: ModeOutcome::Builds(exact),
        },
        ModeCase {
            mode: ModeIs { group: recipe.way.clone(), choice: recipe.as_is.clone() },
            outcome: ModeOutcome::Builds(as_is),
        },
        ModeCase {
            mode: ModeIs { group: recipe.part.group.clone(), choice: recipe.part.whole.clone() },
            outcome: ModeOutcome::Builds(kit::plain(BLOCK)),
        },
        // the ordinary click gives the mesh alone: Enter says the plane is wanted
        ModeCase {
            mode: ModeIs { group: recipe.part.group.clone(), choice: recipe.part.by_plane.clone() },
            outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("hint-cut-plane")))),
        },
    ];
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}
