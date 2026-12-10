//! MERGES AND SPLITS FORWARD NAMES: a named face that survives an operation stays named; two faces merged into one
//! keep the earlier name and the name that gave way is recorded as yielded to it, so whatever stood on it finds where
//! it went; the pieces of a cut face and of a cut edge are named after what cut them, so a piece that does not move
//! keeps its name when a piece beside it goes; a piece the history did not tell is a piece of the face whose surface
//! it lies on, the half keeping the name of the whole the same half on every build and whatever walls of another node
//! border it.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_kernel_port::{
    Answer, BodyKey, Combine, FaceInfo, FaceOn, FaceRole, Intent, NameId, NodeKey, PrismReach, PushAsk, Question,
    SurfaceKind, Way, Work,
};
use qymcad_math::{Frame3, Length, Point2, Point3, Span2, Unit3};

use super::kit::{
    Named, Names, Step, after_entity, cut_through, drawn, fillet, flat_at, polygon, prism, prism_on, rect,
    rect_profile, region, shell, strokes, turned,
};
use crate::contract::merges::up;

/// The face names of a body before and after an operation.
struct Around {
    /// Before.
    before: Vec<NameId>,
    /// After.
    after: Vec<NameId>,
}

/// A block of 40 x 30 x 20 walled 2 inward, open at its top and its bottom, and its outer wall at x = 40 pushed by
/// `distance`: the names of every face before and after the push.
fn pushed_wall(distance: f64) -> Around {
    let mut n = Named::new();
    let profile = rect_profile(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 40.0, y: 30.0 } }, 100);
    let boxy = n.make(prism(profile, up(20.0))).expect("the block");
    let open = n.faces_where(boxy, &|f| f.normal.get().z.abs() > 0.9);
    let wall = n.on(boxy, shell(open, 2.0)).expect("the wall");
    let before = Names::of(n.last()).faces;
    let outer = n.face_by(wall, &|f| (f.normal.get().x > 0.9).then_some(-f.at.x)).expect("the outer wall at x = 40");
    let intent = if distance > 0.0 { Intent::AddsVolume } else { Intent::RemovesVolumeInside };
    let push = Work::PushFace(PushAsk { face: outer, distance: Length::mm(distance) });
    n.on(wall, Step::plain(push, intent)).expect("the push");
    Around { before, after: Names::of(n.last()).faces }
}

#[test]
fn every_named_face_of_a_wall_stays_named_through_a_push_and_a_cut_of_it() {
    // Reported behaviour: one push of a face lost 7 names of 13; the walls became unnamed, and a thickening standing on
    // them lost its face at the next edit
    let mut faults = Vec::new();
    for distance in [3.0, -0.5] {
        let Around { before, after } = pushed_wall(distance);
        let lost: Vec<&NameId> = before.iter().filter(|f| !after.contains(f)).collect();
        if !lost.is_empty() {
            faults.push(format!("pushed by {distance}: {} of {} names lost: {lost:?}", lost.len(), before.len()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A plate drawn through `corners`, 14 high, its four upright edges rounded R3, picked at its corners in their
/// order: the session.
fn rounded_plate(corners: &[Point2; 4]) -> Named {
    let mut n = Named::new();
    let profile = drawn(Frame3::WORLD, vec![region(strokes(polygon(corners), 100), 150)]);
    let plate = n.make(prism(profile, up(14.0))).expect("the plate");
    let uprights = corners.iter().map(|c| n.edge_at(plate, Point3 { x: c.x, y: c.y, z: 7.0 })).collect();
    n.on(plate, fillet(uprights, 3.0)).expect("the four corners rounded");
    n
}

/// The names of one kind before and after the edit.
struct Kind<'a> {
    /// What the kind is called.
    what: &'static str,
    /// Before.
    was: &'a [NameId],
    /// After.
    is: &'a [NameId],
}

#[test]
fn a_corner_of_the_sketch_moved_leaves_no_name_without_a_forwarding_address() {
    // a merge of faces may take a name away; a name that goes leads to the face it yielded to, or whatever stood on it
    // dangles
    let corner = |x: f64, y: f64| Point2 { x, y };
    let before = rounded_plate(&[corner(0.0, 0.0), corner(60.0, 0.0), corner(60.0, 40.0), corner(0.0, 40.0)]);
    let after = rounded_plate(&[corner(0.0, 0.0), corner(60.0, 0.0), corner(65.0, 43.0), corner(0.0, 40.0)]);
    let was = before.k.volume(2);
    let now = after.k.volume(2);
    assert!((now - was).abs() > 1.0, "setup: the corner moved changed nothing ({was:.1} and {now:.1} mm^3)");
    let forwarded: BTreeMap<NameId, NameId> =
        after.landings().iter().flat_map(|l| l.names.absorbed.iter().map(|a| (a.loser, a.winner))).collect();
    let mut faults = Vec::new();
    let old = Names::of(before.last());
    let new = Names::of(after.last());
    let faces = Kind { what: "faces", was: &old.faces, is: &new.faces };
    let edges = Kind { what: "edges", was: &old.edges, is: &new.edges };
    for Kind { what, was, is } in [faces, edges] {
        let lost: Vec<&NameId> = was
            .iter()
            .filter(|n| !is.contains(n) && !forwarded.get(n).is_some_and(|winner| is.contains(winner)))
            .collect();
        if !lost.is_empty() {
            faults.push(format!("{} {what} gone with no forwarding address: {lost:?}", lost.len()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_wall_of_a_boss_merged_into_a_wall_of_the_base_yields_its_name_to_it() {
    // the base of 10 x 10 x 6 drawn from lines 100 to 103, the boss of 10 x 4 x 20 from 200 to 203 added on it: the
    // two walls at x = 0 are one face, the wall of the base, and the wall of the boss is recorded as yielded to it
    let mut n = Named::new();
    let base_profile = rect_profile(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 10.0, y: 10.0 } }, 100);
    let base = n.make(prism(base_profile, up(6.0))).expect("the base");
    let boss_profile = rect_profile(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 10.0, y: 4.0 } }, 200);
    let boss = n.on(base, prism_on(boss_profile, up(20.0), Combine::Add)).expect("the boss");
    let at_x0: Vec<NameId> =
        n.k.faces(boss).iter().filter(|f| f.normal.get().x < -0.99 && f.at.x.abs() < 1e-6).map(|f| f.name).collect();
    let base_wall = after_entity(base, FaceRole::Wall, 103);
    let boss_wall = after_entity(boss, FaceRole::Wall, 203);
    assert_eq!(at_x0, vec![base_wall], "the walls at x = 0 are not one face under the name of the base");
    let yielded = n.last().names.absorbed.iter().any(|a| a.loser == boss_wall && a.winner == base_wall);
    assert!(yielded, "the wall of the boss gave way with no record of where: {:?}", n.last().names.absorbed);
}

/// A bar of 80 x 20 x 10 with three notches 5 wide, 5 into its front wall and 4 deep, the first from `first_from`, the
/// others from 30 and 50: the names of the pieces of the edge between the front wall and the top that do not move
/// (between the second and the third notch, past the third), and how many pieces the edge is in.
fn notched(first_from: f64) -> Notched {
    let mut n = Named::new();
    let bar_profile = rect_profile(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 80.0, y: 20.0 } }, 100);
    let bar = n.make(prism(bar_profile, up(10.0))).expect("the bar");
    let regions = (0_u64..)
        .zip([first_from, 30.0, 50.0])
        .map(|(i, x)| {
            region(rect(Span2 { min: Point2 { x, y: -5.0 }, max: Point2 { x: x + 5.0, y: 5.0 } }, 300 + 4 * i), 400 + i)
        })
        .collect();
    let cut = n.on(bar, prism_on(drawn(flat_at(6.0), regions), cut_through(10.0), Combine::Cut)).expect("the notches");
    let front_top: Vec<qymcad_kernel_port::EdgeInfo> =
        n.k.edges(cut)
            .into_iter()
            .filter(|e| e.edge.middle.y.abs() < 1e-6 && (e.edge.middle.z - 10.0).abs() < 1e-6)
            .filter(|e| e.edge.tangent.get().x.abs() > 0.99)
            .collect();
    let at = |x: f64| front_top.iter().find(|e| (e.edge.middle.x - x).abs() < 1e-6).map(|e| e.edge.name);
    Notched { pieces: front_top.len(), still: [at(42.5), at(67.5)] }
}

/// What a notched bar shows of the edge between its front wall and its top.
struct Notched {
    /// How many pieces the edge is in.
    pieces: usize,
    /// The names of the two pieces that do not move.
    still: [Option<NameId>; 2],
}

#[test]
fn the_pieces_of_an_edge_between_notches_keep_their_names_when_the_piece_beside_them_goes() {
    // Reported behaviour: a chamfer on "the wall with the end cap, 2" took the edge next to its own after an edit of
    // the sketch, and refused - edges of one pair were numbered as the first number free
    let all = notched(10.0);
    assert_eq!(all.pieces, 4, "setup: the edge between the front wall and the top is not in four");
    assert!(all.still.iter().all(Option::is_some), "setup: the pieces between the notches are not found");
    let mut faults = Vec::new();
    for first_from in [5.0, 1.0, -1.0, -3.0] {
        let now = notched(first_from);
        if now.still != all.still {
            faults.push(format!("the first notch from {first_from}: the pieces that did not move were renamed"));
        }
    }
    let gone = notched(-3.0);
    if gone.pieces != 3 {
        faults.push(format!("setup: the first notch past the end leaves the edge in {} pieces, not 3", gone.pieces));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A tube of R20 to R22 along Y from 0 to 40, and a window of `width` along X from y 10 to 30 cut through both its
/// walls: each wall of the window is in two halves, one on either side of the axis. The name of every half, by the way
/// it looks and the side it stands on.
fn window(width: f64) -> BTreeMap<String, NameId> {
    let mut n = Named::new();
    let wall = Span2 { min: Point2 { x: 20.0, y: 0.0 }, max: Point2 { x: 22.0, y: 40.0 } };
    let tube = n.make(turned(rect_profile(wall, 100), 360.0)).expect("the tube");
    let h = 0.5 * width;
    let opening = rect_profile(Span2 { min: Point2 { x: -h, y: 10.0 }, max: Point2 { x: h, y: 30.0 } }, 500);
    let through = PrismReach::ThroughAll { way: Way::BothWays };
    let cut = n.on(tube, prism_on(opening, through, Combine::Cut)).expect("the window");
    n.k.faces(cut)
        .iter()
        .filter(|f| {
            let v = f.normal.get();
            (v.x.abs() > 0.99 && f.at.x.abs() < 15.0) || (v.y.abs() > 0.99 && f.at.y > 5.0 && f.at.y < 35.0)
        })
        .map(|f| {
            let v = f.normal.get();
            let side = if f.at.z > 0.0 { "above" } else { "below" };
            (format!("{:+.0} {:+.0} {side}", v.x, v.y), f.name)
        })
        .collect()
}

#[test]
fn the_halves_of_the_walls_of_a_window_through_a_tube_keep_their_names_when_it_widens() {
    // measured on the filter of the examples: a window through a tube widened from 22 to 24.2, the history told only
    // the upper half of a wall; the lower half, the one keeping the name of the whole, was named as a seam, and the
    // upper half took the name of the whole
    let narrow = window(22.0);
    assert_eq!(narrow.len(), 8, "setup: the four walls of the window are not in eight halves: {narrow:?}");
    let names: BTreeSet<&NameId> = narrow.values().collect();
    assert_eq!(names.len(), 8, "two halves of the walls of the window wear one name");
    assert_eq!(window(22.0), narrow, "a second build named the halves otherwise");
    assert_eq!(window(24.2), narrow, "the window widened renamed a half that did not change side");
}

/// The faces of the window of 22 through the tube of [`window`], cut after another window of the outline `first` cut
/// through it: by the way each half of a wall of the second window looks and the side it stands on, its name; and
/// whether a wall of the first window shares an edge with one of them.
struct AfterAnother {
    halves: BTreeMap<String, NameId>,
    bordered: bool,
}

fn after_another(first: Span2) -> AfterAnother {
    let mut n = Named::new();
    let wall = Span2 { min: Point2 { x: 20.0, y: 0.0 }, max: Point2 { x: 22.0, y: 40.0 } };
    let tube = n.make(turned(rect_profile(wall, 100), 360.0)).expect("the tube");
    let through = PrismReach::ThroughAll { way: Way::BothWays };
    let earlier =
        n.on(tube, prism_on(rect_profile(first, 400), through.clone(), Combine::Cut)).expect("the first window");
    let opening = rect_profile(Span2 { min: Point2 { x: -11.0, y: 10.0 }, max: Point2 { x: 11.0, y: 30.0 } }, 500);
    let cut = n.on(earlier, prism_on(opening, through, Combine::Cut)).expect("the second window");
    let made_by = |name: NameId| n.k.face_name(name).map(|f| f.node);
    let faces = n.k.faces(cut);
    let edges_of = |name: NameId| {
        let asked = n.k.ask(&Question::FaceEdges { face: FaceOn { body: BodyKey::from_bits(cut), face: name } });
        let Answer::FaceEdges(edges) = asked else { panic!("the edges of a face answered {asked:?}") };
        edges.into_iter().collect::<BTreeSet<NameId>>()
    };
    let ours: Vec<&FaceInfo> = faces
        .iter()
        .filter(|f| made_by(f.name) == Some(NodeKey::from_bits(cut)) && f.kind == SurfaceKind::Plane)
        .collect();
    let theirs: Vec<&FaceInfo> =
        faces.iter().filter(|f| made_by(f.name) == Some(NodeKey::from_bits(earlier))).collect();
    let bordered = ours.iter().any(|a| theirs.iter().any(|b| !edges_of(a.name).is_disjoint(&edges_of(b.name))));
    let halves = ours
        .iter()
        // the half keeping the name of the whole; the other half is named after what of the node cut it off, and that
        // changes with what borders it, as released
        .filter(|f| n.k.face_name(f.name).is_some_and(|w| w.piece == 0 && w.cut.is_none()))
        .map(|f| {
            let v = f.normal.get();
            let side = if f.at.z > 0.0 { "above" } else { "below" };
            (format!("{:+.0} {:+.0} {side}", v.x, v.y), f.name)
        })
        .collect();
    AfterAnother { halves, bordered }
}

#[test]
fn the_whole_stays_on_its_half_whatever_borders_it() {
    // measured on the filter of the examples: the halves of a wall of a window through a tube bordered the walls of
    // another window once an edit brought the two together; told by those walls, the name of the whole went to the
    // upper half and a rounding's references to the halves were lost. The first window beside the corner of the
    // second, x 11 to 15 and y 26 to 34, borders its halves; 3 off at y 33 to 37 it borders none
    let touching = after_another(Span2 { min: Point2 { x: 11.0, y: 26.0 }, max: Point2 { x: 15.0, y: 34.0 } });
    let apart = after_another(Span2 { min: Point2 { x: 11.0, y: 33.0 }, max: Point2 { x: 15.0, y: 37.0 } });
    assert!(
        touching.bordered && !apart.bordered,
        "setup: the first window does not border the halves alone when beside"
    );
    assert_eq!(
        apart.halves.len(),
        4,
        "setup: the four walls of the second window do not each keep the name of the whole on one half: {:?}",
        apart.halves
    );
    assert_eq!(touching.halves, apart.halves, "the walls of another node beside the halves renamed them");
}

/// The halves of the wall x = -11 of a window B through the tube of [`window`], cut after a window A through the tube
/// across X (y 10 to 30, z -16 to 16), B running from x -11 to `reach` along X and from y 10 to 30: by the side each
/// half stands on, its name; and whether B's walls on y 10 and y 30 merged into A's, no face of B standing on them.
struct Beside {
    halves: BTreeMap<Half, NameId>,
    merged: bool,
}

/// The side of the axis of the tube a half of a wall stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Half {
    Above,
    Below,
}

fn beside(reach: f64) -> Beside {
    let mut n = Named::new();
    let wall = Span2 { min: Point2 { x: 20.0, y: 0.0 }, max: Point2 { x: 22.0, y: 40.0 } };
    let tube = n.make(turned(rect_profile(wall, 100), 360.0)).expect("the tube");
    let through = PrismReach::ThroughAll { way: Way::BothWays };
    let mut across = rect_profile(Span2 { min: Point2 { x: 10.0, y: -16.0 }, max: Point2 { x: 30.0, y: 16.0 } }, 400);
    across.profiles.plane = Frame3 { origin: Point3::ORIGIN, x: Unit3::Y, y: Unit3::Z };
    let first = n.on(tube, prism_on(across, through.clone(), Combine::Cut)).expect("the window A");
    let opening = rect_profile(Span2 { min: Point2 { x: -11.0, y: 10.0 }, max: Point2 { x: reach, y: 30.0 } }, 500);
    let cut = n.on(first, prism_on(opening, through, Combine::Cut)).expect("the window B");
    let made_by_b = |name: NameId| n.k.face_name(name).is_some_and(|f| f.node == NodeKey::from_bits(cut));
    let faces = n.k.faces(cut);
    let merged = !faces.iter().any(|f| made_by_b(f.name) && f.normal.get().y.abs() > 0.99);
    let halves = faces
        .iter()
        .filter(|f| made_by_b(f.name) && f.normal.get().x.abs() > 0.99 && f.at.x < 0.0)
        .map(|f| (if f.at.z > 0.0 { Half::Above } else { Half::Below }, f.name))
        .collect();
    Beside { halves, merged }
}

/// THE HALVES OF A WALL KEEP THEIR NAMES WHEN THE FLOOR BESIDE THEM MERGES INTO ANOTHER WINDOW: a window B through the
/// tube, its wall x = -11 in two halves, widened from 11 to 13.2 along X - its walls on y 10 and y 30 then merge into
/// those of a window A cut before it across the tube; the wall x = -11 does not move, and both its halves keep their
/// names, the half the floor of B cut off as well as the whole.
///
/// Reported behaviour: on the filter of the examples a window widened, its floor merged into the floor of the window
/// beside it, and the half of a wall it had cut off was renamed: it was told by the faces of its node beside it, and
/// the floor merged away was no longer one.
#[test]
fn the_halves_of_a_wall_keep_their_names_when_the_floor_beside_them_merges_into_another_window() {
    let narrow = beside(11.0);
    let wide = beside(13.2);
    assert!(!narrow.merged && wide.merged, "setup: the floors of B merge into A's only when B is widened");
    assert_eq!(narrow.halves.len(), 2, "setup: the wall x = -11 is not in two halves: {:?}", narrow.halves);
    assert_eq!(wide.halves, narrow.halves, "the halves of the wall that did not move were renamed");
}
