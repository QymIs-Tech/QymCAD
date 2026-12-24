//! The datums: a plane offset from a base plane, a datum plane or a flat face and shifted along its axes, then tilted
//! and turned; an axis along an edge or a round face, through two datum points, or given by hand (its origin dragged by
//! three arrows, its direction turned by three rings about X, Y and Z); a point at a vertex or at coordinates. The one
//! job owned here: the datum tools' specs and hooks. What a tool's inputs make and what a datum reopened gives back
//! (`shape`), where its handles stand (`handles`), what it draws before Enter (`drawn`) and its contract (`contract`)
//! stand apart.
//!
//! A datum is made by [`qymcad_ops::FeatureOp::NewDatum`] and changed by [`qymcad_ops::FeatureOp::ChangeDatum`] with
//! one [`qymcad_ops::DatumShape`], so a datum reopened reads back exactly what was applied.

mod contract;
mod drawn;
mod handles;

pub(in crate::profile) use handles::{arrows_at, point as xyz_point};
mod shape;

use qymcad_doc::{Axis3, DatumNumber, FeatureCode, Refusal};
use qymcad_phrase::{Key, key};
use qymcad_pick::{PickScope, WantKind};
use qymcad_tool::{
    BoxLayout, BoxRow, BoxSection, ChoiceKey, Condition, Derived, DirectionFields, Draft, Drives, FieldKey, FieldSpec,
    HandleKey, HandleKind, HandleLook, HandleSpec, HitAnswer, IconId, IconRef, ModeKey, Need, OpField, OpKind, Pick,
    ProductKind, ReopenTarget, Reopens, RowKind, Shown, SlotKey, SlotSpec, Tag, Takes, TakesBefore, ToolHead, ToolRead,
    ToolSpec, ToolStart, ToolState, usual,
};

use super::frame::{Framed, Hooks, SlotWords, choice, command_spec, field, mode_is, modes, slot};
use super::{DATUM_AXIS, DATUM_PLANE, DATUM_POINT};
use crate::common::{Axes, PartFault, article, bench, builtin, captioned, tool_id};
use qymcad_tool::{BoxPlace, FrameHooks};

/// Which datum a tool makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Datum {
    /// A plane.
    Plane,
    /// An axis.
    Axis,
    /// A point.
    Point,
}

impl Datum {
    /// Every datum, in the order of the bar.
    pub(super) const ALL: [Datum; 3] = [Datum::Plane, Datum::Point, Datum::Axis];

    fn code(self) -> &'static str {
        match self {
            Datum::Plane => DATUM_PLANE,
            Datum::Axis => DATUM_AXIS,
            Datum::Point => DATUM_POINT,
        }
    }

    fn name(self) -> Key {
        match self {
            Datum::Plane => key!("cmdname-datum-plane"),
            Datum::Axis => key!("cmdname-datum-axis"),
            Datum::Point => key!("cmdname-datum-point"),
        }
    }

    fn icon(self) -> IconId {
        match self {
            Datum::Plane => IconId::DatumPlane,
            Datum::Axis => IconId::DatumAxis,
            Datum::Point => IconId::DatumPoint,
        }
    }

    fn node(self) -> FeatureCode {
        match self {
            Datum::Plane => FeatureCode::Plane,
            Datum::Axis => FeatureCode::Axis,
            Datum::Point => FeatureCode::Point,
        }
    }
}

/// Three fields of a datum along X, Y and Z, the arrows that drag them along those axes and the rings that turn the
/// direction they hold about them.
#[derive(Clone, Debug)]
pub(in crate::profile) struct Xyz {
    fields: Axes<FieldKey>,
    arrows: Axes<HandleKey>,
    rings: Axes<HandleKey>,
}

/// How a handle of a number grips it: an arrow drags it along its axis, a ring turns it about its axis.
#[derive(Clone, Copy, Debug)]
enum Grip {
    Arrow,
    Ring,
}

impl Grip {
    /// The last word of the handle's key.
    fn code(self) -> &'static str {
        match self {
            Grip::Arrow => "arrow",
            Grip::Ring => "ring",
        }
    }

    /// The handles `<prefix>-<axis>-<grip>`.
    fn handles(self, prefix: &str) -> Result<Axes<HandleKey>, PartFault> {
        let suffix = self.code();
        Ok(Axes::coded(|axis| HandleKey::new(&format!("{prefix}-{axis}-{suffix}")))?)
    }
}

impl Xyz {
    /// The fields `<prefix>-x`, `-y`, `-z`, their arrows and their rings.
    pub(in crate::profile) fn new(prefix: &str) -> Result<Xyz, PartFault> {
        Ok(Xyz {
            fields: Axes::coded(|axis| FieldKey::new(&format!("{prefix}-{axis}")))?,
            arrows: Grip::Arrow.handles(prefix)?,
            rings: Grip::Ring.handles(prefix)?,
        })
    }

    /// The three fields as the direction a ring turns.
    fn direction(&self) -> DirectionFields {
        let Axes { x, y, z } = self.fields.clone();
        DirectionFields { x, y, z }
    }

    /// The field along an axis.
    pub(in crate::profile) fn of(&self, axis: Axis3) -> &FieldKey {
        self.fields.of(axis)
    }

    /// The arrow along an axis.
    fn arrow(&self, axis: Axis3) -> &HandleKey {
        self.arrows.of(axis)
    }

    /// The ring about an axis.
    fn ring(&self, axis: Axis3) -> &HandleKey {
        self.rings.of(axis)
    }
}

/// The keys of the datum tools' specs; each tool uses those of its datum.
#[derive(Clone, Debug)]
struct Keys {
    /// What a plane is offset from.
    base: SlotKey,
    /// The edge or round face an axis runs along.
    reference: SlotKey,
    /// The two points an axis runs through: datum points or vertices.
    points: SlotKey,
    /// The vertex a point stands at.
    vertex: SlotKey,
    /// The vertex a point at coordinates takes its numbers from: never held, a click on a vertex types its X, Y and Z.
    vertex_numbers: SlotKey,
    /// How an axis or a point is placed.
    by: ModeKey,
    /// An axis along an edge or a face.
    edge_face: ChoiceKey,
    /// An axis through two points.
    two_points: ChoiceKey,
    /// An axis by hand.
    manual: ChoiceKey,
    /// A point at coordinates.
    coordinates: ChoiceKey,
    /// A point at a vertex.
    at_vertex: ChoiceKey,
    /// The offset of a plane, and its arrow.
    offset: FieldKey,
    offset_arrow: HandleKey,
    /// The shifts of a plane along the axes of its base, and their arrows.
    shift_x: FieldKey,
    shift_x_arrow: HandleKey,
    shift_y: FieldKey,
    shift_y_arrow: HandleKey,
    /// The tilts and the turn of a plane, and their rings.
    tilt_x: FieldKey,
    tilt_x_ring: HandleKey,
    tilt_y: FieldKey,
    tilt_y_ring: HandleKey,
    turn: FieldKey,
    turn_ring: HandleKey,
    /// The coordinates of a point or of the origin of an axis.
    at: Xyz,
    /// The direction of an axis by hand.
    dir: Xyz,
}

impl Keys {
    fn new() -> Result<Keys, PartFault> {
        Ok(Keys {
            base: SlotKey::new("base")?,
            reference: SlotKey::new("reference")?,
            points: SlotKey::new("points")?,
            vertex: SlotKey::new("vertex")?,
            vertex_numbers: SlotKey::new("vertex-numbers")?,
            by: ModeKey::new("by")?,
            edge_face: ChoiceKey::new("edge-face")?,
            two_points: ChoiceKey::new("two-points")?,
            manual: ChoiceKey::new("manual")?,
            coordinates: ChoiceKey::new("coordinates")?,
            at_vertex: ChoiceKey::new("vertex")?,
            offset: FieldKey::new("offset")?,
            offset_arrow: HandleKey::new("offset-arrow")?,
            shift_x: FieldKey::new("shift-x")?,
            shift_x_arrow: HandleKey::new("shift-x-arrow")?,
            shift_y: FieldKey::new("shift-y")?,
            shift_y_arrow: HandleKey::new("shift-y-arrow")?,
            tilt_x: FieldKey::new("tilt-x")?,
            tilt_x_ring: HandleKey::new("tilt-x-ring")?,
            tilt_y: FieldKey::new("tilt-y")?,
            tilt_y_ring: HandleKey::new("tilt-y-ring")?,
            turn: FieldKey::new("turn")?,
            turn_ring: HandleKey::new("turn-ring")?,
            at: Xyz::new("at")?,
            dir: Xyz::new("dir")?,
        })
    }
}

/// The hooks of a datum tool.
pub(super) struct Hooked {
    datum: Datum,
    keys: Keys,
}

/// The offset a new datum plane stands at from what it is offset from: 10 mm, the old command's default and the
/// default of a plane offset from a face.
const OFFSET: f64 = 10.0;

/// A datum tool.
fn tool(datum: Datum) -> Result<Framed<Hooked>, PartFault> {
    let keys = Keys::new()?;
    let head = ToolHead {
        name: builtin(datum.name()),
        icon: IconRef::Builtin(datum.icon()),
        help: article("general/04-datums")?,
    };
    let base =
        command_spec(tool_id(&bench()?, datum.code())?, head, ProductKind::Operation(OpKind::Feature(datum.node())));
    let spec = match datum {
        Datum::Plane => plane_spec(base, &keys),
        Datum::Axis => axis_spec(base, &keys),
        Datum::Point => point_spec(base, &keys),
    };
    Ok(Framed { spec, hooks: Hooked { datum, keys } })
}

/// The fields of three numbers along X, Y and Z under their labels ([`qymcad_ops::datum_label`]), `unit` the axis
/// whose number starts at 1 (a direction starts along Z), the others at 0.
fn xyz(numbers: &Xyz, number: fn(Axis3) -> DatumNumber, unit: Option<Axis3>) -> Vec<FieldSpec> {
    Axis3::ALL
        .into_iter()
        .map(|axis| {
            let default = if unit == Some(axis) { 1.0 } else { 0.0 };
            let label = qymcad_ops::datum_label(number(axis));
            field(numbers.of(axis).clone(), label, OpField::Datum(number(axis)), default)
        })
        .collect()
}

/// The row of three numbers under `caption`, each on a line of its own after its tag X, Y, Z with its driver.
fn xyz_row(numbers: &Xyz, caption: Key) -> BoxRow {
    BoxRow::captioned(builtin(caption))
        .tagged(Tag::Word(builtin(Axis3::X.word())), &numbers.fields.x)
        .tagged(Tag::Word(builtin(Axis3::Y.word())), &numbers.fields.y)
        .tagged(Tag::Word(builtin(Axis3::Z.word())), &numbers.fields.z)
}

/// The arrows of three numbers, each along its axis of the world.
pub(in crate::profile) fn arrows(numbers: &Xyz) -> Vec<HandleSpec> {
    Axis3::ALL
        .into_iter()
        .map(|axis| {
            // in the colour of its axis, as a gizmo's arrow, its number captioned so
            let arrow =
                HandleSpec::of_command(numbers.arrow(axis), HandleKind::Arrow, Drives::Field(numbers.of(axis).clone()));
            HandleSpec { look: HandleLook::Axis(axis), ..arrow }
        })
        .collect()
}

/// The rings of a direction of three numbers, one about each axis of the world: a ring dragged turns the direction the
/// three fields hold about its axis and writes the turned numbers back, as the old program's direction rings did.
fn rings(direction: &Xyz) -> Vec<HandleSpec> {
    Axis3::ALL
        .into_iter()
        .map(|axis| {
            let ring = HandleSpec::of_command(
                direction.ring(axis),
                HandleKind::Ring,
                Drives::Direction(direction.direction()),
            );
            HandleSpec { look: HandleLook::Axis(axis), ..ring }
        })
        .collect()
}

/// The plane: its base - a base plane, a datum plane (also as its row) or a flat face of the part, the face behind the
/// base plane among them - then its offset, its two shifts, its two tilts and its turn at the geometry, each with its
/// handle: the offset an arrow along the normal, the shifts arrows along the axes of the base in the colours of those
/// axes, the tilts and the turn rings about the plane's axes and its normal.
fn plane_spec(base: ToolSpec, keys: &Keys) -> ToolSpec {
    let mut from = slot(
        keys.base.clone(),
        SlotWords { ask: key!("msg-plane-pick"), readout: key!("opt-selected-n") },
        vec![WantKind::Plane, WantKind::Face],
    );
    from.rows = vec![RowKind::Plane];
    let number = OpField::Datum;
    let handle =
        |key: &HandleKey, kind, drives: &FieldKey| HandleSpec::of_command(key, kind, Drives::Field(drives.clone()));
    let along = |axis, key: &HandleKey, drives: &FieldKey| HandleSpec {
        look: HandleLook::Axis(axis),
        ..handle(key, HandleKind::Arrow, drives)
    };
    ToolSpec {
        slots: vec![from],
        fields: vec![
            field(keys.offset.clone(), key!("f-offset"), number(DatumNumber::Offset), OFFSET),
            field(keys.shift_x.clone(), key!("f-move-x"), number(DatumNumber::ShiftX), 0.0),
            field(keys.shift_y.clone(), key!("f-move-y"), number(DatumNumber::ShiftY), 0.0),
            field(keys.tilt_x.clone(), key!("f-tilt-x"), number(DatumNumber::TiltX), 0.0),
            field(keys.tilt_y.clone(), key!("f-tilt-y"), number(DatumNumber::TiltY), 0.0),
            field(keys.turn.clone(), key!("f-turn"), number(DatumNumber::Turn), 0.0),
        ],
        handles: vec![
            handle(&keys.offset_arrow, HandleKind::Arrow, &keys.offset),
            along(Axis3::X, &keys.shift_x_arrow, &keys.shift_x),
            along(Axis3::Y, &keys.shift_y_arrow, &keys.shift_y),
            handle(&keys.tilt_x_ring, HandleKind::Ring, &keys.tilt_x),
            handle(&keys.tilt_y_ring, HandleKind::Ring, &keys.tilt_y),
            handle(&keys.turn_ring, HandleKind::Ring, &keys.turn),
        ],
        reopens: vec![Reopens::Node(FeatureCode::Plane)],
        // the box stands at the tip of the arrow of the offset, as the released box did
        box_place: BoxPlace::ByHandle(keys.offset_arrow.clone()),
        ..base
    }
}

/// The axis: along a straight edge or a round face of the part, through two datum points, or by hand (its origin and
/// its direction at the geometry, the origin with three arrows, the direction with three rings at the origin).
fn axis_spec(base: ToolSpec, keys: &Keys) -> ToolSpec {
    let mut reference = slot(
        keys.reference.clone(),
        SlotWords { ask: key!("msg-axis-pick"), readout: key!("opt-selected-n") },
        vec![WantKind::Axis, WantKind::Edge, WantKind::Face],
    );
    reference.shown = Shown::When(mode_is(&keys.by, &keys.edge_face));
    let mut through = SlotSpec {
        takes: Takes::Exactly { count: 2 },
        shown: Shown::When(mode_is(&keys.by, &keys.two_points)),
        ..slot(
            keys.points.clone(),
            SlotWords { ask: key!("cmd-two-points"), readout: key!("opt-selected-n") },
            vec![WantKind::DatumPoint, WantKind::AnyVertex],
        )
    };
    through.rows = vec![RowKind::Point];
    let by_hand = Shown::When(mode_is(&keys.by, &keys.manual));
    let mut fields = xyz(&keys.at, DatumNumber::At, None);
    fields.extend(xyz(&keys.dir, DatumNumber::Direction, Some(Axis3::Z)));
    for field in &mut fields {
        field.shown = by_hand.clone();
    }
    ToolSpec {
        modes: vec![captioned(
            key!("cmd-method"),
            modes(
                &keys.by,
                &keys.edge_face,
                vec![
                    choice(&keys.edge_face, builtin(key!("cmd-by-edge-face"))),
                    choice(&keys.two_points, builtin(key!("cmd-two-points"))),
                    choice(&keys.manual, builtin(key!("cmd-manual"))),
                ],
            ),
        )],
        slots: vec![reference, through],
        fields,
        handles: arrows(&keys.at).into_iter().chain(rings(&keys.dir)).collect(),
        reopens: vec![Reopens::Node(FeatureCode::Axis)],
        // by hand the box stands by the arrows of the origin, clear of all of them; else by the reference taken, as the
        // released box stood by the origin of the axis
        box_place: BoxPlace::ByHandle(keys.at.arrow(Axis3::X).clone()),
        layout: BoxLayout {
            sections: vec![BoxSection::plain(vec![
                xyz_row(&keys.at, key!("box-origin")),
                xyz_row(&keys.dir, key!("cmd-direction")),
            ])],
            foot: Vec::new(),
        },
        ..base
    }
}

/// The point: at coordinates (at the geometry, with three arrows) or at a vertex of a body of the part.
fn point_spec(base: ToolSpec, keys: &Keys) -> ToolSpec {
    let mut at = slot(
        keys.vertex.clone(),
        SlotWords { ask: key!("cmd-pick-vertex"), readout: key!("cmd-vertex-picked") },
        vec![WantKind::AnyVertex],
    );
    at.shown = Shown::When(mode_is(&keys.by, &keys.at_vertex));
    at.wants.scope = PickScope::InContext;
    let by_numbers = Condition::Not(Box::new(mode_is(&keys.by, &keys.at_vertex)));
    // A click on a vertex at coordinates types its numbers into the fields once, not bound to it:
    // the slot is what offers the window's vertices to the tool; it stays empty, so it is never
    // waited for and never on the bar.
    let mut numbers = slot(
        keys.vertex_numbers.clone(),
        SlotWords { ask: key!("cmd-xyz-hint"), readout: key!("opt-selected-n") },
        vec![WantKind::AnyVertex],
    );
    numbers.shown = Shown::When(by_numbers.clone());
    numbers.need = Need::Optional;
    numbers.before = TakesBefore::Never;
    let mut fields = xyz(&keys.at, DatumNumber::At, None);
    for field in &mut fields {
        field.shown = Shown::When(by_numbers.clone());
    }
    ToolSpec {
        modes: vec![captioned(
            key!("cmd-method"),
            modes(
                &keys.by,
                &keys.coordinates,
                vec![
                    choice(&keys.coordinates, builtin(key!("cmd-coordinates"))),
                    choice(&keys.at_vertex, builtin(key!("cmd-to-vertex"))),
                ],
            ),
        )],
        slots: vec![at, numbers],
        fields,
        handles: arrows(&keys.at),
        reopens: vec![Reopens::Node(FeatureCode::Point)],
        // by its coordinates the box stands by the arrows of the point, clear of all of them; at a vertex by the
        // vertex, as the released box stood by the point
        box_place: BoxPlace::ByHandle(keys.at.arrow(Axis3::X).clone()),
        layout: BoxLayout {
            sections: vec![BoxSection::plain(vec![xyz_row(&keys.at, key!("cmd-coordinates"))])],
            foot: Vec::new(),
        },
        ..base
    }
}

impl Hooked {
    /// Whether the tool is a point placed by its coordinates.
    fn point_by_numbers(&self, state: &ToolState) -> bool {
        self.datum == Datum::Point && state.choice(&self.keys.by) != Some(&self.keys.at_vertex)
    }
}

impl Hooks for Hooked {
    fn start(&self, spec: &ToolSpec, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(spec, start))
    }

    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        shape::hit(self, spec, state, pick, read)
    }

    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        shape::request(self, spec, state, read)
    }

    fn reopen(&self, spec: &ToolSpec, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        shape::reopen(self, spec, target, read)
    }

    /// The handles and the datum the tool would make, drawn ([`drawn::drawn`]); a point at coordinates says its numbers
    /// are set at the geometry.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let says = if self.point_by_numbers(state) {
            vec![qymcad_notice::Notice {
                tone: qymcad_phrase::Tone::Info,
                phrase: qymcad_phrase::Phrase::new(key!("cmd-xyz-hint")),
            }]
        } else {
            Vec::new()
        };
        // the plane a datum plane is offset from named on the bar
        let from = usual::SlotNaming { slot: self.keys.base.clone(), words: key!("cmd-from-is"), arg: "what" };
        let words = if self.datum == Datum::Plane {
            usual::named_readout(&read.doc, state, &from).into_iter().collect()
        } else {
            Vec::new()
        };
        Derived {
            handles: handles::places(self, state, read),
            inputs: drawn::drawn(self, state, read),
            says,
            said_once: self.said(state),
            words,
            ..Derived::default()
        }
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Hooked {
    /// A click past every vertex of a point at coordinates is refused "Missed - click a body vertex (or set X/Y/Z at
    /// the geometry)", as the released snap of a point refused it (`datum_point_snap`); a click past every plane and
    /// face with the plane in hand "Missed - click an XY/XZ/YZ plane, a datum or a face", as the released pick of its
    /// base refused it (`take_plane` with no plane under the click).
    fn missed(&self, state: &ToolState) -> Option<Refusal> {
        let key = match self.datum {
            Datum::Point if self.point_by_numbers(state) => key!("vp-miss-vertex-or-xyz"),
            Datum::Plane => key!("vp-miss-plane-short"),
            Datum::Point | Datum::Axis => return None,
        };
        Some(crate::common::refused(key, qymcad_doc::RefusalPlace::Whole))
    }
}

/// The datum tool's own record after a vertex clicked for a point at coordinates typed its numbers.
const NUMBERS_OF_VERTEX: u8 = 1;

impl Hooked {
    /// What a click said, once, on the status line, as the released datum tools said it: a vertex typed into the
    /// numbers of a point (`datum_point_snap`: `vp-point-bound`), the first and the second point of an axis through
    /// two (`take_axis_point`: `vp-point1-set`, `vp-two-points-set`).
    fn said(&self, state: &ToolState) -> Option<qymcad_notice::Notice> {
        let key = match self.datum {
            Datum::Point if self.point_by_numbers(state) && state.memo.bytes() == [NUMBERS_OF_VERTEX] => {
                key!("vp-point-bound")
            }
            Datum::Axis if state.choice(&self.keys.by) == Some(&self.keys.two_points) => {
                match state.values(&self.keys.points).len() {
                    1 => key!("vp-point1-set"),
                    2 => key!("vp-two-points-set"),
                    _ => return None,
                }
            }
            Datum::Point | Datum::Axis | Datum::Plane => return None,
        };
        Some(qymcad_notice::Notice { tone: qymcad_phrase::Tone::Info, phrase: qymcad_phrase::Phrase::new(key) })
    }
}

/// A datum tool and its contract.
pub(super) fn made(datum: Datum) -> Result<super::Made, PartFault> {
    super::Made::framed(tool(datum)?, contract::contract)
}
