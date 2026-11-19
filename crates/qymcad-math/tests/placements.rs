//! Rigid algebra and frames by the cases the released program pinned by hand: turns about the world axes, a diagonal
//! and a line through a point; the order of a composition; the inverse; the twelve stored numbers read back exactly
//! and a drifted matrix repaired; the frames of the base planes and of a datum lifted; a frame from a hint; and the
//! identity leaving a point bit for bit. The generated identities over the whole range stay in
//! `tests/generated/placements.rs` and `tests/generated/frames.rs`; this file holds the named cases they do not.

use qymcad_math::{
    Angle, AxisLine, Frame3, FrameAxes, Length, Matrix3, Placement, PlacementRows, Plane, Point2, Point3, Rotation3,
    Unit2, Unit3, Vec3,
};

/// How far a point moved by a few exact turns may stand from its hand-worked place: the released probes held 1e-9.
const NEAR: f64 = 1e-9;

/// How far a unit axis of a frame may stray from its exact value: the products of unit vectors lose a few units of
/// the last place.
const AXIS: f64 = 1e-12;

/// One turn of the table: a line, an angle, a point taken by the turn and where it lands.
struct Turn {
    name: &'static str,
    line: AxisLine,
    degrees: f64,
    from: Point3,
    to: Point3,
}

fn turns() -> Option<Vec<Turn>> {
    let diagonal = Vec3 { x: 1.0, y: 1.0, z: 1.0 }.unit()?;
    let at_origin = |direction: Unit3| AxisLine { origin: Point3::ORIGIN, direction };
    let pivot = Point3 { x: 5.0, y: 3.0, z: 2.0 };
    Some(vec![
        Turn {
            name: "a quarter about Z takes X to Y",
            line: at_origin(Unit3::Z),
            degrees: 90.0,
            from: Point3 { x: 1.0, y: 0.0, z: 0.0 },
            to: Point3 { x: 0.0, y: 1.0, z: 0.0 },
        },
        Turn {
            name: "a quarter about X takes Y to Z",
            line: at_origin(Unit3::X),
            degrees: 90.0,
            from: Point3 { x: 0.0, y: 1.0, z: 0.0 },
            to: Point3 { x: 0.0, y: 0.0, z: 1.0 },
        },
        Turn {
            name: "120 deg about the diagonal takes X to Y",
            line: at_origin(diagonal),
            degrees: 120.0,
            from: Point3 { x: 1.0, y: 0.0, z: 0.0 },
            to: Point3 { x: 0.0, y: 1.0, z: 0.0 },
        },
        Turn {
            name: "120 deg about the diagonal takes Y to Z",
            line: at_origin(diagonal),
            degrees: 120.0,
            from: Point3 { x: 0.0, y: 1.0, z: 0.0 },
            to: Point3 { x: 0.0, y: 0.0, z: 1.0 },
        },
        Turn {
            name: "120 deg about the diagonal takes Z to X",
            line: at_origin(diagonal),
            degrees: 120.0,
            from: Point3 { x: 0.0, y: 0.0, z: 1.0 },
            to: Point3 { x: 1.0, y: 0.0, z: 0.0 },
        },
        Turn {
            name: "a turn about a line through a point keeps that point",
            line: AxisLine { origin: pivot, direction: Unit3::Z },
            degrees: 37.0,
            from: pivot,
            to: pivot,
        },
    ])
}

#[test]
fn a_turn_about_a_world_axis_a_diagonal_or_a_line_through_a_point_lands_where_the_right_hand_says() {
    let table = turns().expect("every axis of the table has a direction");
    let failures: Vec<String> = table
        .iter()
        .filter_map(|turn| {
            let got = Placement::about_line(turn.line, Angle::degrees(turn.degrees)).point(turn.from);
            (got.distance(turn.to) > NEAR).then(|| format!("{}: want {:?}, got {got:?}", turn.name, turn.to))
        })
        .collect();
    assert!(failures.is_empty(), "{} of {} turns failed:\n{}", failures.len(), table.len(), failures.join("\n"));
}

/// A DIRECTION OF NO LENGTH IS NEVER MADE, AND ONE READ FROM A FILE TURNS ABOUT Z: no direction is made of a zero
/// vector or of one too short to read; a file holding an axis of no length reads it as +Z, and a quarter turn about it
/// takes X to Y, as the released program turned about Z when its axis had no length; one stored as no number reads as
/// +Z too; an axis stored at length three reads at length one. A direction of the plane stored at no length reads as
/// +X, one stored at length four as its own way at length one.
#[test]
fn a_direction_of_no_length_is_never_made_and_one_read_from_a_file_turns_about_z() {
    assert_eq!(Vec3::ZERO.unit(), None, "a zero axis or a zero hint has no direction");
    assert_eq!(Vec3 { x: 1e-300, y: 0.0, z: 0.0 }.unit(), None, "nor has one too short to read");
    let zero: Unit3 = ron::from_str("(v: (x: 0.0, y: 0.0, z: 0.0))").expect("a stored axis of no length reads");
    let turned = Placement::about_line(AxisLine { origin: Point3::ORIGIN, direction: zero }, Angle::degrees(90.0))
        .point(Point3 { x: 1.0, y: 0.0, z: 0.0 });
    let long: Unit3 = ron::from_str("(v: (x: 3.0, y: 0.0, z: 0.0))").expect("a stored axis reads");
    assert_eq!(zero, Unit3::Z, "a stored axis of no length is not read as Z");
    assert!(turned.distance(Point3 { x: 0.0, y: 1.0, z: 0.0 }) <= NEAR, "a quarter turn about it took X to {turned:?}");
    assert_eq!(long, Unit3::X, "an axis stored at length three is not read at length one");
    let no_number: Unit3 = ron::from_str("(v: (x: NaN, y: 0.0, z: 0.0))").expect("a stored axis of no number reads");
    assert_eq!(no_number, Unit3::Z, "a stored axis of no number is not read as Z");
    let flat_zero: Unit2 = ron::from_str("(v: (x: 0.0, y: 0.0))").expect("a stored direction of no length reads");
    assert_eq!(flat_zero, Unit2::X, "a stored direction of the plane of no length is not read as X");
    let flat_long: Unit2 = ron::from_str("(v: (x: 0.0, y: 4.0))").expect("a stored direction reads");
    assert_eq!(flat_long, Unit2::Y, "a direction of the plane stored at length four is not read at length one");
}

#[test]
fn a_composition_applies_its_first_placement_first_and_the_identity_is_neutral_either_side() {
    let a = Placement::shift(Vec3 { x: 1.0, y: 2.0, z: 3.0 });
    let b = Placement::shift(Vec3 { x: 10.0, y: 20.0, z: 30.0 });
    let both = Point3 { x: 11.0, y: 22.0, z: 33.0 };
    assert_eq!(b.then(a).point(Point3::ORIGIN), both, "b then a moves the origin by both");
    assert_eq!(Placement::IDENTITY.then(b), b, "the identity first changes nothing");
    assert_eq!(b.then(Placement::IDENTITY), b, "the identity last changes nothing");

    // A shift along X, then a quarter about Z: the origin goes to (1, 0, 0) and is turned to (0, 1, 0).
    let quarter = Placement::about_line(AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z }, Angle::degrees(90.0));
    let shift_then_turn = Placement::shift(Vec3 { x: 1.0, y: 0.0, z: 0.0 }).then(quarter);
    let got = shift_then_turn.point(Point3::ORIGIN);
    assert!(got.distance(Point3 { x: 0.0, y: 1.0, z: 0.0 }) <= NEAR, "the shift is applied before the turn: {got:?}");
}

#[test]
fn the_inverse_of_a_turn_and_a_shift_undoes_it_from_either_side() {
    let quarter = Placement::about_line(AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z }, Angle::degrees(90.0));
    let m = quarter.then(Placement::shift(Vec3 { x: 5.0, y: 7.0, z: 0.0 }));
    let within = Length::mm(NEAR);
    assert!(m.then(m.inverse()).same_as(Placement::IDENTITY, within), "m then its inverse is the identity");
    assert!(m.inverse().then(m).same_as(Placement::IDENTITY, within), "the inverse then m is the identity");
    let p = Point3 { x: 3.0, y: -2.0, z: 1.5 };
    let back = m.inverse().point(m.point(p));
    assert!(back.distance(p) <= NEAR, "a point there and back: {back:?}");
}

#[test]
fn a_placement_reads_back_from_its_twelve_numbers_bit_for_bit() {
    let axis = Vec3 { x: 1.0, y: 2.0, z: -3.0 }.unit().expect("an axis");
    let placement =
        Placement { rotation: Rotation3::about(axis, Angle::radians(0.9)), shift: Vec3 { x: 3.0, y: -7.0, z: 11.0 } };
    assert_eq!(Placement::from_rows(placement.rows()), placement, "the stored numbers give the placement stored");
}

/// The Frobenius norm of `m^T m - I`: how far a matrix is from orthonormal.
fn off_orthonormal(m: Matrix3) -> f64 {
    let columns = [m.x, m.y, m.z];
    let mut sum = 0.0;
    for (i, a) in columns.iter().enumerate() {
        for (j, b) in columns.iter().enumerate() {
            let identity = if i == j { 1.0 } else { 0.0 };
            let entry = a.dot(*b) - identity;
            sum += entry * entry;
        }
    }
    sum.sqrt()
}

/// A rotation part drifted 1e-6 off orthonormal (a turn of 1e-6 rad about X written to first order) must come back
/// exactly orthonormal: solving against a sheared rotation solves against distorted geometry. The released program
/// repaired it to within 1e-12.
#[test]
fn a_rotation_part_drifted_off_orthonormal_is_repaired_not_trusted() {
    let rows = PlacementRows { values: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1e-6, 0.0, 0.0, -1e-6, 1.0, 0.0] };
    let read = Placement::from_rows(rows);
    let off = off_orthonormal(read.rotation.matrix());
    assert!(off < 1e-12, "the rotation read is off orthonormal by {off:.3e}");
}

/// TEN THOUSAND SMALL TURNS TAKEN ONE AFTER ANOTHER LEAVE A ROTATION A ROTATION: a turn of a thousandth of a radian
/// about Y laid on the left of the rotation before, as the assembly solve steps a pose, ten thousand times; the
/// rotation stays orthonormal within 1e-9 - a turn kept as a bare matrix and stepped so drifts to 1e-6 and moves a body
/// each time it is squared again.
#[test]
fn ten_thousand_small_turns_taken_one_after_another_leave_a_rotation_a_rotation() {
    let step = Rotation3::of_vector(Vec3 { x: 0.0, y: 0.001, z: 0.0 });
    let mut turned = Rotation3::IDENTITY;
    for _ in 0..10_000 {
        turned = step.after(turned);
    }
    let off = off_orthonormal(turned.matrix());
    assert!(off < 1e-9, "the rotation turned 10 000 times stands {off:.3e} off orthonormal");
}

/// One plane of the frame table: its origin and normal, a 2D point and where the frame lifts it.
struct Lift {
    name: &'static str,
    origin: Point3,
    normal: Unit3,
    flat: Point2,
    lifted: Point3,
}

#[test]
fn the_frames_of_the_base_planes_and_of_a_shifted_datum_lift_a_point_where_their_axes_say() {
    let rows = [
        Lift {
            name: "XY lifts (x, y) to (x, y, 0)",
            origin: Point3::ORIGIN,
            normal: Unit3::Z,
            flat: Point2 { x: 2.0, y: 5.0 },
            lifted: Point3 { x: 2.0, y: 5.0, z: 0.0 },
        },
        Lift {
            name: "XZ, seen along -Y, lifts (x, y) to (x, 0, y)",
            origin: Point3::ORIGIN,
            normal: Unit3::Y.reversed(),
            flat: Point2 { x: 2.0, y: 5.0 },
            lifted: Point3 { x: 2.0, y: 0.0, z: 5.0 },
        },
        Lift {
            name: "YZ lifts (x, y) to (0, x, y)",
            origin: Point3::ORIGIN,
            normal: Unit3::X,
            flat: Point2 { x: 2.0, y: 5.0 },
            lifted: Point3 { x: 0.0, y: 2.0, z: 5.0 },
        },
        Lift {
            name: "a datum 10 along X lifts (2, 3) to (12, 3, 0)",
            origin: Point3 { x: 10.0, y: 0.0, z: 0.0 },
            normal: Unit3::Z,
            flat: Point2 { x: 2.0, y: 3.0 },
            lifted: Point3 { x: 12.0, y: 3.0, z: 0.0 },
        },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let frame = Frame3::from_normal(Plane { origin: row.origin, normal: row.normal }, Angle::ZERO);
        let got = frame.lift(row.flat);
        if got.distance(row.lifted) > AXIS {
            failures.push(format!("{}: got {got:?}", row.name));
        }
        if (frame.normal().get() - row.normal.get()).length() > AXIS {
            failures.push(format!("{}: normal {:?}", row.name, frame.normal()));
        }
    }
    assert!(failures.is_empty(), "{} of {} frames failed:\n{}", failures.len(), rows.len(), failures.join("\n"));
}

#[test]
fn the_identity_leaves_every_point_bit_for_bit_and_a_datum_moves_it_by_its_shift() {
    assert!(Frame3::WORLD.placement().rotation.is_identity(), "the frame of XY places as the identity");
    let points =
        [Point3 { x: 1.0, y: 2.0, z: 3.0 }, Point3 { x: -4.5, y: 1e-9, z: 1e6 }, Point3 { x: -0.0, y: 2.0, z: -3.0 }];
    let moved: Vec<String> = points
        .iter()
        .filter_map(|p| {
            let got = Placement::IDENTITY.point(*p);
            let bits = |q: Point3| [q.x.to_bits(), q.y.to_bits(), q.z.to_bits()];
            (bits(got) != bits(*p)).then(|| format!("{p:?} -> {got:?}"))
        })
        .collect();
    assert!(moved.is_empty(), "the identity moved the bits of: {moved:?}");

    let datum_origin = Point3 { x: 10.0, y: 0.0, z: 0.0 };
    let datum = Frame3::from_normal(Plane { origin: datum_origin, normal: Unit3::Z }, Angle::ZERO);
    let got = datum.placement().point(Point3 { x: 1.0, y: 2.0, z: 3.0 });
    let shifted = Point3 { x: 11.0, y: 2.0, z: 3.0 };
    assert!(got.distance(shifted) <= AXIS, "a datum 10 along X moves a vertex by 10 along X: {got:?}");
}

#[test]
fn a_frame_from_a_hint_is_orthonormal_right_handed_keeps_its_origin_and_drops_the_hint_part_along_the_normal() {
    let origin = Point3 { x: 1.0, y: 2.0, z: 3.0 };
    let normal = Vec3 { x: 0.0, y: 0.0, z: 2.0 }.unit().expect("a normal");
    let square_hint = Vec3 { x: 3.0, y: 0.0, z: 0.0 }.unit().expect("a hint");
    let frame = Frame3::from_axes(origin, FrameAxes { normal, x_hint: square_hint }).expect("a hint off the normal");
    let x = frame.x.get();
    let y = frame.y.get();
    let z = frame.normal().get();
    assert!((x.length() - 1.0).abs() <= AXIS && (y.length() - 1.0).abs() <= AXIS, "unit axes");
    assert!(x.dot(z).abs() <= AXIS && x.dot(y).abs() <= AXIS, "square axes");
    assert!((x.cross(y) - z).length() <= AXIS && (z - Unit3::Z.get()).length() <= AXIS, "right-handed about Z");
    assert_eq!(frame.origin, origin, "the origin does not shift");

    let leaning_hint = Vec3 { x: 1.0, y: 0.0, z: 5.0 }.unit().expect("a hint");
    let leaning = Frame3::from_axes(Point3::ORIGIN, FrameAxes { normal: Unit3::Z, x_hint: leaning_hint })
        .expect("a hint off the normal");
    assert!((leaning.x.get() - Unit3::X.get()).length() <= AXIS, "X lies square to Z: {:?}", leaning.x);
}

/// A hint along the normal leaves the turn about the normal open: guessing some square direction would put a body
/// into an arbitrary roll.
#[test]
fn a_hint_along_the_normal_is_refused_not_guessed() {
    let axes = FrameAxes { normal: Unit3::Z, x_hint: Unit3::Z };
    assert_eq!(Frame3::from_axes(Point3::ORIGIN, axes), None, "a hint along the normal");
    assert_eq!(Rotation3::from_axes(axes), None, "the rotation of such a frame");
}

#[test]
fn a_frame_carried_by_a_body_turns_and_shifts_with_it() {
    let anchor =
        Frame3::from_axes(Point3 { x: 10.0, y: 0.0, z: 0.0 }, FrameAxes { normal: Unit3::Z, x_hint: Unit3::X })
            .expect("a hint off the normal");
    let body = Placement {
        rotation: Rotation3::about(Unit3::Z, Angle::degrees(90.0)),
        shift: Vec3 { x: 0.0, y: 5.0, z: 0.0 },
    };
    let carried = anchor.moved(body);
    let landed = Point3 { x: 0.0, y: 15.0, z: 0.0 };
    assert!(carried.origin.distance(landed) <= AXIS, "turned to (0, 10, 0), shifted by 5: {carried:?}");
    assert!((carried.x.get() - Unit3::Y.get()).length() <= AXIS, "the X axis turns with the body: {carried:?}");
}

/// THE STRETCH OF A LINE POINTS FALL ON: the corners of the side of a cylinder from z = 2 to z = 12 about the Z axis
/// fall on the axis from (0, 0, 2) to (0, 0, 12), whatever their order and their distance from it; no point, no
/// stretch.
#[test]
fn the_stretch_of_a_line_points_fall_on_runs_from_the_lowest_to_the_highest() {
    let axis = AxisLine { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, direction: Unit3::Z };
    let corners =
        [Point3 { x: 5.0, y: 0.0, z: 12.0 }, Point3 { x: 0.0, y: -5.0, z: 2.0 }, Point3 { x: -3.0, y: 4.0, z: 7.0 }];
    let span = axis.span_of(corners).expect("a stretch of three points");
    assert!(span.from.distance(Point3 { x: 0.0, y: 0.0, z: 2.0 }) < 1e-12, "it begins at {:?}", span.from);
    assert!(span.to.distance(Point3 { x: 0.0, y: 0.0, z: 12.0 }) < 1e-12, "it ends at {:?}", span.to);
    assert!((span.length().mm - 10.0).abs() < 1e-12, "it is {:?} long", span.length());
    assert!(axis.span_of(Vec::new()).is_none(), "no point gave a stretch");
}

/// A TURN COMPOSED TEN THOUSAND TIMES STAYS A TURN: 10 000 small turns of a milliradian about X and about Y composed
/// one after another, as the steps of a solve compose a pose, leave its matrix orthonormal to 1e-9 - only rounding
/// accumulates, about 1e-12; a drift past it would move a body a little more at every step.
#[test]
fn a_turn_composed_ten_thousand_times_stays_a_turn() {
    let step = Rotation3::of_vector(Vec3 { x: 0.001, y: 0.0, z: 0.0 }).after(Rotation3::of_vector(Vec3 {
        x: 0.0,
        y: 0.001,
        z: 0.0,
    }));
    let mut turned = Rotation3::IDENTITY;
    for _ in 0..10_000 {
        turned = step.after(turned);
    }
    let m = turned.matrix();
    let columns = [m.x, m.y, m.z];
    let mut worst: f64 = 0.0;
    for (i, a) in columns.iter().enumerate() {
        for (j, b) in columns.iter().enumerate() {
            let want = if i == j { 1.0 } else { 0.0 };
            worst = worst.max((a.dot(*b) - want).abs());
        }
    }
    assert!(worst < 1e-9, "the turn drifted off orthonormal by {worst:.3e}");
}

/// A DIRECTION WRITTEN AND READ BACK IS THE SAME TO THE BIT: a thousand directions in space and in the plane, spread
/// over the sphere and the circle, written to a file and read again, each read as it was written. Reported behaviour:
/// brought to length one again on reading, 39 % of directions moved in their last bit, a document read back had
/// another key than the one saved, and its cache was refused.
#[test]
fn a_direction_written_and_read_back_is_the_same_to_the_bit() {
    let mut moved = Vec::new();
    for k in 0..1000_u32 {
        let t = f64::from(k) * 0.017_453_292_519_943_295 * 7.3;
        let s = f64::from(k) * 0.031;
        let Some(space) = (Vec3 { x: t.cos() * s.sin(), y: t.sin() * s.sin(), z: s.cos() }).unit() else { continue };
        let read: Unit3 = ron::from_str(&ron::to_string(&space).expect("written")).expect("read");
        if read != space {
            moved.push(format!("{space:?} read as {read:?}"));
        }
        let Some(flat) = (qymcad_math::Vec2 { x: t.cos() * 3.0, y: t.sin() }).unit() else { continue };
        let read: Unit2 = ron::from_str(&ron::to_string(&flat).expect("written")).expect("read");
        if read != flat {
            moved.push(format!("{flat:?} read as {read:?}"));
        }
    }
    assert!(
        moved.is_empty(),
        "{} of 2000 directions moved: {:?}",
        moved.len(),
        moved.iter().take(3).collect::<Vec<_>>()
    );
}
