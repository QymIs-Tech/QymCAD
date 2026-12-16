//! The whole loop one click stands for: an edge or a wall of a window, of a recess or of the part itself gives the loop
//! of the level face it bounds - the rim of the window, the floor of the recess, the outline of the part - and how far
//! the walls go down from a loop. The one job owned here: from an edge or a wall of a copy to the edges of its loop and
//! the depth of its walls.

use qymcad_cam::SetupSide;
use qymcad_curve2::Contour;
use qymcad_doc::NameId;
use qymcad_kernel_port::EdgeLine;
use qymcad_math::{Angle, Frame3, Length, Placement, Plane, Point3, tol};
use qymcad_mesh::Triangle3;
use qymcad_ops::{BodyDrawn, FaceDrawn, FaceLaidOn, RegionRuns, face_outline, line_named, lines_on};

use crate::chain::{FaceHole, LaidLoops, level, stands_up};
use crate::laid::up_in_copy;

/// A copy whose loops are sought.
#[derive(Clone, Copy)]
pub(crate) struct RimOn<'a> {
    /// The copy, as the view draws it.
    pub(crate) body: BodyDrawn<'a>,
    /// Where it stands on the table.
    pub(crate) placed: Placement,
    /// The side its setup cuts from.
    pub(crate) from: SetupSide,
    /// What a loop gives: itself, or what stands up inside it too.
    pub(crate) region: RegionRuns,
}

/// A level face and the loop of it an edge lies on.
struct LoopOf {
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

/// THE PLANE OF THE FACE `face` WHERE IT IS FLAT: every corner of it on the plane of its middle - the middle of a cone
/// or a dome has a normal too.
pub(crate) fn flat_plane(body: BodyDrawn<'_>, face: NameId) -> Option<Plane> {
    let plane = body.built.face_plane(&face)?;
    let off = |corner: Point3| (corner - plane.origin).dot(plane.normal.get()).abs();
    body.built.face_corners(&face).all(|corner| off(corner) <= tol::HELD.mm).then_some(plane)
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
        let up = up_in_copy(self.placed, self.from).get();
        let height = |line: &EdgeLine| line.points.first().map_or(f64::NEG_INFINITY, |p| p.to_vec().dot(up));
        let rims = lines_on(self.body.lines, wall).filter(bounds);
        rims.max_by(|one, other| height(one).total_cmp(&height(other))).map(|line| line.name)
    }

    /// Whether `face` is a wall: no flat face lying level on the table.
    pub(crate) fn is_wall(&self, face: NameId) -> bool {
        self.level_frame(face).is_none()
    }

    /// HOW FAR THE WALLS OF `laid` GO DOWN FROM IT, as the spindle sees it: the shallowest of its loops, so no window
    /// is cut past its floor. The walls round a face are those of the part itself, which a pocket does not clear:
    /// counted only where the outline alone is asked. `None` where nothing goes down.
    pub(crate) fn walls_down(&self, laid: &LaidLoops) -> Option<Length> {
        let depths = laid.loops.iter().filter_map(|run| self.depth_of(run, laid.plane));
        depths.reduce(f64::min).map(Length::mm)
    }

    /// How far down from the loop `run` of the plane `plane` a cut may go: to the highest of the level faces looking up
    /// under it - inside a window, outside the part - and with none of them, through to the lowest of the part.
    /// Whatever the walls are - chamfered, rounded at the floor, a step in them - the floor is what stops it.
    fn depth_of(&self, run: &Contour<NameId>, plane: Frame3) -> Option<f64> {
        if !self.falls(run, plane) {
            return None;
        }
        let inside = match self.loop_of(run.edges().first()?.tag)?.at {
            LoopAt::Window => true,
            LoopAt::Round if self.region == RegionRuns::Outline => false,
            LoopAt::Round => return None,
        };
        let up = up_in_copy(self.placed, self.from).get();
        let built = self.body.built;
        let down = |corner: Point3| (plane.origin - corner).dot(up);
        let floors = built.faces().iter().filter(|face| {
            let looks_up = face.face.normal().is_some_and(|normal| normal.get().dot(up) > 0.0);
            looks_up && down(face.face.centroid()) > tol::HELD.mm && !self.is_wall(face.name)
        });
        let under = |triangle: &Triangle3| run.contains(plane.project(triangle.centroid())) == inside;
        let stands = floors.filter(|face| {
            let triangles = face.face.triangles().iter().filter_map(|at| built.mesh().placed(*at));
            triangles.into_iter().any(|triangle| under(&triangle))
        });
        let shallowest = stands.map(|face| down(face.face.centroid())).reduce(f64::min);
        let corners = || built.mesh().placed_triangles().flat_map(|triangle| triangle.corners);
        shallowest.or_else(|| corners().map(down).reduce(f64::max))
    }

    /// Whether the part falls away from the loop `run` of the plane `plane`: a face beyond one of its edges goes down.
    fn falls(&self, run: &Contour<NameId>, plane: Frame3) -> bool {
        let up = up_in_copy(self.placed, self.from).get();
        let beyond = run.edges().iter().filter_map(|edge| self.line(edge.tag)).flat_map(|line| line.faces.iter());
        let mut corners = beyond.flat_map(|face| self.body.built.face_corners(face));
        corners.any(|corner| (plane.origin - corner).dot(up) > tol::HELD.mm)
    }

    /// The edge `name` as drawn.
    fn line(&self, name: NameId) -> Option<&EdgeLine> {
        line_named(self.body.lines, name)
    }

    /// The frame of `face` where it lies level on the table.
    fn level_frame(&self, face: NameId) -> Option<Frame3> {
        let plane = flat_plane(self.body, face).filter(|plane| level(self.placed, plane.normal))?;
        Some(Frame3::from_normal(plane, Angle::ZERO))
    }

    /// The loop of a level face `edge` lies on: round a hole of it, or round the face - with what stands up inside it
    /// where that is asked, which is what an edge of an island gives then too.
    fn loop_of(&self, edge: NameId) -> Option<LoopOf> {
        let body = self.body;
        self.line(edge)?.faces.iter().find_map(|face| {
            let frame = self.level_frame(*face)?;
            let on = FaceLaidOn { frame, carry: Placement::IDENTITY };
            let outline = face_outline(&FaceDrawn { built: body.built, lines: body.lines, face: *face }, on)?;
            let island = |hole: &Contour<NameId>| stands_up(body, FaceHole { face: *face, frame, hole });
            let inside = self.region == RegionRuns::WithInside;
            // a recess is a window whatever stands in it; the foot of a boss goes with the face round it
            if let Some(hole) = outline.holes.iter().find(|hole| holds(hole, edge)) {
                let window = self.falls(hole, frame);
                if window || !inside {
                    let at = if window { LoopAt::Window } else { LoopAt::Round };
                    return Some(LoopOf { at, edges: tags(hole) });
                }
            }
            let mut edges = tags(&outline.outer);
            if inside {
                edges.extend(outline.holes.iter().filter(|hole| island(hole)).flat_map(tags));
            }
            edges.contains(&edge).then_some(LoopOf { at: LoopAt::Round, edges })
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
