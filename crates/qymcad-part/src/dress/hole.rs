//! The hole: one hole on a face, shifted from its centre to where the face was clicked, or one at each lone point of a
//! sketch; plain, or with a counterbore or a countersink at its mouth.

use std::f64::consts::PI;

use qymcad_doc::{
    AnyId, FeatureCode, FeatureField, FeatureKind, HoleFeature, HolePlace, HoleShape, HoleShift, ItemRef, Pull,
    TopoKind, TopoRef, ValueInput,
};
use qymcad_math::Point2;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_select::Picked;
use qymcad_tool::{
    Aim, BoxLayout, BoxRow, BoxSection, ChoiceKey, Condition, ContractPoint, Derived, Drives, FieldCase, FieldEntry,
    FieldKey, FieldOrigin, FixtureCase, HandleKey, HandleKind, HandlePlace, HandleSpec, HitAnswer, IconId, Lit,
    ModeCase, ModeIs, ModeKey, ModeOutcome, NameEntry, Need, Opens, Outcome, Pick, RefusalCase, RefusalKind, RowKind,
    Shown, Skip, SkipWhy, SlotFill, SlotKey, SlotValue, SwitchKey, Takes, ToolRead, ToolSpec, ToolState, Wanted,
    WorkbenchId, usual,
};

use super::HOLE;
use super::kit::{
    self, BLOCK, Basis, BlockSize, Dressed, Dressing, FieldDraft, Recipe, Size, SlotDraft, SpecBase, WIDER,
};
use crate::common::{PartFault, bare, builtin, tool_id};

/// The key of the hole's diameter: what a contract laying a hole downstream types into.
pub(super) const DIAMETER_FIELD: &str = "diameter";
/// The key of the hole's depth.
pub(super) const DEPTH_FIELD: &str = "depth";
/// The diameter of a fresh take, mm.
pub(super) const DIAMETER: f64 = 6.0;
/// The depth of a fresh take: right through the block 10 thick.
pub(super) const DEPTH: f64 = 15.0;
/// A depth that stops inside the block 10 thick: past it every depth bores the same hole right through.
const BLIND: f64 = 5.0;
/// The recess of a fresh take: twice the hole across, 4 deep.
const RECESS_DIAMETER: f64 = 12.0;
/// The depth of the recess of a fresh take.
const RECESS_DEPTH: f64 = 4.0;
/// A hole wider than the block 30 deep: the kernel cannot drill it.
const TOO_WIDE: f64 = 60.0;
/// How near the place a hole already stands a second click on its face lets the hole go, mm: a click elsewhere on the
/// face moves the hole there.
const LET_GO_WITHIN: f64 = 0.5;
/// The step a shift taken from a click is written to, mm: the click lands anywhere on the face, the field says a
/// number a person reads.
const SHIFT_STEP: f64 = 1e-3;
/// The diameter the contracts type into a hole reopened.
const REOPENED_DIAMETER: f64 = 8.0;
/// The shift the contracts type along the face: the hole moved 5 off the centre of the top, still wholly in it.
const TYPED_SHIFT: f64 = 5.0;

/// The hole.
struct Hole {
    spec: ToolSpec,
    face: SlotKey,
    sketch: SlotKey,
    body: SlotKey,
    place: ModeKey,
    by_face: ChoiceKey,
    by_sketch: ChoiceKey,
    shape: ModeKey,
    simple: ChoiceKey,
    counterbore: ChoiceKey,
    countersink: ChoiceKey,
    flip: SwitchKey,
    diameter: FieldKey,
    depth: FieldKey,
    recess_diameter: FieldKey,
    recess_depth: FieldKey,
    shift_u: FieldKey,
    shift_v: FieldKey,
    arrows: HoleArrows,
}

/// The arrows of a hole on a face: two that move it along the axes its shift is measured by, one that drags its depth
/// into the material.
struct HoleArrows {
    along_u: HandleKey,
    along_v: HandleKey,
    depth: HandleKey,
}

/// What the field table of the hole needs to declare one number.
struct HoleNumber<'a> {
    key: &'a FieldKey,
    caption: qymcad_phrase::Key,
    field: FeatureField,
    default: f64,
    shown: Shown,
}

impl Hole {
    fn new(bench: &WorkbenchId) -> Result<Hole, PartFault> {
        let face = SlotKey::new("face")?;
        let mut hole = Hole {
            spec: kit::spec(SpecBase {
                id: tool_id(bench, HOLE)?,
                name: key!("cmd-hole"),
                icon: IconId::PartHole,
                help: "part/08-hole",
                node: FeatureCode::Hole,
                by: face.clone(),
            })?,
            face,
            sketch: SlotKey::new("sketch")?,
            body: SlotKey::new("body")?,
            place: ModeKey::new("place")?,
            by_face: ChoiceKey::new("by-face")?,
            by_sketch: ChoiceKey::new("by-sketch")?,
            shape: ModeKey::new("shape")?,
            simple: ChoiceKey::new("simple")?,
            counterbore: ChoiceKey::new("counterbore")?,
            countersink: ChoiceKey::new("countersink")?,
            flip: SwitchKey::new("flip")?,
            diameter: FieldKey::new(DIAMETER_FIELD)?,
            depth: FieldKey::new(DEPTH_FIELD)?,
            recess_diameter: FieldKey::new("recess-diameter")?,
            recess_depth: FieldKey::new("recess-depth")?,
            shift_u: FieldKey::new("shift-u")?,
            shift_v: FieldKey::new("shift-v")?,
            arrows: HoleArrows {
                along_u: HandleKey::new("shift-u-arrow")?,
                along_v: HandleKey::new("shift-v-arrow")?,
                depth: HandleKey::new("depth-arrow")?,
            },
        };
        hole.declare_bar();
        hole.declare_fields();
        let arrow = |handle: &HandleKey, field: &FieldKey| {
            HandleSpec::of_command(handle, HandleKind::Arrow, Drives::Field(field.clone()))
        };
        hole.spec.handles = vec![
            arrow(&hole.arrows.along_u, &hole.shift_u),
            arrow(&hole.arrows.along_v, &hole.shift_v),
            arrow(&hole.arrows.depth, &hole.depth),
        ];
        Ok(hole)
    }

    /// The modes, the switch and the slots: a face, or a sketch of drill marks and the body drilled.
    fn declare_bar(&mut self) {
        self.spec.modes = vec![
            kit::captioned(
                key!("cmd-placement"),
                kit::modes(
                    &self.place,
                    &self.by_face,
                    vec![
                        kit::choice(&self.by_face, builtin(key!("cmd-by-face"))),
                        kit::choice(&self.by_sketch, builtin(key!("cmd-by-sketch"))),
                    ],
                ),
            ),
            kit::captioned(
                key!("cmd-kind"),
                kit::modes(
                    &self.shape,
                    &self.simple,
                    vec![
                        kit::choice(&self.simple, builtin(key!("cmd-simple"))),
                        kit::choice(&self.counterbore, builtin(key!("cmd-counterbore"))),
                        kit::choice(&self.countersink, builtin(key!("cmd-countersink"))),
                    ],
                ),
            ),
        ];
        let on_face = kit::when_mode(&self.place, &self.by_face);
        let on_sketch = kit::when_mode(&self.place, &self.by_sketch);
        let mut flipping = kit::switch(&self.flip, key!("cmd-flip"));
        flipping.shown = on_sketch.clone();
        self.spec.switches = vec![flipping];
        let mut sketch_slot = kit::slot(SlotDraft {
            key: self.sketch.clone(),
            ask: key!("msg-pick-sketch-points"),
            readout: key!("opt-selected-n"),
            kinds: Vec::new(),
            takes: Takes::One,
            need: Need::Required,
            shown: on_sketch.clone(),
        });
        sketch_slot.rows = vec![RowKind::Sketch];
        sketch_slot.wants = Wants { kinds: Vec::new(), scope: PickScope::InContext };
        self.spec.slots = vec![
            kit::slot(SlotDraft {
                key: self.face.clone(),
                ask: key!("cmd-hole-face-hint"),
                readout: key!("cmd-taken-faces"),
                kinds: vec![WantKind::Face],
                takes: Takes::One,
                need: Need::Required,
                shown: on_face,
            }),
            sketch_slot,
            kit::slot(SlotDraft {
                key: self.body.clone(),
                ask: key!("msg-pick-body-drill"),
                readout: key!("opt-selected-n"),
                kinds: vec![WantKind::Body],
                takes: Takes::One,
                need: Need::Required,
                shown: on_sketch,
            }),
        ];
    }

    /// The fields: the hole, its recess when it has one, its shift on the face when it stands on one.
    fn declare_fields(&mut self) {
        let on_face = kit::when_mode(&self.place, &self.by_face);
        let recessed = Shown::When(Condition::Not(Box::new(Condition::Mode(ModeIs {
            group: self.shape.clone(),
            choice: self.simple.clone(),
        }))));
        let rows = [
            HoleNumber {
                key: &self.diameter,
                caption: key!("f-diameter"),
                field: FeatureField::Diameter,
                default: DIAMETER,
                shown: Shown::Always,
            },
            HoleNumber {
                key: &self.depth,
                caption: key!("f-depth"),
                field: FeatureField::HoleDepth,
                default: DEPTH,
                shown: Shown::Always,
            },
            HoleNumber {
                key: &self.recess_diameter,
                caption: key!("f-recess-d"),
                field: FeatureField::SecondDiameter,
                default: RECESS_DIAMETER,
                shown: recessed.clone(),
            },
            HoleNumber {
                key: &self.recess_depth,
                caption: key!("f-recess-depth"),
                field: FeatureField::SecondDepth,
                default: RECESS_DEPTH,
                shown: recessed,
            },
            HoleNumber {
                key: &self.shift_u,
                caption: key!("f-hole-u"),
                field: FeatureField::ShiftU,
                default: 0.0,
                shown: on_face.clone(),
            },
            HoleNumber {
                key: &self.shift_v,
                caption: key!("f-hole-v"),
                field: FeatureField::ShiftV,
                default: 0.0,
                shown: on_face,
            },
        ];
        let fields = rows
            .into_iter()
            .map(|n| {
                kit::field(FieldDraft {
                    key: n.key.clone(),
                    caption: n.caption,
                    kind: FeatureCode::Hole,
                    field: n.field,
                    default: n.default,
                    at: self.face.clone(),
                    shown: n.shown,
                })
            })
            .collect();
        self.spec.fields = fields;
        // the hole and its shift from the centre of the face, a row each (on one line the box grew over the centre of
        // the face the hole is picked on), then its recess - a counterbore or a countersink - under its own title
        self.spec.layout = BoxLayout {
            sections: vec![
                BoxSection::plain(
                    [&self.diameter, &self.depth, &self.shift_u, &self.shift_v].into_iter().map(BoxRow::of).collect(),
                ),
                BoxSection::titled(
                    builtin(key!("box-recess")),
                    Opens::Open,
                    vec![BoxRow::of(&self.recess_diameter), BoxRow::of(&self.recess_depth)],
                ),
            ],
            foot: Vec::new(),
        };
    }
}

impl Recipe for Hole {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let recess = || -> Result<HoleShape, Wanted> {
            let diameter = kit::value(inputs, &self.recess_diameter)?;
            let depth = kit::value(inputs, &self.recess_depth)?;
            Ok(if kit::chosen(inputs, &self.shape, &self.countersink) {
                HoleShape::Countersink { diameter, depth }
            } else {
                HoleShape::Counterbore { diameter, depth }
            })
        };
        let shape = if kit::chosen(inputs, &self.shape, &self.simple) { HoleShape::Simple } else { recess()? };
        let diameter = kit::value(inputs, &self.diameter)?;
        let depth = kit::value(inputs, &self.depth)?;
        if kit::chosen(inputs, &self.place, &self.by_sketch) {
            let sketch = inputs
                .items(&self.sketch)
                .iter()
                .find_map(SlotValue::sketch)
                .ok_or_else(|| Wanted::Slot(self.sketch.clone()))?;
            let pull = match inputs.lit(&self.flip) {
                Lit::On => Pull::AgainstNormal,
                Lit::Off => Pull::AlongNormal,
            };
            return Ok(FeatureKind::Hole(HoleFeature {
                source: kit::body_in(inputs, &self.body)?,
                place: HolePlace::SketchPoints { sketch, pull },
                diameter,
                depth,
                shape,
            }));
        }
        let face = kit::on_body(inputs, &self.face, TopoKind::Face, read)?;
        let first = face.picks.first().copied().ok_or_else(|| Wanted::Slot(self.face.clone()))?;
        let shift = HoleShift { u: kit::value(inputs, &self.shift_u)?, v: kit::value(inputs, &self.shift_v)? };
        Ok(FeatureKind::Hole(HoleFeature {
            source: face.source,
            place: HolePlace::Face { face: TopoRef::one(first), shift },
            diameter,
            depth,
            shape,
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Hole(hole) = kind else { return };
        match &hole.place {
            HolePlace::Face { face, shift: _ } => {
                crate::common::put_ref(state, &self.face, hole.source, face, TopoKind::Face);
                kit::set_mode(state, &self.place, &self.by_face);
            }
            HolePlace::SketchPoints { sketch, pull } => {
                let row = Picked::whole(ItemRef::Record(AnyId::Sketch(*sketch)));
                crate::common::put(state, &self.sketch, SlotValue::Item(row));
                crate::common::put_body(state, &self.body, hole.source);
                kit::set_mode(state, &self.place, &self.by_sketch);
                let flipped = match pull {
                    Pull::AlongNormal => Lit::Off,
                    Pull::AgainstNormal => Lit::On,
                };
                kit::set_switch(state, &self.flip, flipped);
            }
        }
        let shape = match hole.shape {
            HoleShape::Simple => &self.simple,
            HoleShape::Counterbore { .. } => &self.counterbore,
            HoleShape::Countersink { .. } => &self.countersink,
        };
        kit::set_mode(state, &self.shape, shape);
    }

    /// The sketch taken by a hole at a sketch's points named on the bar with the count of the points it drills at, as
    /// the released bar said "Sketch: name - points: N" (`cmd-sketch-points`).
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let taken = state.values(&self.sketch).iter().find_map(SlotValue::sketch);
        // a sketch gone from the document (a hole reopened after its sketch was deleted) is said unset, as released
        let words = taken.and_then(|sketch| {
            let word = match read.doc.sketch(sketch) {
                Some(held) => {
                    let name = qymcad_doc::display_name_arg(&read.doc, AnyId::Sketch(sketch));
                    let points = Arg::count(held.lone_points().count());
                    Phrase::new(key!("cmd-sketch-points")).with("name", name).with("n", points)
                }
                None => Phrase::new(key!("cmd-sketch-unset")),
            };
            usual::slot_said(state, &self.sketch, word)
        });
        Derived { words: words.into_iter().collect(), handles: self.arrows_at(state, read), ..Derived::default() }
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        match self.placed(state, pick, read) {
            Some(answer) => answer,
            None => kit::fill_on_one_body(&self.spec, state, pick),
        }
    }
}

impl Hole {
    /// A click on a flat face while the hole stands on a face: the face is taken and the shift fields are set to the
    /// place clicked, measured from the face's centre along the axes the hole is laid out by; a second click within
    /// [`LET_GO_WITHIN`] of where the hole stands on that face lets it go. `None` for any other click, which goes
    /// where its kind goes.
    fn placed(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> Option<HitAnswer> {
        if !self.on_face(state) {
            return None;
        }
        let click = kit::face_click(pick)?;
        let place = read.facts.face_place(click.face.body()?, &bare(click.face.name()))?;
        let local = place.frame.project(click.at);
        let shift = Point2 { x: snapped(local.x), y: snapped(local.y) };
        let held = state.values(&self.face).iter().any(|value| match value {
            SlotValue::Item(picked) => picked.sub == Some(click.face),
            SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => false,
        });
        let here = if let Some(u) = usual::field_number(state, &self.shift_u, read)
            && let Some(v) = usual::field_number(state, &self.shift_v, read)
        {
            shift.distance(Point2 { x: u, y: v }) < LET_GO_WITHIN
        } else {
            false
        };
        if held && here {
            return Some(kit::let_go(state, &self.face));
        }
        let mut next = state.clone();
        let value = SlotValue::Item(Picked { item: click.item, sub: Some(click.face) });
        next.slots.insert(self.face.clone(), SlotFill::of(vec![value]));
        let mut write = |field: &FieldKey, number: f64| {
            let name = state.entry(field).map_or(NameEntry::None, |entry| entry.name.clone());
            let entry = FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Typed).named(name);
            next.fields.insert(field.clone(), entry);
        };
        write(&self.shift_u, shift.x);
        write(&self.shift_v, shift.y);
        Some(HitAnswer::Replace(Box::new(next)))
    }

    /// Where the arrows stand: at the point of the face the hole is drilled at, the two of its shift along the axes the
    /// shift is measured by, the one of its depth into the material at the depth the field reads (out of the face when
    /// the hole is turned). None before a face is held, or while the hole stands at the points of a sketch.
    fn arrows_at(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<HandlePlace> {
        if !self.on_face(state) {
            return Vec::new();
        }
        let Some(element) = state.values(&self.face).iter().find_map(crate::common::element_of) else {
            return Vec::new();
        };
        let Some(place) = read.facts.face_place(element.body, &bare(element.sub.name())) else {
            return Vec::new();
        };
        let number = |field: &FieldKey| usual::field_number(state, field, read).unwrap_or(0.0);
        let at = place.frame.lift(Point2 { x: number(&self.shift_u), y: number(&self.shift_v) });
        let into = match state.lit(&self.flip) {
            Lit::Off => place.normal.reversed(),
            Lit::On => place.normal,
        };
        vec![
            HandlePlace {
                item: qymcad_tool::HandleItem::Whole,
                rate: qymcad_tool::HandleRate::AsDragged,
                handle: self.arrows.along_u.clone(),
                at,
                dir: place.frame.x,
            },
            HandlePlace {
                item: qymcad_tool::HandleItem::Whole,
                rate: qymcad_tool::HandleRate::AsDragged,
                handle: self.arrows.along_v.clone(),
                at,
                dir: place.frame.y,
            },
            HandlePlace {
                item: qymcad_tool::HandleItem::Whole,
                rate: qymcad_tool::HandleRate::AsDragged,
                handle: self.arrows.depth.clone(),
                at: at + into.get() * number(&self.depth),
                dir: into,
            },
        ]
    }

    /// Whether the hole stands on a face rather than at the points of a sketch.
    fn on_face(&self, state: &ToolState) -> bool {
        state.choice(&self.place).is_none_or(|choice| *choice == self.by_face)
    }
}

/// A shift as the field writes it: to [`SHIFT_STEP`].
fn snapped(shift: f64) -> f64 {
    (shift / SHIFT_STEP).round() * SHIFT_STEP
}

/// The block with a hole of `diameter` bored square into its top, right through: the wall alone, one cylindrical face
/// closed by a seam, so three edges more (the circle at each end and the seam).
fn through(size: BlockSize, diameter: f64) -> Outcome {
    bored(size, Bore { diameter, deep: size.height, faces: 7 })
}

/// The block with the hole `bore` taken into it.
fn bored(size: BlockSize, bore: Bore) -> Outcome {
    let taken = PI * bore.diameter * bore.diameter / 4.0 * bore.deep;
    kit::in_block(Size { volume: size.width * size.depth * size.height - taken, faces: bore.faces, edges: 15 }, size)
}

/// The block with a hole of `diameter` bored [`BLIND`] deep into its top: the wall and the flat bottom.
fn blind(size: BlockSize, diameter: f64) -> Outcome {
    bored(size, Bore { diameter, deep: BLIND, faces: 8 })
}

/// A hole as a contract counts it.
#[derive(Clone, Copy, Debug)]
struct Bore {
    /// Its diameter.
    diameter: f64,
    /// How deep it goes.
    deep: f64,
    /// The faces of the body with it.
    faces: u32,
}

/// The shape of the recess at a hole's mouth, as a contract counts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recess {
    /// A flat shoulder: a counterbore.
    Shoulder,
    /// A cone: a countersink.
    Cone,
}

/// The hole of 6 right through with a recess 12 across and 4 deep at its mouth: a flat shoulder for a counterbore,
/// a cone for a countersink; each takes what the hole has not taken there already.
fn recessed(recess: Recess) -> Outcome {
    let block = BLOCK.volume();
    let hole = PI * 9.0 * BLOCK.height;
    let counted = match recess {
        Recess::Cone => {
            let frustum = PI * RECESS_DEPTH / 3.0 * (36.0 + 18.0 + 9.0) - PI * 9.0 * RECESS_DEPTH;
            Size { volume: block - hole - frustum, faces: 8, edges: 17 }
        }
        Recess::Shoulder => Size { volume: block - hole - PI * (36.0 - 9.0) * RECESS_DEPTH, faces: 9, edges: 18 },
    };
    kit::in_block(counted, BLOCK)
}

/// The hole and its contract: a hole of 6 bored square into the top of the block where it is clicked, its middle,
/// right through it.
pub(super) fn hole(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Hole::new(bench)?;
    let wide = BlockSize { width: WIDER, ..BLOCK };
    let plain = through(BLOCK, DIAMETER);
    let changed = through(BLOCK, REOPENED_DIAMETER);
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Face(BLOCK.top())],
        result: plain.clone(),
        wider: through(wide, DIAMETER),
        followed: kit::followed(&changed),
        node: FeatureCode::Hole,
        undo: key!("f-operation"),
    })?;
    // A hole moved along the face by the shift stays wholly in it: the same body, the same box.
    let case = |field: &FieldKey, typical: f64| FieldCase { field: field.clone(), typical, outcome: plain.clone() };
    // The recess is hidden on a plain hole: its numbers, 12 across and 4 deep as a fresh take gives them, are checked
    // by the counterbore and the countersink cases, which show them.
    contract.typical = vec![
        case(&recipe.diameter, DIAMETER),
        FieldCase { field: recipe.depth.clone(), typical: BLIND, outcome: blind(BLOCK, DIAMETER) },
        case(&recipe.shift_u, TYPED_SHIFT),
        case(&recipe.shift_v, TYPED_SHIFT),
    ];
    contract.skips.push(Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault });
    contract.reopened =
        vec![FieldCase { field: recipe.diameter.clone(), typical: REOPENED_DIAMETER, outcome: changed }];
    let mode = |group: &ModeKey, choice: &ChoiceKey, outcome: ModeOutcome| ModeCase {
        mode: ModeIs { group: group.clone(), choice: choice.clone() },
        outcome,
    };
    // By a sketch the ordinary click on the top is taken as the body to drill, and the sketch of drill marks is still
    // wanted: Enter says what the sketch slot asks.
    let wants_sketch = RefusalKind::Said(builtin(key!("msg-pick-sketch-points")));
    contract.modes = vec![
        mode(&recipe.place, &recipe.by_face, ModeOutcome::Builds(plain.clone())),
        mode(&recipe.place, &recipe.by_sketch, ModeOutcome::Refuses(wants_sketch)),
        mode(&recipe.shape, &recipe.simple, ModeOutcome::Builds(plain.clone())),
        mode(&recipe.shape, &recipe.counterbore, ModeOutcome::Builds(recessed(Recess::Shoulder))),
        mode(&recipe.shape, &recipe.countersink, ModeOutcome::Builds(recessed(Recess::Cone))),
    ];
    // The flip turns the drill of a sketch's points and is shown only for them: a hole on a face, drilled into the
    // face, offers no flip, so no case of it stands on the face.
    contract.kernel_refusal =
        Some(RefusalCase { field: recipe.diameter.clone(), value: TOO_WIDE, refused: RefusalKind::Kernel });
    // On the cylinder the hole is clicked at the middle of its top and goes right down its axis.
    let bored = kit::cylinder::volume() - PI * DIAMETER * DIAMETER / 4.0 * kit::cylinder::HEIGHT;
    contract.fixtures = vec![FixtureCase {
        fixture: kit::cylinder_fixture()?,
        picks: vec![Aim::Face(kit::cylinder::TOP)],
        outcome: ModeOutcome::Builds(kit::cylinder::at_height(bored)),
        mode: None,
        setup: qymcad_tool::FixtureSetup::default(),
    }];
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}
