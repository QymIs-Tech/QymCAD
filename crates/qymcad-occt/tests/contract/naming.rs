//! THE NAMING CONTRACT: the same document gives the same names on every rebuild; an edit renames only what it touched;
//! every face, edge and vertex of a landed body carries a name of its own.

use std::collections::BTreeSet;

use qymcad_curve2::wire::{EdgeRole, ProfileWire, encode};
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_kernel_port::{
    BodyKey, Combine, EdgeChoice, EdgeEnds, EntityKey, FilletAsk, FilletRadius, HoleAsk, HoleDepth, HoleSite, HoleTool,
    Intent, Landed, MeetingEdge, NameId, PickedBy, PickedEdge, PrismAsk, PrismReach, ProfileFrom, Profiles, Recess,
    RoleSources, ShellAsk, ShellSide, SideSource, SiteName, ToolEnds, ToolSpan, VertexName, Work,
};
use qymcad_math::{Frame3, Length, Point2, Point3, Unit3, Vec3};

use super::fixture::{Ask, Kernel, Lands};

mod chains_copies;
mod chains_shapes;
mod chains_shells;
mod every_work;
mod history;
#[expect(
    dead_code,
    reason = "the kit is shared whole by the naming probes and the probe of blends on a seam, and each uses a part of it"
)]
pub(crate) mod kit;
mod picked;
mod recipe;
mod unique;

/// The prism, its fillet, its shell and its hole.
const PRISM: u64 = 1;
/// See [`PRISM`].
const ROUNDED: u64 = 2;
/// See [`PRISM`].
const SHELLED: u64 = 3;
/// See [`PRISM`].
const HOLED: u64 = 4;

/// A 10 square drawn from four sketch entities, each wall named after its entity.
fn drawn_square() -> ProfileWire {
    let corner = |x: f64, y: f64| Point2 { x, y };
    let corners = [corner(0.0, 0.0), corner(10.0, 0.0), corner(10.0, 10.0), corner(0.0, 10.0)];
    let edges: Vec<TaggedEdge<u32>> = (0..4)
        .map(|i| TaggedEdge {
            curve: Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % 4] }),
            tag: u32::try_from(i).expect("four"),
        })
        .collect();
    let outer = Contour::new(edges).expect("a closed square");
    encode(&outer, &[], &|edge: &TaggedEdge<u32>| EdgeRole::Named { face: edge.tag })
}

/// The sources of the walls and the cap of the drawn square.
fn drawn_sources() -> RoleSources {
    let sides = (0..4)
        .map(|i| SideSource { from: ProfileFrom::Sketch(EntityKey::from_bits(100 + i)), piece: 0, cut_by: None })
        .collect();
    RoleSources::Profile { sides, regions: vec![ProfileFrom::Sketch(EntityKey::from_bits(99))] }
}

/// The names a landing shows: its faces and its edges.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    /// The face names.
    faces: BTreeSet<NameId>,
    /// The edge names.
    edges: BTreeSet<NameId>,
}

/// The names of `landed`, each told to be its own.
fn shown(landed: &Landed) -> Shown {
    let faces: Vec<NameId> = landed.built.faces().iter().map(|f| f.name).collect();
    let edges: Vec<NameId> = landed.built.edges().iter().map(|e| e.name).collect();
    let shown = Shown { faces: faces.iter().copied().collect(), edges: edges.iter().copied().collect() };
    assert_eq!(shown.faces.len(), faces.len(), "two faces of one body under one name");
    assert_eq!(shown.edges.len(), edges.len(), "two edges of one body under one name");
    shown
}

/// Whether the document ends with a hole in its bottom.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hole {
    /// It does.
    Drilled,
    /// It does not.
    None,
}

/// The document: a prism of `height`, a fillet of the edge at its top right picked by hand, a shell open at the top,
/// and, when asked, a hole in the bottom. The names each step showed.
fn document(height: f64, hole: Hole) -> Vec<Shown> {
    let mut k = Kernel::new();
    let mut steps = Vec::new();
    let reach = PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(height), ends: ToolEnds::Kept });
    let profiles = Profiles { plane: Frame3::WORLD, regions: vec![drawn_square()] };
    let prism = Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody });
    let ask = Ask { sources: drawn_sources(), ..Ask::new_body(PRISM, prism) };
    steps.push(shown(&k.apply(ask).expect("the prism")));
    let edge = k.edge(PRISM, Point3 { x: 10.0, y: 5.0, z: height });
    let picked = vec![PickedEdge { live: edge, place: 1, by: PickedBy::Name }];
    let fillet = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Constant { radius: Length::mm(1.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    let ask = Ask {
        sources: RoleSources::Blend { picked },
        ..Ask::on(Lands { body: ROUNDED, from: PRISM }, fillet, Intent::ChangesFaces)
    };
    steps.push(shown(&k.apply(ask).expect("the fillet")));
    let top = k.face(ROUNDED, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: height });
    // thinner than the rounding: a wall as thick as the rounding turns its inner face through its axis
    let shell = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: Length::mm(0.5),
        side: ShellSide::Inward,
        open: vec![top],
    });
    steps.push(shown(
        &k.apply(Ask::on(Lands { body: SHELLED, from: ROUNDED }, shell, Intent::RemovesVolumeInside))
            .expect("the shell"),
    ));
    if hole == Hole::Drilled {
        let site = HoleSite {
            frame: Frame3 { origin: Point3 { x: 5.0, y: 5.0, z: 0.0 }, x: Unit3::X, y: Unit3::Y.reversed() },
            name: SiteName::AtPoint { point: EntityKey::from_bits(200) },
        };
        let tool = HoleTool { diameter: Length::mm(2.0), depth: HoleDepth::ThroughAll, recess: Recess::Plain };
        let hole = Work::Hole(HoleAsk { tool, sites: vec![site] });
        steps.push(shown(
            &k.apply(Ask::on(Lands { body: HOLED, from: SHELLED }, hole, Intent::RemovesVolumeInside))
                .expect("the hole"),
        ));
    }
    let _held = k.session().save_bodies(&[BodyKey::from_bits(SHELLED)]).expect("the shell is held");
    steps
}

#[test]
fn two_rebuilds_of_one_document_give_the_same_names() {
    assert_eq!(document(10.0, Hole::None), document(10.0, Hole::None), "a rebuild renamed what nobody touched");
}

#[test]
fn an_edit_of_a_size_renames_nothing() {
    assert_eq!(document(10.0, Hole::None), document(12.0, Hole::None), "a height changed renamed faces or edges");
}

#[test]
fn a_hole_added_renames_no_face_it_did_not_touch() {
    let before = document(10.0, Hole::None);
    let after = document(10.0, Hole::Drilled);
    let shelled = before.last().expect("the shell");
    let holed = after.last().expect("the hole");
    let renamed: BTreeSet<NameId> = shelled.faces.difference(&holed.faces).copied().collect();
    assert!(renamed.is_empty(), "the hole renamed faces it did not make: {renamed:?}");
}

#[test]
fn every_named_edge_lands_with_its_curve_and_the_seam_of_a_cylinder_says_so() {
    let mut k = Kernel::new();
    let shape = qymcad_kernel_port::PrimitiveShape::Cylinder { radius: Length::mm(5.0), height: Length::mm(10.0) };
    let work = Work::Primitive(qymcad_kernel_port::PrimitiveAsk {
        shape,
        placement: qymcad_math::Placement::IDENTITY,
        combine: Combine::NewBody,
    });
    let landed: Landed = k.apply(Ask::new_body(PRISM, work)).expect("a cylinder");
    let edges: Vec<NameId> = landed.built.edges().iter().map(|e| e.name).collect();
    let lines: Vec<NameId> = landed.lines.iter().map(|l| l.name).collect();
    assert_eq!(lines, edges, "every named edge comes with its curve, in the order of the display mesh");
    let seams = landed.lines.iter().filter(|l| l.junction == qymcad_kernel_port::Junction::Seam).count();
    assert_eq!(seams, 1, "the cylinder's side meets itself along one seam");
    for line in landed.lines.iter().filter(|l| l.junction != qymcad_kernel_port::Junction::Seam) {
        assert!(line.points.len() > 2, "a rim is laid through more points than its ends: {:?}", line.points.len());
        let off = line.points.iter().map(|p| (p.x.hypot(p.y) - 5.0).abs()).fold(0.0_f64, f64::max);
        assert!(off < 1e-6, "every point of a rim lies on the circle, {off} off");
    }
}

/// The vertices a landing lists, each checked against the kernel's naming rule and the ends of its edges.
pub(crate) fn listed_vertices(landed: &Landed) -> BTreeSet<NameId> {
    for vertex in &landed.vertices {
        let edges: Vec<NameId> = vertex.edges.iter().map(|m| m.edge).collect();
        let name = VertexName::of_meetings(&vertex.edges, edges);
        assert_eq!(vertex.name, NameId::of_vertex(&name), "a vertex is named by the edges meeting");
        for met in &vertex.edges {
            let edge = landed.built.edges().iter().find(|e| e.name == met.edge).expect("a meeting edge is on the body");
            let ends = [edge.start, edge.end].iter().filter(|p| p.distance(vertex.at) < 1e-9).count();
            let expected = ends_standing(met.ends);
            assert_eq!(ends, expected, "the edge ends at the vertex as many times as it says");
        }
    }
    let names: BTreeSet<NameId> = landed.vertices.iter().map(|v| v.name).collect();
    assert_eq!(names.len(), landed.vertices.len(), "two vertices of one body under one name");
    names
}

/// How many ends of an edge stand at a vertex: one for its start or its finish, two for a closed edge.
fn ends_standing(ends: EdgeEnds) -> usize {
    match ends {
        EdgeEnds::Start | EdgeEnds::Finish => 1,
        EdgeEnds::Both => 2,
    }
}

/// THE TWO POLES OF A SPHERE ARE TWO VERTICES: each stands at one end of the one seam that runs from pole to pole, and
/// is named by that end, so the two wear two names and each stands at its own pole.
#[test]
fn the_two_poles_of_a_sphere_wear_two_names_each_at_its_own_pole() {
    let sphere = Work::Primitive(qymcad_kernel_port::PrimitiveAsk {
        shape: qymcad_kernel_port::PrimitiveShape::Sphere { radius: Length::mm(5.0) },
        placement: qymcad_math::Placement::IDENTITY,
        combine: Combine::NewBody,
    });
    let landed = Kernel::new().apply(Ask::new_body(PRISM, sphere)).expect("the sphere");
    let poles: Vec<_> = landed.vertices.iter().collect();
    assert_eq!(poles.len(), 2, "a sphere has two poles: {:?}", landed.vertices);
    assert_ne!(poles[0].name, poles[1].name, "the two poles wear one name");
    for pole in &poles {
        let [MeetingEdge { edge, ends }] = pole.edges.as_slice() else { panic!("a pole is met by its seam alone") };
        let seam = landed.built.edges().iter().find(|e| e.name == *edge).expect("the seam is on the body");
        let at = match ends {
            EdgeEnds::Start => seam.start,
            EdgeEnds::Finish => seam.end,
            EdgeEnds::Both => panic!("the seam closes at a pole"),
        };
        assert!(at.distance(pole.at) < 1e-9 && (pole.at.z.abs() - 5.0).abs() < 1e-6, "a pole at {:?}", pole.at);
    }
}

#[test]
fn a_landed_body_lists_its_vertices_under_the_kernels_names_and_the_same_on_every_build() {
    struct Row {
        what: &'static str,
        work: fn() -> Work,
        vertices: usize,
        meetings: Vec<usize>,
    }
    let block = || super::fixture::block_work(10.0, Point3::ORIGIN, Combine::NewBody);
    let cylinder = || {
        Work::Primitive(qymcad_kernel_port::PrimitiveAsk {
            shape: qymcad_kernel_port::PrimitiveShape::Cylinder { radius: Length::mm(5.0), height: Length::mm(10.0) },
            placement: qymcad_math::Placement::IDENTITY,
            combine: Combine::NewBody,
        })
    };
    let rows = [
        Row { what: "a block", work: block, vertices: 8, meetings: vec![1; 3] },
        Row { what: "a cylinder", work: cylinder, vertices: 2, meetings: vec![1, 2] },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let first = Kernel::new().apply(Ask::new_body(PRISM, (row.work)())).expect("the first build");
        let again = Kernel::new().apply(Ask::new_body(PRISM, (row.work)())).expect("the second build");
        if first.vertices.len() != row.vertices {
            faults.push(format!("{}: {} vertices, not {}", row.what, first.vertices.len(), row.vertices));
        }
        for vertex in &first.vertices {
            let mut ends: Vec<usize> = vertex.edges.iter().map(|m| ends_standing(m.ends)).collect();
            ends.sort_unstable();
            if ends != row.meetings {
                faults.push(format!("{}: a vertex where {ends:?} meet, not {:?}", row.what, row.meetings));
            }
        }
        let told: BTreeSet<NameId> = first
            .names
            .new_names
            .iter()
            .filter_map(|n| match n {
                qymcad_kernel_port::NewName::Vertex { id, .. } => Some(*id),
                qymcad_kernel_port::NewName::Face { .. } | qymcad_kernel_port::NewName::Edge { .. } => None,
            })
            .collect();
        let names = listed_vertices(&first);
        if !names.is_subset(&told) {
            faults.push(format!("{}: a listed vertex name the table is not told", row.what));
        }
        if names != listed_vertices(&again) {
            faults.push(format!("{}: a second build names its vertices otherwise", row.what));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
