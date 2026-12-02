//! NAMES THROUGH MERGES AND SPLITS: a boss whose walls run on in the planes of the base's walls merges with them, and
//! the merged wall keeps the base's name; three slots across the top of a bar cut the top in pieces, and the pieces
//! that do not move keep their names as the first slot nears the end of the bar until the piece beside it goes; a bar
//! split by a plane gives pieces every face of which has a name of its own. The boss and the split are built twice,
//! in two sessions, and name alike both times. Generated over where the boss stands and how high it is, where the
//! first slot stands, and where the split runs.

use std::collections::BTreeSet;

use qymcad_curve2::wire::{EdgeRole, ProfileWire, encode};
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_kernel_port::{
    BodyKey, BooleanAsk, Combine, EntityKey, FaceInfo, Intent, Joining, Landed, NameId, PieceCount, PrismAsk,
    PrismReach, ProfileFrom, Profiles, RoleSources, SideSource, SplitAsk, ToolEnds, ToolSpan, Work,
};
use qymcad_math::{Frame3, Length, Point2, Point3, Span2, Vec3};

use super::fixture::{Ask, Kernel, Lands, level};
use super::invariant::{Neighbours, faults};

/// The base, the body after the second step, the pieces of a split.
const BASE: u64 = 1;
/// See [`BASE`].
const AFTER: u64 = 2;

/// A rectangle spanning `span` drawn from four sketch entities, each wall named after its entity.
fn drawn(span: Span2) -> Profiles {
    let p = |x: f64, y: f64| Point2 { x, y };
    let corners =
        [p(span.min.x, span.min.y), p(span.max.x, span.min.y), p(span.max.x, span.max.y), p(span.min.x, span.max.y)];
    let edges: Vec<TaggedEdge<u32>> = (0..4)
        .map(|i| TaggedEdge {
            curve: Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % 4] }),
            tag: u32::try_from(i).expect("four"),
        })
        .collect();
    let outer = Contour::new(edges).expect("a closed rectangle");
    let wire: ProfileWire = encode(&outer, &[], &|edge: &TaggedEdge<u32>| EdgeRole::Named { face: edge.tag });
    Profiles { plane: Frame3::WORLD, regions: vec![wire] }
}

/// The sources of a rectangle drawn from entities numbered from `first`.
fn sources(first: u64) -> RoleSources {
    let sides = (0..4)
        .map(|i| SideSource { from: ProfileFrom::Sketch(EntityKey::from_bits(first + i)), piece: 0, cut_by: None })
        .collect();
    RoleSources::Profile { sides, regions: vec![ProfileFrom::Sketch(EntityKey::from_bits(first + 10))] }
}

/// A prism of a drawn rectangle and what its faces are named after.
struct Drawn {
    /// The prism.
    work: Work,
    /// The sources of its walls and caps.
    roles: RoleSources,
}

/// What a prism of a drawn rectangle is asked of.
struct Drawing {
    /// The rectangle.
    span: Span2,
    /// The number of its first entity.
    first: u64,
}

/// A prism of `drawing` as far as `reach`, meeting the source as `combine`.
fn prism(drawing: &Drawing, reach: PrismReach, combine: Combine) -> Drawn {
    Drawn {
        work: Work::Prism(PrismAsk { profiles: drawn(drawing.span), reach, combine }),
        roles: sources(drawing.first),
    }
}

/// The rectangle `span`, drawn from entities from `first`.
fn rect(span: Span2, first: u64) -> Drawing {
    Drawing { span, first }
}

/// A flat wall: the way it looks and a point of its plane.
struct Wall {
    /// The way it looks.
    normal: Vec3,
    /// A point of its plane.
    at: Point3,
}

/// The names a split shows.
#[derive(Debug, PartialEq)]
struct Names {
    /// The faces.
    faces: Vec<NameId>,
    /// The edges.
    edges: Vec<NameId>,
}

/// A span from 0 up, `height` high, kept.
pub(crate) fn up(height: f64) -> PrismReach {
    PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(height), ends: ToolEnds::Kept })
}

/// What a step showed: its faces, its face names and its edge names, the names each told to be the only one.
#[derive(Debug, PartialEq)]
struct Shown {
    /// The faces.
    faces: Vec<FaceInfo>,
    /// The face names in the order of the mesh.
    face_names: Vec<NameId>,
    /// The edge names in the order of the mesh.
    edge_names: Vec<NameId>,
}

/// What `landed` shows, its faults told into `found`.
fn shown(k: &Kernel, landed: &Landed, found: &mut Vec<String>, what: &str) -> Shown {
    let face_names: Vec<NameId> = landed.built.faces().iter().map(|f| f.name).collect();
    let edge_names: Vec<NameId> = landed.built.edges().iter().map(|e| e.name).collect();
    if face_names.iter().collect::<BTreeSet<_>>().len() != face_names.len() {
        found.push(format!("{what}: two faces under one name"));
    }
    if edge_names.iter().collect::<BTreeSet<_>>().len() != edge_names.len() {
        found.push(format!("{what}: two edges under one name"));
    }
    Shown { faces: k.faces(landed.body.bits()), face_names, edge_names }
}

/// The name of the flat face of `shown` looking along `normal` through `at`.
fn wall(shown: &Shown, wall: &Wall) -> Option<NameId> {
    shown
        .faces
        .iter()
        .filter(|f| (f.normal.get() - wall.normal).length() < 1e-6 && wall.normal.dot(f.at - wall.at).abs() < 1e-6)
        .map(|f| f.name)
        .next()
}

/// Where a boss stands along X and how high it is, mm.
#[derive(Clone, Copy)]
struct Boss {
    /// Where it starts along X.
    x: f64,
    /// How high it is.
    height: f64,
}

/// The base bar of 20 x 10 x 10 and a boss of 20 x 10 from `x` along, `height` high, united: what both steps show.
fn boss_document(boss: Boss, found: &mut Vec<String>) -> Vec<Shown> {
    let Boss { x, height } = boss;
    let mut k = Kernel::new();
    let what = format!("a boss from {x}, {height} high");
    let bar = prism(
        &rect(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 20.0, y: 10.0 } }, 100),
        up(10.0),
        Combine::NewBody,
    );
    let base = k.apply(Ask { sources: bar.roles, ..Ask::new_body(BASE, bar.work) }).expect("the base");
    let first = shown(&k, &base, found, &what);
    let raised = prism(
        &rect(Span2 { min: Point2 { x, y: 0.0 }, max: Point2 { x: x + 20.0, y: 10.0 } }, 200),
        up(height),
        Combine::Add,
    );
    let after = k
        .apply(Ask {
            sources: raised.roles,
            ..Ask::on(Lands { body: AFTER, from: BASE }, raised.work, Intent::AddsVolume)
        })
        .expect("the boss");
    found.extend(faults(&k, &after, Neighbours::OneFacePerSurface).into_iter().map(|f| format!("{what}: {f}")));
    vec![first, shown(&k, &after, found, &what)]
}

#[test]
fn a_wall_merged_with_the_base_keeps_the_base_name_on_every_build() {
    let mut found = Vec::new();
    for x in [5.0, 10.0, 15.0] {
        for height in [6.0, 10.0] {
            let once = boss_document(Boss { x, height }, &mut found);
            let twice = boss_document(Boss { x, height }, &mut found);
            if once != twice {
                found.push(format!("a boss from {x}, {height} high: a second build names otherwise"));
            }
            let (base, merged) = (&once[0], &once[1]);
            let mut walls = vec![
                Wall { normal: Vec3 { x: 0.0, y: -1.0, z: 0.0 }, at: Point3 { x: 0.0, y: 0.0, z: 0.0 } },
                Wall { normal: Vec3 { x: 0.0, y: 1.0, z: 0.0 }, at: Point3 { x: 0.0, y: 10.0, z: 0.0 } },
                Wall { normal: Vec3 { x: 0.0, y: 0.0, z: -1.0 }, at: Point3 { x: 0.0, y: 0.0, z: 0.0 } },
            ];
            if (height - 10.0).abs() < 1e-9 {
                walls.push(Wall { normal: Vec3 { x: 0.0, y: 0.0, z: 1.0 }, at: Point3 { x: 0.0, y: 0.0, z: 10.0 } });
            }
            for side in walls {
                let before = wall(base, &side);
                let now = wall(merged, &side);
                if before.is_none() || before != now {
                    let normal = side.normal;
                    found.push(format!(
                        "a boss from {x}, {height} high: the wall {normal:?} was {before:?}, is {now:?}"
                    ));
                }
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Two named bars of 20 x 10 x 10 and their union, each built as a node of its own.
#[derive(Clone, Copy, Debug)]
struct TwoBars {
    /// The node of the bar the union works on, from x = 0.
    worked: u64,
    /// The node of the bar united with it, from x = 15.
    tool: u64,
    /// The number of the first entity of the tool's drawing.
    tool_first: u64,
}

/// The name the merged wall `side` of two named bars wears after their union, and the names it wore on each bar.
struct Merged {
    worked: Option<NameId>,
    tool: Option<NameId>,
    united: Option<NameId>,
}

/// The two bars of `bars` built and united; the wall `side` they share, named on each and after the union.
fn two_bars(bars: TwoBars, side: &Wall, found: &mut Vec<String>) -> Merged {
    let mut k = Kernel::new();
    let what = format!("{bars:?}");
    let span = |x: f64| Span2 { min: Point2 { x, y: 0.0 }, max: Point2 { x: x + 20.0, y: 10.0 } };
    let first = prism(&rect(span(0.0), 100), up(10.0), Combine::NewBody);
    let worked = k.apply(Ask { sources: first.roles, ..Ask::new_body(bars.worked, first.work) }).expect("one bar");
    let second = prism(&rect(span(15.0), bars.tool_first), up(10.0), Combine::NewBody);
    let tool = k.apply(Ask { sources: second.roles, ..Ask::new_body(bars.tool, second.work) }).expect("the other");
    let union = Work::Boolean(BooleanAsk {
        tool: BodyKey::from_bits(bars.tool),
        joining: Joining::Add,
        carry: qymcad_math::Placement::IDENTITY,
    });
    let after = bars.worked.max(bars.tool) + 1;
    let united =
        k.apply(Ask::on(Lands { body: after, from: bars.worked }, union, Intent::AddsVolume)).expect("the bars united");
    let merged = Merged {
        worked: wall(&shown(&k, &worked, found, &what), side),
        tool: wall(&shown(&k, &tool, found, &what), side),
        united: wall(&shown(&k, &united, found, &what), side),
    };
    found.extend(faults(&k, &united, Neighbours::OneFacePerSurface).into_iter().map(|f| format!("{what}: {f}")));
    merged
}

/// TWO NAMED FACES MERGED KEEP THE NAME OF THE EARLIER NODE, the one the released program kept (it took the smaller
/// descriptor, and its table handed descriptors out in the order of the build), whatever the hashes of the two names
/// and whichever bar the union works on. Generated over the order of the two nodes and the entities of the second
/// drawing, which turn the order of the hashes either way.
#[test]
fn two_named_faces_merged_keep_the_name_of_the_earlier_node_whatever_their_hashes() {
    let mut found = Vec::new();
    let sides = [
        Wall { normal: Vec3 { x: 0.0, y: -1.0, z: 0.0 }, at: Point3 { x: 0.0, y: 0.0, z: 0.0 } },
        Wall { normal: Vec3 { x: 0.0, y: 0.0, z: 1.0 }, at: Point3 { x: 0.0, y: 0.0, z: 10.0 } },
    ];
    let orders = [TwoBars { worked: 1, tool: 2, tool_first: 0 }, TwoBars { worked: 3, tool: 1, tool_first: 0 }];
    for order in orders {
        for tool_first in [200, 300, 400, 500] {
            for side in &sides {
                let bars = TwoBars { tool_first, ..order };
                let merged = two_bars(bars, side, &mut found);
                let earlier = if bars.worked < bars.tool { merged.worked } else { merged.tool };
                if earlier.is_none() || merged.united != earlier {
                    found.push(format!(
                        "{bars:?}: the wall {:?} was {:?} on the earlier bar, is {:?} after the union",
                        side.normal, earlier, merged.united
                    ));
                }
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Three rectangles drawn in one sketch at a height of 6, each from four entities of its own numbered on from 300,
/// and the sources of their walls: the slots of one cut.
fn three_slots(first_from: f64) -> Drawn {
    let froms = [first_from, 30.0, 50.0];
    let mut edges_of_regions = Vec::new();
    for (region, from) in (0_u32..).zip(froms) {
        let p = |x: f64, y: f64| Point2 { x, y };
        let corners = [p(from, -5.0), p(from + 5.0, -5.0), p(from + 5.0, 25.0), p(from, 25.0)];
        let edges: Vec<TaggedEdge<u32>> = (0..4)
            .map(|i| TaggedEdge {
                curve: Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % 4] }),
                tag: region * 4 + u32::try_from(i).expect("four"),
            })
            .collect();
        let outer = Contour::new(edges).expect("a closed rectangle");
        edges_of_regions.push(encode(&outer, &[], &|edge: &TaggedEdge<u32>| EdgeRole::Named { face: edge.tag }));
    }
    let plane = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 6.0 }, ..Frame3::WORLD };
    let sides = (0..12)
        .map(|i| SideSource { from: ProfileFrom::Sketch(EntityKey::from_bits(300 + i)), piece: 0, cut_by: None })
        .collect();
    let regions = (0..3).map(|i| ProfileFrom::Sketch(EntityKey::from_bits(400 + i))).collect();
    let reach =
        PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(10.0), ends: ToolEnds::OneSidedCut });
    Drawn {
        work: Work::Prism(PrismAsk {
            profiles: Profiles { plane, regions: edges_of_regions },
            reach,
            combine: Combine::Cut,
        }),
        roles: RoleSources::Profile { sides, regions },
    }
}

/// A bar of 80 x 20 x 10 with three slots 4 deep across its top, the first from `first_from`: the names of the
/// pieces of the top that do not move - between the second and the third slot and past the third - and how many
/// pieces the top is in.
fn slots_document(first_from: f64, found: &mut Vec<String>) -> Vec<Option<NameId>> {
    let mut k = Kernel::new();
    let what = format!("slots from {first_from}");
    let bar = prism(
        &rect(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 80.0, y: 20.0 } }, 100),
        up(10.0),
        Combine::NewBody,
    );
    k.apply(Ask { sources: bar.roles, ..Ask::new_body(BASE, bar.work) }).expect("the bar");
    let slots = three_slots(first_from);
    let cut = match k.apply(Ask {
        sources: slots.roles,
        ..Ask::on(Lands { body: AFTER, from: BASE }, slots.work, Intent::RemovesVolumeInside)
    }) {
        Ok(cut) => cut,
        Err(refusal) => {
            found.push(format!("{what}: refused {:?}", refusal.reason));
            return Vec::new();
        }
    };
    let shown = shown(&k, &cut, found, &what);
    found.extend(faults(&k, &cut, Neighbours::OneFacePerSurface).into_iter().map(|f| format!("{what}: {f}")));
    let top_at = |x: f64| {
        shown
            .faces
            .iter()
            .find(|f| f.normal.get().z > 0.99 && (f.at.z - 10.0).abs() < 1e-6 && (f.at.x - x).abs() < 1e-6)
            .map(|f| f.name)
    };
    vec![top_at(42.5), top_at(67.5)]
}

#[test]
fn the_pieces_of_a_cut_face_that_do_not_move_keep_their_names_when_a_piece_beside_them_goes() {
    let mut found = Vec::new();
    let all_four = slots_document(10.0, &mut found);
    if all_four.iter().any(Option::is_none) {
        found.push(format!("slots from 10: the pieces of the top that do not move were not found: {all_four:?}"));
    }
    // the first slot nearer the end, then reaching past it: the piece of the top left of it narrows, then goes
    for first_from in [5.0, 1.0, -1.0, -3.0] {
        let now = slots_document(first_from, &mut found);
        if now != all_four {
            found.push(format!("slots from {first_from}: the pieces that did not move are {now:?}, were {all_four:?}"));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// A bar split at `z`: what the split shows.
fn split_document(z: f64, found: &mut Vec<String>) -> Names {
    let mut k = Kernel::new();
    let what = format!("a bar split at {z}");
    let bar = prism(
        &rect(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 30.0, y: 10.0 } }, 100),
        up(10.0),
        Combine::NewBody,
    );
    k.apply(Ask { sources: bar.roles, ..Ask::new_body(BASE, bar.work) }).expect("the bar");
    let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
    let split = k
        .apply(Ask::on(Lands { body: AFTER, from: BASE }, Work::SplitBody(SplitAsk { plane: level(z) }), intent))
        .expect("the split");
    let shown = shown(&k, &split, found, &what);
    Names { faces: shown.face_names, edges: shown.edge_names }
}

#[test]
fn the_pieces_of_a_split_name_every_face_and_edge_of_their_own_alike_on_every_build() {
    let mut found = Vec::new();
    for z in [2.0, 5.0, 9.5] {
        let once = split_document(z, &mut found);
        if once != split_document(z, &mut found) {
            found.push(format!("a bar split at {z}: a second build names otherwise"));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
