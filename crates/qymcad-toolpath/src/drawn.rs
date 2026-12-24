//! A toolpath laid as runs of points for the picture: each run one kind of motion (a rapid, a cut, a lead, a
//! plunge), every arc laid within a sag with its Z run evenly along its turn. The one job owned here: how a move and a
//! path are drawn, so the preview of a tool, the path laid at rest and the checks read the same points.

use qymcad_curve2::Curve;
use qymcad_math::{Length, Point3};

use crate::{Course, Leg, MoveKind, Toolpath};

/// What a run of a drawn toolpath is: the four looks a person tells a path by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RunKind {
    /// Through the air: a rapid or a retract.
    Rapid,
    /// Along the wall or the floor.
    Cut,
    /// Into or out of a pass at its level.
    Lead,
    /// Down into the material, straight or along a ramp.
    Plunge,
}

impl RunKind {
    /// The run a move of `kind` is drawn in.
    #[must_use]
    pub fn of(kind: MoveKind) -> RunKind {
        match kind {
            MoveKind::Rapid | MoveKind::Retract => RunKind::Rapid,
            MoveKind::Cut => RunKind::Cut,
            MoveKind::LeadIn | MoveKind::LeadOut => RunKind::Lead,
            MoveKind::Plunge | MoveKind::Ramp => RunKind::Plunge,
        }
    }
}

/// One run of a drawn toolpath: the points of moves of one kind in a row, the first where the move before ended.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnRun {
    /// What it is.
    pub kind: RunKind,
    /// The points, in the order the cutter passes them; at least two.
    pub points: Vec<Point3>,
}

/// One run of a toolpath as the ways its moves go: what a picture smooth at any scale is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct CourseRun {
    /// What it is.
    pub kind: RunKind,
    /// The ways, each from where the one before ended; at least one.
    pub courses: Vec<Course>,
}

impl CourseRun {
    /// The run laid as points within `sag`, each way by [`Course::laid`].
    #[must_use]
    pub fn laid(&self, sag: Length) -> DrawnRun {
        let mut points: Vec<Point3> = Vec::new();
        for course in &self.courses {
            // a way starts where the one before ended: its first point is that end
            let skip = usize::from(!points.is_empty());
            points.extend(course.laid(sag).into_iter().skip(skip));
        }
        DrawnRun { kind: self.kind, points }
    }
}

impl Leg<'_> {
    /// THE MOVE LAID AS POINTS from where it starts, its way laid by [`Course::laid`]. `None` for a move from where
    /// nobody knows: the first of a path.
    #[must_use]
    pub fn laid(&self, sag: Length) -> Option<Vec<Point3>> {
        Some(self.course()?.laid(sag))
    }
}

impl Course {
    /// THE WAY LAID AS POINTS from where it starts: a straight way by its two ends, a turn by the points of its circle
    /// within `sag`, its Z run from the start to the end with the share of the turn each point stands at
    /// ([`Curve::polyline_along`]), its ends the way's own.
    #[must_use]
    pub fn laid(self, sag: Length) -> Vec<Point3> {
        let helix = match self {
            Course::Straight { from, to } => return vec![from, to],
            Course::Round(helix) => helix,
        };
        let mut points: Vec<Point3> = Curve::Round(helix.round())
            .polyline_along(sag)
            .into_iter()
            .map(|one| Point3::at(one.at, helix.height(one.share)))
            .collect();
        // the ends are the move's own, not the circle's points 1e-16 off them: the moves of a path drawn join exactly
        if let Some(first) = points.first_mut() {
            *first = helix.from();
        }
        if let Some(end) = points.last_mut() {
            *end = helix.to();
        }
        points
    }
}

impl Toolpath {
    /// THE TOOLPATH IN RUNS OF ONE [`RunKind`], as the ways its moves go. The first move, from where nobody knows, is
    /// in none: the path is drawn from where it first stands.
    #[must_use]
    pub fn runs(&self) -> Vec<CourseRun> {
        let mut runs: Vec<CourseRun> = Vec::new();
        for leg in self.legs() {
            let Some(course) = leg.course() else { continue };
            let kind = RunKind::of(leg.step.kind());
            match runs.last_mut() {
                Some(run) if run.kind == kind => run.courses.push(course),
                Some(_) | None => runs.push(CourseRun { kind, courses: vec![course] }),
            }
        }
        runs
    }

    /// THE TOOLPATH DRAWN within `sag`: its runs ([`Toolpath::runs`]) laid as points.
    #[must_use]
    pub fn drawn(&self, sag: Length) -> Vec<DrawnRun> {
        self.runs().iter().map(|run| run.laid(sag)).collect()
    }
}
