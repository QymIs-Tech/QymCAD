//! THE QUESTION DOOR: every [`Question`] answered of the held shapes, which the bridge never changes (an algorithm
//! that may write into what it is given works on a copy on the C++ side), with the [`Answer`] named after it. Whether
//! a work will build is asked of the trial door, never here.

use std::collections::HashMap;

use qymcad_kernel_port::{
    Answer, BodyKey, BodyKind, BoxReading, Clash, CurvatureStation, EdgeInfo, FaceCurvature, FaceInfo, FirstLeg,
    GeomQuality, InputBody, MeshStep, NameId, Overlap, PlacedBody, Question, RefusalReason, SolidInfo,
};
use qymcad_math::Volume;

use crate::bridge::{
    self, BodyKindOf, BoxMethod, Context, Laying, PlacedPair, PlacedShape, Precision, Refused, Shape, TrianglesHeld,
};
use crate::door::land;
use crate::naming;

/// Two bodies of different parts sharing no more than this are clear of each other, mm^3: what a touching pair
/// shares by the rounding of the common part.
const CLASH_FLOOR: Volume = Volume::mm3(1e-3);

/// What a question is answered with.
pub(super) struct Asking<'a> {
    /// The context of the call.
    pub(super) cx: &'a Context,
    /// The held shapes.
    pub(super) shapes: &'a HashMap<BodyKey, Shape>,
    /// The quality the session lays its meshes at: an export at a deflection asked turns at its angle.
    pub(super) quality: GeomQuality,
}

impl Asking<'_> {
    /// The held body `body`, named as `input` in a refusal.
    fn held(&self, body: BodyKey, input: InputBody) -> Result<&Shape, Refused> {
        self.shapes.get(&body).ok_or_else(|| Refused::of(RefusalReason::BodyNotHeld { input }, "ask/held"))
    }
}

/// The answer of `question`.
pub(super) fn answer(asking: &Asking<'_>, question: &Question) -> Result<Answer, Refused> {
    let cx = asking.cx;
    let asked = |body: BodyKey| asking.held(body, InputBody::Asked);
    Ok(match question {
        Question::Clashes { bodies } => Answer::Clashes(clashes(asking, bodies)?),
        Question::FaceAxis { face } => Answer::FaceAxis(bridge::face_axis(cx, asked(face.body)?, face.face)?),
        Question::Edges { body } => Answer::Edges(edges(cx, asked(*body)?)?),
        Question::FaceEdges { face } => {
            let labels = bridge::face_edges(cx, asked(face.body)?, face.face)?;
            Answer::FaceEdges(labels.into_iter().filter_map(bridge::Label::name).collect())
        }
        Question::BlendChain { body, edges, chain } => {
            let labels = bridge::blend_chain(cx, asked(*body)?, edges, *chain)?;
            Answer::BlendChain(labels.into_iter().filter_map(bridge::Label::name).collect())
        }
        Question::BlendRibbon { body, edge, radius, stations } => {
            Answer::BlendRibbon(bridge::blend_ribbon(cx, asked(*body)?, *edge, *radius, *stations)?)
        }
        Question::EdgeCurvature { body, edge, stations } => Answer::EdgeCurvature(
            bridge::edge_curvature(cx, asked(*body)?, *edge, *stations)?.into_iter().map(station_of).collect(),
        ),
        Question::ChamferLegs { body, ask } => Answer::ChamferLegs(
            crate::ops::chamfer_legs(cx, asked(*body)?, ask)?
                .into_iter()
                .map(|row| FirstLeg {
                    edge: row.edge,
                    at: row.at,
                    into: row.into,
                    along: row.along,
                    face: row.face.and_then(bridge::Label::name),
                })
                .collect(),
        ),
        Question::Validity { body } => Answer::Validity(bridge::validity(cx, asked(*body)?)?),
        Question::Volume { body } => Answer::Volume(bridge::volume(cx, asked(*body)?, Precision::Exact)?),
        Question::Solids { body } => Answer::Solids(
            bridge::solids(cx, asked(*body)?)?
                .into_iter()
                .map(|s| SolidInfo { centre: s.centre, volume: s.volume, mark: s.mark })
                .collect(),
        ),
        Question::SolidCount { body } => Answer::SolidCount(bridge::kind(cx, asked(*body)?)?.solids),
        Question::Tolerance { body } => Answer::Tolerance(bridge::tolerance(cx, asked(*body)?)?),
        Question::Faces { body } => Answer::Faces(face_infos(bridge::faces(cx, asked(*body)?)?)),
        Question::Topology { body } => Answer::Topology(bridge::kind(cx, asked(*body)?)?.counts),
        Question::Kind { body } => match bridge::kind(cx, asked(*body)?)?.body {
            BodyKindOf::Solid => Answer::Kind(BodyKind::Solid),
            BodyKindOf::Sheet => Answer::Kind(BodyKind::Sheet),
            BodyKindOf::Empty => return Err(Refused::of(RefusalReason::EmptyResult, "ask/kind")),
        },
        Question::Bounds { body, reading } => {
            let method = match reading {
                BoxReading::Exact => BoxMethod::Exact,
                BoxReading::Poles => BoxMethod::Poles,
                BoxReading::MadeFaces => BoxMethod::NewFaces,
            };
            Answer::Bounds(bridge::bounds(cx, asked(*body)?, method)?)
        }
        Question::BlendKept { source, made, reach } => {
            let source = asking.held(*source, InputBody::Source)?;
            bridge::kept_in(cx, bridge::BlendPair { source, made: asked(*made)? }, *reach)?;
            Answer::BlendKept
        }
        Question::Marks { body } => Answer::Marks(bridge::marks(cx, asked(*body)?)?),
        Question::ExportMesh { body, deflection } => {
            let shape = asked(*body)?;
            // the deflection the export asks for, at the angle of the density the bodies are drawn at
            let step = MeshStep { deflection: *deflection, angle: asking.quality.angle() };
            // on a copy without them: the triangles the body is drawn by stay on it, for a move of it carries them, and
            // a solid of a mesh is exported by its faces laid anew, not by the triangles it came with
            let own = shape.copy(cx, TrianglesHeld::Dropped)?;
            Answer::ExportMesh(land::named(&land::display(cx, &own, Laying::anew(step))?)?)
        }
    })
}

/// A station of an edge as the port says it: each face by its name.
fn station_of(row: bridge::CurvatureRow) -> CurvatureStation {
    let side = |face: bridge::FaceCurvatureRow| FaceCurvature {
        face: face.face.and_then(bridge::Label::name),
        curvature: face.curvature,
    };
    CurvatureStation { at: row.at, across: row.across, first: side(row.first), second: side(row.second) }
}

/// The pairs of bodies of different parts that go into each other by more than [`CLASH_FLOOR`]. Bodies of one part
/// overlap as they are made and are not asked about. A pair the kernel cannot measure is told too: "could not measure"
/// is not "clear of each other", and taking it for the second is how a part ends up inside another with nothing said.
fn clashes(asking: &Asking<'_>, bodies: &[PlacedBody]) -> Result<Vec<Clash>, Refused> {
    let mut out = Vec::new();
    for (i, first) in bodies.iter().enumerate() {
        for second in bodies.iter().skip(i + 1) {
            if first.part == second.part {
                continue;
            }
            let pair = PlacedPair {
                first: PlacedShape { shape: asking.held(first.body, InputBody::Asked)?, place: first.place },
                second: PlacedShape { shape: asking.held(second.body, InputBody::Asked)?, place: second.place },
            };
            let overlap = match bridge::interference(asking.cx, pair)? {
                None => Some(Overlap::Unmeasured),
                Some(volume) if volume.mm3 > CLASH_FLOOR.mm3 => Some(Overlap::Volume { volume }),
                Some(_) => None,
            };
            if let Some(overlap) = overlap {
                out.push(Clash { first: first.body, second: second.body, overlap });
            }
        }
    }
    Ok(out)
}

/// The edges of a body with all the kernel knows of them; an edge with no name (an edge of no face) is not told.
fn edges(cx: &Context, shape: &Shape) -> Result<Vec<EdgeInfo>, Refused> {
    let list = bridge::edges(cx, shape)?;
    let vertices = naming::vertices_of_no_document(&land::meetings(&list));
    let vertex = |at: Option<u32>| -> Option<NameId> { vertices.get(usize::try_from(at?).ok()?).copied().flatten() };
    Ok(list
        .edges
        .iter()
        .filter_map(|row| {
            Some(EdgeInfo {
                edge: land::mesh_edge(row, row.label.name()?)?,
                start_vertex: vertex(row.start_vertex),
                end_vertex: vertex(row.end_vertex),
                junction: row.junction,
                polyline: row.polyline.clone(),
            })
        })
        .collect())
}

/// THE FACES OF A SHAPE AS THE PORT NAMES THEM: every row the bridge read that carries a name, as a [`FaceInfo`] - the
/// one reading of the faces for a question on a held body and for a shape drawn.
pub(crate) fn face_infos(rows: Vec<bridge::FaceRow>) -> Vec<FaceInfo> {
    rows.into_iter()
        .filter_map(|f| {
            Some(FaceInfo {
                name: f.label.name()?,
                kind: f.kind,
                at: f.at,
                normal: f.normal,
                surface_normal: f.surface_normal,
                axis: f.axis,
            })
        })
        .collect()
}
