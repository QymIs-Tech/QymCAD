//! Where regions meet: the corners and the edges of the faces a recognition hands out. Every answer is known before the
//! mesh is read: a cube of 100 has 8 corners and 12 edges 100 long, each face one loop turning anticlockwise seen from
//! outside round 10 000 mm^2; a washer has 4 round edges and no corner, each flat side turning about its outer edge
//! and against its hole; a bar with every edge rounded has 24 corners and 48 edges; a cube whose corners the mesh
//! pushed off within the tolerance has them back where its faces meet. On every one, each edge is run once each way by
//! the loops of its two faces, and each corner lies on the surface of every face its edges part.

use core::f64::consts::PI;

use qymcad_math::Point3;
use qymcad_meshfit::{
    EdgeEnds, EdgeSide, Facing, RecogniseSettings, RecognisedFace, RecognisedSurface, Recognition, SurfaceFace, Way,
};

use crate::shapes::{CUBE_SIDE, GridCube, gridded_cube, off, recognised, rounded_bar, washer};
use crate::specimens::Soup;

/// How often the loops run an edge each way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Ways {
    along: u32,
    against: u32,
}

/// A mesh recognised, with the distance tolerance it ran with.
struct Found {
    recognition: Recognition,
    tolerance: f64,
}

fn recognition_of(soup: &Soup) -> Found {
    let mesh = soup.mesh().expect("a generated mesh");
    let settings = RecogniseSettings::default();
    let tolerance = settings.tolerance(&mesh).distance().mm;
    Found { recognition: recognised(soup, &settings).expect("a recognition"), tolerance }
}

/// The faces of a recognition that lie on a surface.
fn surface_faces(r: &Recognition) -> impl Iterator<Item = &SurfaceFace> {
    r.faces.iter().filter_map(|face| match face {
        RecognisedFace::Surface(face) => Some(face.as_ref()),
        RecognisedFace::Mesh(_) => None,
    })
}

/// Every edge is run once each way by the loops of the two faces it parts; every corner lies on the surface of every
/// face whose edge ends in it.
fn well_formed(name: &str, found: &Found) -> Vec<String> {
    let r = &found.recognition;
    let mut out = Vec::new();
    let mut ways = vec![Ways::default(); r.edges.len()];
    for used in surface_faces(r).flat_map(|face| face.loops.iter()).flat_map(|l| l.uses.iter()) {
        if let Some(slot) = ways.get_mut(used.edge) {
            match used.way {
                Way::Along => slot.along += 1,
                Way::Against => slot.against += 1,
            }
        }
    }
    let once = Ways { along: 1, against: 1 };
    for (edge, run) in ways.iter().enumerate().filter(|(_, run)| **run != once) {
        out.push(format!("{name}: edge {edge} run {run:?}"));
    }
    let surface_of =
        |f: usize| if let Some(RecognisedFace::Surface(face)) = r.faces.get(f) { Some(&face.surface) } else { None };
    for edge in &r.edges {
        let EdgeEnds::Between { start, end } = edge.ends else { continue };
        let mut faces = vec![edge.left];
        if let EdgeSide::Face(right) = edge.right {
            faces.push(right);
        }
        for v in [start, end] {
            let Some(p) = r.vertices.get(v) else { continue };
            for f in &faces {
                let away = surface_of(*f).and_then(|s| off(s, *p));
                if away.is_some_and(|d| d > found.tolerance) {
                    out.push(format!("{name}: corner {v} at {p:?} lies {away:?} off face {f}"));
                }
            }
        }
    }
    out
}

/// The area each loop of plane face `face` encloses, signed by how it turns about the face's outward normal:
/// positive anticlockwise seen from outside.
fn loop_areas(r: &Recognition, face: usize) -> Vec<f64> {
    let Some(RecognisedFace::Surface(face)) = r.faces.get(face) else { return Vec::new() };
    let RecognisedSurface::Plane(plane) = &face.surface else { return Vec::new() };
    let normal = if face.facing == Facing::Out { plane.normal } else { plane.normal.reversed() };
    face.loops
        .iter()
        .map(|l| {
            let mut points: Vec<Point3> = Vec::new();
            for used in &l.uses {
                let Some(edge) = r.edges.get(used.edge) else { continue };
                match used.way {
                    Way::Along => points.extend(edge.points.iter().copied()),
                    Way::Against => points.extend(edge.points.iter().rev().copied()),
                }
            }
            let twice: f64 = points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .map(|(a, b)| a.to_vec().cross(b.to_vec()).dot(normal.get()))
                .sum();
            twice / 2.0
        })
        .collect()
}

/// The faces of a recognition that lie on planes, by place.
fn planes(r: &Recognition) -> Vec<usize> {
    let on_plane = |face: &RecognisedFace| matches!(face, RecognisedFace::Surface(face) if matches!(face.surface, RecognisedSurface::Plane(_)));
    r.faces.iter().enumerate().filter(|(_, face)| on_plane(face)).map(|(f, _)| f).collect()
}

/// How near a coordinate stands to an end of the cube to be taken at it, mm.
#[derive(Clone, Copy)]
struct Within {
    mm: f64,
}

/// Whether `c` is 0 or the cube's side, within `within`.
fn at_cube_end(c: f64, within: Within) -> bool {
    c.abs() < within.mm || (c - CUBE_SIDE).abs() < within.mm
}

#[test]
fn a_cube_has_eight_corners_and_twelve_edges() {
    let mut failures = Vec::new();
    for cells in [1, 10] {
        let name = format!("cube of {cells} x {cells}");
        let found = recognition_of(&gridded_cube(GridCube { cells, push: 0.0, dent: 0.0 }));
        let r = &found.recognition;
        if r.faces.len() != 6 || r.vertices.len() != 8 || r.edges.len() != 12 {
            failures.push(format!(
                "{name}: {} faces, {} corners, {} edges",
                r.faces.len(),
                r.vertices.len(),
                r.edges.len()
            ));
        }
        for p in &r.vertices {
            if !(at_cube_end(p.x, Within { mm: 1e-6 })
                && at_cube_end(p.y, Within { mm: 1e-6 })
                && at_cube_end(p.z, Within { mm: 1e-6 }))
            {
                failures.push(format!("{name}: a corner at {p:?}, not a corner of the cube"));
            }
        }
        for edge in &r.edges {
            let EdgeEnds::Between { start, end } = edge.ends else {
                failures.push(format!("{name}: an edge of the cube without ends"));
                continue;
            };
            let Some(a) = r.vertices.get(start) else { continue };
            let Some(z) = r.vertices.get(end) else { continue };
            let length = a.distance(*z);
            if (length - CUBE_SIDE).abs() > 0.01 {
                failures.push(format!("{name}: an edge {length} long"));
            }
            if edge.points.iter().any(|q| (a.distance(*q) + q.distance(*z) - length).abs() > 1e-6) {
                failures.push(format!("{name}: a point of the edge {a:?} - {z:?} lies off its straight line"));
            }
        }
        for f in planes(r) {
            let areas = loop_areas(r, f);
            if areas.len() != 1 || areas.iter().any(|a| (a - CUBE_SIDE * CUBE_SIDE).abs() > 0.01) {
                failures.push(format!("{name}: face {f} encloses {areas:?}, not 10000 turning anticlockwise"));
            }
        }
        for face in surface_faces(r).filter(|f| f.loops.len() != 1 || f.loops.iter().any(|l| l.uses.len() != 4)) {
            failures.push(format!("{name}: a face bounded by {:?}", face.loops));
        }
        failures.extend(well_formed(&name, &found));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_washer_has_four_round_edges_and_no_corner() {
    let found = recognition_of(&washer(0.01));
    let r = &found.recognition;
    let mut failures = Vec::new();
    if r.faces.len() != 4 || !r.vertices.is_empty() || r.edges.len() != 4 {
        failures.push(format!(
            "washer: {} faces, {} corners, {} edges",
            r.faces.len(),
            r.vertices.len(),
            r.edges.len()
        ));
    }
    for edge in &r.edges {
        if edge.ends != EdgeEnds::Closed {
            failures.push(format!("washer: a round edge with ends {:?}", edge.ends));
        }
        let Some(first) = edge.points.first() else { continue };
        let height = first.z;
        let reach = first.x.hypot(first.y);
        let height_fine = height.abs() < 1e-6 || (height - 4.0).abs() < 1e-6;
        let reach_fine = (reach - 5.0).abs() < 0.01 || (reach - 10.0).abs() < 0.01;
        let on_circle =
            edge.points.iter().all(|q| (q.z - height).abs() < 1e-6 && (q.x.hypot(q.y) - reach).abs() < 0.01);
        if !(height_fine && reach_fine && on_circle) {
            failures.push(format!("washer: a round edge at z = {height}, r = {reach}, its points on it: {on_circle}"));
        }
    }
    // a flat side turns anticlockwise about its outer edge and clockwise about its hole
    let hole = PI * 25.0;
    let outer = PI * 100.0;
    for f in planes(r) {
        let mut areas = loop_areas(r, f);
        areas.sort_by(f64::total_cmp);
        let fine = areas.len() == 2
            && areas.first().is_some_and(|a| (a + hole).abs() < 0.01 * hole)
            && areas.last().is_some_and(|a| (a - outer).abs() < 0.01 * outer);
        if !fine {
            failures.push(format!("washer: the flat side {f} encloses {areas:?}, not -{hole:.1} and {outer:.1}"));
        }
    }
    for face in surface_faces(r).filter(|f| f.loops.len() != 2) {
        failures.push(format!("washer: a face bounded by {} loops, not a ring between two edges", face.loops.len()));
    }
    failures.extend(well_formed("washer", &found));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_rounded_bar_has_its_corners_where_the_roundings_meet() {
    let mut failures = Vec::new();
    for deflection in [0.1, 0.02] {
        let name = format!("rounded bar at {deflection}");
        let found = recognition_of(&rounded_bar(deflection));
        let r = &found.recognition;
        if r.faces.len() != 26 || r.vertices.len() != 24 || r.edges.len() != 48 {
            failures.push(format!(
                "{name}: {} faces, {} corners, {} edges",
                r.faces.len(),
                r.vertices.len(),
                r.edges.len()
            ));
        }
        for face in surface_faces(r).filter(|f| f.loops.len() != 1) {
            failures.push(format!("{name}: a face with {} loops", face.loops.len()));
        }
        failures.extend(well_formed(&name, &found));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A CORNER THE MESH PUTS OFF ITS FACES STANDS WHERE THE FACES MEET. The cube of 100 drawn 10 x 10, its eight corners
/// pushed 0.001 out along the diagonal - within the tolerance, the way a text STL rounds them: every corner found lies
/// within 0.0001 of the true one, where the mesh put it 0.00058 off along every axis.
#[test]
fn a_corner_off_its_faces_is_placed_where_they_meet() {
    let push = 1e-3;
    let found = recognition_of(&gridded_cube(GridCube { cells: 10, push, dent: 0.0 }));
    let r = &found.recognition;
    let mut failures = Vec::new();
    if r.faces.len() != 6 || r.vertices.len() != 8 || r.edges.len() != 12 {
        failures.push(format!(
            "pushed cube: {} faces, {} corners, {} edges",
            r.faces.len(),
            r.vertices.len(),
            r.edges.len()
        ));
    }
    for p in &r.vertices {
        if !(at_cube_end(p.x, Within { mm: push / 10.0 })
            && at_cube_end(p.y, Within { mm: push / 10.0 })
            && at_cube_end(p.z, Within { mm: push / 10.0 }))
        {
            failures.push(format!("pushed cube: a corner at {p:?}, more than {} off the true one", push / 10.0));
        }
    }
    failures.extend(well_formed("pushed cube", &found));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
