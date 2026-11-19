//! The six primitives: a box, a cylinder, a sphere, a cone, a torus and a regular prism, made of their sizes alone
//! and placed at the origin of the part or at a point clicked - a datum point, a vertex, a point of a face. A primitive
//! in a part that has a body joins it. The one job owned here: the primitives' specs, their hooks, their reopen and
//! their contracts.
//!
//! Every primitive is a node of one kind; each shape is reopened by the tool that makes it ([`Reopens::Primitive`]), so
//! a double click on a cylinder opens the cylinder with its sizes.

use std::f64::consts::PI;

use qymcad_doc::{
    AnyId, Axis3, Combine, DatumNumber, FeatureCode, FeatureField, FeatureKind, ItemRef, PrimitiveFeature,
    PrimitiveShape, Refusal, Target, Value,
};
use qymcad_math::{Frame3, Placement, Point2, Point3, Unit3};
use qymcad_ops::OffsetFrom;
use qymcad_phrase::{Key, key};
use qymcad_pick::{Hit, PlaceKind, PlaneRef, WantKind};
use qymcad_select::Picked;
use qymcad_tool::{
    ContractPoint, Derived, Draft, FieldCase, FieldKey, FieldSpec, HitAnswer, IconId, IconRef, Need, OpField, OpKind,
    Outcome, Pick, PreviewKind, PrimitiveKind, ProductKind, RefusalCase, RefusalKind, ReopenTarget, Reopens, Reset,
    Skip, SkipWhy, SlotFill, SlotKey, SlotPut, SlotSpec, SlotValue, SpacePoint, TakesBefore, ToolContract, ToolHead,
    ToolRead, ToolSpec, ToolStart, ToolState, Upstream, usual,
};

use super::datum::Xyz;
use super::frame::{BUDGET, Corners, Framed, Hooks, Size, SlotWords, body, command_spec, field, fixture, slot};
use super::{BOX, CONE, CYLINDER, PRISM, SPHERE, TORUS};
use crate::common::{PartFault, article, bench, builtin, follows_unchanged, parameter_change, sketch_on, tool_id};

/// Which primitive a tool makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    /// A box.
    Box,
    /// A cylinder.
    Cylinder,
    /// A sphere.
    Sphere,
    /// A cone.
    Cone,
    /// A torus.
    Torus,
    /// A regular prism.
    Prism,
}

impl Shape {
    /// Every primitive, in the order of the bar.
    pub(super) const ALL: [Shape; 6] =
        [Shape::Box, Shape::Cylinder, Shape::Sphere, Shape::Cone, Shape::Torus, Shape::Prism];

    /// The code of its tool.
    fn code(self) -> &'static str {
        match self {
            Shape::Box => BOX,
            Shape::Cylinder => CYLINDER,
            Shape::Sphere => SPHERE,
            Shape::Cone => CONE,
            Shape::Torus => TORUS,
            Shape::Prism => PRISM,
        }
    }

    /// Its name.
    fn name(self) -> Key {
        match self {
            Shape::Box => key!("cmd-box"),
            Shape::Cylinder => key!("cmd-cylinder"),
            Shape::Sphere => key!("cmd-sphere"),
            Shape::Cone => key!("cmd-cone"),
            Shape::Torus => key!("cmd-torus"),
            Shape::Prism => key!("cmd-prism"),
        }
    }

    /// Its icon.
    fn icon(self) -> IconId {
        match self {
            Shape::Box => IconId::PartBox,
            Shape::Cylinder => IconId::PartCylinder,
            Shape::Sphere => IconId::PartSphere,
            Shape::Cone => IconId::PartCone,
            Shape::Torus => IconId::PartTorus,
            Shape::Prism => IconId::PartPrism,
        }
    }

    /// The shape of a primitive node it reopens.
    fn kind(self) -> PrimitiveKind {
        match self {
            Shape::Box => PrimitiveKind::Box,
            Shape::Cylinder => PrimitiveKind::Cylinder,
            Shape::Sphere => PrimitiveKind::Sphere,
            Shape::Cone => PrimitiveKind::Cone,
            Shape::Torus => PrimitiveKind::Torus,
            Shape::Prism => PrimitiveKind::Prism,
        }
    }
}

/// One size of a primitive: its key, its caption, the number of the node it is, its first value.
struct SizeDecl {
    code: &'static str,
    caption: Key,
    field: FeatureField,
    default: f64,
}

impl Shape {
    /// A point of the surface of the shape of its first sizes, about the origin, on a face a camera from above sees:
    /// where a contract clicks the body to lay a move downstream - the middle of the top of a box, a cylinder and a
    /// prism, the top of a sphere, the middle of the side of a cone, the outer rim of a torus.
    fn on_top(self) -> Point3 {
        match self {
            Shape::Box | Shape::Cylinder | Shape::Prism => Point3 { x: 0.0, y: 0.0, z: 20.0 },
            Shape::Sphere => Point3 { x: 0.0, y: 0.0, z: 10.0 },
            Shape::Cone => Point3 { x: 5.0, y: 0.0, z: 10.0 },
            Shape::Torus => Point3 { x: 16.0, y: 0.0, z: 0.0 },
        }
    }

    /// Its sizes, in the order of the box: the keys of the regen, the captions and the first values of the bar.
    fn sizes(self) -> Vec<SizeDecl> {
        let size = |code, caption, field, default| SizeDecl { code, caption, field, default };
        match self {
            Shape::Box => vec![
                size("width", key!("f-length-x"), FeatureField::Width, 20.0),
                size("depth", key!("f-width-y"), FeatureField::Depth, 20.0),
                size("height", key!("f-height-z"), FeatureField::Height, 20.0),
            ],
            Shape::Cylinder => vec![
                size("radius", key!("f-radius"), FeatureField::Radius, 10.0),
                size("height", key!("f-height"), FeatureField::Height, 20.0),
            ],
            Shape::Sphere => vec![size("radius", key!("f-radius"), FeatureField::Radius, 10.0)],
            Shape::Cone => vec![
                size("radius", key!("f-radius-bottom"), FeatureField::Radius, 10.0),
                size("top-radius", key!("f-radius-top"), FeatureField::SecondRadius, 0.0),
                size("height", key!("f-height"), FeatureField::Height, 20.0),
            ],
            Shape::Torus => vec![
                size("radius", key!("f-ring-r"), FeatureField::Radius, 12.0),
                size("tube-radius", key!("f-tube-r"), FeatureField::SecondRadius, 4.0),
            ],
            Shape::Prism => vec![
                size("radius", key!("f-radius-circ"), FeatureField::Radius, 10.0),
                size("height", key!("f-height"), FeatureField::Height, 20.0),
                size("sides", key!("cmd-sides"), FeatureField::Sides, 6.0),
            ],
        }
    }
}

/// The hooks of a primitive: which it is, the slot it is placed by and its fields by the number of the node.
pub(super) struct Hooked {
    shape: Shape,
    at: SlotKey,
    fields: Vec<FieldOf>,
    /// Where the primitive stands from its place: three numbers along X, Y and Z of the world and their arrows.
    shift: Xyz,
}

/// A field of a primitive and the number of the node it is.
struct FieldOf {
    key: FieldKey,
    field: FeatureField,
}

/// A primitive tool.
pub(super) fn tool(shape: Shape) -> Result<Framed<Hooked>, PartFault> {
    let at = SlotKey::new("at")?;
    let shift = Xyz::new("shift")?;
    let sizes = shape.sizes();
    let mut fields = Vec::with_capacity(sizes.len());
    let mut specs: Vec<FieldSpec> = Vec::with_capacity(sizes.len());
    for size in sizes {
        let key = FieldKey::new(size.code)?;
        let value = OpField::Feature { kind: FeatureCode::Primitive, field: size.field };
        specs.push(field(key.clone(), size.caption, value, size.default));
        fields.push(FieldOf { key, field: size.field });
    }
    let head = ToolHead {
        name: builtin(shape.name()),
        icon: IconRef::Builtin(shape.icon()),
        help: article("part/19-primitives")?,
    };
    let place = SlotSpec {
        need: Need::Optional,
        before: TakesBefore::Never,
        reset: Reset::Offered,
        ..slot(
            at.clone(),
            SlotWords { ask: key!("msg-primitive"), readout: key!("opt-selected-n") },
            vec![
                WantKind::DatumPoint,
                WantKind::Corner,
                WantKind::Face,
                WantKind::Plane,
                WantKind::DatumPlane,
                WantKind::Place(PlaceKind::Space),
            ],
        )
    };
    // the place set by numbers at the geometry and by the arrows in the view, from the point clicked or the origin
    specs.extend(Axis3::ALL.into_iter().map(|axis| shift_field(&shift, axis)));
    let spec = ToolSpec {
        slots: vec![place],
        fields: specs,
        handles: super::datum::arrows(&shift),
        reopens: vec![Reopens::Primitive(shape.kind())],
        // a torus whose tube is wider than its ring turns inside out: only the body answers, as the released Part's
        // trial of the torus did
        preview: if shape == Shape::Torus { PreviewKind::Trial } else { PreviewKind::OfOperation },
        ..command_spec(
            tool_id(&bench()?, shape.code())?,
            head,
            ProductKind::Operation(OpKind::Feature(FeatureCode::Primitive)),
        )
    };
    Ok(Framed { spec, hooks: Hooked { shape, at, fields, shift } })
}

/// The number along `axis` the primitive is moved by from its place, at the geometry with its arrow, starting at 0 on
/// every take: a step of the placement, as the gizmo of a component steps it ([`qymcad_ops::PlacementField`]), not a
/// stored number - written into the placement of the node, it reopens at 0 with the place moved by it.
fn shift_field(shift: &Xyz, axis: Axis3) -> FieldSpec {
    let caption = qymcad_ops::datum_label(DatumNumber::At(axis));
    field(shift.of(axis).clone(), caption, OpField::Placement(qymcad_ops::PlacementField::Shift(axis)), 0.0)
}

impl Hooked {
    /// The point the primitive's own origin stands at, in the world: the place clicked (else the zero of the part),
    /// moved by the three numbers along the axes of the part.
    fn origin(&self, state: &ToolState, read: &ToolRead<'_>) -> Point3 {
        let world = read.worked_world();
        let base = state.values(&self.at).first().and_then(|value| match value {
            SlotValue::Space(point) => Some(point.at),
            SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Sheet(_) => None,
        });
        let shift = super::datum::xyz_point(&self.shift, state, read).to_vec();
        base.unwrap_or_else(|| world.point(Point3::ORIGIN)) + world.rotation.apply(shift)
    }

    /// The value of the field that is this number of the node.
    fn value(&self, inputs: usual::Inputs<'_>, field: FeatureField) -> Value {
        self.fields
            .iter()
            .find(|f| f.field == field)
            .and_then(|f| inputs.value(&f.key))
            .unwrap_or_else(|| Value::literal(0.0))
    }

    /// The shape and its sizes, as the fields hold them.
    fn shape_of(&self, inputs: usual::Inputs<'_>) -> PrimitiveShape {
        let v = |field| self.value(inputs, field);
        match self.shape {
            Shape::Box => PrimitiveShape::Box {
                width: v(FeatureField::Width),
                depth: v(FeatureField::Depth),
                height: v(FeatureField::Height),
            },
            Shape::Cylinder => {
                PrimitiveShape::Cylinder { radius: v(FeatureField::Radius), height: v(FeatureField::Height) }
            }
            Shape::Sphere => PrimitiveShape::Sphere { radius: v(FeatureField::Radius) },
            Shape::Cone => PrimitiveShape::Cone {
                radius: v(FeatureField::Radius),
                top_radius: v(FeatureField::SecondRadius),
                height: v(FeatureField::Height),
            },
            Shape::Torus => {
                PrimitiveShape::Torus { radius: v(FeatureField::Radius), tube_radius: v(FeatureField::SecondRadius) }
            }
            Shape::Prism => PrimitiveShape::Prism {
                radius: v(FeatureField::Radius),
                sides: v(FeatureField::Sides),
                height: v(FeatureField::Height),
            },
        }
    }
}

impl Hooks for Hooked {
    /// The arrows of the place, at the primitive's own origin.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        Derived {
            handles: super::datum::arrows_at(&self.shift, self.origin(state, read), read.worked_world()),
            ..Derived::default()
        }
    }

    fn start(&self, spec: &ToolSpec, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(spec, start))
    }

    /// A datum point, a vertex or a point of a face is taken as the point it stands at, with what it lay on; a click
    /// on empty space as that point. A face or a plane clicked lays the primitive on it, its Z axis along the normal
    /// ([`placed_on`]), as the released `pick_place_frame_at` laid it; a vertex or a datum point only shifts it.
    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let point = match pick.on {
            Hit::DatumPoint { point, at } => {
                SpacePoint { at, on: Some(Picked::whole(ItemRef::Record(AnyId::Point(point)))), frame: None }
            }
            Hit::Corner { item, vertex, at } => {
                SpacePoint { at, on: Some(Picked { item, sub: Some(vertex) }), frame: None }
            }
            Hit::Face { item, face, at } => {
                let on = Picked { item, sub: Some(face) };
                SpacePoint { at, on: Some(on), frame: placed_on(&SlotValue::Item(on), at, read) }
            }
            Hit::Plane { plane, at } => {
                let on = match plane {
                    PlaneRef::Datum(datum) => Some(Picked::whole(ItemRef::Record(AnyId::Plane(datum)))),
                    PlaneRef::Base(_) => None,
                };
                SpacePoint { at, on, frame: placed_on(&SlotValue::Plane(plane), at, read) }
            }
            Hit::Edge { .. }
            | Hit::Body { .. }
            | Hit::Axis { .. }
            | Hit::Sketch { .. }
            | Hit::Contour { .. }
            | Hit::Glyph { .. }
            | Hit::Handle { .. }
            | Hit::Row { .. }
            | Hit::Place { .. } => return usual::fill_by_wants(spec, state, pick),
        };
        HitAnswer::Fill(SlotPut { slot: self.at.clone(), value: SlotValue::Space(point) })
    }

    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        // the click stands in the world and the primitive in the frame of its part: a part moved in its assembly had
        // the primitive laid where the click would be with the part at zero
        let back = read.worked_world().inverse();
        let placement = match inputs.items(&self.at).first() {
            Some(SlotValue::Space(point)) => point
                .frame
                .map_or_else(|| Placement::shift(back.point(point.at).to_vec()), |frame| frame.moved(back).placement()),
            Some(SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Sheet(_)) | None => {
                Placement::IDENTITY
            }
        };
        let mut placement = placement;
        placement.shift += super::datum::xyz_point(&self.shift, state, read).to_vec();
        let kind = FeatureKind::Primitive(PrimitiveFeature {
            shape: self.shape_of(inputs),
            placement,
            combine: Combine::Add(Target::PartBody),
        });
        crate::common::node_draft(inputs, read, kind)
    }

    fn reopen(&self, spec: &ToolSpec, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        if let ReopenTarget::Node(node) = target
            && let Some(FeatureKind::Primitive(primitive)) = read.doc.node(*node).map(|n| &n.kind)
        {
            let mut state = usual::reopen_from_values(spec, target, &read.doc)?;
            // the place kept in the frame of the part, given back where the part stands, as a click holds it
            let world = read.worked_world();
            let turn = primitive.placement.rotation;
            let laid = Frame3 {
                origin: primitive.placement.point(Point3::ORIGIN),
                x: turn.apply_unit(Unit3::X),
                y: turn.apply_unit(Unit3::Y),
            }
            .moved(world);
            let at = laid.origin;
            let frame = (!turn.is_identity() || !world.rotation.is_identity()).then_some(laid);
            state.slots.insert(
                self.at.clone(),
                SlotFill { values: vec![SlotValue::Space(SpacePoint { at, on: None, frame })] },
            );
            return Ok(state);
        }
        usual::reopen_from_values(spec, target, &read.doc)
    }
}

/// How near the normal of a plane clicked may lie to the X axis before the released rule takes the Y axis to lay the
/// primitive's X axis by: the cosine 0.9 (about 26 deg), the bound of `pick_place_frame_at`.
const NEAR_X: f64 = 0.9;

/// The frame a primitive is laid in on the face or the plane `on` clicked at `at`, by the rule of the released
/// `pick_place_frame_at`: Z along the normal of the face or the plane, X = a x Z with a the world X axis, or the world
/// Y axis when the normal lies within [`NEAR_X`] of X, and Y = Z x X. On the top of a block (normal +Z) the X axis of
/// the primitive lies along world -Y. `None` when the plane cannot be read.
fn placed_on(on: &SlotValue, at: Point3, read: &ToolRead<'_>) -> Option<Frame3> {
    let normal = match crate::common::offset_from(on, read)? {
        OffsetFrom::World(plane) => plane.frame().normal(),
        OffsetFrom::Seated { plane, placed } => placed.rotation.apply_unit(plane.frame().normal()),
        OffsetFrom::Frame(frame) => frame.normal(),
    };
    let along = if normal.get().x.abs() < NEAR_X { Unit3::X } else { Unit3::Y };
    let x = along.get().cross(normal.get()).unit()?;
    let y = normal.get().cross(x.get()).unit()?;
    Some(Frame3 { origin: at, x, y })
}

/// A body of a primitive standing about the origin.
fn about_origin(size: Size, half: Point2, rise: Rise2) -> Outcome {
    body(
        size,
        Corners {
            low: Point3 { x: -half.x, y: -half.y, z: rise.bottom },
            high: Point3 { x: half.x, y: half.y, z: rise.top },
        },
    )
}

/// How high a primitive stands, from its bottom to its top.
#[derive(Clone, Copy)]
struct Rise2 {
    bottom: f64,
    top: f64,
}

/// What a primitive makes about the origin with its first size `first` and its other sizes at their first values: a
/// box `first` x 20 x 20 (its six faces and twelve edges); a cylinder of radius `first` and height 20 (its side and two
/// ends; two circles and the seam); a sphere of radius `first` (one face and its seam); a cone of base radius `first`
/// to a point at 20 (its side and its base; the circle and the seam); a torus of ring `first` and tube 4 (one face, two
/// seams); a prism of six sides in a circle of radius `first`, 20 high (eight faces, three edges to a side, its first
/// corner on +X). The edges counted are the edges a person sees and picks: the poles of a sphere and the apex of a cone
/// are degenerate edges of the kernel, of no length, which the released program never drew, picked or named
/// (`edges_on_their_face_of` and the mesh skip `BRep_Tool::Degenerated`).
fn sized(shape: Shape, first: f64) -> Outcome {
    let up = Rise2 { bottom: 0.0, top: 20.0 };
    let round = Point2 { x: first, y: first };
    match shape {
        Shape::Box => {
            about_origin(Size { volume: first * 400.0, faces: 6, edges: 12 }, Point2 { x: first / 2.0, y: 10.0 }, up)
        }
        Shape::Cylinder => about_origin(Size { volume: PI * first * first * 20.0, faces: 3, edges: 3 }, round, up),
        Shape::Sphere => about_origin(
            Size { volume: 4.0 / 3.0 * PI * first.powi(3), faces: 1, edges: 1 },
            round,
            Rise2 { bottom: -first, top: first },
        ),
        Shape::Cone => about_origin(Size { volume: PI * 20.0 / 3.0 * first * first, faces: 2, edges: 2 }, round, up),
        Shape::Torus => about_origin(
            Size { volume: 2.0 * PI * PI * first * 16.0, faces: 1, edges: 2 },
            Point2 { x: first + 4.0, y: first + 4.0 },
            Rise2 { bottom: -4.0, top: 4.0 },
        ),
        Shape::Prism => {
            let hexagon = 1.5 * 3.0_f64.sqrt() * first * first;
            let half = Point2 { x: first, y: first * (PI / 3.0).sin() };
            about_origin(Size { volume: hexagon * 20.0, faces: 8, edges: 18 }, half, up)
        }
    }
}

/// What a primitive of its first sizes makes, about the origin.
fn first_body(shape: Shape) -> Outcome {
    let first = shape.sizes().first().map_or(0.0, |size| size.default);
    sized(shape, first)
}

/// The first size a contract changes a primitive to, on the reopened node and through a parameter: 30, larger than
/// every first value, so each shape grows and the torus keeps its tube of 4 inside its ring.
const CHANGED: f64 = 30.0;

/// The contract of a primitive: made of its first sizes in an empty part, about the origin; each size typed at its
/// first value makes the same; a point of the sheet with no sketch open refused (the tool takes points of space). The
/// torus refuses a ring of 3 under its tube of 4; each number of the place typed at 0 makes the same. The first size typed as 30 on the node reopened, or read from a
/// parameter set to 30, makes the shape of that first size; a sketch laid on its top follows the reopened change.
fn contract(made: &Framed<Hooked>) -> Result<ToolContract, PartFault> {
    let shape = made.hooks.shape;
    let result = first_body(shape);
    let typical = made
        .hooks
        .fields
        .iter()
        .zip(shape.sizes())
        .map(|(f, size)| FieldCase { field: f.key.clone(), typical: size.default, outcome: result.clone() })
        // each number of the place typed at its first value, 0, leaves the shape about the origin
        .chain(Axis3::ALL.into_iter().map(|axis| FieldCase {
            field: made.hooks.shift.of(axis).clone(),
            typical: 0.0,
            outcome: result.clone(),
        }))
        .collect();
    let first = made.hooks.fields.first();
    let kernel_refusal = if shape == Shape::Torus {
        first.map(|ring| RefusalCase {
            field: ring.key.clone(),
            value: 3.0,
            refused: RefusalKind::Said(builtin(key!("torus-tube-not-under-ring"))),
        })
    } else {
        None
    };
    let reopened: Vec<FieldCase> = first
        .map(|f| FieldCase { field: f.key.clone(), typical: CHANGED, outcome: sized(shape, CHANGED) })
        .into_iter()
        .collect();
    let dependency = follows_unchanged(sketch_on(shape.on_top())?, &reopened, &result);
    let upstream = parameter_change("w", CHANGED).map(|change| Upstream { change, outcome: sized(shape, CHANGED) });
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened,
        switches: Vec::new(),
        tool: made.spec.id.clone(),
        fixture: fixture("first-part")?,
        picks: Vec::new(),
        // the released primitive took every click of the view: a body, a plane, or the place in space under it
        wrong: Vec::new(),
        typical,
        words: Vec::new(),
        modes: Vec::new(),
        result: result.clone(),
        node: Some(FeatureCode::Primitive),
        undo: Some(builtin(key!("f-operation"))),
        undo_steps: 1,
        kernel_refusal,
        upstream,
        dependency: Some(dependency),
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: vec![Skip { point: ContractPoint::WrongPicks, why: SkipWhy::TakesEveryClick }],
    })
}

/// A primitive tool and its contract.
pub(super) fn made(shape: Shape) -> Result<super::Made, PartFault> {
    let made = tool(shape)?;
    let contract = contract(&made)?;
    Ok(super::Made { tool: std::sync::Arc::new(made), contract })
}
