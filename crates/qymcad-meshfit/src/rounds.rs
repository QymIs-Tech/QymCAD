//! The rounds a recognition is built in: the faces are tried by the kernel ([`FaceTrial`]), and a region whose face
//! took a wrong piece of its surface - or none - is given a free form, then left as mesh; where the shell still does
//! not close, the regions at its unsewn sides go back to the mesh while fewer sides stay unsewn.

use crate::boundary::Boundaries;
use crate::curve;
use crate::grower::Grower;
use crate::partition::Partition;
use crate::prep::{Prepared, chord_deflection};
use crate::surface::Surface;
use crate::walls::wall_surface;
use crate::{FaceBuild, FaceTrial, FaceTrialReport, Recognition, Stop, Stopped, Tolerance, assemble, heard};

/// A face that took between nine tenths and eleven tenths of its region's area took its own piece of the surface.
/// Measured on a set of printed gears: the faces taken back were crumbs of one or two triangles fitted by spheres of
/// 4 676 mm on a part of 30, and they took pieces 10^5 to 10^8 times their own.
const AREA_TAKEN_LEAST: f64 = 0.9;
const AREA_TAKEN_MOST: f64 = 1.1;

/// TAKEN BACK UNTIL NOTHING IS LEFT WRONG, for at most six rounds. A region left as mesh changes the edges of its
/// neighbours, and a neighbour's face can fail in its turn; with one round only, those failures stayed as holes -
/// measured on the printed gears, 5 to 40 sides of every gear met no second face. On a smooth handle the fifth round
/// was the first to find nothing wrong.
const AREA_ROUNDS: usize = 6;

/// WHERE THE SHELL STILL DID NOT CLOSE, the regions at its unsewn sides go back to the mesh, round by round while fewer
/// sides stay unsewn, for at most eight rounds. Faces on regions that fit their surfaces only in patches meet one
/// another badly: measured on a cylinder of 10 by 20 with its corners moved by up to 0.005 mm, 140 sides stayed
/// unsewn, on such a sphere moved by 0.02 mm, 46. A region as mesh closes by construction - its triangles are its
/// faces.
const CLOSING_ROUNDS: usize = 8;

/// What stays the same through the rounds: the prepared mesh, the corners and edges, the tolerance.
pub(crate) struct Fixed<'a> {
    pub(crate) prepared: &'a Prepared,
    pub(crate) bounds: &'a Boundaries,
    pub(crate) tol: &'a Tolerance,
}

/// The recognition of `part`: its curves traced again on its surfaces, and its faces made.
fn described(fixed: &Fixed<'_>, part: &Partition, stop: &dyn Stop) -> Result<Recognition, Stopped> {
    let traced = curve::curves(fixed.bounds, part, fixed.tol, stop)?;
    let found = assemble::Found { prepared: fixed.prepared, partition: part, bounds: fixed.bounds, traced: &traced };
    assemble::recognition(&found, stop)
}

/// Whether the face of region `r` took its own piece of its surface.
fn took_its_own(report: &FaceTrialReport, r: usize, region_area: f64) -> bool {
    report.faces.get(r).is_some_and(|tried| match tried.build {
        FaceBuild::Built { area } => {
            let share = area / region_area.max(f64::MIN_POSITIVE);
            (AREA_TAKEN_LEAST..=AREA_TAKEN_MOST).contains(&share)
        }
        FaceBuild::Failed => false,
    })
}

/// The recognition built in rounds from the regions `start`, asking `trial` what each round's faces came to.
pub(crate) fn built(
    fixed: &Fixed<'_>,
    start: Partition,
    trial: &dyn FaceTrial,
    stop: &dyn Stop,
) -> Result<Recognition, Stopped> {
    let made = described(fixed, &start, stop)?;
    let report = trial.try_faces(&made, stop);
    let mut round = Round { kept: start, made, report };
    let asked = Asked { fixed, trial, stop };
    free_forms_for_wrong_faces(&mut round, asked)?;
    unsewn_back_to_mesh(&mut round, asked)?;
    Ok(round.made)
}

/// What the rounds are built with: the fixed inputs, the kernel's trial of the faces, and the stop.
#[derive(Clone, Copy)]
struct Asked<'a> {
    fixed: &'a Fixed<'a>,
    trial: &'a dyn FaceTrial,
    stop: &'a dyn Stop,
}

/// Where the rounds stand: the regions kept, the recognition they make, and what the kernel made of its faces.
struct Round {
    kept: Partition,
    made: Recognition,
    report: FaceTrialReport,
}

/// The rounds of the area: a region whose face took a wrong share of its triangles' area gets a free form, then mesh.
fn free_forms_for_wrong_faces(round: &mut Round, asked: Asked<'_>) -> Result<(), Stopped> {
    let Asked { fixed, trial, stop } = asked;
    let g = Grower::new(fixed.prepared, fixed.tol);
    let mut sag = None;
    for _ in 0..AREA_ROUNDS {
        heard(stop)?;
        let kept = &round.kept;
        let area = |r: usize| kept.tris(r).iter().map(|&t| fixed.prepared.area(t)).sum::<f64>();
        let wrong: Vec<usize> =
            kept.ids().filter(|&r| kept.surface(r).is_some() && !took_its_own(&round.report, r, area(r))).collect();
        if wrong.is_empty() {
            break;
        }
        // A PRIMITIVE THAT MADE NO FACE GETS A FREE FORM over its own triangles before it is left as mesh: measured on
        // a smooth handle, 176 regions (107 strips of cylinders) failed on their primitives and went back as 13 000
        // loose triangles; a region that fails on a free form too is mesh
        for r in wrong {
            heard(stop)?;
            let next = match round.kept.surface(r) {
                Some(Surface::Spline(_)) | None => None,
                Some(_) => {
                    let deflection = *sag.get_or_insert_with(|| chord_deflection(fixed.prepared, fixed.tol.sharp));
                    wall_surface(&g, round.kept.tris(r), deflection).map(|wall| Surface::Spline(Box::new(wall)))
                }
            };
            round.kept.set_surface(r, next);
        }
        round.made = described(fixed, &round.kept, stop)?;
        round.report = trial.try_faces(&round.made, stop);
    }
    Ok(())
}

/// The closing rounds: the regions at the unsewn sides of the shell go back to the mesh while fewer sides stay
/// unsewn.
fn unsewn_back_to_mesh(round: &mut Round, asked: Asked<'_>) -> Result<(), Stopped> {
    let Asked { fixed, trial, stop } = asked;
    for _ in 0..CLOSING_ROUNDS {
        heard(stop)?;
        let unsewn = round.report.unsewn();
        if unsewn == 0 {
            break;
        }
        let kept = &round.kept;
        let report = &round.report;
        let back: Vec<usize> = kept
            .ids()
            .filter(|&r| kept.surface(r).is_some() && report.faces.get(r).is_some_and(|tried| tried.unsewn > 0))
            .collect();
        if back.is_empty() {
            break;
        }
        let mut tried = round.kept.clone();
        for r in back {
            tried.set_surface(r, None);
        }
        let next = described(fixed, &tried, stop)?;
        let next_report = trial.try_faces(&next, stop);
        heard(stop)?;
        if next_report.unsewn() >= unsewn {
            break;
        }
        *round = Round { kept: tried, made: next, report: next_report };
    }
    Ok(())
}
