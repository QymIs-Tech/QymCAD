//! The tools that move or take the faces of a body as walls: shell, thicken, push a face, remove faces, draft.

use std::f64::consts::PI;

use qymcad_doc::{
    BodyRef, DraftFeature, FeatureCode, FeatureField, FeatureKind, Pull, PushFaceFeature, RemoveFaceFeature,
    ShellFeature, ShellSide, ThickenFeature, ThickenJoin, TopoKind, TopoRef,
};
use qymcad_kernel_port::BodyKind;
use qymcad_math::Point3;
use qymcad_ops::BodyMade;
use qymcad_phrase::key;
use qymcad_pick::WantKind;
use qymcad_tool::{
    Aim, ChoiceKey, Derived, FieldCase, FieldKey, FixtureCase, HitAnswer, IconId, IconRef, ItemGlyph, Lit, Memo,
    ModeCase, ModeIs, ModeKey, ModeOutcome, Need, Outcome, Pick, PressAnswer, PressKey, PressSpec, RefusalCase,
    RefusalKind, Shown, SlotFill, SlotKey, SwitchCase, SwitchIs, SwitchKey, SwitchSpec, Takes, ToolRead, ToolSpec,
    ToolState, Wanted, WorkbenchId, usual,
};

use super::arrow::FaceArrow;
use super::kit::{
    self, BLOCK, Basis, BlockSize, Corners, Dressed, Dressing, FieldDraft, MANY, Recipe, Size, SlotDraft, SpecBase,
    WIDER, cylinder,
};
use super::{DRAFT, PUSH_FACE, REMOVE_FACE, SHELL, THICKEN};
use crate::common::{PartFault, tool_id};
use qymcad_tool::kit::builtin;

/// The wall a shell or a plate opens with.
const WALL: f64 = 2.0;
/// A wall the block 10 high cannot be hollowed to: more than its height.
const WALL_TOO_THICK: f64 = 10.5;
/// How far a face is pushed on a fresh take.
const PUSH: f64 = 5.0;
/// A push into the block by its whole height: no body would be left.
const PUSH_THROUGH: f64 = -10.0;
/// The draft angle of a fresh take, deg.
const DRAFT_ANGLE: f64 = 3.0;
/// The wall the contracts type into a shell reopened.
const WALL_REOPENED: f64 = 3.0;
/// The plate the contracts type into a thickening reopened.
const PLATE_REOPENED: f64 = 3.0;
/// The push the contracts type into a pushed face reopened.
const PUSH_REOPENED: f64 = 8.0;
/// The angle the contracts type into a draft reopened, deg.
const DRAFT_REOPENED: f64 = 5.0;

/// The top face of the block, where the contracts click.
const TOP: Point3 = BLOCK.top();
/// The front face of the block.
const FRONT: Point3 = BLOCK.front();

/// The block made wider by the change upstream.
const WIDE: BlockSize = BlockSize { width: WIDER, depth: BLOCK.depth, height: BLOCK.height };

/// A slot of faces of one body.
fn faces(key: &SlotKey, ask: qymcad_phrase::Key, takes: Takes) -> qymcad_tool::SlotSpec {
    kit::slot(SlotDraft {
        key: key.clone(),
        ask,
        readout: key!("cmd-taken-faces"),
        kinds: vec![WantKind::Face],
        takes,
        need: Need::Required,
        shown: Shown::Always,
    })
}

/// The shell: faces opened, a wall into the body, out of it or about its surface.
struct Shell {
    spec: ToolSpec,
    open: SlotKey,
    side: ModeKey,
    inward: ChoiceKey,
    outward: ChoiceKey,
    centred: ChoiceKey,
    thickness: FieldKey,
    arrow: FaceArrow,
    /// The switch "Tangent chain": the faces running on tangentially from a face picked are opened with it.
    chain: SwitchKey,
}

impl Shell {
    fn new(bench: &WorkbenchId) -> Result<Shell, PartFault> {
        let open = SlotKey::new("open")?;
        let side = ModeKey::new("side")?;
        let inward = ChoiceKey::new("inward")?;
        let outward = ChoiceKey::new("outward")?;
        let centred = ChoiceKey::new("centred")?;
        let thickness = FieldKey::new("thickness")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, SHELL)?,
            name: key!("cmd-shell"),
            icon: IconId::PartShell,
            help: "part/07-shell",
            node: FeatureCode::Shell,
            by: open.clone(),
        })?;
        spec.modes = vec![kit::captioned(
            key!("cmd-thickness"),
            kit::modes(
                &side,
                &inward,
                vec![
                    kit::choice(&inward, builtin(key!("cmd-inwards"))),
                    kit::choice(&outward, builtin(key!("cmd-outwards"))),
                    kit::choice(&centred, builtin(key!("cmd-centred"))),
                ],
            ),
        )];
        // the faces to open counted in the released words of the shell (`cmd-open-faces-n`)
        let mut opened = faces(&open, key!("hint-faces-thickness"), MANY);
        opened.readout = builtin(key!("cmd-open-faces-n"));
        spec.slots = vec![opened];
        spec.fields = vec![kit::field(FieldDraft {
            key: thickness.clone(),
            caption: key!("f-thickness"),
            kind: FeatureCode::Shell,
            field: FeatureField::Thickness,
            default: WALL,
            at: open.clone(),
            shown: Shown::Always,
        })];
        let arrow = FaceArrow::new(&open, &thickness)?;
        spec.handles = vec![arrow.spec()];
        let chain = SwitchKey::new("tangent-chain")?;
        let mut along = kit::switch(&chain, key!("cmd-tangent-faces"));
        along.hint = Some(builtin(key!("cmd-tangent-faces-hint")));
        spec.switches = vec![along];
        Ok(Shell { spec, open, side, inward, outward, centred, thickness, arrow, chain })
    }
}

impl Recipe for Shell {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let open = kit::on_body(inputs, &self.open, TopoKind::Face, read)?;
        let side = if kit::chosen(inputs, &self.side, &self.outward) {
            ShellSide::Outward
        } else if kit::chosen(inputs, &self.side, &self.centred) {
            ShellSide::Centred
        } else {
            ShellSide::Inward
        };
        Ok(FeatureKind::Shell(ShellFeature {
            reach: super::edges::reach_of(inputs.lit(&self.chain)),
            source: open.source,
            open: TopoRef::picks(open.picks),
            thickness: kit::value(inputs, &self.thickness)?,
            side,
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Shell(shell) = kind else { return };
        crate::common::put_ref(state, &self.open, shell.source, &shell.open, TopoKind::Face);
        let choice = match shell.side {
            ShellSide::Inward => &self.inward,
            ShellSide::Outward => &self.outward,
            ShellSide::Centred => &self.centred,
        };
        kit::set_mode(state, &self.side, choice);
        kit::set_switch(state, &self.chain, super::edges::lit_of(shell.reach));
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        kit::fill_on_one_body(&self.spec, state, pick)
    }

    /// The arrow of the thickness on the first face opened.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        Derived { handles: self.arrow.places(state, read), ..Derived::default() }
    }
}

/// One face and one number of its node: thicken and push face.
struct OneFace {
    spec: ToolSpec,
    face: SlotKey,
    number: FieldKey,
    make: fn(&OneFaceInputs) -> FeatureKind,
    arrow: FaceArrow,
}

/// What a one-face tool builds its node from.
struct OneFaceInputs {
    source: BodyRef,
    face: TopoRef,
    number: qymcad_doc::Value,
    /// What a plate grown on the face is welded onto ([`plate_join`]); read by thicken alone.
    join: ThickenJoin,
}

/// What a one-face tool is, as data.
#[derive(Clone, Copy)]
struct OneFaceDraft {
    code: &'static str,
    name: qymcad_phrase::Key,
    icon: IconId,
    help: &'static str,
    node: FeatureCode,
    ask: qymcad_phrase::Key,
    caption: qymcad_phrase::Key,
    field: FeatureField,
    default: f64,
    make: fn(&OneFaceInputs) -> FeatureKind,
}

impl OneFace {
    fn new(bench: &WorkbenchId, draft: OneFaceDraft) -> Result<OneFace, PartFault> {
        let face = SlotKey::new("face")?;
        let number = FieldKey::new("value")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, draft.code)?,
            name: draft.name,
            icon: draft.icon,
            help: draft.help,
            node: draft.node,
            by: face.clone(),
        })?;
        spec.slots = vec![faces(&face, draft.ask, Takes::One)];
        spec.fields = vec![kit::field(FieldDraft {
            key: number.clone(),
            caption: draft.caption,
            kind: draft.node,
            field: draft.field,
            default: draft.default,
            at: face.clone(),
            shown: Shown::Always,
        })];
        let arrow = FaceArrow::new(&face, &number)?;
        spec.handles = vec![arrow.spec()];
        Ok(OneFace { spec, face, number, make: draft.make, arrow })
    }
}

impl Recipe for OneFace {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let face = kit::on_body(inputs, &self.face, TopoKind::Face, read)?;
        let first = face.picks.first().copied().ok_or_else(|| Wanted::Slot(self.face.clone()))?;
        let number = kit::value(inputs, &self.number)?;
        let join = plate_join(read, face.source);
        Ok((self.make)(&OneFaceInputs { source: face.source, face: TopoRef::one(first), number, join }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        if let FeatureKind::Thicken(thicken) = kind {
            crate::common::put_ref(state, &self.face, thicken.source, &thicken.face, TopoKind::Face);
        } else if let FeatureKind::PushFace(push) = kind {
            crate::common::put_ref(state, &self.face, push.source, &push.face, TopoKind::Face);
        }
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        kit::fill_on_one_body(&self.spec, state, pick)
    }

    /// The arrow of the number on the face held.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        Derived { handles: self.arrow.places(state, read), ..Derived::default() }
    }
}

/// A plate grown on the face, out of it for a positive thickness and into it for a negative one, welded as
/// [`plate_join`] says.
fn thicken_node(inputs: &OneFaceInputs) -> FeatureKind {
    FeatureKind::Thicken(ThickenFeature {
        source: inputs.source,
        face: inputs.face.clone(),
        thickness: inputs.number.clone(),
        join: inputs.join,
    })
}

/// What a plate grown on a face of `source` is welded onto, so the plate joins the body it grows from: a face of a
/// solid grows into that solid; a face of a sheet grows into the solid body of the part worked in (a sheet copied off a
/// part returns into it), and stands alone when the part has no solid but the sheet. A body not built yet is taken as a
/// solid, the body a face is most often picked on.
fn plate_join(read: &ToolRead<'_>, source: BodyRef) -> ThickenJoin {
    let made = |body: BodyRef| read.facts.body_facts(body).map(|facts| facts.made);
    if made(source) != Some(BodyMade::Exact(BodyKind::Sheet)) {
        return ThickenJoin::Into(source);
    }
    match read.facts.part_body(crate::common::part_worked(read)) {
        Some(body) if body != source && made(body) == Some(BodyMade::Exact(BodyKind::Solid)) => ThickenJoin::Into(body),
        Some(_) | None => ThickenJoin::Alone,
    }
}

/// A face moved along its normal.
fn push_node(inputs: &OneFaceInputs) -> FeatureKind {
    FeatureKind::PushFace(PushFaceFeature {
        source: inputs.source,
        face: inputs.face.clone(),
        distance: inputs.number.clone(),
    })
}

/// Remove face: the faces of a feature taken away, their neighbours closed over them.
struct RemoveFace {
    spec: ToolSpec,
    faces: SlotKey,
}

impl RemoveFace {
    fn new(bench: &WorkbenchId) -> Result<RemoveFace, PartFault> {
        let slot = SlotKey::new("faces")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, REMOVE_FACE)?,
            name: key!("feat-name-remove-face"),
            icon: IconId::PartRemoveFace,
            help: "part/12-remove-face",
            node: FeatureCode::RemoveFace,
            by: slot.clone(),
        })?;
        spec.slots = vec![faces(&slot, key!("hint-feature-faces"), MANY)];
        Ok(RemoveFace { spec, faces: slot })
    }
}

impl Recipe for RemoveFace {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let faces = kit::on_body(inputs, &self.faces, TopoKind::Face, read)?;
        Ok(FeatureKind::RemoveFace(RemoveFaceFeature { source: faces.source, faces: TopoRef::picks(faces.picks) }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::RemoveFace(remove) = kind else { return };
        crate::common::put_ref(state, &self.faces, remove.source, &remove.faces, TopoKind::Face);
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        kit::fill_on_one_body(&self.spec, state, pick)
    }
}

/// The draft: faces tilted about their line with a neutral face. The button "Neutral face" sends the next click to
/// the neutral face; once it is taken clicks pick faces to tilt again.
struct Draft {
    spec: ToolSpec,
    faces: SlotKey,
    neutral: SlotKey,
    to_neutral: PressKey,
    flip: SwitchKey,
    angle: FieldKey,
}

/// The tool's own record while the next click goes to the neutral face.
const NEUTRAL_NEXT: u8 = 1;

impl Draft {
    fn new(bench: &WorkbenchId) -> Result<Draft, PartFault> {
        let tilted = SlotKey::new("faces")?;
        let neutral = SlotKey::new("neutral")?;
        let to_neutral = PressKey::new("neutral")?;
        let flip = SwitchKey::new("flip")?;
        let angle = FieldKey::new("angle")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, DRAFT)?,
            name: key!("cmd-draft"),
            icon: IconId::PartDraft,
            help: "part/09-draft",
            node: FeatureCode::Draft,
            by: tilted.clone(),
        })?;
        // the released words under the pointer
        spec.switches = vec![SwitchSpec {
            hint: Some(builtin(key!("cmd-flip-draft-hint"))),
            ..kit::switch(&flip, key!("cmd-flip"))
        }];
        // the released pick of the neutral face: a cube before its words, what it does under the pointer
        spec.presses = vec![PressSpec {
            face: qymcad_tool::PressFace::IconWords(IconRef::Glyph(ItemGlyph::Cube)),
            hint: Some(builtin(key!("cmd-draft-neutral-hint"))),
            ..kit::press(&to_neutral, key!("cmd-neutral-face"))
        }];
        // Both slots stand shown, so the plate asks for the neutral face once the faces to tilt are held; a click
        // goes to the faces to tilt, which always have room, unless the button sent it to the neutral face.
        let mut neutral_slot = faces(&neutral, key!("msg-pick-neutral"), Takes::One);
        neutral_slot.before = qymcad_tool::TakesBefore::Never;
        // held, it reads as the released bar named it, "Neutral face", with no count of one face
        neutral_slot.readout = builtin(key!("cmd-neutral-face"));
        // the faces to tilt counted in the released words of the draft (`cmd-draft-faces-n`)
        let mut tilting = faces(&tilted, key!("hint-draft-faces"), MANY);
        tilting.readout = builtin(key!("cmd-draft-faces-n"));
        spec.slots = vec![tilting, neutral_slot];
        spec.fields = vec![kit::field(FieldDraft {
            key: angle.clone(),
            caption: key!("f-angle"),
            kind: FeatureCode::Draft,
            field: FeatureField::Angle,
            default: DRAFT_ANGLE,
            at: tilted.clone(),
            shown: Shown::Always,
        })];
        Ok(Draft { spec, faces: tilted, neutral, to_neutral, flip, angle })
    }
}

impl Recipe for Draft {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let faces = kit::on_body(inputs, &self.faces, TopoKind::Face, read)?;
        let neutral = kit::picks_of(inputs.items(&self.neutral), TopoKind::Face, faces.source, read)
            .first()
            .copied()
            .ok_or_else(|| Wanted::Slot(self.neutral.clone()))?;
        let pull = match inputs.lit(&self.flip) {
            Lit::On => Pull::AgainstNormal,
            Lit::Off => Pull::AlongNormal,
        };
        Ok(FeatureKind::Draft(DraftFeature {
            source: faces.source,
            faces: TopoRef::picks(faces.picks),
            neutral: TopoRef::one(neutral),
            angle: kit::value(inputs, &self.angle)?,
            pull,
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Draft(draft) = kind else { return };
        crate::common::put_ref(state, &self.faces, draft.source, &draft.faces, TopoKind::Face);
        crate::common::put_ref(state, &self.neutral, draft.source, &draft.neutral, TopoKind::Face);
        let flipped = match draft.pull {
            Pull::AlongNormal => Lit::Off,
            Pull::AgainstNormal => Lit::On,
        };
        kit::set_switch(state, &self.flip, flipped);
    }

    /// While the button sent the next click to the neutral face, a face clicked is that face - the neutral face
    /// clicked again is let go - it leaves the faces to tilt, and the button lets go, as the released draft did
    /// (`click_on_body`: the neutral face cannot also be a drafted one); any other click goes where its kind goes.
    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        let answer = kit::fill_on_one_body(&self.spec, state, pick);
        if state.memo.bytes() != [NEUTRAL_NEXT] {
            return answer;
        }
        let put = match &answer {
            HitAnswer::Fill(put) | HitAnswer::Toggle(put) => put,
            HitAnswer::Replace(_)
            | HitAnswer::Finish(_)
            | HitAnswer::Refuse(_)
            | HitAnswer::HandOver(_)
            | HitAnswer::Pass => return answer,
        };
        let mut next = state.clone();
        let again = state.values(&self.neutral).contains(&put.value);
        let neutral = if again { Vec::new() } else { vec![put.value] };
        next.slots.insert(self.neutral.clone(), SlotFill::of(neutral));
        let tilted: Vec<_> = state.values(&self.faces).iter().copied().filter(|v| *v != put.value).collect();
        next.slots.insert(self.faces.clone(), SlotFill::of(tilted));
        next.memo = Memo::empty();
        HitAnswer::Replace(Box::new(next))
    }

    /// "Neutral face" sends the next click to the neutral face; pressed again it takes that back.
    fn pressed(&self, state: &ToolState, press: &PressKey) -> PressAnswer {
        kit::toggled_on_press(state, press, kit::Toggle { button: &self.to_neutral, armed: NEUTRAL_NEXT })
    }
}

/// The block hollowed to the wall `t`, open at its top: the cavity is a box of the wall inside it.
fn shelled(size: BlockSize, t: f64) -> Outcome {
    let cavity = (size.width - 2.0 * t) * (size.depth - 2.0 * t) * (size.height - t);
    kit::in_block(Size { volume: size.width * size.depth * size.height - cavity, faces: 11, edges: 24 }, size)
}

/// A wall standing outside the block's surface: its thickness and the cavity it leaves inside the block, mm^3.
#[derive(Clone, Copy, Debug)]
struct OffsetWall {
    thickness: f64,
    cavity: f64,
}

/// The block with the wall standing outside its surface, less the cavity inside it: the five faces under the open top
/// move out by the thickness `t` and meet sharp, as the walls of a pro-CAD shell do - a box of
/// (40 + 2t) x (30 + 2t) x (10 + t) on the block 40 x 30 x 10, its 11 faces and 24 edges.
fn offset_wall(wall: OffsetWall) -> Outcome {
    let OffsetWall { thickness: t, cavity } = wall;
    let grown = (BLOCK.width + 2.0 * t) * (BLOCK.depth + 2.0 * t) * (BLOCK.height + t);
    kit::body(
        Size { volume: grown - cavity, faces: 11, edges: 24 },
        Corners {
            low: Point3 { x: -t, y: -t, z: -t },
            high: Point3 { x: BLOCK.width + t, y: BLOCK.depth + t, z: BLOCK.height },
        },
    )
}

/// The block with its top grown or pushed by `rise`: a block still, `rise` taller.
fn raised(size: BlockSize, rise: f64) -> Outcome {
    kit::plain(BlockSize { height: size.height + rise, ..size })
}

/// The block with its front face tilted by `angle` about its top edge, where the neutral top face holds it: the face
/// leans out by 10 tan(angle) at the bottom, the wedge under it is width x 10 x lean / 2. Pulled the other way the
/// face leans in: the wedge is taken off and the box keeps y = 0 at the top edge.
fn drafted(size: BlockSize, angle: f64, pull: Pull) -> Outcome {
    let tilt = size.height * angle.to_radians().tan();
    let lean = match pull {
        Pull::AlongNormal => tilt,
        Pull::AgainstNormal => -tilt,
    };
    let volume = size.width * size.depth * size.height + size.width * size.height * lean / 2.0;
    kit::body(
        Size { volume, faces: 6, edges: 12 },
        Corners {
            low: Point3 { x: 0.0, y: -lean.max(0.0), z: 0.0 },
            high: Point3 { x: size.width, y: size.depth, z: size.height },
        },
    )
}

/// The cylinder of the fixture with its top grown or pushed by `rise`: a cylinder still, `rise` taller.
fn taller_cylinder(rise: f64) -> Outcome {
    let height = cylinder::HEIGHT + rise;
    cylinder::within(cylinder::RoundBody { volume: PI * cylinder::RADIUS * cylinder::RADIUS * height, height })
}

/// The case of a tool of a face on the cylinder of the fixture, its top clicked, in `mode` where one is asked, making
/// `outcome`.
fn on_cylinder(outcome: Outcome, mode: Option<ModeIs>) -> Result<FixtureCase, PartFault> {
    Ok(FixtureCase {
        fixture: kit::cylinder_fixture()?,
        picks: vec![Aim::Face(cylinder::TOP)],
        outcome: ModeOutcome::Builds(outcome),
        mode,
        setup: qymcad_tool::FixtureSetup::default(),
    })
}

/// How far a wall stands out of a surface and how far in, mm.
#[derive(Clone, Copy, Debug)]
struct WallSides {
    out: f64,
    inside: f64,
}

/// The cylinder of the fixture opened at its top and walled out by `out` and in by `inside` from its side and its
/// bottom: the wall between the cylinder grown by `out` and the cavity shrunk by `inside`, its rim level with the top.
fn walled_cylinder(sides: WallSides) -> Outcome {
    let WallSides { out, inside } = sides;
    let r = cylinder::RADIUS;
    let h = cylinder::HEIGHT;
    let volume = PI * ((r + out).powi(2) * (h + out) - (r - inside).powi(2) * (h - inside));
    let at = cylinder::TOP;
    let bounds = qymcad_math::Box3::of_points([
        Point3 { x: at.x - r - out, y: at.y - r - out, z: -out },
        Point3 { x: at.x + r + out, y: at.y + r + out, z: h },
    ]);
    Outcome::Body(qymcad_tool::BodyOutcome { volume, faces: None, edges: None, bounds })
}

/// The least and the most a wall can hold, mm^3.
#[derive(Clone, Copy, Debug)]
struct WallBetween {
    least: f64,
    most: f64,
}

/// The plate with bosses of its fixture (34053.0965 mm^3), opened at the top of the plate and walled 2 inward: the
/// bosses are hollowed with it, a tube 2 thick under a top 2 thick each, open into the cavity of the plate. The wall
/// lies between a model leaving out the walls of the bosses under the open rim (12285.6 mm^3) and one rounding the
/// cavity at 2, every point of the body nearer than 2 to a face other than the open one (13094.6; a sampling of 400000
/// points gives 13120 on a body sampled 34060) - the middle within half the span.
/// Reported behaviour: such a part of the person's own was refused, "the result is no whole body".
fn on_plate_with_bosses() -> Result<FixtureCase, PartFault> {
    let between = WallBetween { least: 12_285.6, most: 13_094.6 };
    let wall = f64::midpoint(between.least, between.most);
    let bounds =
        qymcad_math::Box3::of_points([Point3 { x: -8.0, y: -8.0, z: 0.0 }, Point3 { x: 68.0, y: 48.0, z: 20.0 }]);
    let outcome = Outcome::Body(qymcad_tool::BodyOutcome { volume: wall, faces: None, edges: None, bounds });
    Ok(FixtureCase {
        fixture: kit::plate_with_bosses_fixture()?,
        picks: vec![Aim::Face(Point3 { x: 30.0, y: 15.0, z: 10.0 })],
        outcome: ModeOutcome::Builds(Outcome::Within(Box::new(qymcad_tool::Within {
            outcome,
            within: 0.5 * (between.most - between.least),
        }))),
        mode: None,
        setup: qymcad_tool::FixtureSetup::default(),
    })
}

/// The shell and its contract.
pub(super) fn shell(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Shell::new(bench)?;
    let changed = shelled(BLOCK, WALL_REOPENED);
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Face(TOP)],
        result: shelled(BLOCK, WALL),
        wider: shelled(WIDE, WALL),
        followed: kit::followed(&changed),
        node: FeatureCode::Shell,
        undo: key!("f-shell"),
    })?;
    contract.typical =
        vec![FieldCase { field: recipe.thickness.clone(), typical: WALL, outcome: shelled(BLOCK, WALL) }];
    contract.reopened = vec![FieldCase { field: recipe.thickness.clone(), typical: WALL_REOPENED, outcome: changed }];
    let mode = |choice: &ChoiceKey, outcome: Outcome| ModeCase {
        mode: ModeIs { group: recipe.side.clone(), choice: choice.clone() },
        outcome: ModeOutcome::Builds(outcome),
    };
    let half = WALL / 2.0;
    let inner = (BLOCK.width - WALL) * (BLOCK.depth - WALL) * (BLOCK.height - half);
    contract.modes = vec![
        mode(&recipe.inward, shelled(BLOCK, WALL)),
        mode(&recipe.outward, offset_wall(OffsetWall { thickness: WALL, cavity: BLOCK.volume() })),
        mode(&recipe.centred, offset_wall(OffsetWall { thickness: half, cavity: inner })),
    ];
    contract.kernel_refusal =
        Some(RefusalCase { field: recipe.thickness.clone(), value: WALL_TOO_THICK, refused: RefusalKind::Kernel });
    // the top of the block runs on tangentially into no face: the chain opens the top alone, walled alike
    contract.switches.push(SwitchCase {
        mode: None,
        switch: SwitchIs { key: recipe.chain.clone(), is: Lit::On },
        outcome: ModeOutcome::Builds(shelled(BLOCK, WALL)),
    });
    // The cylinder opened at its top and hollowed to the wall: the cavity a cylinder the wall in from its side and its
    // bottom.
    let inner = cylinder::RADIUS - WALL;
    let cavity = PI * inner * inner * (cylinder::HEIGHT - WALL);
    let side = |choice: &ChoiceKey| Some(ModeIs { group: recipe.side.clone(), choice: choice.clone() });
    contract.fixtures = vec![
        on_cylinder(cylinder::at_height(cylinder::volume() - cavity), None)?,
        // grown out by the wall: pi (12^2 x 12 - 10^2 x 10); centred, half of it each way: pi (11^2 x 11 - 9^2 x 9)
        on_cylinder(walled_cylinder(WallSides { out: WALL, inside: 0.0 }), side(&recipe.outward))?,
        on_cylinder(walled_cylinder(WallSides { out: half, inside: half }), side(&recipe.centred))?,
        on_plate_with_bosses()?,
    ];
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// Thicken and its contract: the top of the block, a face of a solid, grown into a plate welded onto it.
pub(super) fn thicken(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = OneFace::new(
        bench,
        OneFaceDraft {
            code: THICKEN,
            name: key!("feat-name-thicken"),
            icon: IconId::PartThicken,
            help: "part/15-thicken",
            node: FeatureCode::Thicken,
            ask: key!("hint-face-thickness"),
            caption: key!("f-thickness"),
            field: FeatureField::Thickness,
            default: WALL,
            make: thicken_node,
        },
    )?;
    let changed = raised(BLOCK, PLATE_REOPENED);
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Face(TOP)],
        result: raised(BLOCK, WALL),
        wider: raised(WIDE, WALL),
        followed: kit::followed(&changed),
        node: FeatureCode::Thicken,
        undo: key!("f-operation"),
    })?;
    contract.typical = vec![FieldCase { field: recipe.number.clone(), typical: WALL, outcome: raised(BLOCK, WALL) }];
    contract.reopened = vec![FieldCase { field: recipe.number.clone(), typical: PLATE_REOPENED, outcome: changed }];
    contract.fixtures = vec![on_cylinder(taller_cylinder(WALL), None)?];
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// Push face and its contract: the top of the block moved 5 out; in by the whole height there is no body left.
pub(super) fn push_face(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = OneFace::new(
        bench,
        OneFaceDraft {
            code: PUSH_FACE,
            name: key!("feat-name-push-face"),
            icon: IconId::PartPushFace,
            help: "part/11-push-face",
            node: FeatureCode::PushFace,
            ask: key!("hint-flat-face-offset"),
            caption: key!("f-offset"),
            field: FeatureField::Distance,
            default: PUSH,
            make: push_node,
        },
    )?;
    let changed = raised(BLOCK, PUSH_REOPENED);
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Face(TOP)],
        result: raised(BLOCK, PUSH),
        wider: raised(WIDE, PUSH),
        followed: kit::followed(&changed),
        node: FeatureCode::PushFace,
        undo: key!("f-push-face"),
    })?;
    contract.typical = vec![FieldCase { field: recipe.number.clone(), typical: PUSH, outcome: raised(BLOCK, PUSH) }];
    contract.reopened = vec![FieldCase { field: recipe.number.clone(), typical: PUSH_REOPENED, outcome: changed }];
    contract.kernel_refusal =
        Some(RefusalCase { field: recipe.number.clone(), value: PUSH_THROUGH, refused: RefusalKind::Kernel });
    contract.fixtures = vec![on_cylinder(taller_cylinder(PUSH), None)?];
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// Where the wall of the hole (20 across about (20, 15), right through the 10 of the block) is clicked: half way down,
/// at 135 deg round the hole, back and to the left of its middle as the fixtures' view sees it. Clicked with nothing
/// in hand an edge within 8 px wins over the face, in the released window too (`edge_or_corner_under`, `Grab::Curve`);
/// the wall seen from the fixtures' view is a band some 15 to 20 px high, and at the back (90 deg) its middle stands
/// 7.3 px from the top rim, so a click there selected the rim. At 135 deg both rims stand 10.2 px away.
const HOLE_WALL: Point3 = Point3 { x: 20.0 - 7.071_067_811_865_475, y: 15.0 + 7.071_067_811_865_475, z: 5.0 };

/// Remove face and its contract: the wall of the hole taken away gives the plain block back.
pub(super) fn remove_face(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = RemoveFace::new(bench)?;
    let contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block-with-hole",
        picks: vec![Aim::Face(HOLE_WALL)],
        result: kit::plain(BLOCK),
        wider: kit::plain(WIDE),
        followed: kit::followed(&kit::plain(BLOCK)),
        node: FeatureCode::RemoveFace,
        undo: key!("f-remove-face"),
    })?;
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// The draft and its contract: the front of the block tilted 3 deg, then "Neutral face" and the top face, which holds
/// the edge the front turns about.
pub(super) fn draft(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Draft::new(bench)?;
    let out = Pull::AlongNormal;
    let changed = drafted(BLOCK, DRAFT_REOPENED, out);
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Face(FRONT), Aim::Press(recipe.to_neutral.clone()), Aim::Face(TOP)],
        result: drafted(BLOCK, DRAFT_ANGLE, out),
        wider: drafted(WIDE, DRAFT_ANGLE, out),
        followed: kit::followed(&changed),
        node: FeatureCode::Draft,
        undo: key!("f-draft"),
    })?;
    contract.typical = vec![FieldCase {
        field: recipe.angle.clone(),
        typical: DRAFT_ANGLE,
        outcome: drafted(BLOCK, DRAFT_ANGLE, out),
    }];
    contract.reopened = vec![FieldCase { field: recipe.angle.clone(), typical: DRAFT_REOPENED, outcome: changed }];
    contract.switches = vec![SwitchCase {
        mode: None,
        switch: SwitchIs { key: recipe.flip.clone(), is: Lit::On },
        outcome: ModeOutcome::Builds(drafted(BLOCK, DRAFT_ANGLE, Pull::AgainstNormal)),
    }];
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}
