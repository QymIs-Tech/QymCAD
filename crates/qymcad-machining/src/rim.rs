//! The whole loop one click stands for: an edge or a wall of a window, of a recess or of the part itself gives the loop
//! of the level face it bounds - the rim of the window, the floor of the recess, the outline of the part - and how far
//! the walls go down from a loop. The one job owned here: from an edge or a wall of a copy to the edges of its loop and
//! the depth of its walls, with the bosses that stand in it.

use std::collections::BTreeMap;

use qymcad_cam::WindowsIn;
use qymcad_curve2::Contour;
use qymcad_doc::NameId;
use qymcad_kernel_port::EdgeLine;
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Angle, Frame3, Length, Placement, Plane, Point2, Point3, Unit3, tol};
use qymcad_ops::{BodyDrawn, FaceDrawn, FaceLaidOn, RegionRuns, face_outline, line_named, lines_on};

use crate::chain::{FaceHole, LaidLoops, LoopsAsk, level, stands_up};
use crate::copy_index::CopyIndex;
use crate::laid::up_in_copy;

/// A copy whose loops are sought.
#[derive(Clone, Copy)]
pub(crate) struct RimOn<'a> {
    /// The copy, as the view draws it.
    pub(crate) body: BodyDrawn<'a>,
    /// Its triangles, found by where they stand.
    pub(crate) index: &'a CopyIndex,
    /// Where it stands on the table.
    pub(crate) placed: Placement,
    /// What its loops are asked for.
    pub(crate) ask: LoopsAsk,
}

/// What lies under loops taken by their edges or walls.
pub(crate) struct Under {
    /// How far down a cut may go: the shallowest of the loops; `None` where nothing goes down.
    pub(crate) down: Option<Length>,
    /// What stands up over that level inside them, laid in their plane.
    pub(crate) islands: Vec<Contour<NameId>>,
}

/// The side of a loop of the plane `plane` something is sought on.
#[derive(Clone, Copy)]
struct Beside {
    plane: Frame3,
    side: Within,
}

/// A side of a loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Within {
    /// Inside it.
    Inside,
    /// Outside it.
    Outside,
}

/// A level so far under the plane of loops.
#[derive(Clone, Copy)]
struct LevelAt {
    plane: Frame3,
    down: f64,
}

/// A hole of a floor under a loop: the floor, how far under, and the edge of the hole laid in the plane of the loop.
struct Hole {
    floor: NameId,
    down: f64,
    foot: Contour<NameId>,
}

/// A level face looking up under a loop, and how far under.
struct Floor {
    face: NameId,
    down: f64,
}

/// A level face and the loop of it an edge lies on.
struct LoopOf {
    face: NameId,
    at: LoopAt,
    edges: Vec<NameId>,
}

/// Where a loop of a face stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoopAt {
    /// Round the face.
    Round,
    /// Round a hole in it, the part going down inside.
    Window,
}

/// Whether every one of `corners`, those of a face, lies on `plane`, the plane of its middle.
fn lies_on(plane: Plane, mut corners: impl Iterator<Item = Point3>) -> bool {
    corners.all(|corner| plane.depth(corner).abs() <= tol::HELD.mm)
}

/// Whether the normal of a face looks up, `up` the way to the spindle.
fn looks(up: Unit3) -> impl Fn(&Unit3) -> bool {
    move |normal| normal.get().dot(up.get()) >= 1.0 - tol::SAME_WAY
}

/// THE PLANE OF THE FACE `face` WHERE IT IS FLAT: every corner of it on the plane of its middle - the middle of a cone
/// or a dome has a normal too.
pub(crate) fn flat_plane(body: BodyDrawn<'_>, face: NameId) -> Option<Plane> {
    let plane = body.built.face_plane(&face)?;
    lies_on(plane, body.built.face_corners(&face)).then_some(plane)
}

/// THE FRAME OF THE FACE `drawn` OF A COPY STANDING AT `placed` WHERE IT LIES LEVEL on the table, looking up or down.
pub(crate) fn level_frame(drawn: FaceDrawn<'_>, placed: Placement) -> Option<Frame3> {
    let body = BodyDrawn { built: drawn.built, lines: drawn.lines };
    let plane = flat_plane(body, drawn.face).filter(|plane| level(placed, plane.normal))?;
    Some(Frame3::from_normal(plane, Angle::ZERO))
}

/// THE PLANE OF THE FACE `drawn` WHERE IT IS FLAT AND LOOKS UP, `up` the way to the spindle.
pub(crate) fn plane_up(drawn: FaceDrawn<'_>, up: Unit3) -> Option<Plane> {
    let plane = flat_plane(BodyDrawn { built: drawn.built, lines: drawn.lines }, drawn.face)?;
    looks(up)(&plane.normal).then_some(plane)
}

/// A level face looking up, and its plane.
#[derive(Clone, Copy)]
pub(crate) struct LevelUp {
    /// The face.
    pub(crate) face: NameId,
    /// Its plane, through its middle.
    pub(crate) plane: Plane,
}

/// THE LEVEL FACES OF `body` LOOKING UP, `up` the way to the spindle: flat and square to it - the floor of a recess, a
/// step, the top - in the order the body holds them. The faces are read once in their order, a name found among them
/// by a map: asked one by one by name, a body of 20 000 faces took 4e8 comparisons.
pub(crate) fn levels_up(body: BodyDrawn<'_>, up: Unit3) -> Vec<LevelUp> {
    let faces = body.built.faces();
    let mut planes: BTreeMap<NameId, Option<Plane>> = BTreeMap::new();
    for named in faces {
        let normal = named.face.normal().filter(looks(up));
        let plane = normal.map(|normal| Plane { origin: named.face.centroid(), normal });
        let _first = planes.entry(named.name).or_insert(plane);
    }
    let mut sought: usize = 0;
    for named in faces {
        let Some(held) = planes.get_mut(&named.name) else { continue };
        let Some(plane) = *held else { continue };
        let placed = named.face.triangles().iter().filter_map(|at| body.built.mesh().placed(*at));
        if !lies_on(plane, placed.inspect(|_| sought += 1).flat_map(|triangle| triangle.corners)) {
            *held = None;
        }
    }
    did(WorkKind::TriangleSought, sought);
    let level = |face: NameId| planes.get(&face).copied().flatten().map(|plane| LevelUp { face, plane });
    faces.iter().filter_map(|named| level(named.name)).collect()
}

impl RimOn<'_> {
    /// THE EDGES OF THE WHOLE LOOPS `edges` LIE ON, each loop once, in the order first met; `None` where one of them
    /// bounds no level face.
    pub(crate) fn of_edges(&self, edges: &[NameId]) -> Option<Vec<NameId>> {
        let mut whole: Vec<NameId> = Vec::new();
        for edge in edges {
            if !whole.contains(edge) {
                let found = self.loop_of(*edge)?;
                whole.extend(found.edges.into_iter().filter(|edge| !whole.contains(edge)).collect::<Vec<_>>());
            }
        }
        Some(whole)
    }

    /// THE EDGE OF THE WALL `wall` ITS LOOP IS SOUGHT BY: the highest of its edges that bounds a level face, as the
    /// spindle sees it - the rim of a window rather than its floor. `None` for a wall with none.
    pub(crate) fn rim_of_wall(&self, wall: NameId) -> Option<NameId> {
        let bounds = |line: &&EdgeLine| self.loop_of(line.name).is_some();
        let up = up_in_copy(self.placed, self.ask.from).get();
        let height = |line: &EdgeLine| line.points.first().map_or(f64::NEG_INFINITY, |p| p.to_vec().dot(up));
        let rims = lines_on(self.body.lines, wall).filter(bounds);
        rims.max_by(|one, other| height(one).total_cmp(&height(other))).map(|line| line.name)
    }

    /// Whether `face` is a wall: no flat face lying level on the table.
    pub(crate) fn is_wall(&self, face: NameId) -> bool {
        self.level_frame(face).is_none()
    }

    /// WHAT LIES UNDER `laid`, as the spindle sees it: how far its walls go down - by the shallowest of its loops, so
    /// no window is cut past its floor - and, where what is inside a loop is asked, the bosses that stand up over
    /// that level ([`RimOn::islands`]). The walls round a face are those of the part itself, which a pocket does not
    /// clear: counted only where the outline alone is asked.
    pub(crate) fn under(&self, laid: &LaidLoops) -> Under {
        let LaidLoops { plane, loops, .. } = laid;
        let down = loops.iter().filter_map(|run| self.depth_of(run, *plane)).reduce(f64::min);
        let islands = match self.ask.curves.region {
            RegionRuns::Outline => Vec::new(),
            RegionRuns::WithInside => loops.iter().flat_map(|run| self.inside(run, laid, down)).collect(),
        };
        Under { down: down.map(Length::mm), islands }
    }

    /// What stands inside the loop `run` of `laid`, a cut going `down` from it: the islands of the face it runs round,
    /// or of the floors under it round a window. What lies in another of the loops, picked as an island, is its.
    fn inside(&self, run: &Contour<NameId>, laid: &LaidLoops, down: Option<f64>) -> Vec<Contour<NameId>> {
        let plane = laid.plane;
        let Some(found) = run.edges().first().and_then(|edge| self.loop_of(edge.tag)) else { return Vec::new() };
        let islands = match (found.at, down) {
            (LoopAt::Round, _) => self.islands_of(found.face, plane),
            (LoopAt::Window, Some(down)) => {
                let floors = self.floors(run, Beside { plane, side: Within::Inside });
                self.islands(&floors, LevelAt { plane, down })
            }
            (LoopAt::Window, None) => Vec::new(),
        };
        let begins = |one: &Contour<NameId>| one.edges().first().map(|edge| edge.curve.at(0.0));
        let lies_in = |one: &Contour<NameId>, other: &Contour<NameId>| begins(one).is_some_and(|p| other.contains(p));
        // a loop begins on itself, which is in it or out of it as it rounds
        let others = laid.loops.iter().filter(|one| !std::ptr::eq(*one, run));
        let picked: Vec<&Contour<NameId>> = others.filter(|one| lies_in(one, run)).collect();
        let taken = |one: &Contour<NameId>| {
            let same = |other: &Contour<NameId>| one.edges().first().is_some_and(|edge| holds(other, edge.tag));
            picked.iter().any(|other| same(other) || lies_in(one, other))
        };
        islands.into_iter().filter(|one| lies_in(one, run) && !taken(one)).collect()
    }

    /// The islands of the level face `face` cut down to itself, laid in the plane `plane` of it.
    pub(crate) fn islands_of(&self, face: NameId, plane: Frame3) -> Vec<Contour<NameId>> {
        self.islands(&[Floor { face, down: 0.0 }], LevelAt { plane, down: 0.0 })
    }

    /// How far down from the loop `run` of the plane `plane` a cut may go: to the highest of the level faces looking
    /// up under it - inside a window, the tops of its bosses left out, outside the part - and with none of them,
    /// through to the lowest of the part. Whatever the walls are - chamfered, rounded at the floor, a step in them -
    /// the floor is what stops it.
    fn depth_of(&self, run: &Contour<NameId>, plane: Frame3) -> Option<f64> {
        if !self.falls(run, plane) {
            return None;
        }
        let side = match self.loop_of(run.edges().first()?.tag)?.at {
            LoopAt::Window => Within::Inside,
            LoopAt::Round if self.ask.curves.region == RegionRuns::Outline => Within::Outside,
            LoopAt::Round => return None,
        };
        let floors = self.floors(run, Beside { plane, side });
        let bosses = match side {
            Within::Inside => self.bosses(&floors, plane),
            Within::Outside => Vec::new(),
        };
        let is_top = |floor: &&Floor| {
            let on: Vec<Point2> = self.seen(floor.face, plane).collect();
            bosses.iter().any(|boss| boss.floor != floor.face && on.iter().any(|p| boss.foot.contains(*p)))
        };
        let shallowest = floors.iter().filter(|floor| !is_top(floor)).map(|floor| floor.down).reduce(f64::min);
        let down = up_in_copy(self.placed, self.ask.from).reversed();
        shallowest.or_else(|| self.index.corner_along(down.get()).map(|corner| self.down_from(plane, corner)))
    }

    /// How far `corner` stands under the plane `plane`, as the spindle sees it.
    fn down_from(&self, plane: Frame3, corner: Point3) -> f64 {
        (plane.origin - corner).dot(up_in_copy(self.placed, self.ask.from).get())
    }

    /// The middles of the triangles of `face` seen from over the plane `plane`.
    fn seen(&self, face: NameId, plane: Frame3) -> impl Iterator<Item = Point2> {
        let built = self.body.built;
        let found = built.faces().iter().find(|one| one.name == face);
        let triangles = found.into_iter().flat_map(|one| one.face.triangles());
        triangles.filter_map(|at| built.mesh().placed(*at)).map(move |triangle| plane.project(triangle.centroid()))
    }

    /// The level faces looking up under the loop `run`, on the side of it `beside` says.
    fn floors(&self, run: &Contour<NameId>, beside: Beside) -> Vec<Floor> {
        let Beside { plane, side } = beside;
        let up = up_in_copy(self.placed, self.ask.from);
        let floor = |level: LevelUp| {
            let down = self.down_from(plane, level.plane.origin);
            (down > tol::HELD.mm).then_some(Floor { face: level.face, down })
        };
        let looking_up = levels_up(self.body, up).into_iter().filter_map(floor);
        looking_up
            .filter(|floor| self.seen(floor.face, plane).any(|p| run.contains(p) == (side == Within::Inside)))
            .collect()
    }

    /// The holes of `floors`, laid in the plane `plane` of the loop over them, the part standing up in them or not.
    fn holes_in(&self, floors: &[Floor], plane: Frame3) -> Vec<Hole> {
        let up = up_in_copy(self.placed, self.ask.from).get();
        let holes = floors.iter().filter_map(|floor| {
            let on = FaceLaidOn {
                frame: Frame3 { origin: plane.origin + up * -floor.down, ..plane },
                carry: Placement::IDENTITY,
            };
            let outline =
                face_outline(&FaceDrawn { built: self.body.built, lines: self.body.lines, face: floor.face }, on)?;
            Some(outline.holes.into_iter().map(|foot| Hole { floor: floor.face, down: floor.down, foot }))
        });
        holes.flatten().collect()
    }

    /// Whether the part stands up in `hole` over the level `down` under the plane `plane`.
    fn stands_over(&self, hole: &Hole, level: LevelAt) -> bool {
        let LevelAt { plane, down } = level;
        let up = up_in_copy(self.placed, self.ask.from);
        let over = Plane { origin: plane.origin + up.get() * -down, normal: up };
        stands_up(self.body, self.index, FaceHole { face: hole.floor, frame: plane, over, hole: &hole.foot })
    }

    /// The bosses standing on `floors`, each where it stands up over its own floor.
    fn bosses(&self, floors: &[Floor], plane: Frame3) -> Vec<Hole> {
        let holes = self.holes_in(floors, plane).into_iter();
        holes.filter(|hole| self.stands_over(hole, LevelAt { plane, down: hole.down })).collect()
    }

    /// WHAT A CUT OVER `floors` DOWN TO `level` GOES ROUND, the one rule of an island: the holes of them the part
    /// stands up in over that level, and where windows are gone round those it goes down in from that level; of one
    /// standing in another - a hole through a boss, the second step of a boss - the outer alone.
    fn islands(&self, floors: &[Floor], level: LevelAt) -> Vec<Contour<NameId>> {
        let round = self.ask.curves.windows == WindowsIn::GoneRound;
        let is_island =
            |hole: &Hole| round && (hole.down - level.down).abs() <= tol::HELD.mm || self.stands_over(hole, level);
        let holes = self.holes_in(floors, level.plane).into_iter().filter(is_island);
        let feet: Vec<Contour<NameId>> = holes.map(|hole| hole.foot).collect();
        let begins = |foot: &Contour<NameId>| foot.edges().first().map(|edge| edge.curve.at(0.0));
        let outer = |place: usize| {
            let begins = feet.get(place).and_then(begins);
            let mut others = feet.iter().enumerate().filter(|(other, _)| *other != place);
            !others.any(|(_, other)| begins.is_some_and(|p| other.contains(p)))
        };
        feet.iter().enumerate().filter(|(place, _)| outer(*place)).map(|(_, foot)| foot.clone()).collect()
    }

    /// Whether the part falls away from the loop `run` of the plane `plane`: a face beyond one of its edges goes down.
    fn falls(&self, run: &Contour<NameId>, plane: Frame3) -> bool {
        let up = up_in_copy(self.placed, self.ask.from).get();
        let beyond = run.edges().iter().filter_map(|edge| self.line(edge.tag)).flat_map(|line| line.faces.iter());
        let mut corners = beyond.flat_map(|face| self.body.built.face_corners(face));
        corners.any(|corner| (plane.origin - corner).dot(up) > tol::HELD.mm)
    }

    /// The edge `name` as drawn.
    fn line(&self, name: NameId) -> Option<&EdgeLine> {
        line_named(self.body.lines, name)
    }

    /// The frame of `face` where it lies level on the table ([`level_frame`]).
    fn level_frame(&self, face: NameId) -> Option<Frame3> {
        level_frame(FaceDrawn { built: self.body.built, lines: self.body.lines, face }, self.placed)
    }

    /// The loop of a level face `edge` lies on: round a hole of it, or round the face - which is what an edge of an
    /// island gives too where what stands inside is asked.
    fn loop_of(&self, edge: NameId) -> Option<LoopOf> {
        let body = self.body;
        self.line(edge)?.faces.iter().find_map(|face| {
            let frame = self.level_frame(*face)?;
            let on = FaceLaidOn { frame, carry: Placement::IDENTITY };
            let outline = face_outline(&FaceDrawn { built: body.built, lines: body.lines, face: *face }, on)?;
            let inside = self.ask.curves.region == RegionRuns::WithInside;
            let hole = outline.holes.iter().find(|hole| holds(hole, edge));
            // a recess is a window whatever stands in it; the foot of a boss goes with the face round it
            if let Some(hole) = hole {
                let window = self.falls(hole, frame);
                if window || !inside {
                    let at = if window { LoopAt::Window } else { LoopAt::Round };
                    return Some(LoopOf { face: *face, at, edges: tags(hole) });
                }
            }
            let round = hole.is_some() || holds(&outline.outer, edge);
            round.then(|| LoopOf { face: *face, at: LoopAt::Round, edges: tags(&outline.outer) })
        })
    }
}

/// Whether `edge` is one of the edges of `run`.
fn holds(run: &Contour<NameId>, edge: NameId) -> bool {
    run.edges().iter().any(|one| one.tag == edge)
}

/// The names of the edges of `run`, each once.
fn tags(run: &Contour<NameId>) -> Vec<NameId> {
    let mut names: Vec<NameId> = Vec::new();
    for edge in run.edges() {
        if !names.contains(&edge.tag) {
            names.push(edge.tag);
        }
    }
    names
}
