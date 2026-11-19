//! The reading of cylindrical faces the generated tubes of `tests/cylinders.rs` do not make: a lone wall wound out
//! (a shaft) or in (a bore), half of one, one turned 90 deg about X and moved away with its axis given either way, a
//! cone told from a cylinder by the spread of its radius, the way along read from the picked face whichever way the
//! axis was given, and the side of the body counted over the mesh while the way along follows the face (a boss on a
//! plate).

use qymcad_math::{Affine3, Angle, AxisLine, Length, Matrix3, Point3, Rotation3, Unit3, Vec3};
use qymcad_mesh::cylinders::{Around, CylinderReading, CylinderRefusal, CylinderSide, analyse};
use qymcad_mesh::{Mesh, TriangleIndex};

use crate::joined::joined;
use crate::walls::{Facing, Wall};

/// Every triangle of a mesh.
fn every(mesh: &Mesh) -> Vec<TriangleIndex> {
    mesh.triangle_indices().collect()
}

/// A straight wall about Z from z = 0: its radius, height and corners around.
#[derive(Clone, Copy)]
struct Straight {
    radius: f64,
    height: f64,
    segments: u32,
}

/// The open wall of `s` in one band, facing `facing`.
fn wall(s: Straight, facing: Facing) -> Mesh {
    Wall { bottom: s.radius, top: s.radius, height: s.height, segments: s.segments, bands: 1, facing }.mesh()
}

/// The axis along `direction` through `origin`.
fn axis(origin: Point3, direction: Unit3) -> AxisLine {
    AxisLine { origin, direction }
}

/// The mesh moved by `shift`.
fn shifted(mesh: &Mesh, shift: Vec3) -> Mesh {
    mesh.transformed(Affine3 { linear: Matrix3::IDENTITY, shift }).expect("a mesh moved")
}

/// A picked face and what its reading must say.
struct Picked {
    name: &'static str,
    mesh: Mesh,
    triangles: Vec<TriangleIndex>,
    axis: AxisLine,
    side: CylinderSide,
    along: Unit3,
    radius: f64,
}

/// A wall of radius 10 and height 20 cut to the triangles whose centroid lies at x > 0.
fn half(facing: Facing) -> Picked {
    let mesh = wall(Straight { radius: 10.0, height: 20.0, segments: 64 }, facing);
    let triangles = mesh.triangle_indices().filter(|t| mesh.placed(*t).is_some_and(|p| p.centroid().x > 0.0)).collect();
    let side = match facing {
        Facing::Out => CylinderSide::Shaft,
        Facing::In => CylinderSide::Hole,
    };
    Picked { name: "", mesh, triangles, axis: axis(Point3::ORIGIN, Unit3::Z), side, along: Unit3::Z, radius: 10.0 }
}

/// The shaft of radius 8 and height 40 turned 90 deg about X (its axis then runs along -Y) and moved to
/// (100, 50, -20), with its axis given along `given`.
fn turned_shaft(given: Unit3) -> Picked {
    let linear = Rotation3::about(Unit3::X, Angle::degrees(90.0)).matrix();
    let at = Vec3 { x: 100.0, y: 50.0, z: -20.0 };
    let upright = wall(Straight { radius: 8.0, height: 40.0, segments: 48 }, Facing::Out);
    let mesh = upright.transformed(Affine3 { linear, shift: at }).expect("a placed wall");
    let triangles = every(&mesh);
    Picked {
        name: "",
        mesh,
        triangles,
        axis: axis(Point3::from_vec(at), given),
        side: CylinderSide::Shaft,
        along: Unit3::Y.reversed(),
        radius: 8.0,
    }
}

/// A rim of the wall of radius 10 from z = 0 to 40: its height, the way its axis is given, and the way the reading
/// must run along.
#[derive(Clone, Copy)]
struct Rim {
    z: f64,
    given: Unit3,
    along: Unit3,
}

fn from_rim(rim: Rim) -> Picked {
    let mesh = wall(Straight { radius: 10.0, height: 40.0, segments: 48 }, Facing::Out);
    let triangles = every(&mesh);
    let axis = axis(Point3 { x: 0.0, y: 0.0, z: rim.z }, rim.given);
    Picked { name: "", mesh, triangles, axis, side: CylinderSide::Shaft, along: rim.along, radius: 10.0 }
}

fn picked() -> Vec<Picked> {
    let up = Unit3::Z;
    let down = up.reversed();
    let thirty = Straight { radius: 15.0, height: 100.0, segments: 64 };
    let shaft = wall(thirty, Facing::Out);
    let bore = wall(thirty, Facing::In);
    let shaft_all = every(&shaft);
    let bore_all = every(&bore);
    vec![
        Picked {
            name: "a whole shaft of diameter 30",
            mesh: shaft,
            triangles: shaft_all,
            axis: axis(Point3::ORIGIN, up),
            side: CylinderSide::Shaft,
            along: up,
            radius: 15.0,
        },
        Picked {
            name: "a whole bore of diameter 30",
            mesh: bore,
            triangles: bore_all,
            axis: axis(Point3::ORIGIN, up),
            side: CylinderSide::Hole,
            along: up,
            radius: 15.0,
        },
        Picked { name: "a shaft turned and moved, axis along -Y", ..turned_shaft(Unit3::Y.reversed()) },
        Picked { name: "a shaft turned and moved, axis given along +Y", ..turned_shaft(Unit3::Y) },
        Picked { name: "half a shaft", ..half(Facing::Out) },
        Picked { name: "half a bore", ..half(Facing::In) },
        Picked {
            name: "from the top rim, axis up: the way runs down",
            ..from_rim(Rim { z: 40.0, given: up, along: down })
        },
        Picked {
            name: "from the top rim, axis down: the way runs down",
            ..from_rim(Rim { z: 40.0, given: down, along: down })
        },
        Picked {
            name: "from the bottom rim, axis down: the way runs up",
            ..from_rim(Rim { z: 0.0, given: down, along: up })
        },
    ]
}

/// What is wrong with a reading of a picked face, if anything.
fn picked_faults(row: &Picked, got: Result<CylinderReading, CylinderRefusal>) -> Option<String> {
    let reading = match got {
        Ok(reading) => reading,
        Err(why) => return Some(format!("{}: refused {why:?}", row.name)),
    };
    let fine = reading.side == row.side
        && reading.along.get().dot(row.along.get()) > 1.0 - 1e-9
        && (reading.radius.mm - row.radius).abs() < 1e-6;
    (!fine).then(|| format!("{}: {reading:?}", row.name))
}

#[test]
fn every_picked_face_reads_its_side_and_its_way_along() {
    let mut failures = Vec::new();
    for row in picked() {
        let got = analyse(&row.mesh, Around::Face { triangles: &row.triangles, axis: row.axis });
        failures.extend(picked_faults(&row, got));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// How far a radius may spread over a face, as a share of it.
#[derive(Clone, Copy, Debug)]
enum Spread {
    /// Under this: a cylinder.
    Under(f64),
    /// Over it: a cone, a chamfer.
    Over(f64),
}

/// A wall, the mean radius it must read and how near, and its spread.
struct Round {
    name: &'static str,
    wall: Wall,
    radius: f64,
    within: f64,
    spread: Spread,
}

/// The released oracle: a cylinder R12 reads 12 within 0.05 and spreads under 0.01; a cone from R12 to R8 reads
/// about 10 and spreads over 0.3 (0.4 by the corners); a 1 mm chamfer on diameter 20 spreads over 0.08 (0.105).
#[test]
fn a_cone_is_told_from_a_cylinder_by_the_spread_of_its_radius() {
    let cylinder = Wall { bottom: 12.0, top: 12.0, height: 40.0, segments: 64, bands: 1, facing: Facing::Out };
    let rows = [
        Round { name: "cylinder R12", wall: cylinder, radius: 12.0, within: 0.05, spread: Spread::Under(0.01) },
        Round {
            name: "cone R12 -> R8",
            wall: Wall { top: 8.0, height: 4.0, ..cylinder },
            radius: 10.0,
            within: 0.6,
            spread: Spread::Over(0.3),
        },
        Round {
            name: "a 1 mm chamfer on diameter 20",
            wall: Wall { bottom: 10.0, top: 9.0, height: 1.0, ..cylinder },
            radius: 9.5,
            within: 0.6,
            spread: Spread::Over(0.08),
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let mesh = row.wall.mesh();
        let all = every(&mesh);
        match analyse(&mesh, Around::Face { triangles: &all, axis: axis(Point3::ORIGIN, Unit3::Z) }) {
            Ok(got) => {
                let spread_fits = match row.spread {
                    Spread::Under(most) => got.spread.share < most,
                    Spread::Over(least) => got.spread.share > least,
                };
                if (got.radius.mm - row.radius).abs() >= row.within || !spread_fits {
                    failures.push(format!("{}: radius {}, spread {}", row.name, got.radius.mm, got.spread.share));
                }
            }
            Err(why) => failures.push(format!("{}: refused {why:?}", row.name)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_face_of_no_triangles_is_refused() {
    let mesh = wall(Straight { radius: 5.0, height: 10.0, segments: 16 }, Facing::Out);
    let got = analyse(&mesh, Around::Face { triangles: &[], axis: axis(Point3::ORIGIN, Unit3::Z) });
    assert_eq!(got.err(), Some(CylinderRefusal::TooFewTriangles { found: 0 }));
}

/// A rim of radius 10 at the origin and the side of its plane the body must be read on.
struct Material {
    name: &'static str,
    mesh: Mesh,
    given: Unit3,
    into: Unit3,
}

/// A boss of radius 5 from z = 0 to 10 standing on a plate: a wall of radius 40 from z = -5 to 0 in 19 bands of
/// 200, so 3800 vertices lie below the boss's foot against 48 above it. The boss's 96 triangles come first.
fn boss_on_plate() -> Mesh {
    let boss = wall(Straight { radius: 5.0, height: 10.0, segments: 48 }, Facing::Out);
    let plate = Wall { bottom: 40.0, top: 40.0, height: 5.0, segments: 200, bands: 19, facing: Facing::Out }.mesh();
    joined(&[boss, shifted(&plate, Vec3 { x: 0.0, y: 0.0, z: -5.0 })])
}

/// The boss's reading: along its face (+Z) while the body's bulk lies below (-Z).
fn runs_up_into_the_plate(got: &CylinderReading) -> bool {
    got.along.get().dot(Unit3::Z.get()) > 1.0 - 1e-12 && got.into_material.get().z < 0.0
}

#[test]
fn the_side_of_the_body_is_counted_over_the_mesh_and_the_way_along_follows_the_face() {
    let up = Unit3::Z;
    let down = up.reversed();
    let above = wall(Straight { radius: 10.0, height: 10.0, segments: 32 }, Facing::Out);
    let below = shifted(&above, Vec3 { x: 0.0, y: 0.0, z: -10.0 });
    let rows = [
        Material { name: "body above, axis given down", mesh: above.clone(), given: down, into: up },
        Material { name: "body above, axis given up", mesh: above, given: up, into: up },
        Material { name: "body below, axis given up", mesh: below, given: up, into: down },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let rim = Around::Rim { axis: axis(Point3::ORIGIN, row.given), radius: Length::mm(10.0) };
        match analyse(&row.mesh, rim) {
            Ok(got) if got.into_material.get().dot(row.into.get()) > 1.0 - 1e-12 => {}
            other => failures.push(format!("{}: {other:?}", row.name)),
        }
    }
    let plate = boss_on_plate();
    let boss: Vec<TriangleIndex> = (0..2 * 48).map(TriangleIndex::new).collect();
    for given in [up, down] {
        let face = Around::Face { triangles: &boss, axis: axis(Point3::ORIGIN, given) };
        match analyse(&plate, face) {
            Ok(got) if runs_up_into_the_plate(&got) => {}
            other => failures.push(format!("a boss on a plate, axis given {given:?}: {other:?}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
