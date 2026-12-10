//! The steps a pick is looked for by: the place of an edge a pick saw, found again on another drawing of the same
//! curve; the same edge between the same faces; the only face of a body; the other piece of a face or an edge told.

use qymcad_kernel_port::{
    Absorbed, EdgeName, EndFaces, EntityKey, FaceName, FacePair, FaceRole, Junction, NamedAfter, NewName, NodeKey,
};
use qymcad_mesh::{FaceTriangles, Mesh, Triangle, TriangleIndex, VertexIndex};

use super::*;

/// An arc of radius `radius` about the origin in the XY plane, from 0 to 1 rad, drawn as `chords` chords.
fn arc(radius: f64, chords: u32) -> Vec<Point3> {
    (0..=chords)
        .map(|i| {
            let angle = f64::from(i) / f64::from(chords);
            Point3 { x: radius * angle.cos(), y: radius * angle.sin(), z: 0.0 }
        })
        .collect()
}

/// Where a pick saw the edge drawn as `points`.
fn seen(points: &[Point3]) -> PlaceHint {
    line_middle(points).expect("a line of two points or more").hint
}

/// One edge drawn twice: as it is drawn now, and as it was drawn when a pick saw it.
struct Drawn<'d> {
    now: &'d [Point3],
    then: &'d [Point3],
}

/// Whether the edge stands now where a pick saw it then.
fn found(drawn: &Drawn<'_>) -> bool {
    let now = line_middle(drawn.now).expect("a line of two points or more");
    same_place(Sighting { now, seen: seen(drawn.then) })
}

/// ONE ARC DRAWN TWICE STANDS IN ONE PLACE: the middle of an arc of R100 drawn with 33 chords stands 4 um off the
/// middle of the same arc drawn with 41, within the sag of the chord holding it (7.4 um); its direction is the same.
/// A straight line moved by 2 um, whose every drawing is the line, is not where it was seen, nor is an arc of R100.002
/// drawn alike. Measured before: the arc drawn twice was not found, as 18 picks of a rounding on the curved edges of a
/// file of the released program were not.
#[test]
fn an_arc_drawn_with_other_chords_stands_where_it_was_seen() {
    let (fine, coarse) = (arc(100.0, 41), arc(100.0, 33));
    assert!(found(&Drawn { now: &fine, then: &coarse }), "the same arc drawn with other chords");
    assert!(found(&Drawn { now: &coarse, then: &fine }), "and the other way round");
    let line = |y: f64| vec![Point3 { x: 0.0, y, z: 0.0 }, Point3 { x: 10.0, y, z: 0.0 }];
    assert!(found(&Drawn { now: &line(0.0), then: &line(0.0) }), "a line where it was");
    assert!(!found(&Drawn { now: &line(0.002), then: &line(0.0) }), "a line moved by 2 um");
    assert!(!found(&Drawn { now: &arc(100.02, 41), then: &fine }), "an arc grown by 20 um, drawn alike");
}

/// A FACE IS WHERE A PICK SAW IT ONLY AT ITS PLACE AND FACING ITS WAY: a face whose centre a file of the released
/// program kept in single precision at 1000 mm (3e-5 mm off) is where it was; a face moved by the smallest step a
/// person types (from 10 to 10.001 mm) and a face turned over at the same centre are not. Red before: both were
/// taken, the step because 10.001 - 10 rounds to 0.000999999999999446, under the cut of 1e-3 mm, the turned face
/// because the directions were compared either way.
#[test]
fn a_face_moved_by_the_least_step_or_turned_over_is_not_where_it_was_seen() {
    let face = |x: f64, way: Unit3| Standing {
        hint: PlaceHint { at: Point3 { x, y: 0.0, z: 0.0 }, way: Some(way) },
        bend: Bend::NONE,
        sense: Sense::Facing,
    };
    let seen = |x: f64| PlaceHint { at: Point3 { x, y: 0.0, z: 0.0 }, way: Some(Unit3::Z) };
    let kept = f64::from(1000.0001_f32);
    assert!(same_place(Sighting { now: face(1000.0001, Unit3::Z), seen: seen(kept) }), "kept in single precision");
    assert!(!same_place(Sighting { now: face(10.001, Unit3::Z), seen: seen(10.0) }), "moved by 0.001 mm");
    assert!(!same_place(Sighting { now: face(10.0, Unit3::Z.reversed()), seen: seen(10.0) }), "turned over");
}

/// A PLACE FAR FROM THE ORIGIN KEPT IN SINGLE PRECISION IS WHERE IT WAS: a face whose centre stands 9 m out along
/// each axis, kept by a file of the released program in single precision (each coordinate 4.8e-4 mm off, 8.3e-4 mm
/// in all, under the step of 9.8e-4 mm single precision has there), is where it was seen. Red before: the cut of
/// 5e-4 mm lost it.
#[test]
fn a_place_far_from_the_origin_kept_in_single_precision_is_where_it_was() {
    let at = 9000.00048;
    let kept = f64::from(9000.00048_f32);
    let now = Standing {
        hint: PlaceHint { at: Point3 { x: at, y: at, z: at }, way: Some(Unit3::Z) },
        bend: Bend::NONE,
        sense: Sense::Facing,
    };
    let seen = PlaceHint { at: Point3 { x: kept, y: kept, z: kept }, way: Some(Unit3::Z) };
    assert!(same_place(Sighting { now, seen }), "kept {kept}, now {at}");
}

/// The names and the live geometry of a body for the steps of a pick.
struct Bench {
    names: NameTable,
    built: Built<NameId>,
    /// The lines the edges are drawn as; none where only the edges' own places matter.
    lines: Vec<EdgeLine>,
    /// The axes of the round faces; none here.
    axes: BTreeMap<NameId, AxisLine>,
}

impl Bench {
    fn live(&self) -> Live<'_> {
        Live {
            built: &self.built,
            lines: &self.lines,
            axes: &self.axes,
            names: &self.names,
            witnessing: None,
            pools: None,
        }
    }

    /// `picked` looked for with what a pick saw, and how it was found.
    fn pick(&self, picked: Picked) -> Picking {
        let mut found = Vec::new();
        let now = pick(picked, &self.live(), &mut found);
        Picking { now, by: found.iter().map(|f| f.by).collect() }
    }
}

/// What a pick found, and by which steps.
#[derive(Debug, PartialEq)]
struct Picking {
    now: Option<NameId>,
    by: Vec<FoundBy>,
}

/// A face name of node 1 in `role` made from the entity `entity`, piece `piece` of it (0 for the whole).
fn face_name(role: FaceRole, entity: u64, piece: u16) -> FaceName {
    let source = NameSource::Entity { entity: EntityKey::from_bits(entity) };
    FaceName { piece, ..FaceName::whole(NodeKey::from_bits(1), role, source) }
}

/// `name` filed in `names`.
fn face(names: &mut NameTable, name: FaceName) -> NameId {
    names.intern(&NewName::Face { id: NameId::of_face(&name), name }).expect("a fresh face name")
}

/// An edge as a check names it: the faces it runs between, the faces at its ends, its number among its twins.
#[derive(Clone, Copy)]
struct EdgeOf {
    faces: [NameId; 2],
    ends: [NameId; 2],
    index: u16,
}

/// The edge `of`, filed in `names`.
fn edge(names: &mut NameTable, of: EdgeOf) -> NameId {
    let [first, second] = of.ends;
    let name =
        EdgeName { faces: FacePair::of(of.faces), ends: EndFaces::of([Some(first), Some(second)]), index: of.index };
    names.intern(&NewName::Edge { id: NameId::of_edge(&name), name }).expect("a fresh edge name")
}

/// A straight edge named `name` along X at height `y`, 10 mm long.
fn straight(name: NameId, y: f64) -> MeshEdge<NameId> {
    let start = Point3 { x: 0.0, y, z: 0.0 };
    let end = Point3 { x: 10.0, y, z: 0.0 };
    MeshEdge {
        name,
        start,
        end,
        middle: Point3 { x: 5.0, y, z: 0.0 },
        tangent: Unit3::X,
        shape: EdgeShape::Other,
        face_normal: None,
    }
}

/// The faces of a wall and a base the edges stand between: the base the pick saw gave way to the base of today, whose
/// edges with the wall are named after a piece of it, and two faces the edges end at.
struct Pair {
    wall: NameId,
    base_before: NameId,
    base_piece: NameId,
    end_a: NameId,
    end_b: NameId,
}

fn pair(names: &mut NameTable) -> Pair {
    let wall = face(names, face_name(FaceRole::Wall, 1, 0));
    let base_before = face(names, face_name(FaceRole::CapStart, 2, 0));
    let base = face(names, face_name(FaceRole::CapStart, 3, 0));
    let base_piece = face(names, face_name(FaceRole::CapStart, 3, 1));
    let end_a = face(names, face_name(FaceRole::Wall, 4, 0));
    let end_b = face(names, face_name(FaceRole::Wall, 5, 0));
    let merged = NamedAfter { absorbed: vec![Absorbed { loser: base_before, winner: base }], new_names: Vec::new() };
    names.land(&merged, &[]).expect("the merge is filed");
    Pair { wall, base_before, base_piece, end_a, end_b }
}

/// THE ONE EDGE OF A PAIR IS THE SAME EDGE, WHATEVER ITS ENDS: the base a fillet's edge ran along gave way to a merged
/// base, and the one edge left between the wall and that base ends at another face. The released program took it as
/// the same edge; compared with its ends it was lost (measured before: no edge, nothing found).
#[test]
fn the_one_edge_of_a_pair_is_found_whatever_its_ends() {
    let mut names = NameTable::default();
    let p = pair(&mut names);
    let picked = edge(&mut names, EdgeOf { faces: [p.wall, p.base_before], ends: [p.end_a, p.end_b], index: 0 });
    let other_end = face(&mut names, face_name(FaceRole::Wall, 6, 0));
    let live = edge(&mut names, EdgeOf { faces: [p.wall, p.base_piece], ends: [p.end_a, other_end], index: 0 });
    let built = Built::new(Mesh::default(), Vec::new(), vec![straight(live, 0.0)]).expect("a body of one edge");
    let bench = Bench { names, built, lines: Vec::new(), axes: BTreeMap::new() };
    let found = Picking { now: Some(live), by: vec![FoundBy::CanonicalEdge] };
    assert_eq!(bench.pick(Picked { name: picked, seen: None }), found);
}

/// TWINS OF ONE PAIR WITH THE SAME ENDS ARE NEVER TOLD BY THEIR NUMBER: the edge picked as the second twin is found by
/// the place the pick saw, the first twin, not by the number the build gave the twins this time; with no place it drops
/// out, and the reference says it is lost. Measured before: with no place the second twin was taken by its number.
#[test]
fn twins_of_a_pair_are_told_by_place_never_by_their_number() {
    let mut names = NameTable::default();
    let p = pair(&mut names);
    let picked = edge(&mut names, EdgeOf { faces: [p.wall, p.base_before], ends: [p.end_a, p.end_b], index: 1 });
    let first = edge(&mut names, EdgeOf { faces: [p.wall, p.base_piece], ends: [p.end_a, p.end_b], index: 0 });
    let second = edge(&mut names, EdgeOf { faces: [p.wall, p.base_piece], ends: [p.end_a, p.end_b], index: 1 });
    let edges = vec![straight(first, 0.0), straight(second, 5.0)];
    let built = Built::new(Mesh::default(), Vec::new(), edges).expect("a body of two edges");
    let bench = Bench { names, built, lines: Vec::new(), axes: BTreeMap::new() };
    let seen = PlaceHint { at: Point3 { x: 5.0, y: 0.0, z: 0.0 }, way: Some(Unit3::X) };
    let by_place = Picking { now: Some(first), by: vec![FoundBy::Place] };
    assert_eq!(bench.pick(Picked { name: picked, seen: Some(seen) }), by_place);
    let lost = Picking { now: None, by: Vec::new() };
    assert_eq!(bench.pick(Picked { name: picked, seen: None }), lost, "no place: the twins are a guess");
    let said = resolve(
        &TopoRef::one(Picked { name: picked, seen: None }),
        &bench.live(),
        Phrase::new(key!("rebuild-what-fillet-edges")),
    );
    assert!(matches!(said, Err(RefFault::Lost { .. })), "the reference says it is lost: {said:?}");
}

/// A PICK THE TABLE NEVER HELD, FOUND NOWHERE, IS SAID LOST: the number of an old kernel no recipe named (an edge of
/// a rounding of a file of schema 2) names what cannot be told, and a rounding on the rest says it left one out.
/// Reported behaviour: the rounding of a reported file built on three of its four edges and said nothing.
#[test]
fn a_pick_the_table_never_held_found_nowhere_is_said_lost() {
    let mut names = NameTable::default();
    let p = pair(&mut names);
    let kept = edge(&mut names, EdgeOf { faces: [p.wall, p.base_piece], ends: [p.end_a, p.end_b], index: 0 });
    let built = Built::new(Mesh::default(), Vec::new(), vec![straight(kept, 0.0)]).expect("a body of one edge");
    let bench = Bench { names, built, lines: Vec::new(), axes: BTreeMap::new() };
    let never = NameId::of_face(&face_name(FaceRole::Placed, 99, 0));
    let picks = TopoRef {
        query: TopoQuery::Picks(vec![Picked { name: kept, seen: None }, Picked { name: never, seen: None }]),
        expect: Cardinality::AtLeastOne,
    };
    let said = resolve(&picks, &bench.live(), Phrase::new(key!("rebuild-what-fillet-edges")));
    let lost = said.map(|resolved| resolved.lost).unwrap_or_default();
    assert_eq!(lost, vec![never], "the pick never held is said lost");
}

/// THE ONLY FACE OF A BODY is the face a lost face pick names: there is nothing to confuse it with (the face of a sheet
/// a thicken reads). Measured before: lost.
#[test]
fn the_only_face_of_a_body_is_found() {
    let mut names = NameTable::default();
    let picked = face(&mut names, face_name(FaceRole::CapStart, 1, 0));
    let only = face(&mut names, face_name(FaceRole::Wall, 2, 0));
    let corners =
        vec![Point3 { x: 0.0, y: 0.0, z: 0.0 }, Point3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 1.0, z: 0.0 }];
    let triangle = Triangle { corners: [VertexIndex::new(0), VertexIndex::new(1), VertexIndex::new(2)] };
    let mesh = Mesh::new(corners, vec![triangle]).expect("a mesh of one triangle");
    let faces = vec![FaceTriangles { name: only, triangles: vec![TriangleIndex::new(0)] }];
    let built = Built::new(mesh, faces, Vec::new()).expect("a body of one face");
    let bench = Bench { names, built, lines: Vec::new(), axes: BTreeMap::new() };
    let found = Picking { now: Some(only), by: vec![FoundBy::OnlyFace] };
    assert_eq!(bench.pick(Picked { name: picked, seen: None }), found);
}

/// A FACE PICK WITH A PLACE IS NOT CARRIED ONTO THE OTHER PIECE ELSEWHERE: a wall split, the piece picked gone, the
/// whole and another piece standing away from where the pick saw it. With the place seen the pick is lost; with no
/// place seen it goes to the other piece. Red before: it went to the other piece whatever the place said.
#[test]
fn a_face_pick_with_a_place_is_not_carried_onto_the_other_piece_elsewhere() {
    let mut names = NameTable::default();
    let picked = face(&mut names, face_name(FaceRole::Wall, 1, 1));
    let whole = face(&mut names, face_name(FaceRole::Wall, 1, 0));
    let other = face(&mut names, face_name(FaceRole::Wall, 1, 2));
    let corner = |x: f64, y: f64| Point3 { x, y, z: 0.0 };
    let corners = vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0), corner(5.0, 0.0), corner(6.0, 0.0)];
    let triangle =
        |a: u32, b: u32, c: u32| Triangle { corners: [VertexIndex::new(a), VertexIndex::new(b), VertexIndex::new(c)] };
    let mesh = Mesh::new(corners, vec![triangle(0, 1, 2), triangle(3, 4, 2)]).expect("a mesh of two triangles");
    let faces = vec![
        FaceTriangles { name: whole, triangles: vec![TriangleIndex::new(0)] },
        FaceTriangles { name: other, triangles: vec![TriangleIndex::new(1)] },
    ];
    let built = Built::new(mesh, faces, Vec::new()).expect("a body of two faces");
    let bench = Bench { names, built, lines: Vec::new(), axes: BTreeMap::new() };
    let far = PlaceHint { at: Point3 { x: 100.0, y: 100.0, z: 100.0 }, way: Some(Unit3::Z) };
    let lost = Picking { now: None, by: Vec::new() };
    assert_eq!(bench.pick(Picked { name: picked, seen: Some(far) }), lost, "a place seen");
    let carried = Picking { now: Some(other), by: vec![FoundBy::OtherPiece] };
    assert_eq!(bench.pick(Picked { name: picked, seen: None }), carried, "no place seen");
}

/// A REFERENCE CARRIED ONTO THE OTHER PIECE OF A FACE IS TOLD as one found by place: the node is yellow with the note
/// the person accepts, and the count of the status line stays the finds by place. Measured before: no note.
#[test]
fn the_other_piece_is_told_as_a_find_by_place() {
    let mut report = crate::RebuildReport::default();
    let node = qymcad_doc::IdAlloc::past(1, None).fresh::<Node>();
    let mut names = NameTable::default();
    let was = face(&mut names, face_name(FaceRole::Wall, 1, 1));
    let now = face(&mut names, face_name(FaceRole::Wall, 1, 2));
    let notes = crate::land::notes_of(&[Found { was, now, by: FoundBy::OtherPiece }], &mut report, node);
    assert_eq!(notes, vec![crate::NodeNote::FoundByPlace { was, now }]);
    assert_eq!(report.found_by_place, 0, "the status line counts the finds by place");
}

/// AN EDGE FOUND AS THE OTHER PIECE MARKS ITS STEP: a tube across a wall split into pieces, the edge picked between the
/// tube and the old piece of the wall, gone; live stand the edge of the tube with the whole wall at y = -21 and with
/// the other piece at y = 21. With no place seen, the pick goes to the edge on the other piece, and the step that took
/// it is told as a find by place.
#[test]
fn an_edge_found_as_the_other_piece_marks_its_step() {
    let mut names = NameTable::default();
    let tube = face(&mut names, face_name(FaceRole::Wall, 1, 0));
    let whole = face(&mut names, face_name(FaceRole::Wall, 2, 0));
    let old_piece = face(&mut names, face_name(FaceRole::Wall, 2, 1));
    let new_piece = face(&mut names, face_name(FaceRole::Wall, 2, 2));
    let ends =
        [face(&mut names, face_name(FaceRole::CapStart, 3, 0)), face(&mut names, face_name(FaceRole::CapEnd, 3, 0))];
    let picked = edge(&mut names, EdgeOf { faces: [tube, old_piece], ends, index: 0 });
    let of_whole = edge(&mut names, EdgeOf { faces: [tube, whole], ends, index: 0 });
    let of_piece = edge(&mut names, EdgeOf { faces: [tube, new_piece], ends, index: 0 });
    let edges = vec![straight(of_whole, -21.0), straight(of_piece, 21.0)];
    let built = Built::new(Mesh::default(), Vec::new(), edges).expect("a body of two edges");
    let bench = Bench { names, built, lines: Vec::new(), axes: BTreeMap::new() };
    let carried = Picking { now: Some(of_piece), by: vec![FoundBy::OtherPiece] };
    assert_eq!(bench.pick(Picked { name: picked, seen: None }), carried, "the edge on the other piece");
    let mut report = crate::RebuildReport::default();
    let node = qymcad_doc::IdAlloc::past(1, None).fresh::<Node>();
    let found = Found { was: picked, now: of_piece, by: FoundBy::OtherPiece };
    let notes = crate::land::notes_of(&[found], &mut report, node);
    assert_eq!(notes, vec![crate::NodeNote::FoundByPlace { was: picked, now: of_piece }], "the step is marked");
}

/// The arc of R5 about `centre` in the XY plane over `share`, drawn as `chords` chords.
fn arc_share(centre: Point3, share: Share, chords: u32) -> Vec<Point3> {
    (0..=chords)
        .map(|i| {
            let angle = share.from + (share.to - share.from) * f64::from(i) / f64::from(chords);
            Point3 { x: centre.x + 5.0 * angle.cos(), y: centre.y + 5.0 * angle.sin(), z: centre.z }
        })
        .collect()
}

/// A share of the arc, in radians round it.
#[derive(Clone, Copy)]
struct Share {
    from: f64,
    to: f64,
}

/// A body whose live edges are drawn as `shares` of the arc about `centre`, beside a straight edge away from it, and
/// a pick whose faces no live edge runs between: the pick, the bench, and the names of the live shares in order.
struct Grown {
    picked: NameId,
    bench: Bench,
    live: Vec<NameId>,
}

fn grown(centre: Point3, shares: &[Share]) -> Grown {
    let mut names = NameTable::default();
    let p = pair(&mut names);
    let gone = face(&mut names, face_name(FaceRole::Wall, 7, 0));
    let picked = edge(&mut names, EdgeOf { faces: [gone, p.base_piece], ends: [p.end_a, p.end_b], index: 0 });
    let live: Vec<NameId> = (0..shares.len())
        .map(|k| {
            let index = u16::try_from(k).expect("a few shares");
            edge(&mut names, EdgeOf { faces: [p.wall, p.base_piece], ends: [p.end_a, p.end_b], index })
        })
        .collect();
    let beside = edge(&mut names, EdgeOf { faces: [p.wall, p.end_a], ends: [p.end_b, p.base_piece], index: 0 });
    // the mesh edges stand anywhere: the place steps read the lines the edges are drawn as
    let edges = live.iter().chain([&beside]).map(|n| straight(*n, 100.0)).collect();
    let built = Built::new(Mesh::default(), Vec::new(), edges).expect("a body of the shares and one edge beside");
    let drawn = |name: NameId, points: Vec<Point3>| EdgeLine {
        name,
        points,
        junction: Junction::Sharp { lean: None },
        faces: Vec::new(),
    };
    let mut lines: Vec<EdgeLine> =
        live.iter().zip(shares).map(|(name, share)| drawn(*name, arc_share(centre, *share, 41))).collect();
    let away = |x: f64| Point3 { x: centre.x + x, y: centre.y + 10.0, z: centre.z };
    lines.push(drawn(beside, vec![away(0.0), away(10.0)]));
    Grown { picked, bench: Bench { names, built, lines, axes: BTreeMap::new() }, live }
}

/// Where a pick saw the share of the arc about `centre`: the middle of it drawn with 33 chords.
fn seen_share(centre: Point3, share: Share) -> PlaceHint {
    seen(&arc_share(centre, share, 33))
}

/// AN EDGE GROWN OR SHORTENED SINCE IT WAS PICKED IS FOUND WHERE IT RUNS THROUGH THE PLACE SEEN, its faces named anew:
/// over arcs of R5 at the origin and 9 m out, each piece of an arc of one radian cut in 2 to 4 seen and the whole arc
/// live (grown), the whole seen and each piece live (shortened: found when the middle of the whole lies inside the
/// piece; the middle piece of three stands where the whole did and is found by its middle), each drawn with other
/// chords than it was seen with. Two pieces meeting where the pick saw it are no one edge, and a place 5 um off the arc
/// or the way seen across it is lost. Red before: every grown and shortened pick was lost.
#[test]
fn an_edge_grown_or_shortened_since_it_was_picked_is_found_where_it_runs_through_the_place_seen() {
    let whole = Share { from: 0.0, to: 1.0 };
    let lost = Picking { now: None, by: Vec::new() };
    for centre in [Point3::ORIGIN, Point3 { x: 9000.0, y: 9000.0, z: 9000.0 }] {
        for k in 2..=4_u32 {
            for j in 0..k {
                let piece = Share { from: f64::from(j) / f64::from(k), to: f64::from(j + 1) / f64::from(k) };
                let g = grown(centre, &[whole]);
                let found = Picking { now: Some(g.live[0]), by: vec![FoundBy::Place] };
                let at = seen_share(centre, piece);
                assert_eq!(g.bench.pick(Picked { name: g.picked, seen: Some(at) }), found, "grown: {j} of {k}");
                // a piece ending at the middle of the whole holds it within the sag of a chord only, either way: two
                // pieces meeting there are tried below
                let middle = 0.5;
                if (piece.from - middle).abs() < 1e-9 || (piece.to - middle).abs() < 1e-9 {
                    continue;
                }
                let s = grown(centre, &[piece]);
                let expected = if piece.from < middle && middle < piece.to {
                    Picking { now: Some(s.live[0]), by: vec![FoundBy::Place] }
                } else {
                    Picking { now: None, by: Vec::new() }
                };
                let at = seen_share(centre, whole);
                assert_eq!(s.bench.pick(Picked { name: s.picked, seen: Some(at) }), expected, "shortened: {j} of {k}");
            }
        }
        let halves = grown(centre, &[Share { from: 0.0, to: 0.5 }, Share { from: 0.5, to: 1.0 }]);
        let at = seen_share(centre, whole);
        assert_eq!(halves.bench.pick(Picked { name: halves.picked, seen: Some(at) }), lost, "two pieces meet there");
        let g = grown(centre, &[whole]);
        let at = seen_share(centre, Share { from: 0.0, to: 0.5 });
        let off = PlaceHint { at: at.at + (at.at - centre) * (0.005 / 5.0), ..at };
        assert_eq!(g.bench.pick(Picked { name: g.picked, seen: Some(off) }), lost, "5 um off the arc");
        let across = PlaceHint { way: Some(Unit3::Z), ..at };
        assert_eq!(g.bench.pick(Picked { name: g.picked, seen: Some(across) }), lost, "the way seen across the arc");
    }
}
