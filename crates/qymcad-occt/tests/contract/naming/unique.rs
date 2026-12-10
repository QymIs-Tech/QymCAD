//! NO TWO ELEMENTS OF A BODY UNDER ONE NAME, on the bodies where the released program found two: regions touching only
//! at points pushed by one node, a wall open at both ends (the inner and the outer rim edge under one name), a rim
//! pinched in two by a rounding and a bevel (one face in two places), a bevelled conical hole whose bevels the seam of
//! the cone cuts in two, the copies of a pattern and of a mirror and the inner walls of a shell, the pieces of an edge
//! cut by a split of its faces, the corner patches at the two ends of one rounded edge, the pieces of an edge a union
//! leaves, and the pieces of a seam a groove cuts. A name is an address: two elements under one name are lit, rounded
//! and pushed together, and nothing can pick one of them.

use std::collections::{BTreeSet, HashMap};

use qymcad_curve2::wire::encode_curves;
use qymcad_kernel_port::{
    Combine, FaceRole, Intent, Joining, Junction, Landed, MoveAsk, NameId, NameLookup, PrimitiveAsk, PrimitiveShape,
    PrismAsk, Profiles, PushAsk, RevolveAsk, RevolveTurn, SplitFacesAsk, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Point2, Point3, Span2, Unit3, Vec3};

use super::kit::{
    Made, Named, Names, Round, Step, bar_of, block, boolean, chamfer, drawn, fillet, mirror, pattern, plane, polygon,
    prism, radius_of, rect, rect_profile, region, row, shell, split, strokes, turns,
};
use crate::contract::fixture::level;
use crate::contract::merges::up;

/// The face names worn more than once in `landed`.
fn shared_faces(landed: &Landed) -> usize {
    let names = Names::of(landed);
    names.faces.len() - names.faces.iter().collect::<BTreeSet<_>>().len()
}

/// A drawn rectangle spanning `plan` pushed `height` up as a new body: its key.
fn slab(n: &mut Named, plan: Span2, height: f64) -> u64 {
    n.make(prism(rect_profile(plan, 100), up(height))).expect("the slab")
}

#[test]
fn regions_touching_only_at_points_pushed_by_one_node_name_every_edge_apart() {
    // Reported behaviour: three regions of one sketch touching only at points, pushed by one node into three islands
    // of one body: 36 edges on 15 names, the cursor on one edge lit a diagonal edge elsewhere
    let mut n = Named::new();
    let squares = [
        Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 10.0, y: 10.0 } },
        Span2 { min: Point2 { x: 10.0, y: 10.0 }, max: Point2 { x: 20.0, y: 20.0 } },
        Span2 { min: Point2 { x: 20.0, y: 0.0 }, max: Point2 { x: 30.0, y: 10.0 } },
    ];
    let regions = (0_u64..).zip(squares).map(|(i, plan)| region(rect(plan, 100 + 10 * i), 200 + i)).collect();
    n.make(prism(drawn(Frame3::WORLD, regions), up(10.0))).expect("three islands in one body");
    assert_eq!(n.last().built.edges().len(), 36, "setup: three boxes have 36 edges");
    let faults = n.faults();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A session and the wall it landed last.
struct Walled {
    /// The session.
    n: Named,
    /// The wall.
    wall: u64,
}

/// A block of 40 x 30 x 20 walled 2 inward, its top and its bottom left open.
fn through_shell() -> Walled {
    let mut n = Named::new();
    let boxy = slab(&mut n, Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 40.0, y: 30.0 } }, 20.0);
    let open = n.faces_where(boxy, &|f| f.normal.get().z.abs() > 0.9);
    assert_eq!(open.len(), 2, "setup: the box has a top and a bottom");
    let wall = n.on(boxy, shell(open, 2.0)).expect("the wall open at both ends");
    Walled { n, wall }
}

#[test]
fn every_edge_of_a_wall_open_at_both_ends_has_a_name_of_its_own() {
    // Reported behaviour: on a wall open at both ends the outer and the inner rim edge wore one name; a click on one
    // lit both, a rounding cut both
    let Walled { n, .. } = through_shell();
    assert!(n.last().built.edges().len() >= 24, "setup: the frame has {} edges", n.last().built.edges().len());
    let faults = n.faults();
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_rounding_of_one_rim_edge_rounds_that_edge_alone() {
    let Walled { mut n, wall } = through_shell();
    let outer = n
        .edge_by(wall, &|e| {
            let on_top = (e.edge.start.z - 20.0).abs() < 1e-6 && (e.edge.end.z - 20.0).abs() < 1e-6;
            on_top.then(|| -e.edge.start.distance(e.edge.end))
        })
        .expect("the outer rim edge, the longest on top");
    let round = n.on(wall, fillet(vec![outer], 0.5)).expect("a rounding of one rim edge builds");
    let blends =
        Named::told_faces(n.last()).values().filter(|f| f.role == FaceRole::Blend && f.node.bits() == round).count();
    assert_eq!(blends, 1, "a rounding of one edge made {blends} surfaces: another edge answers to its name");
}

/// The frame of 50 walled 2, open at both ends, its front rim eaten by a rounding of R1 of both its edges and its back
/// rim by a bevel of 2 of its outer edge: the session, the rounded and the bevelled body.
struct Chewed {
    /// The session.
    n: Named,
    /// The body after the rounding.
    rounded: u64,
    /// The body after the bevel.
    bevelled: u64,
}

/// See [`Chewed`].
fn chewed() -> Chewed {
    let mut n = Named::new();
    let boxy = slab(&mut n, Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 50.0, y: 50.0 } }, 50.0);
    let open = n.faces_where(boxy, &|f| f.normal.get().z.abs() > 0.9);
    let frame = n.on(boxy, shell(open, 2.0)).expect("the frame");
    let on_top_along_x = |e: &qymcad_kernel_port::EdgeInfo| {
        let on_top = (e.edge.start.z - 50.0).abs() < 1e-6 && (e.edge.end.z - 50.0).abs() < 1e-6;
        on_top && e.edge.tangent.get().x.abs() > 0.99
    };
    let front: Vec<NameId> =
        n.k.edges(frame).iter().filter(|e| on_top_along_x(e) && e.edge.middle.y < 2.5).map(|e| e.edge.name).collect();
    assert_eq!(front.len(), 2, "setup: two edges on the front rim");
    let rounded = n.on(frame, fillet(front, 1.0)).expect("the rounding eats the front rim");
    let back: Vec<NameId> =
        n.k.edges(rounded)
            .iter()
            .filter(|e| on_top_along_x(e) && e.edge.middle.y > 49.5)
            .map(|e| e.edge.name)
            .collect();
    assert_eq!(back.len(), 1, "setup: one outer edge on the back rim");
    let bevelled = n.on(rounded, chamfer(back, 2.0)).expect("the bevel eats the back rim");
    Chewed { n, rounded, bevelled }
}

/// A face of the top of the rim: its name, its area, how many triangles lay it, and where its middle stands along X.
#[derive(Clone, Copy, Debug)]
struct RimFace {
    /// Its name.
    name: NameId,
    /// Its area, mm^2.
    area: f64,
    /// How many triangles lay it.
    triangles: usize,
    /// Where its middle stands along X.
    x: f64,
}

/// The faces of `landed` looking up at its top, 50.
fn rim(landed: &Landed) -> Vec<RimFace> {
    landed
        .built
        .faces()
        .iter()
        .filter(|f| f.face.normal().is_some_and(|n| n.get().z > 0.9) && f.face.centroid().z > 49.0)
        .map(|f| RimFace {
            name: f.name,
            area: f.face.area(),
            triangles: f.face.triangles().len(),
            x: f.face.centroid().x,
        })
        .collect()
}

#[test]
fn a_rim_eaten_from_one_side_is_one_face_and_eaten_from_two_is_two() {
    let c = chewed();
    let after_round = rim(&c.n.landings()[2]);
    let mut faults = Vec::new();
    if after_round.len() != 1 || (after_round[0].area - 288.0).abs() > 1.0 || after_round[0].triangles == 0 {
        faults.push(format!("eaten at the front the rim is one U face of 288 mm^2 with triangles: {after_round:?}"));
    }
    // a face the tessellation gave up on leaves a hole in the mesh: measured 14379 mm^3 for the 19178.5 of the body
    let mesh = c.n.landings()[2].built.mesh().volume();
    if (mesh - 19178.5).abs() > 1.0 {
        faults.push(format!("the mesh of the rounded frame holds {mesh:.1} mm^3, the frame 19178.5"));
    }
    let after_bevel = rim(c.n.last());
    if after_bevel.len() != 2 || after_bevel.iter().any(|f| (f.area - 94.0).abs() > 0.5) {
        faults.push(format!("eaten at both ends the rim is two strips of 2 x 47 mm: {after_bevel:?}"));
    }
    if after_bevel.len() == 2 && after_bevel[0].name == after_bevel[1].name {
        faults.push("the two strips of the rim wear one name".to_owned());
    }
    faults.extend(c.n.faults());
    assert!(faults.is_empty(), "{faults:#?} (bodies {} and {})", c.rounded, c.bevelled);
}

#[test]
fn either_strip_of_a_pinched_rim_pushed_lifts_that_strip_alone() {
    // Reported behaviour: the push of one strip lifted both; the strip named second, a piece of the first, was not
    // found at all
    let mut faults = Vec::new();
    for leftmost in [1.0, -1.0] {
        let mut c = chewed();
        let before = c.n.k.volume(c.bevelled);
        let strip = rim(c.n.last())
            .into_iter()
            .min_by(|a, b| (leftmost * a.x).total_cmp(&(leftmost * b.x)))
            .expect("a strip of the rim");
        let pushed = c.n.on(
            c.bevelled,
            Step::plain(Work::PushFace(PushAsk { face: strip.name, distance: Length::mm(5.0) }), Intent::AddsVolume),
        );
        match pushed {
            Ok(body) => {
                let added = c.n.k.volume(body) - before;
                if (added - strip.area * 5.0).abs() > 1.0 {
                    faults.push(format!("a strip of {:.2} mm^2 pushed 5 added {added:.2} mm^3", strip.area));
                }
            }
            Err(refusal) => faults.push(format!("a strip did not push: {:?}", refusal.reason)),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn every_face_of_a_bevelled_conical_hole_has_a_name_of_its_own() {
    // Reported behaviour (#173): a conical hole through a 15 x 15 x 10 block, both mouths bevelled 0.5, had 11 faces on
    // 9 names - the seam of the cone cut two bevels in two and both halves wore one name
    let mut n = Named::new();
    let stock =
        n.make(block(Vec3 { x: 15.0, y: 15.0, z: 10.0 }, Point3 { x: -7.5, y: -7.5, z: 0.0 })).expect("the stock");
    let side = Frame3 { origin: Point3::ORIGIN, x: Unit3::X, y: Unit3::Z };
    let half = [
        Point2 { x: 0.0, y: -1.0 },
        Point2 { x: -3.375, y: -1.0 },
        Point2 { x: -1.875, y: 11.0 },
        Point2 { x: 0.0, y: 11.0 },
    ];
    let cone = drawn(side, vec![region(strokes(polygon(&half), 100), 150)]);
    let work = Work::Revolve(RevolveAsk {
        profiles: cone.profiles,
        axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z },
        turn: RevolveTurn { angle: Angle::degrees(360.0), way: Way::Forward },
        combine: Combine::Cut,
    });
    let cut = n
        .on(stock, Step { work, intent: Intent::RemovesVolumeInside, sources: cone.sources })
        .expect("the conical hole");
    let mouths: Vec<NameId> =
        n.k.edges(cut)
            .iter()
            .filter(|e| radius_of(e).is_some_and(|r| r > 1.9 && r < 3.3))
            .map(|e| e.edge.name)
            .collect();
    assert_eq!(mouths.len(), 2, "setup: the hole has two round mouths");
    n.on(cut, chamfer(mouths, 0.5)).expect("both mouths bevelled");
    let faults = n.faults();
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_copies_of_a_pattern_and_a_mirror_and_the_walls_of_a_shell_do_not_share_names() {
    // measured in the released program: a pattern of three 18 faces on 6 names, a shell 11 faces on 6
    /// A body of copies or walls, and how many faces it has.
    struct Case {
        /// What it is.
        what: &'static str,
        /// How it is built.
        build: fn(&mut Named) -> u64,
        /// How many faces it has.
        faces: usize,
    }
    let cases = [
        Case {
            what: "a pattern of three",
            build: |n| {
                let plate = slab(n, Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 20.0, y: 10.0 } }, 5.0);
                n.on(plate, pattern(row(3, Vec3 { x: 30.0, y: 0.0, z: 0.0 }))).expect("the pattern")
            },
            faces: 18,
        },
        Case {
            what: "a mirror kept with its original",
            build: |n| {
                let plate = slab(n, Span2 { min: Point2 { x: 10.0, y: 10.0 }, max: Point2 { x: 30.0, y: 20.0 } }, 5.0);
                n.on(plate, mirror(plane(Point3::ORIGIN, Unit3::X))).expect("the mirror")
            },
            faces: 12,
        },
        Case {
            what: "a circular pattern of four",
            build: |n| {
                let blade = slab(n, Span2 { min: Point2 { x: 10.0, y: -2.0 }, max: Point2 { x: 20.0, y: 2.0 } }, 4.0);
                n.on(blade, pattern(turns(4, 360.0))).expect("the circular pattern")
            },
            faces: 24,
        },
        Case {
            what: "a shell open at the top",
            build: |n| {
                let boxy = slab(n, Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 40.0, y: 30.0 } }, 20.0);
                let top = n.faces_where(boxy, &|f| f.normal.get().z > 0.9);
                n.on(boxy, shell(top, 2.0)).expect("the shell")
            },
            faces: 11,
        },
        Case {
            what: "a pattern of 4 x 5 boxes",
            build: |n| {
                let cube = n.make(block(Vec3 { x: 5.0, y: 5.0, z: 5.0 }, Point3::ORIGIN)).expect("a box");
                let at =
                    |i: u32, j: u32| Placement::shift(Vec3 { x: 10.0 * f64::from(i), y: 10.0 * f64::from(j), z: 0.0 });
                let copies = (0..5).flat_map(|j| (0..4).map(move |i| at(i, j))).collect();
                n.on(cube, pattern(copies)).expect("the grid")
            },
            faces: 120,
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut n = Named::new();
        (case.build)(&mut n);
        let shared = shared_faces(n.last());
        if n.last().built.faces().len() != case.faces {
            faults.push(format!("{}: {} faces, not {}", case.what, n.last().built.faces().len(), case.faces));
        }
        if shared > 0 {
            let faces = n.last().built.faces().len();
            faults.push(format!("{}: {faces} faces, {shared} of them under a name another wears", case.what));
        }
        faults.extend(n.faults().into_iter().map(|f| format!("{}: {f}", case.what)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_two_pieces_of_an_edge_cut_by_a_split_of_its_faces_are_named_by_their_own_faces() {
    let mut n = Named::new();
    let body = n.make(block(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN)).expect("the block");
    let work = Work::SplitFaces(SplitFacesAsk { plane: level(5.0) });
    let cut = n.on(body, Step::plain(work, Intent::ChangesFaces)).expect("the faces split");
    let upright: Vec<qymcad_kernel_port::EdgeInfo> =
        n.k.edges(cut)
            .into_iter()
            .filter(|e| (e.edge.middle.x - 40.0).abs() < 1e-6 && e.edge.middle.y.abs() < 1e-6)
            .collect();
    assert_eq!(upright.len(), 2, "setup: the front right upright edge is in two");
    let upper = upright.iter().find(|e| e.edge.middle.z > 5.0).expect("the upper piece").edge.name;
    let lower = upright.iter().find(|e| e.edge.middle.z < 5.0).expect("the lower piece").edge.name;
    assert_ne!(upper, lower, "the two pieces of the edge wear one name");
    let height: HashMap<NameId, f64> = n.last().built.faces().iter().map(|f| (f.name, f.face.centroid().z)).collect();
    let pair = n.k.table.edge(upper).expect("the upper piece is named by a pair of faces").faces;
    let above = [pair.low(), pair.high()].iter().all(|f| height.get(f).is_some_and(|z| *z > 5.0));
    assert!(above, "the upper piece is named after faces not beside it");
}

#[test]
fn the_corner_patches_at_the_two_ends_of_one_rounded_edge_are_two_names_on_every_build() {
    let corners = || {
        let mut n = Named::new();
        let cube = n.make(block(Vec3 { x: 10.0, y: 10.0, z: 10.0 }, Point3::ORIGIN)).expect("the cube");
        // the front top edge first, then the two side top edges and the two front uprights meeting it at its ends
        let at = [
            Point3 { x: 5.0, y: 0.0, z: 10.0 },
            Point3 { x: 10.0, y: 5.0, z: 10.0 },
            Point3 { x: 0.0, y: 5.0, z: 10.0 },
            Point3 { x: 10.0, y: 0.0, z: 5.0 },
            Point3 { x: 0.0, y: 0.0, z: 5.0 },
        ];
        let edges = at.iter().map(|p| n.edge_at(cube, *p)).collect();
        let round = n.on(cube, fillet(edges, 2.0)).expect("the rounding of five edges");
        let told = Named::told_faces(n.last());
        let mut patches: Vec<NameId> = n
            .last()
            .built
            .faces()
            .iter()
            .filter(|f| told.get(&f.name).is_some_and(|t| t.role == FaceRole::Corner && t.node.bits() == round))
            .map(|f| f.name)
            .collect();
        patches.sort_unstable();
        patches
    };
    let once = corners();
    assert!(once.len() >= 2, "setup: the two ends of the front edge have no patch: {once:?}");
    assert_eq!(once.iter().collect::<BTreeSet<_>>().len(), once.len(), "two corner patches under one name");
    assert_eq!(once, corners(), "a second build named the corner patches otherwise: the order of a walk named them");
}

#[test]
fn every_vertex_of_a_hexagonal_prism_is_named_by_the_edges_meeting_there() {
    let corners: Vec<Point2> = (0..6)
        .map(|k: i32| {
            let a = std::f64::consts::TAU * f64::from(k) / 6.0;
            Point2 { x: 10.0 * a.cos(), y: 10.0 * a.sin() }
        })
        .collect();
    let profiles = Profiles { plane: Frame3::WORLD, regions: vec![encode_curves(&polygon(&corners))] };
    let mut n = Named::new();
    n.make(Made::plain(Work::Prism(PrismAsk { profiles, reach: up(10.0), combine: Combine::NewBody })))
        .expect("the hexagonal prism");
    let names = crate::contract::naming::listed_vertices(n.last());
    assert_eq!(names.len(), 12, "a hexagonal prism has 12 vertices, each of its own name");
}

#[test]
fn the_pieces_of_an_edge_a_union_leaves_have_names_of_their_own() {
    // a block of 10 x 10 x 20 and one of 6 x 8 x 12 against its front, flush at x = 0, from z 2 to 14: the edge at
    // the front left corner of the first is left in two
    let mut n = Named::new();
    let base = n.make(block(Vec3 { x: 10.0, y: 10.0, z: 20.0 }, Point3::ORIGIN)).expect("the base");
    let lug = n.make(block(Vec3 { x: 6.0, y: 8.0, z: 12.0 }, Point3 { x: 0.0, y: -8.0, z: 2.0 })).expect("the lug");
    let joined = n.on(base, boolean(lug, Joining::Add)).expect("the union");
    let upright: Vec<NameId> = n
        .k
        .edges(joined)
        .iter()
        .filter(|e| e.edge.middle.x.abs() < 1e-6 && e.edge.middle.y.abs() < 1e-6 && e.edge.tangent.get().z.abs() > 0.99)
        .map(|e| e.edge.name)
        .collect();
    assert!(upright.len() >= 2, "setup: the front left edge is in {} pieces", upright.len());
    assert_eq!(upright.iter().collect::<BTreeSet<_>>().len(), upright.len(), "two pieces of the edge wear one name");
    let faults = n.faults();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What a split cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cut {
    /// The body, into two.
    Body,
    /// Its faces, the body whole.
    Faces,
}

#[test]
fn a_split_of_the_body_or_of_its_faces_keeps_the_names_of_the_faces_it_did_not_cut() {
    let mut faults = Vec::new();
    for cut in [Cut::Body, Cut::Faces] {
        let mut n = Named::new();
        let cube = n.make(block(Vec3 { x: 20.0, y: 20.0, z: 20.0 }, Point3::ORIGIN)).expect("the cube");
        let bottom = n.face_at(cube, Vec3 { x: 0.0, y: 0.0, z: -1.0 }, Point3 { x: 10.0, y: 10.0, z: 0.0 });
        let top = n.face_at(cube, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 10.0, y: 10.0, z: 20.0 });
        let step = match cut {
            Cut::Body => split(level(10.0), 2),
            Cut::Faces => Step::plain(Work::SplitFaces(SplitFacesAsk { plane: level(10.0) }), Intent::ChangesFaces),
        };
        if let Err(refusal) = n.on(cube, step) {
            faults.push(format!("{cut:?}: refused {:?}", refusal.reason));
            continue;
        }
        let names = Names::of(n.last());
        if !names.faces.contains(&bottom) || !names.faces.contains(&top) {
            faults.push(format!("{cut:?}: the bottom or the top the plane did not touch lost its name"));
        }
        if cut == Cut::Body && names.faces.len() != 12 {
            faults.push(format!("{cut:?}: {} faces, two halves of a cube have 12", names.faces.len()));
        }
        faults.extend(n.faults().into_iter().map(|f| format!("{cut:?}: {f}")));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A round bar of 10 by 20 with a groove of a ring of R10, tube 1.5, at `z` cut round it: the seam pieces, lower first.
fn seams_of_a_grooved_bar(z: f64) -> Vec<NameId> {
    let mut n = Named::new();
    let shaft = n.make(bar_of(Round { radius: 10.0, length: 20.0 })).expect("the bar");
    let ring = PrimitiveShape::Torus { ring: Length::mm(10.0), tube: Length::mm(1.5) };
    let placement = Placement::shift(Vec3 { x: 0.0, y: 0.0, z });
    let groove = Work::Primitive(PrimitiveAsk { shape: ring, placement, combine: Combine::Cut });
    let cut = n.on(shaft, Step::plain(groove, Intent::RemovesVolumeInside)).expect("the groove");
    let mut seams: Vec<qymcad_kernel_port::EdgeInfo> = n.k.edges(cut)
            .into_iter()
            // the seam of the side of the bar: upright at its middle and on the round of R10; the seam of the groove's
            // own round face stands upright at its middle too, inside the groove
            .filter(|e| e.junction == Junction::Seam && e.edge.tangent.get().z.abs() > 0.99)
            .filter(|e| (e.edge.middle.x.hypot(e.edge.middle.y) - 10.0).abs() < 1e-6)
            .collect();
    seams.sort_by(|a, b| a.edge.middle.z.total_cmp(&b.edge.middle.z));
    seams.into_iter().map(|e| e.edge.name).collect()
}

#[test]
fn the_pieces_of_a_seam_are_named_apart_by_where_they_stand_on_every_build() {
    let at_ten = seams_of_a_grooved_bar(10.0);
    assert_eq!(at_ten.len(), 2, "setup: the groove cuts the seam of the side in two: {at_ten:?}");
    assert_ne!(at_ten[0], at_ten[1], "the two pieces of the seam wear one name");
    assert_eq!(at_ten, seams_of_a_grooved_bar(10.0), "a second build named the seam pieces otherwise");
    assert_eq!(at_ten, seams_of_a_grooved_bar(11.0), "the groove moved by 1 renamed the pieces of the seam");
}

#[test]
fn two_copies_named_alike_come_out_of_a_union_named_apart() {
    // a block of 5 and its copy moved 20 along X wear the same names, face for face; united, the two boxes apart are
    // twelve faces of twelve names: a name the union handed both would lead a reference to one face to the other too
    let mut n = Named::new();
    let original = n.make(block(Vec3 { x: 5.0, y: 5.0, z: 5.0 }, Point3::ORIGIN)).expect("the block");
    let moved = Work::Move(MoveAsk {
        by: Placement::shift(Vec3 { x: 20.0, y: 0.0, z: 0.0 }),
        names: qymcad_kernel_port::MovedNames::Kept,
        with: Vec::new(),
    });
    let copy = n.on(original, Step::plain(moved, Intent::Places)).expect("the copy");
    let names_of = |n: &Named, body: u64| n.k.faces(body).iter().map(|f| f.name).collect::<BTreeSet<NameId>>();
    assert_eq!(names_of(&n, copy), names_of(&n, original), "setup: the copy does not wear the names of the block");
    let both = n.on(original, boolean(copy, Joining::Add)).expect("the union of the two");
    let faces = n.k.faces(both).len();
    let names = names_of(&n, both).len();
    assert!(faces == 12 && names == 12, "two boxes apart are {faces} faces under {names} names, not twelve of twelve");
}
