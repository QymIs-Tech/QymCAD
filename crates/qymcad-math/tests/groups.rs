//! The one union-find: every place is in the group of every place it was joined to through any chain of joins, in
//! no other, and every group is named by its lowest place, whatever the order of the joins; and the scale map scales
//! every point about the origin, the mirror map sets every point as far behind its plane.

use qymcad_math::{Affine3, Groups, Handedness, Joined, Plane, Point3, Unit3, Vec3};

/// Places joined by a chain of joins, in the order given, and the groups they must make.
struct Case {
    what: &'static str,
    size: usize,
    joins: &'static [Joined],
    names: &'static [usize],
}

const CASES: &[Case] = &[
    Case { what: "nothing joined", size: 4, joins: &[], names: &[0, 1, 2, 3] },
    Case {
        what: "a chain from the top",
        size: 5,
        joins: &[Joined { one: 4, other: 3 }, Joined { one: 3, other: 2 }, Joined { one: 2, other: 1 }],
        names: &[0, 1, 1, 1, 1],
    },
    Case {
        what: "a chain from the bottom",
        size: 5,
        joins: &[Joined { one: 1, other: 2 }, Joined { one: 2, other: 3 }, Joined { one: 3, other: 4 }],
        names: &[0, 1, 1, 1, 1],
    },
    Case {
        what: "two groups made one late",
        size: 6,
        joins: &[Joined { one: 5, other: 4 }, Joined { one: 3, other: 2 }, Joined { one: 4, other: 2 }],
        names: &[0, 1, 2, 2, 2, 2],
    },
    Case {
        what: "a place joined to itself",
        size: 3,
        joins: &[Joined { one: 2, other: 2 }, Joined { one: 1, other: 2 }],
        names: &[0, 1, 1],
    },
    Case {
        what: "everything into the last",
        size: 4,
        joins: &[Joined { one: 0, other: 3 }, Joined { one: 1, other: 3 }, Joined { one: 2, other: 3 }],
        names: &[0, 0, 0, 0],
    },
];

#[test]
fn every_group_holds_its_chain_and_is_named_by_its_lowest_place() {
    let mut faults = Vec::new();
    for case in CASES {
        let mut groups = Groups::new(case.size);
        for joined in case.joins {
            groups.join(*joined);
        }
        let got = groups.all();
        if got != case.names {
            faults.push(format!("{}: {got:?}, want {:?}", case.what, case.names));
        }
        if groups.group(case.size + 3) != case.size + 3 {
            faults.push(format!("{}: a place past the size is not its own group", case.what));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_scale_map_scales_every_point_about_the_origin() {
    for factor in [0.001, 0.5, 1.0, 25.4, 1000.0] {
        let p = Point3 { x: 3.0, y: -4.0, z: 12.0 };
        let moved = Affine3::scale(factor).point(p);
        let want = Point3 { x: 3.0 * factor, y: -4.0 * factor, z: 12.0 * factor };
        assert!(moved.distance(want) <= 1e-12 * factor.max(1.0), "{factor}: {moved:?}, want {want:?}");
    }
}

/// THE REFLECTION THROUGH ANY PLANE: the middle between a point and its image lies on the plane, the two stand apart
/// along its normal alone, the map applied twice moves nothing, and it turns space over.
#[test]
fn the_mirror_map_sets_every_point_as_far_behind_the_plane() {
    let point = |x: f64, y: f64, z: f64| Point3 { x, y, z };
    let normals = [Unit3::X, Unit3::Y, Unit3::Z, Vec3 { x: 1.0, y: -2.0, z: 3.0 }.unit().expect("a direction")];
    let mut faults = Vec::new();
    for normal in normals {
        for origin in [Point3::ORIGIN, point(5.0, -7.0, 11.0), point(-300.0, 40.0, 0.5)] {
            let map = Affine3::mirror(Plane { origin, normal });
            for at in [Point3::ORIGIN, point(3.0, -4.0, 12.0), point(-100.0, 0.25, 7.0)] {
                let image = map.point(at);
                let between = image - at;
                let middle = at + between * 0.5;
                let off = (middle - origin).dot(normal.get()).abs();
                let aside = between.cross(normal.get()).length();
                let back = map.point(image).distance(at);
                if off.max(aside).max(back) > 1e-10 || map.handedness() != Handedness::Mirrored {
                    faults.push(format!("{normal:?} at {origin:?}: {at:?} -> {image:?}, {off} {aside} {back}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
