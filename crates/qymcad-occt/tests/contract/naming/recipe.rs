//! A NAME SAYS WHO MADE THE ELEMENT, IN WHICH ROLE, FROM WHAT: a wall after the sketch entity it was pushed from, a
//! cap after the contour, a surface of revolution after its profile edge, the faces of a primitive by their roles, a
//! hole wall after its sketch point, a blend surface after the place of its edge in the pick, an edge after the pair
//! of its faces. So a name is known before the body is built, an edit of a size renames nothing, a wall inserted in
//! the middle of a contour renames no other wall, two operations never share a name, and a boolean keeps the names of
//! its tool.

use std::collections::{BTreeSet, HashMap};

use qymcad_kernel_port::{
    ChamferAsk, ChamferSize, EdgeChoice, EntityKey, FaceName, FaceRole, FilletAsk, FilletRadius, Intent, Junction,
    NameId, NameLookup, NameSource, NodeKey, PickedBy, PickedEdge, RadiusAt, ReferenceFace, Work,
};
use qymcad_math::{Angle, Frame3, Length, Point2, Point3, Span2, Unit3, Vec3};

use super::kit::{
    Edit, Named, Names, Round, Step, Stroke, after_entity, bar_of, block, boolean, circle, drawn, fillet, holes, picks,
    polygon, prism, prism_on, rect, rect_profile, region, site, strokes,
};
use crate::contract::merges::up;

/// The width and the height of a plate, mm.
#[derive(Clone, Copy)]
struct Plate {
    width: f64,
    height: f64,
}

/// The plate from (0, 0) to (`width`, 20) pushed `height` up in a session of its own: its sides drawn from entities
/// 100 to 103 (y min, x max, y max, x min), its contour 150.
fn pushed(plate: Plate) -> Named {
    let mut n = Named::new();
    n.stock(Vec3 { x: plate.width, y: 20.0, z: plate.height }, Edit::NONE).expect("the plate");
    n
}

#[test]
fn a_face_name_says_which_node_made_it_in_which_role_and_from_which_entity() {
    let n = pushed(Plate { width: 30.0, height: 10.0 });
    let told = Named::told_faces(n.last());
    let names: Vec<FaceName> = n.last().built.faces().iter().filter_map(|f| told.get(&f.name).copied()).collect();
    assert_eq!(names.len(), 6, "every face of the plate is named by this landing");
    let mut faults = Vec::new();
    for role in [FaceRole::CapStart, FaceRole::CapEnd] {
        let cap = NameSource::Entity { entity: EntityKey::from_bits(150) };
        if !names.iter().any(|f| f.role == role && f.source == cap) {
            faults.push(format!("no {role:?} named after the contour"));
        }
    }
    let walls: Vec<&FaceName> = names.iter().filter(|f| f.role == FaceRole::Wall).collect();
    let entities: BTreeSet<NameSource> =
        (100..104).map(|e| NameSource::Entity { entity: EntityKey::from_bits(e) }).collect();
    if walls.len() != 4 || walls.iter().any(|w| w.node != NodeKey::from_bits(1) || !entities.contains(&w.source)) {
        faults.push(format!("the four walls are not each named after the node and one line: {walls:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_edit_of_a_size_renames_no_face_and_no_edge() {
    /// A plate built after an edit, and what the edit was.
    struct Edited {
        /// What the edit was.
        what: &'static str,
        /// The plate built after it.
        n: Named,
    }
    let base = Names::of(pushed(Plate { width: 30.0, height: 10.0 }).last());
    let mut faults = Vec::new();
    let edits = [
        Edited { what: "wider", n: pushed(Plate { width: 45.0, height: 10.0 }) },
        Edited { what: "higher", n: pushed(Plate { width: 30.0, height: 20.0 }) },
    ];
    for Edited { what, n } in edits {
        let now = Names::of(n.last());
        if now.faces != base.faces {
            faults.push(format!("{what}: the faces were renamed"));
        }
        if now.edges != base.edges {
            faults.push(format!("{what}: the edges were renamed"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_caps_of_one_region_are_named_after_its_contour() {
    // the rectangle of contour 150 deleted and an L of six new lines drawn in its place, contour 160: the caps of a
    // region are named after its contour, so the caps of the L are those of contour 160, and a region drawn again of
    // new lines is a new contour
    let caps = |n: &Named| -> Vec<NameId> {
        let told = Named::told_faces(n.last());
        let mut caps: Vec<NameId> = told
            .iter()
            .filter(|(_, f)| matches!(f.role, FaceRole::CapStart | FaceRole::CapEnd))
            .map(|(id, _)| *id)
            .collect();
        caps.sort_unstable();
        caps
    };
    let want = |contour: u64| {
        let mut v = vec![after_entity(1, FaceRole::CapStart, contour), after_entity(1, FaceRole::CapEnd, contour)];
        v.sort_unstable();
        v
    };
    assert_eq!(caps(&pushed(Plate { width: 30.0, height: 10.0 })), want(150), "the caps of the plate");
    let mut n = Named::new();
    let l = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 30.0, y: 0.0 },
        Point2 { x: 30.0, y: 10.0 },
        Point2 { x: 12.0, y: 10.0 },
        Point2 { x: 12.0, y: 20.0 },
        Point2 { x: 0.0, y: 20.0 },
    ];
    n.make(prism(drawn(Frame3::WORLD, vec![region(strokes(polygon(&l), 110), 160)]), up(10.0))).expect("the L");
    assert_eq!(n.last().built.faces().len(), 8, "setup: the L has six walls and two caps");
    assert_eq!(caps(&n), want(160), "the caps of the L are not named after its contour");
}

#[test]
fn a_wall_inserted_in_the_middle_of_a_contour_renames_no_other_wall() {
    let wall = |n: &Named, normal: Vec3, near: Point3| n.k.face(1, normal, near);
    let before = pushed(Plate { width: 30.0, height: 10.0 });
    let right = wall(&before, Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 30.0, y: 10.0, z: 5.0 });
    let left = wall(&before, Vec3 { x: -1.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 10.0, z: 5.0 });
    // the bottom line, entity 100, replaced by a step of four lines; the other three kept
    let line = |from: Point2, to: Point2, entity: u64| Stroke {
        curve: qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 { from, to }),
        entity,
    };
    let outer = vec![
        line(Point2 { x: 0.0, y: 0.0 }, Point2 { x: 12.0, y: 0.0 }, 120),
        line(Point2 { x: 12.0, y: 0.0 }, Point2 { x: 12.0, y: -4.0 }, 121),
        line(Point2 { x: 12.0, y: -4.0 }, Point2 { x: 30.0, y: -4.0 }, 122),
        line(Point2 { x: 30.0, y: -4.0 }, Point2 { x: 30.0, y: 0.0 }, 123),
        line(Point2 { x: 30.0, y: 0.0 }, Point2 { x: 30.0, y: 20.0 }, 101),
        line(Point2 { x: 30.0, y: 20.0 }, Point2 { x: 0.0, y: 20.0 }, 102),
        line(Point2 { x: 0.0, y: 20.0 }, Point2 { x: 0.0, y: 0.0 }, 103),
    ];
    let mut after = Named::new();
    after.make(prism(drawn(Frame3::WORLD, vec![region(outer, 150)]), up(10.0))).expect("the stepped plate");
    assert_eq!(
        wall(&after, Vec3 { x: -1.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 10.0, z: 5.0 }),
        left,
        "the left wall was renamed"
    );
    // the right wall of line 101 lies on one straight with the new wall of line 123 and is merged with it: one name
    // wins and the other is absorbed, so a reference to the right wall goes on finding the face it became
    let merged = wall(&after, Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 30.0, y: 10.0, z: 5.0 });
    let absorbed = after.last().names.absorbed.iter().any(|a| a.loser == right && a.winner == merged);
    assert!(merged == right || absorbed, "the right wall was renamed and nothing finds it: {right:?} -> {merged:?}");
}

/// A plate of 40 x 30 x 10 with a round hole of R5 at (20, 15) drawn from entity 104 and, when asked, a second of R3
/// at (8, 8) from 105: the face names.
fn holed_plate(second: Option<u64>) -> Vec<NameId> {
    let mut holes = vec![circle(Point2 { x: 20.0, y: 15.0 }, 5.0, 104)];
    holes.extend(second.map(|e| circle(Point2 { x: 8.0, y: 8.0 }, 3.0, e)));
    let outer = rect(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 40.0, y: 30.0 } }, 100);
    let plate = super::kit::Region { outer, holes, contour: 150 };
    let mut n = Named::new();
    n.make(prism(drawn(Frame3::WORLD, vec![plate]), up(10.0))).expect("the holed plate");
    Names::of(n.last()).faces
}

#[test]
fn the_wall_of_a_round_hole_is_named_after_its_circle_before_and_after_another_is_drawn() {
    let wall = after_entity(1, FaceRole::Wall, 104);
    assert!(holed_plate(None).contains(&wall), "the hole wall is not the wall of node 1 from circle 104");
    assert!(holed_plate(Some(105)).contains(&wall), "a second hole drawn renamed the wall of the first");
}

#[test]
fn two_operations_never_share_a_name() {
    let mut n = Named::new();
    let a = n.stock(Vec3 { x: 20.0, y: 20.0, z: 10.0 }, Edit::NONE).expect("A");
    let first = Names::of(n.last());
    let far = Span2 { min: Point2 { x: 50.0, y: 0.0 }, max: Point2 { x: 70.0, y: 20.0 } };
    let b = n.make(prism(rect_profile(far, 100), up(10.0))).expect("B");
    let second = Names::of(n.last());
    let faces: BTreeSet<&NameId> = first.faces.iter().collect();
    let shared: Vec<&NameId> = second.faces.iter().filter(|f| faces.contains(f)).collect();
    assert!(shared.is_empty(), "bodies {a} and {b} drawn alike share face names: {shared:?}");
}

#[test]
fn a_boolean_keeps_the_names_of_its_tool_and_of_its_base() {
    let mut n = Named::new();
    let base = n.stock(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Edit::NONE).expect("the base");
    let pocket = drawn(Frame3::WORLD, vec![region(circle(Point2 { x: 20.0, y: 15.0 }, 5.0, 200), 250)]);
    let reach = qymcad_kernel_port::PrismReach::Span(qymcad_kernel_port::ToolSpan {
        start: Length::mm(5.0),
        length: Length::mm(20.0),
        ends: qymcad_kernel_port::ToolEnds::Kept,
    });
    let tool = n.make(prism(pocket, reach)).expect("the tool");
    n.on(base, boolean(tool, qymcad_kernel_port::Joining::Cut)).expect("the cut");
    let faces = Names::of(n.last()).faces;
    assert!(faces.contains(&after_entity(tool, FaceRole::Wall, 200)), "the pocket wall lost the name of its tool");
    assert!(faces.contains(&after_entity(base, FaceRole::CapStart, 150)), "the bottom of the base lost its name");
}

#[test]
fn a_cut_keeps_every_face_of_the_body_and_adds_the_wall_of_its_tool() {
    let mut n = Named::new();
    let base = n.stock(Vec3 { x: 10.0, y: 10.0, z: 10.0 }, Edit::NONE).expect("the cube");
    let before = Names::of(n.last()).faces;
    let pocket = drawn(Frame3::WORLD, vec![region(circle(Point2 { x: 5.0, y: 5.0 }, 2.0, 200), 250)]);
    n.on(base, prism_on(pocket, super::kit::cut_through(10.0), qymcad_kernel_port::Combine::Cut)).expect("the hole");
    let after = Names::of(n.last()).faces;
    let lost: Vec<&NameId> = before.iter().filter(|f| !after.contains(f)).collect();
    assert!(lost.is_empty(), "the cut renamed faces of the cube: {lost:?}");
    assert!(after.len() > before.len(), "the cut made no wall of its own");
}

#[test]
fn a_revolve_and_a_primitive_name_their_faces_by_their_recipe() {
    let mut faults = Vec::new();
    let mut n = Named::new();
    let ring = n
        .ring(Span2 { min: Point2 { x: 5.0, y: 0.0 }, max: Point2 { x: 15.0, y: 8.0 } }, 270.0, Edit::NONE)
        .expect("a partial turn");
    let told = Named::told_faces(n.last());
    let revolved: Vec<&FaceName> = told.values().filter(|f| f.role == FaceRole::Revolved).collect();
    let lines: BTreeSet<NameSource> =
        (100..104).map(|e| NameSource::Entity { entity: EntityKey::from_bits(e) }).collect();
    if revolved.is_empty() || revolved.iter().any(|f| f.node.bits() != ring || !lines.contains(&f.source)) {
        faults.push(format!("the surfaces of revolution are not named after their lines: {revolved:?}"));
    }
    for role in [FaceRole::CapStart, FaceRole::CapEnd] {
        if !told.values().any(|f| f.role == role) {
            faults.push(format!("a partial turn has no {role:?}"));
        }
    }
    let mut m = Named::new();
    let shaft = m.make(bar_of(Round { radius: 5.0, length: 20.0 })).expect("a cylinder");
    let told = Named::told_faces(m.last());
    let roles: BTreeSet<FaceRole> = told.values().map(|f| f.role).collect();
    for role in [FaceRole::CapStart, FaceRole::CapEnd, FaceRole::Side] {
        if !roles.contains(&role) {
            faults.push(format!("the cylinder has no {role:?}: {roles:?}"));
        }
    }
    if m.last().built.faces().iter().any(|f| told.get(&f.name).is_none_or(|t| t.node.bits() != shaft)) {
        faults.push("a face of the cylinder does not know its node".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn every_edge_is_named_by_two_faces_of_its_body() {
    let n = pushed(Plate { width: 30.0, height: 10.0 });
    let faces: BTreeSet<NameId> = Names::of(n.last()).faces.into_iter().collect();
    let mut faults = Vec::new();
    for edge in n.last().built.edges() {
        match n.k.table.edge(edge.name) {
            Some(name) if name.faces.low() != name.faces.high() => {
                if !faces.contains(&name.faces.low()) || !faces.contains(&name.faces.high()) {
                    faults.push(format!("{:#x}: named after a face not of the body", edge.name.bits()));
                }
            }
            Some(_) => faults.push(format!("{:#x}: named after one face twice", edge.name.bits())),
            None => faults.push(format!("{:#x}: not named by a pair of faces", edge.name.bits())),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_caps_of_several_regions_are_named_after_their_own_contours() {
    let mut n = Named::new();
    let a = region(rect(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 10.0, y: 10.0 } }, 100), 150);
    let b = region(rect(Span2 { min: Point2 { x: 20.0, y: 0.0 }, max: Point2 { x: 30.0, y: 10.0 } }, 110), 160);
    let body = n.make(prism(drawn(Frame3::WORLD, vec![a, b]), up(5.0))).expect("two regions");
    let faces = Names::of(n.last()).faces;
    for contour in [150, 160] {
        assert!(faces.contains(&after_entity(body, FaceRole::CapStart, contour)), "no bottom after contour {contour}");
        assert!(faces.contains(&after_entity(body, FaceRole::CapEnd, contour)), "no top after contour {contour}");
    }
}

#[test]
fn the_caps_of_one_region_are_named_after_its_contour_as_well() {
    // a cap is named after the contour picked, whether the contour stands alone or among others
    let mut n = Named::new();
    let alone = region(rect(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 10.0, y: 10.0 } }, 100), 150);
    let body = n.make(prism(drawn(Frame3::WORLD, vec![alone]), up(5.0))).expect("one region");
    let faces = Names::of(n.last()).faces;
    assert!(faces.contains(&after_entity(body, FaceRole::CapStart, 150)), "the bottom is not named after contour 150");
    assert!(faces.contains(&after_entity(body, FaceRole::CapEnd, 150)), "the top is not named after contour 150");
}

/// The name a blend of node `node` gives the surface of the edge at `place` in its pick.
fn blend_of(node: u64, place: u32) -> NameId {
    NameId::of_face(&FaceName::whole(NodeKey::from_bits(node), FaceRole::Blend, NameSource::Index { index: place }))
}

/// A way to blend the upright edge at the corner (0, 0) of a block of 40 x 30 x 10.
struct Way {
    /// What it is.
    what: &'static str,
    /// The work on that edge.
    work: fn(NameId) -> Work,
}

/// The bevel of the edge `e` at `size`, flat at its corners, along its tangent chain.
fn bevel(e: NameId, size: ChamferSize) -> Work {
    Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![e] },
        size,
        sets: Vec::new(),
        turned: Vec::new(),
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    })
}

#[test]
fn every_blend_names_its_surface_after_the_place_of_its_edge_in_the_pick() {
    let ways = [
        Way {
            what: "a fillet of one radius",
            work: |e| {
                let radius = FilletRadius::Constant { radius: Length::mm(2.0) };
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![e] },
                    radius,
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                })
            },
        },
        Way {
            what: "a fillet with a radius at a vertex",
            work: |e| {
                let at = vec![RadiusAt { at: Point3 { x: 0.0, y: 0.0, z: 10.0 }, radius: Length::mm(3.0) }];
                let radius = FilletRadius::Varied {
                    default: Length::mm(2.0),
                    at,
                    along: Vec::new(),
                    transition: qymcad_kernel_port::RadiusTransition::Smooth,
                };
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![e] },
                    radius,
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                })
            },
        },
        Way {
            what: "a bevel by one leg",
            work: |e| {
                let size = ChamferSize::Equal { leg: Length::mm(2.0) };
                bevel(e, size)
            },
        },
        Way {
            what: "a bevel by two legs",
            work: |e| {
                let size = ChamferSize::TwoLegs {
                    first: Length::mm(2.0),
                    second: Length::mm(3.0),
                    from: ReferenceFace::FirstSide,
                };
                bevel(e, size)
            },
        },
        Way {
            what: "a bevel by a leg and an angle",
            work: |e| {
                let from = ReferenceFace::FirstSide;
                let size = ChamferSize::LegAndAngle { leg: Length::mm(2.0), angle: Angle::degrees(30.0), from };
                bevel(e, size)
            },
        },
    ];
    let mut faults = Vec::new();
    for way in ways {
        let mut n = Named::new();
        let b = n.make(block(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN)).expect("the block");
        let edge = n.edge_at(b, Point3 { x: 0.0, y: 0.0, z: 5.0 });
        let step = Step { work: (way.work)(edge), intent: Intent::ChangesFaces, sources: picks(&[edge]) };
        let node = match n.on(b, step) {
            Ok(node) => node,
            Err(refusal) => {
                faults.push(format!("{}: did not build - {:?}", way.what, refusal.reason));
                continue;
            }
        };
        let at_corner = n
            .last()
            .built
            .faces()
            .iter()
            .find(|f| f.face.centroid().x < 3.0 && f.face.centroid().y < 3.0)
            .map(|f| f.name);
        if at_corner != Some(blend_of(node, 1)) {
            faults.push(format!("{}: the surface at the corner is not named after the first pick", way.what));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_blend_is_named_after_its_own_pick_when_a_pick_before_it_is_left_out() {
    // Reported behaviour: of 8 edges of a rounding the face credited to one edge was the blend of its neighbour - an
    // edge left out shifted every name after it
    let mut n = Named::new();
    let b = n.make(block(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN)).expect("the block");
    let first = n.edge_at(b, Point3 { x: 20.0, y: 0.0, z: 10.0 });
    let round = n.on(b, fillet(vec![first], 1.0)).expect("the first rounding");
    let old: BTreeSet<NameId> = n.k.edges(b).iter().map(|e| e.edge.name).collect();
    let tangent = n
        .edge_by(round, &|e| (e.junction == Junction::Smooth && !old.contains(&e.edge.name)).then_some(0.0))
        .expect("a smooth edge the first rounding left");
    let other = n.edge_at(round, Point3 { x: 20.0, y: 30.0, z: 10.0 });
    let second = n.on(round, fillet(vec![tangent, other], 1.0)).expect("the second rounding, the smooth edge left out");
    let told = Named::told_faces(n.last());
    let blends: Vec<NameSource> =
        told.values().filter(|f| f.role == FaceRole::Blend && f.node.bits() == second).map(|f| f.source).collect();
    assert_eq!(blends, vec![NameSource::Index { index: 2 }], "the blend of the second pick is named otherwise");
}

#[test]
fn a_blend_keeps_its_name_when_an_edit_above_renames_its_edge() {
    // the same block drawn from other lines - an edit above that renames every face and edge of it - and the same edge
    // rounded, picked first: the surface did not move and keeps its name
    /// The edge a rounding picked, and the name of its surface.
    struct Rounded {
        /// The edge.
        edge: NameId,
        /// The surface at the corner.
        surface: Option<NameId>,
    }
    let rounded = |first: u64| {
        let mut n = Named::new();
        let profile = rect_profile(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 40.0, y: 30.0 } }, first);
        let b = n.make(prism(profile, up(10.0))).expect("the block");
        let edge = n.edge_at(b, Point3 { x: 0.0, y: 0.0, z: 5.0 });
        n.on(b, fillet(vec![edge], 2.0)).expect("the rounding");
        let landed = n.last();
        let name = landed.built.faces().iter().find(|f| f.face.centroid().x < 3.0 && f.face.centroid().y < 3.0);
        Rounded { edge, surface: name.map(|f| f.name) }
    };
    let one = rounded(100);
    let other = rounded(300);
    assert_ne!(one.edge, other.edge, "setup: the edit above did not rename the edge");
    assert_eq!(one.surface, other.surface, "the surface of the rounding was renamed with its edge");
}

#[test]
fn two_picks_found_on_one_edge_name_its_surface_after_the_pick_holding_it_by_its_name() {
    // an edit above merged two edges a rounding picked into one; the pick that translated onto it yields to the one
    // that holds it by its name
    let mut faults = Vec::new();
    for named_at in [1_u16, 2] {
        let mut n = Named::new();
        let b = n.make(block(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN)).expect("the block");
        let edge = n.edge_at(b, Point3 { x: 0.0, y: 0.0, z: 5.0 });
        let by = |place: u16| if place == named_at { PickedBy::Name } else { PickedBy::Translation };
        let picked = [1_u16, 2].into_iter().map(|place| PickedEdge { live: edge, place, by: by(place) }).collect();
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            radius: FilletRadius::Constant { radius: Length::mm(2.0) },
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner: qymcad_kernel_port::FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        });
        let sources = qymcad_kernel_port::RoleSources::Blend { picked };
        let node = n.on(b, Step { work, intent: Intent::ChangesFaces, sources }).expect("the rounding");
        if !Names::of(n.last()).faces.contains(&blend_of(node, u32::from(named_at))) {
            faults.push(format!("held by its name at place {named_at}, the surface is named after another pick"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_wall_of_a_hole_is_named_after_its_point_and_a_point_added_renames_no_other() {
    let walls = |points: usize| -> HashMap<u64, NameId> {
        let mut n = Named::new();
        let base = n.stock(Vec3 { x: 30.0, y: 20.0, z: 10.0 }, Edit::NONE).expect("the plate");
        let at = [
            Point3 { x: 6.0, y: 10.0, z: 10.0 },
            Point3 { x: 15.0, y: 10.0, z: 10.0 },
            Point3 { x: 24.0, y: 10.0, z: 10.0 },
        ];
        let sites: Vec<Frame3> = at.iter().take(points).map(|p| site(*p, Unit3::Z)).collect();
        let node = n.on(base, holes(&sites, 4.0, 300)).expect("the holes");
        let last = 300 + u64::try_from(points).expect("a few points");
        (300..last).map(|point| (point, after_entity(node, FaceRole::Hole, point))).collect()
    };
    let two = walls(2);
    let three = walls(3);
    let mut faults = Vec::new();
    for (point, name) in &two {
        if three.get(point) != Some(name) {
            faults.push(format!("the wall of the hole at point {point} was renamed when a third point was added"));
        }
    }
    let mut n = Named::new();
    let base = n.stock(Vec3 { x: 30.0, y: 20.0, z: 10.0 }, Edit::NONE).expect("the plate");
    let node = n.on(base, holes(&[site(Point3 { x: 6.0, y: 10.0, z: 10.0 }, Unit3::Z)], 4.0, 300)).expect("a hole");
    if !Names::of(n.last()).faces.contains(&after_entity(node, FaceRole::Hole, 300)) {
        faults.push("the wall of a hole is not named after its sketch point".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A session holding the cylinder of radius 5 lying along Y at the height 10 (body 1) and `regions` extruded from the
/// table up to the last crossing of its round (body 2).
fn up_to_the_last_crossing(regions: Vec<super::kit::Region>) -> Named {
    let mut n = Named::new();
    let roll = crate::contract::fixture::lying_roll(qymcad_math::Placement::IDENTITY);
    let body = n.make(super::kit::Made::plain(roll)).expect("the lying cylinder");
    let round = n.face_by(body, &|f| (f.normal.get().dot(Vec3 { x: 0.0, y: 1.0, z: 0.0 }).abs() < 0.5).then_some(0.0));
    let face = qymcad_kernel_port::FaceOn {
        body: qymcad_kernel_port::BodyKey::from_bits(body),
        face: round.expect("the round"),
    };
    let reach = qymcad_kernel_port::PrismReach::UpToFace {
        start: Length::mm(0.0),
        faces: qymcad_kernel_port::FacesOn { body: face.body, faces: vec![face.face] },
        carry: qymcad_math::Placement::IDENTITY,
        way: qymcad_kernel_port::UpToWay::Toward,
        crossing: qymcad_kernel_port::Crossing::Last,
    };
    n.make(prism(drawn(Frame3::WORLD, regions), reach)).expect("up to the last crossing");
    n
}

/// THE FACES OF A REGION EXTRUDED UP TO THE LAST CROSSING KEEP THEIR NAMES WHEN A REGION BEFORE IT IS LET GO: two
/// squares 2 x 2 under a cylinder lying along Y (A at x -3 .. -1 from lines 100 to 103, contour 150; B at x 1 .. 3
/// from lines 110 to 113, contour 160), extruded up to the last crossing of its round; B alone the same way - every
/// face of B alone (four walls after its lines, its bottom after its contour, its end on the round after the round)
/// carries a name the extrusion of both gives too, its walls and bottom the same face for face. Named by place, B's
/// region was the second and then the first, and B alone took the names A has among both.
#[test]
fn the_faces_of_a_region_up_to_the_last_crossing_keep_their_names_when_a_region_before_it_is_let_go() {
    let square = |min: f64, first: u64, contour: u64| {
        region(rect(Span2 { min: Point2 { x: min, y: -1.0 }, max: Point2 { x: min + 2.0, y: 1.0 } }, first), contour)
    };
    let both = up_to_the_last_crossing(vec![square(-3.0, 100, 150), square(1.0, 110, 160)]);
    let alone = up_to_the_last_crossing(vec![square(1.0, 110, 160)]);
    let of_both = Names::of(both.last()).faces;
    let of_alone = Names::of(alone.last()).faces;
    assert_eq!(of_alone.len(), 6, "GUARD: B alone has four walls, a bottom and an end");
    // the walls of B by their normals and its bottom on the table, read in either
    let of_b = |n: &Named| -> Vec<NameId> {
        let at = |normal: Vec3, near: Point3| n.k.face(2, normal, near);
        vec![
            at(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 3.0, y: 0.0, z: 5.0 }),
            at(Vec3 { x: -1.0, y: 0.0, z: 0.0 }, Point3 { x: 1.0, y: 0.0, z: 5.0 }),
            at(Vec3 { x: 0.0, y: 1.0, z: 0.0 }, Point3 { x: 2.0, y: 1.0, z: 5.0 }),
            at(Vec3 { x: 0.0, y: -1.0, z: 0.0 }, Point3 { x: 2.0, y: -1.0, z: 5.0 }),
            at(Vec3 { x: 0.0, y: 0.0, z: -1.0 }, Point3 { x: 2.0, y: 0.0, z: 0.0 }),
        ]
    };
    assert_eq!(of_b(&both), of_b(&alone), "the walls and the bottom of B, with A before it and alone");
    let lost: Vec<&NameId> = of_alone.iter().filter(|name| !of_both.contains(name)).collect();
    assert!(lost.is_empty(), "names of B alone the extrusion of both does not give: {lost:?}");
    assert!(of_alone.contains(&after_entity(2, FaceRole::CapStart, 160)), "GUARD: the bottom of B after contour 160");
}
