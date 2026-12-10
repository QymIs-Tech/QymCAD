//! The rows of the nodes of the timeline, one per shape of every feature kind.

use super::*;

#[expect(clippy::too_many_lines, reason = "one row per shape of a node that builds from a profile or a body")]
pub(super) fn node_cases() -> Vec<Case> {
    vec![
        node_case("sketch node", |m| FeatureKind::Sketch(m.r())),
        node_case("plane node", |m| FeatureKind::Plane(m.r())),
        node_case("point node", |m| FeatureKind::Point(m.r())),
        node_case("axis node", |m| FeatureKind::Axis(m.r())),
        node_case("pattern of components node", |m| FeatureKind::CompPattern(m.r())),
        node_case("prism to a face onto a piece", |m| {
            FeatureKind::Prism(PrismFeature {
                faces: Vec::new(),
                profiles: vec![m.r(), m.r()],
                extent: Extent::ToFace {
                    body: m.body(),
                    face: m.face(),
                    side: Some(Sides::AgainstNormal),
                    crossing: Crossing::Last,
                },
                combine: Combine::Add(Target::Piece(m.body())),
            })
        }),
        node_case("prism to a datum plane", |m| {
            FeatureKind::Prism(PrismFeature {
                faces: Vec::new(),
                profiles: vec![m.r()],
                extent: Extent::ToPlane { plane: FeaturePlane::Datum(m.r()), side: None },
                combine: Combine::NewBody,
            })
        }),
        node_case("revolve about a line", |m| {
            FeatureKind::Revolve(RevolveFeature {
                profiles: vec![m.r()],
                axis: RevolveAxis::Line(m.r()),
                turn: Turn { angle: v(), way: Way::OneWay },
                combine: Combine::NewBody,
                faces: Vec::new(),
            })
        }),
        node_case("revolve about a datum axis", |m| {
            FeatureKind::Revolve(RevolveFeature {
                profiles: vec![m.r()],
                axis: RevolveAxis::Datum(m.r()),
                turn: Turn { angle: v(), way: Way::BothWays },
                combine: Combine::Cut(Target::PartBody),
                faces: Vec::new(),
            })
        }),
        node_case("revolve about an edge of the body", |m| {
            FeatureKind::Revolve(RevolveFeature {
                profiles: vec![m.r()],
                axis: RevolveAxis::Body(AxisOnBody { body: m.body(), axis: BodyAxis::Edge(m.face()) }),
                turn: Turn { angle: v(), way: Way::OneWay },
                combine: Combine::NewBody,
                faces: Vec::new(),
            })
        }),
        node_case("revolve through two vertices of the body", |m| {
            FeatureKind::Revolve(RevolveFeature {
                profiles: vec![m.r()],
                axis: RevolveAxis::Body(AxisOnBody {
                    body: m.body(),
                    axis: BodyAxis::Vertices(VertexPair { from: m.face(), to: m.face() }),
                }),
                turn: Turn { angle: v(), way: Way::OneWay },
                combine: Combine::NewBody,
                faces: Vec::new(),
            })
        }),
        node_case("sweep along a contour", |m| {
            FeatureKind::Sweep(SweepFeature {
                faces: Vec::new(),
                profiles: vec![m.r()],
                path: SweepPath::Contour(m.r()),
                combine: Combine::Cut(Target::Piece(m.body())),
            })
        }),
        node_case("sweep along edges", |m| {
            FeatureKind::Sweep(SweepFeature {
                faces: Vec::new(),
                profiles: vec![m.r()],
                path: SweepPath::Edges(EdgePath { body: m.body(), edges: m.face() }),
                combine: Combine::NewBody,
            })
        }),
        node_case("loft", |m| {
            FeatureKind::Loft(LoftFeature {
                sections: vec![m.r(), m.r()],
                face_sections: Vec::new(),
                walls: LoftWalls::Smooth,
                result: LoftResult::Solid(Combine::Intersect(Target::Piece(m.body()))),
                path: Some(SweepPath::Contour(m.r())),
            })
        }),
        node_case("primitive", |_| {
            FeatureKind::Primitive(PrimitiveFeature {
                shape: PrimitiveShape::Sphere { radius: v() },
                placement: Placement::IDENTITY,
                combine: Combine::Add(Target::PartBody),
            })
        }),
        node_case("fillet with vertex radii", |m| {
            FeatureKind::Fillet(FilletFeature {
                legs: FilletLegs::Equal,
                counted_from: Vec::new(),
                edge_spans: Vec::new(),
                partial: FilletPartial::Whole,
                source: m.body(),
                edges: m.face(),
                radius: v(),
                at_vertices: vec![VertexRadius { vertex: m.face(), radius: v() }],
                edge_radii: Vec::new(),
                along: Vec::new(),
                transition: FilletTransition::Smooth,
                reach: EdgeReach::TangentChain,
                corner: FilletCorner::Ball,
                by: FilletBy::Radius,
                section: FilletSection::Circular,
                tangency: Value::literal(1.0),
                overflow: BlendOverflow::KeepEdge,
            })
        }),
        node_case("chamfer from a face", |m| {
            FeatureKind::Chamfer(ChamferFeature {
                source: m.body(),
                edges: m.face(),
                size: ChamferSize::Symmetric { distance: v() },
                reference: ChamferReference {
                    face: Some(m.face()),
                    otherwise: FaceOfPair::First,
                    order: LegOrder::Axes,
                    turned: Vec::new(),
                },
                reach: EdgeReach::TangentChain,
                corner: ChamferCorner::Flat,
                overflow: BlendOverflow::KeepEdge,
                edge_sizes: Vec::new(),
                partial: FilletPartial::Whole,
                edge_spans: Vec::new(),
                counted_from: Vec::new(),
            })
        }),
        node_case("shell", |m| {
            let source = m.body();
            let open = m.face();
            FeatureKind::Shell(ShellFeature {
                reach: EdgeReach::PickedOnly,
                source,
                open,
                thickness: v(),
                side: ShellSide::Inward,
            })
        }),
        node_case("draft", |m| {
            FeatureKind::Draft(DraftFeature {
                source: m.body(),
                faces: m.face(),
                neutral: m.face(),
                angle: v(),
                pull: Pull::AlongNormal,
            })
        }),
        node_case("hole on a face", |m| {
            FeatureKind::Hole(HoleFeature {
                source: m.body(),
                place: HolePlace::Face { face: m.face(), shift: HoleShift { u: v(), v: v() } },
                diameter: v(),
                depth: v(),
                shape: HoleShape::Simple,
            })
        }),
        node_case("holes at sketch points", |m| {
            FeatureKind::Hole(HoleFeature {
                source: m.body(),
                place: HolePlace::SketchPoints { sketch: m.r(), pull: Pull::AgainstNormal },
                diameter: v(),
                depth: v(),
                shape: HoleShape::Counterbore { diameter: v(), depth: v() },
            })
        }),
        node_case("thread", |m| {
            FeatureKind::Thread(ThreadFeature {
                source: m.body(),
                rim: m.face(),
                size: ThreadSize {
                    standard: ThreadStandard::MetricIso,
                    nominal: v(),
                    pitch: ThreadPitch::Standard,
                    fit: v(),
                    crest_radius: ByStandard::Standard,
                    root_radius: ByStandard::Given(v()),
                    profile_angle: v(),
                    depth: ByStandard::Standard,
                    starts: v(),
                    hand: Hand::Right,
                    side: ThreadSide::External,
                },
                run: HelixRun { length: v(), lead_in: v(), lead_out: v() },
            })
        }),
        node_case("auger", |m| {
            FeatureKind::Auger(AugerFeature {
                source: m.body(),
                rim: m.face(),
                size: AugerSize {
                    pitch: v(),
                    outer_diameter: v(),
                    flight_thickness: v(),
                    edge_radius: v(),
                    starts: v(),
                    hand: Hand::Left,
                },
                run: HelixRun { length: v(), lead_in: v(), lead_out: v() },
            })
        }),
        node_case("push a face", |m| {
            FeatureKind::PushFace(PushFaceFeature { source: m.body(), face: m.face(), distance: v() })
        }),
        node_case("remove faces", |m| FeatureKind::RemoveFace(RemoveFaceFeature { source: m.body(), faces: m.face() })),
        node_case("thicken into a body", |m| {
            FeatureKind::Thicken(ThickenFeature {
                source: m.body(),
                face: m.face(),
                thickness: v(),
                join: ThickenJoin::Into(m.body()),
            })
        }),
    ]
}

/// One row per shape of a node on surfaces, copies and files.
pub(super) fn copy_node_cases() -> Vec<Case> {
    let mut all = vec![
        node_case("face copy", |m| FeatureKind::FaceCopy(FaceCopyFeature { source: m.body(), faces: m.face() })),
        node_case("offset surface", |m| {
            FeatureKind::OffsetSurface(OffsetSurfaceFeature { source: m.body(), faces: m.face(), offset: v() })
        }),
        node_case("surface replace", |m| {
            FeatureKind::SurfaceReplace(SurfaceReplaceFeature { source: m.body(), faces: m.face(), surface: m.body() })
        }),
        node_case("patch", |m| {
            FeatureKind::Patch(PatchFeature { source: m.body(), edges: m.face(), meeting: PatchMeeting::Tangent })
        }),
        node_case("stitch", |m| {
            FeatureKind::Stitch(StitchFeature { sheets: vec![m.body(), m.body()], tolerance: v() })
        }),
        node_case("trim", |m| {
            FeatureKind::Trim(TrimFeature { sheet: m.body(), tool: m.body(), keep: Point3::default() })
        }),
        node_case("split faces by a datum", |m| {
            let source = m.body();
            let plane = FeaturePlane::Datum(m.r());
            FeatureKind::SplitFace(SplitFaceFeature { source, plane, offset: v() })
        }),
        node_case("split a body by a face", |m| {
            let source = m.body();
            let plane = FeaturePlane::Face(m.face());
            FeatureKind::SplitBody(SplitBodyFeature {
                source,
                plane,
                offset: v(),
                pieces: qymcad_kernel_port::PieceCount::of(2),
            })
        }),
        node_case("mirror in a world plane", |m| {
            FeatureKind::Mirror(MirrorFeature {
                source: m.body(),
                features: Vec::new(),
                plane: FeaturePlane::World(BasePlane::Xz),
                keeps: MirrorKeeps::Both,
            })
        }),
        node_case("boolean of bodies", |m| {
            FeatureKind::BodyBoolean(BodyBooleanFeature {
                base: m.body(),
                tool: m.body(),
                op: BodyOp::Union,
                met: ToolMet::InPart,
            })
        }),
        node_case("move", |m| {
            FeatureKind::Move(MoveFeature {
                source: m.body(),
                by: MoveBy { shift: xyz(), turn: xyz() },
                keeps: MoveKeeps::Moved,
            })
        }),
        node_case("piece", |m| FeatureKind::Piece(PieceFeature { source: m.body() })),
        node_case("mirrored part", |m| {
            FeatureKind::MirrorPart(MirrorPartFeature { source: m.r(), normal: up(), of: None, plane: None })
        }),
        node_case("instance", |m| FeatureKind::Instance(InstanceFeature { source: m.r() })),
        node_case("import", |m| {
            FeatureKind::Import(ImportFeature {
                source: m.r(),
                solid: SourceItem { index: 0 },
                scale: v(),
                face_colours: Vec::new(),
            })
        }),
        node_case("mesh piece", |m| {
            FeatureKind::MeshPiece(MeshPieceFeature { source: m.r(), piece: SourceItem { index: 1 }, scale: v() })
        }),
        node_case("mesh solid", |m| FeatureKind::MeshSolid(MeshSolidFeature { source: m.body(), simplify: v() })),
        node_case("mesh recognised", |m| {
            FeatureKind::MeshRecognised(MeshRecognisedFeature {
                source: m.body(),
                tolerance: v(),
                sharp: v(),
                simplify: v(),
            })
        }),
    ];
    all.extend(array_node_cases());
    all
}

/// One row per shape of a linear or circular array: of the body whole, along an edge, about a round face or a datum, and
/// repeating a feature.
fn array_node_cases() -> Vec<Case> {
    vec![
        node_case("linear array", |m| {
            let row = || ArrayRow { count: v(), step: RowStep::Vector(xyz()) };
            FeatureKind::LinearArray(LinearArrayFeature {
                keeps: ArrayKeeps::United,
                features: Vec::new(),
                source: m.body(),
                first: row(),
                second: row(),
                third: row(),
            })
        }),
        node_case("linear array along an edge", |m| {
            let row = || ArrayRow { count: v(), step: RowStep::Vector(xyz()) };
            let along = ArrayRow {
                count: v(),
                step: RowStep::AlongEdge(EdgeStep { body: m.body(), edge: m.face(), length: v() }),
            };
            FeatureKind::LinearArray(LinearArrayFeature {
                keeps: ArrayKeeps::United,
                features: Vec::new(),
                source: m.body(),
                first: along,
                second: row(),
                third: row(),
            })
        }),
        node_case("circular array about a round face", |m| {
            FeatureKind::CircularArray(CircularArrayFeature {
                keeps: ArrayKeeps::United,
                features: Vec::new(),
                source: m.body(),
                count: v(),
                angle: v(),
                axis: ArrayAxis::Body(AxisOnBody { body: m.body(), axis: BodyAxis::Face(m.face()) }),
            })
        }),
        node_case("circular array about a datum", |m| {
            FeatureKind::CircularArray(CircularArrayFeature {
                keeps: ArrayKeeps::United,
                features: Vec::new(),
                source: m.body(),
                count: v(),
                angle: v(),
                axis: ArrayAxis::Datum(m.r()),
            })
        }),
        node_case("linear array of a feature", |m| {
            let row = || ArrayRow { count: v(), step: RowStep::Vector(xyz()) };
            FeatureKind::LinearArray(LinearArrayFeature {
                keeps: ArrayKeeps::United,
                features: vec![m.r()],
                source: m.body(),
                first: row(),
                second: row(),
                third: row(),
            })
        }),
    ]
}
