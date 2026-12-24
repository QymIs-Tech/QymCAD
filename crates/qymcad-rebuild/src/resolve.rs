//! THE TOPOLOGY RESOLVER: a stored reference ([`TopoRef`]) evaluated afresh against the faces and edges of a body as
//! it was built this time. The one job owned here is "find what a reference asks for, or say it is not there": a
//! reference is a query, the result a set, its count judged by [`TopoRef::admit`]; nothing is guessed.
//!
//! A picked name is looked for in a fixed order, kept from the measured behaviour: the name itself; the record of a
//! merge it gave way in ([`NameTable::absorbed_target_among`]); the same edge between the same faces after a face was
//! split or merged ([`NameTable::canonical_edge`]: the one edge of the pair, else the one with the same faces at its
//! ends); the one element of the same recipe ([`NameTable::same_recipe`]); the only face of the body, for a face; the
//! one element standing exactly where it was picked, which is told to the person; for an edge, the one edge whose
//! line runs through the place it was picked at the way it was picked - an edge grown or shortened since - told as a
//! find by place; the other piece of a split edge, or of a face picked with no place ([`NameTable::other_piece`]),
//! told as a find by place is. A twin is never taken by its number. Anything else drops out and the holder of the
//! reference says so.
//!
//! The pass resolves every reference of a node through it; an operation or a fact of the session resolves a reference
//! on the derived bodies through the same rule ([`Derived::resolve`]), so a reference reads the same everywhere.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    Axis3, Cardinality, ExtremeEnd, Id, NameId, NameTable, Node, Picked, PlaceHint, RefFault, RoleFilter, TopoKind,
    TopoQuery, TopoRef, TopoSource,
};
use qymcad_kernel_port::{EdgeLine, Junction, Lean, NameSource, VertexEnd};
use qymcad_math::measure::Segment3;
use qymcad_math::{Angle, AxisLine, Point3, Unit3, tol};
use qymcad_mesh::{Built, EdgeShape, MeshEdge};
use qymcad_phrase::{Phrase, key};

use crate::ctx::{ref_refusal, what};
use crate::derived::{SeenAt, Witness, Witnesses};
use crate::{BodyKey, Derived, Found, FoundBy, RebuildRefusal};
use neighbours::{by_neighbours, neighbours_of};
use place::{Bend, OnFace, Sense, Sighting, Standing, reach, same_place, turned_within};

mod neighbours;
pub(crate) mod on_shape;
mod place;
#[cfg(test)]
mod tests;

/// What a reference resolved to.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Resolved {
    /// The names found, in the order of the query.
    pub(crate) names: Vec<NameId>,
    /// The names carried onto another one on the way.
    pub(crate) found: Vec<Found>,
    /// The edges picked in the query, at any depth of it, which are gone and were carried onto none: the rest
    /// resolved without them, and the node says so.
    pub(crate) lost: Vec<NameId>,
}

/// The live geometry of one body and the names it stands on.
pub(crate) struct Live<'a> {
    pub(crate) built: &'a Built<NameId>,
    /// The lines its edges are drawn as: where an edge stands for a reference ([`Live::place`]).
    pub(crate) lines: &'a [EdgeLine],
    /// The axis of each round face ([`crate::BodyDerived::axes`]): what a round face grown along it is found by
    /// ([`Live::face_holds`]).
    pub(crate) axes: &'a BTreeMap<NameId, AxisLine>,
    pub(crate) names: &'a NameTable,
    /// Where the faces references name stood when last found by name, and where a face found by name now is
    /// written; `None` where no witness is kept (a check of an element that is no reference of a node).
    pub(crate) witnessing: Option<Witnessing<'a>>,
    /// The elements a pick is looked for among, when the derived data keeps them; `None` in a pass, whose table of
    /// names still grows.
    pub(crate) pools: Option<&'a BodyPools>,
}

/// THE ELEMENTS A PICK IS LOOKED FOR AMONG on one body of derived data that no longer changes, remembered by the
/// derived data ([`Derived::resolve`]): a tool reads the references of a node on every frame, and the vertices alone
/// are a walk of every vertex name of the document against the edges of the body.
#[derive(Debug, Default)]
pub(crate) struct BodyPools {
    faces: Vec<NameId>,
    edges: Vec<NameId>,
    vertices: Vec<NameId>,
}

impl BodyPools {
    /// The pools of `live`, worked out once.
    pub(crate) fn of(live: &Live<'_>) -> BodyPools {
        BodyPools { faces: live.faces(), edges: live.edges(), vertices: live.vertices() }
    }
}

/// The witnesses a resolution on one body reads, and where it writes the faces it finds by name.
#[derive(Clone, Copy)]
pub(crate) struct Witnessing<'a> {
    /// The body resolved on.
    pub(crate) body: BodyKey,
    /// Where the faces stood when the last run found them by name.
    pub(crate) before: &'a Witnesses,
    /// Where this run writes the faces it finds by name; `None` for a resolution that keeps no witness (a tool's read).
    pub(crate) seen: Option<&'a RefCell<Vec<Witness>>>,
}

/// The pool a query takes its elements from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pool {
    Faces,
    Edges,
    Vertices,
}

impl Live<'_> {
    fn faces(&self) -> Vec<NameId> {
        self.built.faces().iter().map(|f| f.name).collect()
    }

    fn edges(&self) -> Vec<NameId> {
        self.built.edges().iter().map(|e| e.name).collect()
    }

    /// The vertices of the table whose edges are all live.
    fn vertices(&self) -> Vec<NameId> {
        let edges: BTreeSet<NameId> = self.edges().into_iter().collect();
        self.names
            .vertex_ids()
            .filter(|v| self.names.vertex_name(*v).is_some_and(|n| n.edges().iter().all(|e| edges.contains(e))))
            .collect()
    }

    /// The elements of a pool: the ones remembered when the body's pools are kept ([`BodyPools`]), else worked out.
    fn pool(&self, pool: Pool) -> Cow<'_, [NameId]> {
        match (pool, self.pools) {
            (Pool::Faces, Some(kept)) => Cow::Borrowed(&kept.faces),
            (Pool::Edges, Some(kept)) => Cow::Borrowed(&kept.edges),
            (Pool::Vertices, Some(kept)) => Cow::Borrowed(&kept.vertices),
            (Pool::Faces, None) => Cow::Owned(self.faces()),
            (Pool::Edges, None) => Cow::Owned(self.edges()),
            (Pool::Vertices, None) => Cow::Owned(self.vertices()),
        }
    }

    fn edge(&self, name: NameId) -> Option<&MeshEdge<NameId>> {
        self.built.edge_named(&name)
    }

    /// Where an element stands and which way it faces: the point and normal of a face ([`Live::face_point`]), the
    /// middle of the line an edge is drawn as and the direction of that line there ([`line_middle`]), the point of a
    /// vertex.
    pub(crate) fn place(&self, name: NameId) -> Option<PlaceHint> {
        self.standing(name).map(|standing| standing.hint)
    }

    /// The one face of `pool` that holds the place `seen` ([`Live::face_holds`]); `None` when none or several do.
    fn face_holding(&self, pool: &[NameId], seen: PlaceHint) -> Option<NameId> {
        let on: Vec<NameId> = pool.iter().copied().filter(|n| self.face_holds(*n, seen)).collect();
        if let [now] = on.as_slice() { Some(*now) } else { None }
    }

    /// WHETHER THE FACE `name` HOLDS THE PLACE `seen`. A flat face: the point lies on one of its triangles, and the
    /// face faces the way seen, as [`same_place`] judges a way ([`turned_within`]). A round face, seen as a curved
    /// face is - its centre, with no way: the face grown or shrunk along its axis, its centre moved along that axis
    /// alone ([`Live::round_face_holds`]). A curved face with no axis (a spline's): the point lies on it, within the
    /// sag a mesh of a curved face may differ by ([`Live::on_face`]). A flat face holds no place seen with no way.
    fn face_holds(&self, name: NameId, seen: PlaceHint) -> bool {
        let Some(face) = self.built.faces().iter().find(|f| f.name == name) else { return false };
        match (face.face.normal(), seen.way) {
            (Some(now), Some(was)) => {
                turned_within(now.get().dot(was.get()), Bend::NONE) && self.on_face(face, OnFace::Flat(seen.at))
            }
            (None, None) if self.axes.contains_key(&name) => self.round_face_holds(name, seen.at),
            (None, None) => self.on_face(face, OnFace::Curved(seen.at)),
            (Some(_), None) | (None, Some(_)) => false,
        }
    }

    /// WHETHER THE ROUND FACE `name` IS THE FACE WHOSE CENTRE STOOD AT `was` before it grew or shrank along its axis:
    /// the centre moved along the axis alone - off it no farther than the sag a mesh of a curved face may differ by
    /// ([`tol::SAG_MAX`]) - and the place it stood at falls within the stretch of the axis the face covers now. A face
    /// of part of a turn (a rounding) keeps its radius and its side of the axis so; a whole turn centres on its axis
    /// whatever its radius, so two whole round faces on one axis over one stretch (the walls of a tube) both hold the
    /// place, and [`Live::face_holding`] takes neither. Reported behaviour: a face renamed after its base was edited
    /// was lost, its centre moved; a round face was lost the same way.
    fn round_face_holds(&self, name: NameId, was: Point3) -> bool {
        let Some(axis) = self.axes.get(&name) else { return false };
        let Some(face) = self.built.faces().iter().find(|f| f.name == name) else { return false };
        let way = axis.direction.get();
        let moved = was - face.face.centroid();
        let across = moved - way * moved.dot(way);
        if across.length() > tol::SAG_MAX.mm {
            return false;
        }
        let Some(span) = axis.span_of(self.built.face_corners(&name)) else { return false };
        let along = |p: Point3| (p - axis.origin).dot(way);
        let reach = reach(was);
        along(was) >= along(span.from) - reach && along(was) <= along(span.to) + reach
    }

    /// Where an element stands, and how far a place seen of it on another drawing of its line may stand off that: no
    /// way at all for a face and a vertex, the bend of its line at the middle for an edge ([`line_middle`]).
    fn standing(&self, name: NameId) -> Option<Standing> {
        if let Some(face) = self.built.faces().iter().find(|f| f.name == name) {
            let hint = PlaceHint { at: self.face_point(name, face), way: face.face.normal() };
            return Some(Standing { hint, bend: Bend::NONE, sense: Sense::Facing });
        }
        if let Some(edge) = self.edge(name) {
            let drawn = self.lines.iter().find(|l| l.name == name).and_then(|l| line_middle(&l.points));
            let exact = Standing {
                hint: PlaceHint { at: edge.middle, way: Some(edge.tangent) },
                bend: Bend::NONE,
                sense: Sense::EitherWay,
            };
            return Some(drawn.unwrap_or(exact));
        }
        self.vertex_point(name).map(|at| Standing {
            hint: PlaceHint { at, way: None },
            bend: Bend::NONE,
            sense: Sense::EitherWay,
        })
    }

    /// Where a live edge starts, as the body walks it.
    pub(crate) fn edge_start(&self, edge: NameId) -> Option<Point3> {
        self.edge(edge).map(|e| e.start)
    }

    /// The point of the line a live edge is drawn as a quarter of its length on from its start, as the body walks it:
    /// the way along an edge whose ends are one point. Its start where the edge is drawn as no line.
    pub(crate) fn edge_toward(&self, edge: NameId) -> Option<Point3> {
        let start = self.edge_start(edge)?;
        let Some(line) = self.lines.iter().find(|l| l.name == edge) else { return Some(start) };
        Some(crate::mesh_edges::at_share(&line.points, 0.25).map_or(start, |on| on.at))
    }

    /// WHETHER THE LINE EDGE `name` IS DRAWN AS RUNS THROUGH THE PLACE `seen` OF A PICK, the way the pick saw it there:
    /// a chord of the line holds the point within the sag of that chord and runs the way seen within its turn
    /// ([`Bend`]). An edge grown or shortened since it was picked - its pieces joined into one, or cut at another
    /// point - still runs through the place it was seen at, while its middle moved. No way seen, no line: no.
    /// The line is walked in double precision; a place kept in single precision stands within the reach
    /// [`same_place`] allows it.
    fn runs_through(&self, name: NameId, seen: PlaceHint) -> bool {
        if seen.way.is_none() {
            return false;
        }
        let Some(line) = self.lines.iter().find(|l| l.name == name) else { return false };
        line.points.windows(2).enumerate().any(|(k, pair)| {
            let Some(chord) = Segment3::new(pair[0], pair[1] - pair[0]) else { return false };
            let way = chord.direction();
            let now = Standing {
                hint: PlaceHint { at: chord.nearest(seen.at), way: Some(way) },
                bend: bend_at(&line.points, k, Some(way)),
                sense: Sense::EitherWay,
            };
            same_place(Sighting { now, seen })
        })
    }

    /// The point of a live vertex: the end its edges share, or the end of its one edge the name says.
    pub(crate) fn vertex_point(&self, vertex: NameId) -> Option<Point3> {
        let name = self.names.vertex_name(vertex)?;
        let edges: Vec<&MeshEdge<NameId>> = name.edges().iter().filter_map(|e| self.edge(*e)).collect();
        let first = edges.first()?;
        match name.end() {
            VertexEnd::Start => return Some(first.start),
            VertexEnd::Finish => return Some(first.end),
            VertexEnd::Meeting => {}
        }
        [first.start, first.end].into_iter().find(|p| {
            edges
                .iter()
                .all(|e| e.start.distance(*p) <= tol::SHARED_VERTEX.mm || e.end.distance(*p) <= tol::SHARED_VERTEX.mm)
        })
    }
}

/// WHERE AN EDGE STANDS FOR A REFERENCE, as the released program kept it beside a pick: the middle by length of the
/// line the edge is drawn as, each point in single precision as that program's kernel handed its lines out, and the
/// direction of the segment holding that middle; with it the bend of the line there ([`Bend`]). A file of the
/// released program keeps the place of every pick so, and a pick whose name a build no longer gives is found by an
/// edge standing there. With the exact middle and tangent of the curve the edges of a rounding stand a chord off their
/// places: measured on the private cooler sample, 13 picks of rounding 264 stood 0.46 um and 0.5 deg off the edges
/// they name, were not found, and the rounding was refused for edges it could not find where the released program
/// found them. `None` for a line of fewer than two points.
fn line_middle(points: &[Point3]) -> Option<Standing> {
    let line: Vec<Point3> = points.iter().map(|p| Point3 { x: single(p.x), y: single(p.y), z: single(p.z) }).collect();
    if line.len() < 2 {
        return None;
    }
    if let Some(on) = crate::mesh_edges::at_share(&line, 0.5)
        && let Some(a) = line.get(on.chord)
        && let Some(b) = line.get(on.chord + 1)
    {
        let way = (*b - *a).unit();
        let hint = PlaceHint { at: on.at, way };
        return Some(Standing { hint, bend: bend_at(&line, on.chord, way), sense: Sense::EitherWay });
    }
    line.last().map(|at| Standing {
        hint: PlaceHint { at: *at, way: Some(Unit3::Z) },
        bend: Bend::NONE,
        sense: Sense::EitherWay,
    })
}

/// The bend of `line` at its chord `k`, whose direction is `way`: the largest turn to the chord before and after it or
/// from the one before to the one after, and the sag of a chord of that turn, a circle through the three points
/// (`c / 2 * tan(angle / 4)` for a chord `c` turning `angle` to the next).
fn bend_at(line: &[Point3], k: usize, way: Option<Unit3>) -> Bend {
    let Some(way) = way else { return Bend::NONE };
    let chord = |j: usize| line.get(j).zip(line.get(j + 1)).and_then(|(a, b)| (*b - *a).unit());
    let before = k.checked_sub(1).and_then(chord);
    let after = chord(k + 1);
    let to_neighbours =
        [before, after].into_iter().flatten().map(|other| 1.0 - other.get().dot(way.get()).abs().min(1.0));
    // the turn across the chord too, from the one before it to the one after: another drawing of the curve holds the
    // middle on a chord anywhere in that run. Drawn in 51 points, the edges of nine of the 22 picks of a rounding
    // of a cooler stood 6.2e-5 of a turn from the chord of their middle, past its turn to its neighbours (5.07e-5).
    let across = before.zip(after).map(|(b, a)| 1.0 - b.get().dot(a.get()).abs().min(1.0));
    let turn = to_neighbours.chain(across).fold(0.0_f64, f64::max);
    let length = line.get(k).zip(line.get(k + 1)).map_or(0.0, |(a, b)| a.distance(*b));
    let angle = (1.0 - turn).clamp(-1.0, 1.0).acos();
    Bend { off: 0.5 * length * (0.25 * angle).tan(), turn }
}

/// A coordinate as the released kernel handed it out, in single precision.
fn single(value: f64) -> f64 {
    f64::from(qymcad_math::single(value))
}

/// The pool of a picked name: its kind by the table; a name the table does not hold - the copy of a bare mesh keeps
/// its names in no table - is an edge where the shape has an edge of that name, else it is taken as a face.
fn pool_of_name(name: NameId, live: &Live<'_>) -> Pool {
    match live.names.kind(name) {
        Some(TopoKind::Edge) => Pool::Edges,
        Some(TopoKind::Vertex) => Pool::Vertices,
        None if live.edge(name).is_some() => Pool::Edges,
        Some(TopoKind::Face) | None => Pool::Faces,
    }
}

/// RESOLVES `reference` on `live`, judging the count it expects. `what` names the reference for the person.
pub(crate) fn resolve(reference: &TopoRef, live: &Live<'_>, what: Phrase) -> Result<Resolved, RefFault> {
    let mut trail = Trail { found: Vec::new(), lost: Vec::new() };
    let names = query(&reference.query, live, &mut trail);
    let names = reference.admit(names, what)?;
    Ok(Resolved { names, found: trail.found, lost: trail.lost })
}

impl Derived {
    /// THE RESOLVER as a door: `reference` evaluated on the derived body `body` as it was last built, its count judged
    /// by the reference, the names it finds in the order of its query.
    ///
    /// # Errors
    ///
    /// [`RebuildRefusal::InputNotBuilt`] when the body is not built; [`RebuildRefusal::Reference`] with the fault of a
    /// reference that does not resolve or finds a count it does not take.
    pub fn resolve(&self, reference: &TopoRef, body: BodyKey) -> Result<Vec<NameId>, qymcad_doc::Refusal> {
        let derived =
            self.body(body).ok_or_else(|| RebuildRefusal::InputNotBuilt { maker: body.node }.of_node(body.node))?;
        let witnessing = Some(Witnessing { body, before: self.witnesses(), seen: None });
        let pools = self.pools_of(body, derived);
        let live = Live {
            built: &derived.built,
            lines: &derived.lines,
            axes: derived.kinds.axes(),
            names: self.names(),
            witnessing,
            pools: Some(&pools),
        };
        resolve(reference, &live, what(key!("rebuild-what-reference")))
            .map(|resolved| resolved.names)
            .map_err(|fault| ref_refusal(fault, body.node))
    }
}

/// One element a reference resolved to, with how it was found.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct One {
    /// The element.
    pub(crate) name: NameId,
    /// The resolution, for the names carried on the way.
    pub(crate) resolved: Resolved,
}

/// Resolves a reference that must name exactly one element, whatever count it declares.
pub(crate) fn resolve_one(reference: &TopoRef, live: &Live<'_>, what: Phrase) -> Result<One, RefFault> {
    let one = TopoRef { query: reference.query.clone(), expect: Cardinality::One };
    let resolved = resolve(&one, live, what.clone())?;
    let name = the_one(&resolved.names, what)?;
    Ok(One { name, resolved })
}

/// THE ONE ELEMENT a reference asking for one resolved to: the first of `names`, or the reference lost as `what`. The
/// one rule of "exactly one", for [`resolve_one`] and a reader that resolved the reference on its own way.
pub(crate) fn the_one(names: &[NameId], what: Phrase) -> Result<NameId, RefFault> {
    names.first().copied().ok_or(RefFault::Lost { what, was: None })
}

/// What resolving a query leaves beside the names: the names carried onto others, and the picks found nowhere.
struct Trail {
    found: Vec<Found>,
    lost: Vec<NameId>,
}

impl Trail {
    /// One pick looked for ([`pick`]); an edge found nowhere is noted lost, once, wherever in the query it stands, and
    /// so is a name the table never held (the number of an old kernel no recipe named: what it was cannot be told,
    /// and its loss is said rather than passed over). A face the table knows, found nowhere, is no edge left out of a
    /// blend: it takes its edges with it, and says so by their count.
    fn pick(&mut self, one: Picked, live: &Live<'_>) -> Option<NameId> {
        let found = pick(one, live, &mut self.found);
        let unknown = live.names.kind(one.name).is_none();
        let edge = pool_of_name(one.name, live) == Pool::Edges;
        if found.is_none() && (edge || unknown) && !self.lost.contains(&one.name) {
            self.lost.push(one.name);
        }
        found
    }
}

/// The names a query finds, without judging their count.
fn query(q: &TopoQuery, live: &Live<'_>, trail: &mut Trail) -> Vec<NameId> {
    match q {
        TopoQuery::Pick(one) => trail.pick(*one, live).into_iter().collect(),
        TopoQuery::Picks(many) => picks(many, live, trail),
        TopoQuery::OfNode { node, roles } => of_node(live, *node, *roles),
        TopoQuery::FromSource { source } => from_source(live, source),
        TopoQuery::Oriented { direction, within } => oriented(live, *direction, *within),
        TopoQuery::Extreme { axis, end } => extreme(live, *axis, *end),
        TopoQuery::Largest => largest(live),
        TopoQuery::Whole => live.faces(),
        TopoQuery::Leaning { edges, lean } => leaning(query(edges, live, trail), live, *lean),
        // every edge of the body: its named edges, without the walk of every face for each
        TopoQuery::Adjacent { faces } if **faces == TopoQuery::Whole => {
            live.edges().into_iter().filter(|e| live.names.edge_name(*e).is_some()).collect()
        }
        TopoQuery::Adjacent { faces } => adjacent(&query(faces, live, trail), live),
        TopoQuery::TangentChain { seed, within } => tangent_chain(query(seed, live, trail), live, within.cos()),
        TopoQuery::Between { first, second } => {
            let sides = Sides { first: query(first, live, trail), second: query(second, live, trail) };
            sides.joined_by(live)
        }
        TopoQuery::Union { first, second } => {
            let mut out = query(first, live, trail);
            let mut taken: BTreeSet<NameId> = out.iter().copied().collect();
            for name in query(second, live, trail) {
                if taken.insert(name) {
                    out.push(name);
                }
            }
            out
        }
        TopoQuery::Minus { from, take } => {
            let drop: BTreeSet<NameId> = query(take, live, trail).into_iter().collect();
            query(from, live, trail).into_iter().filter(|n| !drop.contains(n)).collect()
        }
        TopoQuery::Filter { from, keep } => {
            let keep: BTreeSet<NameId> = query(keep, live, trail).into_iter().collect();
            query(from, live, trail).into_iter().filter(|n| keep.contains(n)).collect()
        }
    }
}

/// The picks found, each once, in their order: the ones found told by a set, not by a walk of the list, which makes a
/// list of a thousand edges picked one by one a million comparisons.
fn picks(many: &[Picked], live: &Live<'_>, trail: &mut Trail) -> Vec<NameId> {
    let mut out = Vec::new();
    let mut taken: BTreeSet<NameId> = BTreeSet::new();
    for one in many {
        if let Some(name) = trail.pick(*one, live)
            && taken.insert(name)
        {
            out.push(name);
        }
    }
    out
}

/// The faces a node made, of every role or of one.
fn of_node(live: &Live<'_>, node: Id<Node>, roles: RoleFilter) -> Vec<NameId> {
    live.faces()
        .into_iter()
        .filter(|f| {
            live.names.face_name(*f).is_some_and(|n| {
                n.node == node.key()
                    && match roles {
                        RoleFilter::Every => true,
                        RoleFilter::Only(role) => n.role == role,
                    }
            })
        })
        .collect()
}

/// The faces made from one source: a curve, a point or a name.
fn from_source(live: &Live<'_>, source: &TopoSource) -> Vec<NameId> {
    let wanted = match source {
        TopoSource::Entity(entity) => NameSource::Entity { entity: entity.key() },
        TopoSource::Point(point) => NameSource::Entity { entity: point.key() },
        TopoSource::Name(name) => NameSource::Name { name: *name },
    };
    live.faces().into_iter().filter(|f| live.names.face_name(*f).is_some_and(|n| n.source == wanted)).collect()
}

/// The faces whose normal lies within `within` of `direction`.
fn oriented(live: &Live<'_>, direction: Unit3, within: Angle) -> Vec<NameId> {
    let cos = within.cos();
    live.built
        .faces()
        .iter()
        .filter(|f| f.face.normal().is_some_and(|n| n.get().dot(direction.get()) >= cos))
        .map(|f| f.name)
        .collect()
}

/// The faces of the largest area, within [`tol::LARGEST_SHARE`] of it.
fn largest(live: &Live<'_>) -> Vec<NameId> {
    let best = live.built.faces().iter().map(|f| f.face.area()).fold(0.0_f64, f64::max);
    live.built
        .faces()
        .iter()
        .filter(|f| (f.face.area() - best).abs() <= tol::LARGEST_SHARE.share * best.max(1.0))
        .map(|f| f.name)
        .collect()
}

/// The edges bounding any of `faces`, by the faces each edge's name was made between: a query reads the identity of an
/// edge, which its name holds, not where it lies now ([`crate::BodyDerived::edges_on`] answers that) - a reference
/// picked on an edge keeps that edge when a face beside it is split later.
fn adjacent(faces: &[NameId], live: &Live<'_>) -> Vec<NameId> {
    live.edges()
        .into_iter()
        .filter(|e| {
            live.names.edge_name(*e).is_some_and(|n| faces.contains(&n.faces.low()) || faces.contains(&n.faces.high()))
        })
        .collect()
}

/// The edges of `edges` that go `lean`, as the kernel told each edge it drew: a smooth edge, a seam and a sharp one
/// whose way was not told are kept by neither lean.
fn leaning(edges: Vec<NameId>, live: &Live<'_>, lean: Lean) -> Vec<NameId> {
    let leaning: BTreeSet<NameId> = live
        .lines
        .iter()
        .filter(|line| line.junction == Junction::Sharp { lean: Some(lean) })
        .map(|line| line.name)
        .collect();
    edges.into_iter().filter(|edge| leaning.contains(edge)).collect()
}

/// The faces on the two sides of an edge looked for.
struct Sides {
    first: Vec<NameId>,
    second: Vec<NameId>,
}

impl Sides {
    /// The edges between a face of `first` and one of `second`, by the faces their names were made between, as
    /// [`adjacent`] reads them: the identity of an edge, not where it lies now.
    fn joined_by(&self, live: &Live<'_>) -> Vec<NameId> {
        let (a, b) = (&self.first, &self.second);
        live.edges()
            .into_iter()
            .filter(|e| {
                live.names.edge_name(*e).is_some_and(|n| {
                    let (low, high) = (n.faces.low(), n.faces.high());
                    (a.contains(&low) && b.contains(&high)) || (a.contains(&high) && b.contains(&low))
                })
            })
            .collect()
    }
}

/// The faces at one end of an axis: every face whose centre lies within [`tol::EXTREME_SAME`] of the extreme.
fn extreme(live: &Live<'_>, axis: Axis3, end: ExtremeEnd) -> Vec<NameId> {
    let along = |p: Point3| axis.of(p.to_vec());
    let values = live.built.faces().iter().map(|f| along(f.face.centroid()));
    let best = match end {
        ExtremeEnd::Least => values.fold(f64::INFINITY, f64::min),
        ExtremeEnd::Greatest => values.fold(f64::NEG_INFINITY, f64::max),
    };
    live.built
        .faces()
        .iter()
        .filter(|f| (along(f.face.centroid()) - best).abs() <= tol::EXTREME_SAME.mm)
        .map(|f| f.name)
        .collect()
}

/// The tangent of an edge at a point on it: exact for a circle, the edge's own direction otherwise. The sign does not
/// matter.
fn tangent_at(edge: &MeshEdge<NameId>, at: Point3) -> Option<Unit3> {
    match edge.shape {
        EdgeShape::Circular(circle) => circle.axis.get().cross(at - circle.centre).unit(),
        EdgeShape::Straight | EdgeShape::Other => Some(edge.tangent),
    }
}

/// The end two edges share, if they share one. The two are alike in meaning, so they come as one array.
fn shared_end(edges: [&MeshEdge<NameId>; 2]) -> Option<Point3> {
    let [a, b] = edges;
    [a.start, a.end]
        .into_iter()
        .find(|p| b.start.distance(*p) <= tol::SHARED_VERTEX.mm || b.end.distance(*p) <= tol::SHARED_VERTEX.mm)
}

/// The edges continuing `seed` smoothly, grown as a wave across shared vertices, judged at the vertex.
fn tangent_chain(seed: Vec<NameId>, live: &Live<'_>, cos: f64) -> Vec<NameId> {
    let mut out = seed.clone();
    let mut taken: BTreeSet<NameId> = seed.iter().copied().collect();
    let mut queue = seed;
    while let Some(name) = queue.pop() {
        let Some(current) = live.edge(name) else { continue };
        for other in live.built.edges() {
            if taken.contains(&other.name) {
                continue;
            }
            let Some(at) = shared_end([current, other]) else { continue };
            let smooth = match (tangent_at(current, at), tangent_at(other, at)) {
                (Some(t1), Some(t2)) => t1.get().dot(t2.get()).abs() >= cos,
                (None, _) | (_, None) => false,
            };
            if smooth {
                taken.insert(other.name);
                out.push(other.name);
                queue.push(other.name);
            }
        }
    }
    out
}

/// One picked element, looked for by the steps of the module comment. A face found by its name is written as a
/// witness of where it stands now ([`Witnesses`]); a face lost is looked for by place where it stood when last found
/// by name, else where the pick saw it.
fn pick(one: Picked, live: &Live<'_>, found: &mut Vec<Found>) -> Option<NameId> {
    let kind = pool_of_name(one.name, live);
    let pool = live.pool(kind);
    let witness = live.witnessing.filter(|_| kind == Pool::Faces);
    if pool.contains(&one.name) {
        if let Some(w) = witness
            && let Some(seen) = w.seen
            && let Some(place) = live.place(one.name)
        {
            let neighbours = neighbours_of(one.name, live);
            seen.borrow_mut().push(Witness { at: SeenAt { body: w.body, name: one.name }, place, neighbours });
        }
        return Some(one.name);
    }
    let mut carried = |now: NameId, by: FoundBy| {
        found.push(Found { was: one.name, now, by });
        Some(now)
    };
    if let Some(now) = live.names.absorbed_target_among(one.name, &pool) {
        return carried(now, FoundBy::Absorbed);
    }
    if let Some(now) = live.names.canonical_edge(one.name).and_then(|canonical| same_edge(canonical, &pool, live)) {
        return carried(now, FoundBy::CanonicalEdge);
    }
    if let Some(now) = live.names.same_recipe(one.name, &pool) {
        return carried(now, FoundBy::SameRecipe);
    }
    // THE ONLY FACE OF THE BODY: there is nothing to confuse it with, so this is proof rather than similarity (the
    // face a thicken of a sheet reads)
    if let (Pool::Faces, [now]) = (kind, &*pool) {
        return carried(*now, FoundBy::OnlyFace);
    }
    let last = witness.and_then(|w| w.before.place(SeenAt { body: w.body, name: one.name }));
    let seen = last.or(one.seen);
    if let Some(seen) = seen {
        // with a place seen, the place decides: a face standing elsewhere is lost, not carried to the other piece -
        // but for the face its old neighbours still name, once both its name and its place are gone
        if let Some(f) = seen_at(Sought { name: one.name, kind, seen }, &pool, live) {
            return carried(f.now, f.by);
        }
        let known = witness.map_or(&[][..], |w| w.before.neighbours(SeenAt { body: w.body, name: one.name }));
        return by_neighbours(neighbours::Around { known, pool: &pool }, live)
            .and_then(|now| carried(now, FoundBy::Neighbours));
    }
    // THE OTHER PIECE of a split face or edge, when no place was seen
    live.names.other_piece(one.name, &pool).and_then(|now| carried(now, FoundBy::OtherPiece))
}

/// A pick looked for by the place it was seen at: its name, the pool it is looked for in, and where it was seen.
#[derive(Clone, Copy)]
struct Sought {
    name: NameId,
    kind: Pool,
    seen: PlaceHint,
}

/// An element a pick was carried onto, and the step that found it.
#[derive(Clone, Copy)]
struct Carried {
    now: NameId,
    by: FoundBy,
}

/// THE STEPS BY THE PLACE A PICK WAS SEEN AT, in order: the one element of `pool` standing there; for a name the table
/// does not hold, the one edge standing there, else the one whose line runs through the place; for an edge, the one
/// edge whose line runs through the place, the way it was seen ([`Live::runs_through`]) - an edge grown or shortened
/// since it was picked; then the other piece of a split edge; for a face, the one flat face that holds the place and
/// faces the way seen, the one round face grown or shrunk along its axis, or the one curved face with no axis the
/// place lies on ([`Live::face_holds`]) - a face grown or shrunk since it was picked. A face found nowhere so is lost.
fn seen_at(pick: Sought, pool: &[NameId], live: &Live<'_>) -> Option<Carried> {
    let Sought { name, kind, seen } = pick;
    let standing_there = |n: &NameId| live.standing(*n).is_some_and(|now| same_place(Sighting { now, seen }));
    let there: Vec<NameId> = pool.iter().copied().filter(standing_there).collect();
    if let [now] = there.as_slice() {
        return Some(Carried { now: *now, by: FoundBy::Place });
    }
    // A FACE GROWN OR SHRUNK: its centre moved; a flat face still holds the point it was picked at, facing the way it
    // faced, a round face's centre moved along its axis alone. Reported behaviour: a sketch on the side of a base
    // picked at (11.5, 0, 2.5) lost its face when the base was built 6 high instead of 5 - the side's centre stood at
    // (11.5, 0, 3.0) - and every sketch on it went unplaced.
    if there.is_empty()
        && kind == Pool::Faces
        && let Some(now) = live.face_holding(pool, seen)
    {
        return Some(Carried { now, by: FoundBy::Place });
    }
    // a name the table does not hold - a pick of a file that kept no names, or a name of a build before - is looked
    // for among the edges too when no face stands where it was seen and the pick saw a direction there: an edge of
    // such a file is told from a point only by its tangent; the one standing there, else the one whose line runs
    // through the place, grown or shortened since (the root of a boss below, opened with no names kept)
    if there.is_empty() && seen.way.is_some() && live.names.kind(name).is_none() {
        let edges = live.pool(Pool::Edges);
        let standing: Vec<NameId> = edges.iter().copied().filter(standing_there).collect();
        if let [now] = standing.as_slice() {
            return Some(Carried { now: *now, by: FoundBy::Place });
        }
        let through: Vec<NameId> = edges.iter().copied().filter(|n| live.runs_through(*n, seen)).collect();
        if let [now] = through.as_slice() {
            return Some(Carried { now: *now, by: FoundBy::Place });
        }
    }
    if kind != Pool::Edges {
        return None;
    }
    // AN EDGE GROWN OR SHORTENED. Reported behaviour: the root of a boss standing on the round corner of a plate,
    // picked as a piece of the arc standing at (10.47, 2.12, 5), was built again as one arc standing at
    // (10.15, 1.19, 5) between faces named anew; the place seen lies on it, and the rounding was refused for an edge
    // lost.
    let through: Vec<NameId> = pool.iter().copied().filter(|n| live.runs_through(*n, seen)).collect();
    if let [now] = through.as_slice() {
        return Some(Carried { now: *now, by: FoundBy::Place });
    }
    live.names.other_piece(name, pool).map(|now| Carried { now, by: FoundBy::OtherPiece })
}

/// THE SAME EDGE BETWEEN THE SAME FACES, its faces taken where they were absorbed ([`NameTable::canonical_edge`]): the
/// one edge of `pool` between the faces of `canonical`, whatever its ends; else, of those, the one with the same faces
/// at its ends. Its number never takes part: it tells apart only edges of one pair with the same faces at their ends,
/// by where they stand, and taking the one whose number matches is a coin flip - measured in the released program, it
/// put a reference on the twin edge and a rounding of R2.0 stopped building. Twins left so go to the place, and with no
/// place they drop out: a rounding on the wrong edge is worse than a reference said lost.
fn same_edge(canonical: qymcad_kernel_port::EdgeName, pool: &[NameId], live: &Live<'_>) -> Option<NameId> {
    let one = |hits: &[NameId]| match hits {
        [now] => Some(*now),
        [] | [_, _, ..] => None,
    };
    let pair: Vec<NameId> = pool
        .iter()
        .copied()
        .filter(|e| live.names.canonical_edge(*e).is_some_and(|c| c.faces == canonical.faces))
        .collect();
    one(&pair).or_else(|| {
        let at_ends: Vec<NameId> = pair
            .iter()
            .copied()
            .filter(|e| live.names.canonical_edge(*e).is_some_and(|c| c.ends == canonical.ends))
            .collect();
        one(&at_ends)
    })
}
