//! THE BODY FAMILIES the cross matrix runs every work on: a block, a cylinder, a sphere, a block with every edge
//! rounded, a block hollowed open at the top, a block with a hole through, a revolved stepped ring, a holed block read
//! back from a STEP file, a box mesh and a cylinder mesh recognised into exact faces. Each is built through the port
//! as body [`BASE`], and what a row needs of it - faces, edges, box, volume, mesh - is asked of the kernel, never
//! written by hand, so one row runs on every family alike.

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    Answer, BodyKey, BoxReading, Combine, EdgeChoice, EdgeInfo, ExactFormat, ExchangeSource, ExportNode, ExportTree,
    FaceAxis, FaceInfo, FaceOn, FilletAsk, FilletRadius, HoleAsk, HoleDepth, HoleSite, HoleTool, ImportAsk, Intent,
    KernelRefusal, Landed, LengthUnit, NameId, NeverStop, PrimitiveAsk, PrimitiveShape, Profiles, Question, Recess,
    RecogniseAsk, RevolveAsk, RevolveTurn, ShellAsk, ShellSide, SiteName, SurfaceKind, Way, Work,
};
use qymcad_math::{
    Angle, AxisLine, Box3, Frame3, Length, Placement, Plane, Point2, Point3, Relative, Span3, Unit3, Vec3,
};
use qymcad_mesh::{Built, Mesh, Triangle, VertexIndex};

use super::fixture::{Ask, Kernel, Lands};

/// The body every family lands as.
pub(crate) const BASE: u64 = 1;
/// The first key a family may build its steps under; the rows use keys from 100.
const STEP: u64 = 2;

/// A family of bodies: its name and how it is built as [`BASE`].
#[derive(Clone, Copy)]
pub(crate) struct Family {
    /// The name a fault is reported under.
    pub(crate) name: &'static str,
    /// Builds the body as [`BASE`].
    pub(crate) build: fn(&mut Kernel) -> Result<Landed, KernelRefusal>,
}

/// The block every block-based family starts from: 30 x 20 x 10, a corner at the origin, so no two sides are alike.
fn block(k: &mut Kernel, body: u64) -> Result<Landed, KernelRefusal> {
    let work = crate::contract::fixture::block_at(Vec3 { x: 30.0, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(body, work))
}

/// A primitive of `shape` at the origin as a new body.
pub(crate) fn primitive(shape: PrimitiveShape) -> Work {
    Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody })
}

/// The top face of the block of [`block`] landed as `body`.
fn block_top(k: &Kernel, body: u64) -> NameId {
    k.face(body, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 15.0, y: 10.0, z: 10.0 })
}

/// The holed block: a hole of 6 through the middle of the top of the block.
fn holed(k: &mut Kernel, body: u64) -> Result<Landed, KernelRefusal> {
    block(k, STEP)?;
    let frame = Frame3 { origin: Point3 { x: 15.0, y: 10.0, z: 10.0 }, x: Unit3::X, y: Unit3::Y };
    let tool = HoleTool { diameter: Length::mm(6.0), depth: HoleDepth::ThroughAll, recess: Recess::Plain };
    let work = Work::Hole(HoleAsk { tool, sites: vec![HoleSite { frame, name: SiteName::OnFace }] });
    k.apply(Ask::on(Lands { body, from: STEP }, work, Intent::RemovesVolumeInside))
}

/// A closed box mesh of `size` with a corner at the origin, every triangle wound outward.
pub(crate) fn box_mesh(size: Vec3) -> Mesh {
    let at = |x: f64, y: f64, z: f64| Point3 { x: x * size.x, y: y * size.y, z: z * size.z };
    let verts = vec![
        at(0.0, 0.0, 0.0),
        at(1.0, 0.0, 0.0),
        at(1.0, 1.0, 0.0),
        at(0.0, 1.0, 0.0),
        at(0.0, 0.0, 1.0),
        at(1.0, 0.0, 1.0),
        at(1.0, 1.0, 1.0),
        at(0.0, 1.0, 1.0),
    ];
    let quads: [[u32; 4]; 6] = [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
    let mut triangles = Vec::new();
    for q in quads {
        let corner = |i: usize| VertexIndex::new(q[i]);
        triangles.push(Triangle { corners: [corner(0), corner(1), corner(2)] });
        triangles.push(Triangle { corners: [corner(0), corner(2), corner(3)] });
    }
    Mesh::new(verts, triangles).expect("a box mesh")
}

/// How a ball of a mesh is cut: steps around its axis, and bands from pole to pole.
#[derive(Clone, Copy)]
pub(crate) struct Bands {
    pub(crate) around: u32,
    pub(crate) up: u32,
}

/// A closed ball of `radius` mm as a mesh of `bands`, wound outwards.
pub(crate) fn ball_mesh(radius: f64, bands: Bands) -> Mesh {
    let Bands { around, up } = bands;
    let mut vertices = vec![Point3 { x: 0.0, y: 0.0, z: -radius }];
    for band in 1..up {
        let tilt = std::f64::consts::PI * f64::from(band) / f64::from(up);
        for step in 0..around {
            let turn = TAU * f64::from(step) / f64::from(around);
            let ring = radius * tilt.sin();
            vertices.push(Point3 { x: ring * turn.cos(), y: ring * turn.sin(), z: -radius * tilt.cos() });
        }
    }
    vertices.push(Point3 { x: 0.0, y: 0.0, z: radius });
    let top = 1 + (up - 1) * around;
    let at = |band: u32, step: u32| 1 + (band - 1) * around + step % around;
    let corners = |three: [u32; 3]| Triangle { corners: three.map(VertexIndex::new) };
    let mut triangles = Vec::new();
    for step in 0..around {
        triangles.push(corners([0, at(1, step + 1), at(1, step)]));
        triangles.push(corners([top, at(up - 1, step), at(up - 1, step + 1)]));
    }
    for band in 1..up - 1 {
        for step in 0..around {
            triangles.push(corners([at(band, step), at(band, step + 1), at(band + 1, step)]));
            triangles.push(corners([at(band, step + 1), at(band + 1, step + 1), at(band + 1, step)]));
        }
    }
    Mesh::new(vertices, triangles).expect("a ball of a mesh")
}

/// An open relief of `cells` by `cells` squares of a millimetre, its corners at heights that follow no surface.
pub(crate) fn rough_relief(cells: u32) -> Mesh {
    // the remainders of squares scatter the heights over a millimetre the same way every time: those of a step lie on
    // planes across the whole relief
    relief(cells, &|at| f64::from(at * at % 1009) / 1009.0)
}

/// An open flat sheet of `cells` by `cells` squares of a millimetre at the height of zero: one face, however many its
/// triangles.
pub(crate) fn flat_sheet(cells: u32) -> Mesh {
    relief(cells, &|_| 0.0)
}

/// An open relief of `cells` by `cells` squares of a millimetre, each corner at the `height` of its number, row by row.
fn relief(cells: u32, height: &dyn Fn(u32) -> f64) -> Mesh {
    let across = cells + 1;
    let place = |at: u32| Point3 { x: f64::from(at % across), y: f64::from(at / across), z: height(at) };
    let corners = |three: [u32; 3]| Triangle { corners: three.map(VertexIndex::new) };
    let squares = (0..cells).flat_map(|row| (0..cells).map(move |step| row * across + step));
    let triangles = squares.flat_map(|low| {
        let high = low + across;
        [corners([low, low + 1, high]), corners([low + 1, high + 1, high])]
    });
    Mesh::new((0..across * across).map(place).collect(), triangles.collect()).expect("a relief of a mesh")
}

/// A recognition of `mesh` as a new body.
pub(crate) fn recognised(mesh: Mesh) -> Work {
    recognised_at(mesh, Relative::of(1.0), Length::mm(0.0))
}

/// A recognition of `mesh` as a new body at `tolerance` times the one the mesh gives, and at least `within`.
pub(crate) fn recognised_at(mesh: Mesh, tolerance: Relative, within: Length) -> Work {
    Work::Recognise(RecogniseAsk { mesh: Arc::new(mesh), tolerance, sharp: Angle::degrees(30.0), within })
}

/// The stepped profile the revolved family turns: a ring of 3..8 by 4 under a ring of 3..5 by 8.
fn stepped() -> Profiles {
    let p = |x: f64, y: f64| Point2 { x, y };
    let corners = [p(3.0, 0.0), p(8.0, 0.0), p(8.0, 4.0), p(5.0, 4.0), p(5.0, 12.0), p(3.0, 12.0)];
    let sides: Vec<Curve> = (0..corners.len())
        .map(|i| Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % corners.len()] }))
        .collect();
    Profiles { plane: Frame3::WORLD, regions: vec![encode_curves(&sides)] }
}

/// Every family.
pub(crate) fn families() -> Vec<Family> {
    vec![
        Family { name: "block", build: |k| block(k, BASE) },
        Family {
            name: "cylinder",
            build: |k| {
                let shape = PrimitiveShape::Cylinder { radius: Length::mm(8.0), height: Length::mm(20.0) };
                k.apply(Ask::new_body(BASE, primitive(shape)))
            },
        },
        Family {
            name: "sphere",
            build: |k| k.apply(Ask::new_body(BASE, primitive(PrimitiveShape::Sphere { radius: Length::mm(10.0) }))),
        },
        Family {
            name: "filleted block",
            build: |k| {
                block(k, STEP)?;
                let work = Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Every,
                    radius: FilletRadius::Constant { radius: Length::mm(2.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                });
                k.apply(Ask::on(Lands { body: BASE, from: STEP }, work, Intent::ChangesFaces))
            },
        },
        Family {
            name: "shell",
            build: |k| {
                block(k, STEP)?;
                let open = vec![block_top(k, STEP)];
                let work = Work::Shell(ShellAsk {
                    reach: qymcad_kernel_port::ChainReach::Asked,
                    thickness: Length::mm(2.0),
                    side: ShellSide::Inward,
                    open,
                });
                k.apply(Ask::on(Lands { body: BASE, from: STEP }, work, Intent::RemovesVolumeInside))
            },
        },
        Family { name: "holed block", build: |k| holed(k, BASE) },
        Family {
            name: "revolved ring",
            build: |k| {
                let work = Work::Revolve(RevolveAsk {
                    profiles: stepped(),
                    axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Y },
                    turn: RevolveTurn { angle: Angle::radians(TAU), way: Way::Forward },
                    combine: Combine::NewBody,
                });
                k.apply(Ask::new_body(BASE, work))
            },
        },
        Family {
            name: "holed block read from STEP",
            build: |k| {
                holed(k, STEP + 1)?;
                let tree = ExportTree {
                    nodes: vec![ExportNode {
                        name: String::from("holed"),
                        parent: None,
                        place: Placement::IDENTITY,
                        body: Some(BodyKey::from_bits(STEP + 1)),
                        same_as: None,
                        colour: None,
                        face_colours: vec![],
                    }],
                };
                let bytes = k.session().write(&tree, ExactFormat::Step, LengthUnit::Millimetre).expect("written");
                let read = k
                    .session()
                    .read(&ExchangeSource::Bytes { bytes: Arc::from(bytes) }, ExactFormat::Step, &NeverStop)
                    .expect("read");
                let shape = read.solids.first().expect("a solid").shape.clone();
                let work = Work::LandImport(ImportAsk { shape, scale: Relative::of(1.0) });
                k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(BASE, work) })
            },
        },
        Family {
            name: "recognised box mesh",
            build: |k| {
                let mesh = box_mesh(Vec3 { x: 30.0, y: 20.0, z: 10.0 });
                k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(BASE, recognised(mesh)) })
            },
        },
        Family {
            name: "recognised cylinder mesh",
            build: |k| {
                let shape = PrimitiveShape::Cylinder { radius: Length::mm(8.0), height: Length::mm(20.0) };
                let landed = k.apply(Ask::new_body(STEP, primitive(shape)))?;
                let mesh = landed.built.mesh().clone();
                k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(BASE, recognised(mesh)) })
            },
        },
    ]
}

/// What a row reads of the body it works on, all asked of the kernel.
pub(crate) struct Facts {
    /// The box.
    pub(crate) span: Span3,
    /// The exact volume.
    pub(crate) volume: f64,
    /// The faces.
    pub(crate) faces: Vec<FaceInfo>,
    /// The edges.
    pub(crate) edges: Vec<EdgeInfo>,
    /// The display mesh, its faces under their names.
    pub(crate) built: Built<NameId>,
    /// The axis of every round face, by name.
    pub(crate) axes: HashMap<NameId, AxisLine>,
}

/// The facts of `body`.
pub(crate) fn facts(k: &mut Kernel, body: u64) -> Facts {
    let key = BodyKey::from_bits(body);
    let answer = k.ask(&Question::Bounds { body: key, reading: BoxReading::Exact });
    let Answer::Bounds(Box3::Spanned(span)) = answer else { panic!("a box answered {answer:?}") };
    let faces = k.faces(body);
    let mut axes = HashMap::new();
    for face in faces.iter().filter(|f| f.kind != SurfaceKind::Plane) {
        if let Answer::FaceAxis(FaceAxis::Axis { axis }) =
            k.ask(&Question::FaceAxis { face: FaceOn { body: key, face: face.name } })
        {
            axes.insert(face.name, axis);
        }
    }
    let built = k.session().mesh(key).expect("the display mesh");
    Facts { span, volume: k.volume(body), faces, edges: k.edges(body), built, axes }
}

/// Which way a face looks along a direction.
#[derive(Clone, Copy)]
pub(crate) struct Facing {
    /// The direction.
    pub(crate) normal: Vec3,
}

/// A flat face and a point inside it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FlatFace {
    /// The face.
    pub(crate) name: NameId,
    /// A point of the face away from its rim: the centroid of its largest triangle.
    pub(crate) at: Point3,
    /// Its outward normal.
    pub(crate) normal: Unit3,
    /// Its area.
    pub(crate) area: f64,
}

impl Facts {
    /// The smallest extent of the box: what the sizes of a row are shares of.
    pub(crate) fn size(&self) -> f64 {
        let e = self.span.max - self.span.min;
        e.x.min(e.y).min(e.z)
    }

    /// The centre of the box.
    pub(crate) fn centre(&self) -> Point3 {
        self.span.min.lerp(self.span.max, 0.5)
    }

    /// The largest flat face looking along `facing`, the highest of equal ones.
    pub(crate) fn flat(&self, facing: Facing) -> Option<FlatFace> {
        self.faces
            .iter()
            .filter(|f| f.kind == SurfaceKind::Plane && (f.normal.get() - facing.normal).length() < 1e-6)
            .filter_map(|f| self.flat_face(f.name, f.normal))
            .max_by(|a, b| a.area.total_cmp(&b.area).then(a.at.z.total_cmp(&b.at.z)))
    }

    /// The largest flat face of any direction.
    pub(crate) fn any_flat(&self) -> Option<FlatFace> {
        self.faces
            .iter()
            .filter(|f| f.kind == SurfaceKind::Plane)
            .filter_map(|f| self.flat_face(f.name, f.normal))
            .max_by(|a, b| a.area.total_cmp(&b.area))
    }

    /// The top: the largest face looking up.
    pub(crate) fn top(&self) -> Option<FlatFace> {
        self.flat(Facing { normal: Vec3 { x: 0.0, y: 0.0, z: 1.0 } })
    }

    /// The face of `name` as a flat face, from its triangles.
    fn flat_face(&self, name: NameId, normal: Unit3) -> Option<FlatFace> {
        let face = self.built.faces().iter().find(|f| f.name == name)?;
        let mesh = self.built.mesh();
        let largest = face
            .face
            .triangles()
            .iter()
            .filter_map(|t| mesh.placed(*t))
            .map(qymcad_mesh::Triangle3::facet)
            .max_by(|a, b| a.area.total_cmp(&b.area))?;
        Some(FlatFace { name, at: largest.centroid, normal, area: face.face.area() })
    }

    /// The point of the surface at the centroid of the largest triangle of the whole mesh, and its normal.
    pub(crate) fn surface_point(&self) -> FlatFace {
        let mesh = self.built.mesh();
        self.built
            .faces()
            .iter()
            .flat_map(|f| f.face.triangles().iter().map(move |t| (f.name, *t)))
            .filter_map(|(name, t)| mesh.placed(t).map(|placed| Placed { name, facet: placed.facet() }))
            .filter_map(|p| {
                p.facet.normal.map(|normal| FlatFace { name: p.name, at: p.facet.centroid, normal, area: p.facet.area })
            })
            .max_by(|a, b| a.area.total_cmp(&b.area))
            .expect("a mesh with a triangle of some area")
    }

    /// The sharp edge standing highest, then farthest along X and Y: one edge every family that has one picks alike.
    pub(crate) fn sharp_edge(&self) -> Option<&EdgeInfo> {
        self.sharp_edges().into_iter().max_by(|a, b| {
            let (p, q) = (a.edge.middle, b.edge.middle);
            p.z.total_cmp(&q.z).then(p.x.total_cmp(&q.x)).then(p.y.total_cmp(&q.y))
        })
    }

    /// Every edge whose faces meet at a corner.
    pub(crate) fn sharp_edges(&self) -> Vec<&EdgeInfo> {
        self.edges.iter().filter(|e| e.junction.is_sharp()).collect()
    }

    /// The length of an edge along its laid points.
    pub(crate) fn length(edge: &EdgeInfo) -> f64 {
        edge.polyline.windows(2).map(|w| w[0].distance(w[1])).sum()
    }

    /// A round face whose material is inside its circle (a shaft, not a bore), its axis and radius.
    pub(crate) fn shaft(&self) -> Option<Shaft> {
        self.faces.iter().filter(|f| f.kind == SurfaceKind::Cylinder).find_map(|f| {
            let axis = *self.axes.get(&f.name)?;
            let foot = axis.nearest(f.at);
            let out = f.at - foot;
            (out.dot(f.normal.get()) > 0.0).then(|| Shaft { axis, radius: out.length() })
        })
    }

    /// The round faces whose material is outside their circle: the walls of holes.
    pub(crate) fn bores(&self) -> Vec<NameId> {
        self.faces
            .iter()
            .filter(|f| f.kind == SurfaceKind::Cylinder)
            .filter(|f| {
                self.axes.get(&f.name).is_some_and(|axis| (f.at - axis.nearest(f.at)).dot(f.normal.get()) < 0.0)
            })
            .map(|f| f.name)
            .collect()
    }
}

/// A triangle of a face of the mesh.
struct Placed {
    /// The face.
    name: NameId,
    /// The triangle.
    facet: qymcad_mesh::Facet,
}

/// A round face that is a shaft.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shaft {
    /// Its axis.
    pub(crate) axis: AxisLine,
    /// Its radius.
    pub(crate) radius: f64,
}

/// The frame on a flat face at its point, its normal out of the body.
pub(crate) fn frame_on(face: FlatFace) -> Frame3 {
    Frame3::from_normal(Plane { origin: face.at, normal: face.normal }, Angle::ZERO)
}

/// The frame on a flat face at its point, its normal into the body.
pub(crate) fn frame_into(face: FlatFace) -> Frame3 {
    Frame3::from_normal(Plane { origin: face.at, normal: face.normal.reversed() }, Angle::ZERO)
}
