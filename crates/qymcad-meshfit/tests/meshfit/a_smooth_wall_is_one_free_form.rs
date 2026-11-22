//! A SMOOTH WALL IS ONE FREE FORM: a bicubic B-spline fitted to the whole wall, every corner of it near the surface,
//! with a modest net of poles - not a mosaic of primitives lying on it strip by strip (a smooth handle came back as
//! 1 887 strips of cylinders). A saddle, a wave and the side of a loft as open sheets each come back one spline face;
//! the vaulted box comes back its five planes and one spline top, every edge run by both its faces.

use qymcad_math::Point3;
use qymcad_meshfit::{RecogniseSettings, RecognisedFace, RecognisedSurface, SurfaceKind};

use crate::shapes::{recognised, sheet, vaulted_box};
use crate::specimens::Soup;

/// The most poles a wall is given: 21 across in each direction. Past that it is a mosaic of spans, not one wall.
const MOST_POLES: usize = 441;

/// A smooth sheet, and how near its corners must lie to the spline beyond the distance tolerance: the sag of the
/// triangles' chords off the wall, which the fit is let off by - 0.0022 mm on the saddle's cells of 0.67 mm at a
/// curvature of 0.02, 0.0057 mm on the wave's of 0.86 mm at 0.031.
struct Row {
    name: &'static str,
    soup: Soup,
    sag: f64,
}

fn rows() -> [Row; 3] {
    let saddle = |p: Point3| 0.01 * (p.x * p.x - p.y * p.y);
    let wave = |p: Point3| 2.0 * (p.x / 8.0).sin() * (p.y / 10.0).cos();
    // the side of a smooth loft: bent one way only, its radius running slowly across it - 46 mm across, it is seven
    // strips of cylinders, which a gate of eight left seven faces
    let loft_side = |p: Point3| p.x * p.x / 117.0 + 1.2e-5 * p.x * p.x * p.x;
    [
        Row { name: "saddle", soup: sheet(20.0, 60, &saddle), sag: 0.003 },
        Row { name: "wave", soup: sheet(30.0, 70, &wave), sag: 0.006 },
        Row { name: "side of a loft", soup: sheet(23.0, 80, &loft_side), sag: 0.003 },
    ]
}

#[test]
fn a_smooth_sheet_is_one_spline_face_near_every_corner() {
    let mut failures = Vec::new();
    for row in rows() {
        let mesh = row.soup.mesh().expect("a generated mesh");
        let settings = RecogniseSettings::default();
        let within = settings.tolerance(&mesh).distance().mm + row.sag;
        let found = match recognised(&row.soup, &settings) {
            Ok(found) => found,
            Err(why) => {
                failures.push(format!("{}: {why}", row.name));
                continue;
            }
        };
        let spline = match found.faces.as_slice() {
            [RecognisedFace::Surface(face)] => match &face.surface {
                RecognisedSurface::Spline(spline) => Some(spline),
                other @ (RecognisedSurface::Plane(_)
                | RecognisedSurface::Cylinder(_)
                | RecognisedSurface::Cone(_)
                | RecognisedSurface::Sphere(_)
                | RecognisedSurface::Torus(_)
                | RecognisedSurface::Helix(_)
                | RecognisedSurface::RoundHelix(_)
                | RecognisedSurface::Coil(_)
                | RecognisedSurface::Free(_)) => {
                    failures.push(format!("{}: one face on {:?}, not a spline", row.name, other.kind()));
                    None
                }
            },
            faces => {
                let kinds: Vec<Option<SurfaceKind>> = faces.iter().map(RecognisedFace::kind).collect();
                failures.push(format!("{}: {} faces {kinds:?}, not one wall", row.name, faces.len()));
                None
            }
        };
        let Some(spline) = spline else { continue };
        let worst = row.soup.points.iter().map(|p| p.distance(spline.at(spline.param_of(*p)))).fold(0.0, f64::max);
        if worst > within {
            failures.push(format!("{}: a corner stands {worst} off the spline, past {within}", row.name));
        }
        if spline.poles().len() > MOST_POLES {
            failures.push(format!("{}: {} poles - a mosaic of spans", row.name, spline.poles().len()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The vaulted box is six faces - five planes and the vault on one spline - and every edge between them is run by
/// both its faces: a closed recognition for the kernel to sew.
#[test]
fn a_vaulted_box_is_five_planes_and_one_spline_top() {
    let found = recognised(&vaulted_box(60), &RecogniseSettings::default()).expect("a recognition");
    let planes = found.faces.iter().filter(|f| f.kind() == Some(SurfaceKind::Plane)).count();
    let splines = found
        .faces
        .iter()
        .filter(|f| matches!(f, RecognisedFace::Surface(face) if matches!(face.surface, RecognisedSurface::Spline(_))))
        .count();
    assert!(
        found.faces.len() == 6 && planes == 5 && splines == 1,
        "the vaulted box: {:?}",
        found.faces.iter().map(RecognisedFace::kind).collect::<Vec<_>>()
    );
    let mut uses = vec![0_u32; found.edges.len()];
    for face in &found.faces {
        if let RecognisedFace::Surface(face) = face {
            for used in face.loops.iter().flat_map(|l| l.uses.iter()) {
                if let Some(count) = uses.get_mut(used.edge) {
                    *count += 1;
                }
            }
        }
    }
    let once_each_side = uses.iter().all(|count| *count == 2);
    assert!(once_each_side && found.broken_walks == 0, "edge uses {uses:?}, {} walks cut short", found.broken_walks);
}
