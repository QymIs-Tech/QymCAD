//! The rounds a recognition is built in: the faces are tried by the kernel ([`FaceTrial`]), and a region whose face
//! took a wrong piece of its surface - or none - is cut into smooth walls, then left as mesh; where the shell still
//! does not close, the regions at its unsewn sides go back to the mesh while fewer sides stay unsewn.

use std::collections::BTreeSet;

use crate::borders::shortened;
use crate::boundary::boundaries;
use crate::corners;
use crate::curve::{self, Traced};
use crate::fair;
use crate::grower::Grower;
use crate::partition::Partition;
use crate::surface::Surface;
use crate::walls::{apart, in_walls};
use crate::{FaceBuild, FaceLoop, FaceTrial, FaceTrialReport, FaceTried, Recognition, Stopped, assemble};

/// A face that took between nine tenths and eleven tenths of its region's area took its own piece of the surface.
/// Measured on a set of printed gears: the faces taken back were crumbs of one or two triangles fitted by spheres of
/// 4 676 mm on a part of 30, and they took pieces 10^5 to 10^8 times their own.
const AREA_TAKEN_LEAST: f64 = 0.9;
const AREA_TAKEN_MOST: f64 = 1.1;

/// Of the area the borders of a face moved over, drawn smooth, no more than this share of its triangles' area is let off
/// it: a face of nothing, and one of a wrong piece, stay told.
const MOST_MOVED: f64 = 0.5;

/// TAKEN BACK UNTIL NOTHING IS LEFT WRONG, cut into smooth walls for at most six rounds; what is wrong after them is
/// left as mesh. A region left as mesh changes the edges of its neighbours, and a neighbour's face can fail in its
/// turn; with one round only, those failures stayed as holes - measured on the printed gears, 5 to 40 sides of every
/// gear met no second face. On a smooth handle the fifth round was the first to find nothing wrong.
const AREA_ROUNDS: usize = 6;

/// WHERE THE SHELL STILL DID NOT CLOSE, the regions at its unsewn sides go back to the mesh, round by round while fewer
/// sides stay unsewn, for at most eight rounds. Faces on regions that fit their surfaces only in patches meet one
/// another badly: measured on a cylinder of 10 by 20 with its corners moved by up to 0.005 mm, 140 sides stayed
/// unsewn, on such a sphere moved by 0.02 mm, 46. A region as mesh closes by construction - its triangles are its
/// faces.
const CLOSING_ROUNDS: usize = 8;

/// A recognition, and how far the borders of each of its faces stand off the sides of the mesh.
struct Described {
    made: Recognition,
    /// For every face of it, what its borders moved over.
    moved: Vec<Moved>,
}

/// The area the borders of a face moved over from the sides of the mesh, mm^2.
#[derive(Clone, Copy, Default)]
struct Moved {
    /// All of its edges.
    all: f64,
    /// The edges drawn smooth ([`fair::drawn`]).
    drawn: f64,
}

/// The recognition of `part`: its corners and edges found, their curves traced on its surfaces and drawn smooth where
/// none is traced, and its faces made.
fn described(g: &Grower<'_>, part: &Partition) -> Result<Described, Stopped> {
    let mut bounds = boundaries(g.p, part, g.stop)?;
    let mut traced = curve::curves(&bounds, part, g.tol, g.stop)?;
    corners::seated(&mut bounds, &mut traced, part, g.tol, g.stop)?;
    fair::drawn(g, &mut bounds, &mut traced, part)?;
    let along = |walks: &Vec<FaceLoop>| {
        let mut moved = Moved::default();
        for used in walks.iter().flat_map(|walk| &walk.uses) {
            let by = bounds.edges[used.edge].moved;
            moved.all += by;
            if traced[used.edge] == Traced::Drawn {
                moved.drawn += by;
            }
        }
        moved
    };
    let moved = bounds.loops.iter().map(along).collect();
    let found = assemble::Found { prepared: g.p, partition: part, bounds: &bounds, traced: &traced };
    Ok(Described { made: assemble::recognition(&found, g.stop)?, moved })
}

/// What a face is to take of its surface: the area of its triangles, and what its borders moved over.
#[derive(Clone, Copy)]
struct Due {
    triangles: f64,
    moved: Moved,
}

/// Whether the face of region `r` took its own piece of its surface.
fn took_its_own(report: &FaceTrialReport, r: usize, due: Due) -> bool {
    report.faces.get(r).is_some_and(|tried| match tried.build {
        FaceBuild::Built { area } => {
            let share = |by: f64| area / by.max(f64::MIN_POSITIVE);
            let room = due.moved.all.min(MOST_MOVED * due.triangles);
            share(due.triangles - room) >= AREA_TAKEN_LEAST && share(due.triangles + room) <= AREA_TAKEN_MOST
        }
        FaceBuild::Failed => false,
    })
}

/// The recognition built in rounds from the regions `start`, asking `trial` what each round's faces came to.
pub(crate) fn built(g: &Grower<'_>, start: Partition, trial: &dyn FaceTrial) -> Result<Recognition, Stopped> {
    let asked = Asked { g, trial };
    let mut round = asked.round(start)?;
    walls_for_wrong_faces(&mut round, asked)?;
    unsewn_back_to_mesh(&mut round, asked)?;
    closed_by_mesh(&mut round, asked)?;
    Ok(round.described.made)
}

/// What the rounds are built with: the mesh with its tolerance and its stop, and the kernel's trial of the faces.
#[derive(Clone, Copy)]
struct Asked<'a> {
    g: &'a Grower<'a>,
    trial: &'a dyn FaceTrial,
}

impl Asked<'_> {
    /// The round of the regions `kept`: described, and its faces tried.
    fn round(self, kept: Partition) -> Result<Round, Stopped> {
        let described = described(self.g, &kept)?;
        let report = self.trial.try_faces(&described.made, self.g.stop);
        self.g.heard()?;
        Ok(Round { kept, described, report })
    }
}

/// Where the rounds stand: the regions kept, the recognition they make, and what the kernel made of its faces.
struct Round {
    kept: Partition,
    described: Described,
    report: FaceTrialReport,
}

impl Round {
    /// What the face of region `r` is to take.
    fn due(&self, g: &Grower<'_>, r: usize) -> Due {
        Due {
            triangles: self.kept.tris(r).iter().map(|&t| g.area(t)).sum(),
            moved: self.described.moved.get(r).copied().unwrap_or_default(),
        }
    }

    /// The regions on a surface whose face took a wrong share of it.
    fn wrong(&self, g: &Grower<'_>) -> Vec<usize> {
        let own = |r: usize| took_its_own(&self.report, r, self.due(g, r));
        self.kept.ids().filter(|&r| self.kept.surface(r).is_some() && !own(r)).collect()
    }

    /// The regions the shell does not close at: with a side unsewn, or on a surface with no face made.
    fn open(&self) -> Vec<usize> {
        let open = |r: usize, tried: &FaceTried| {
            tried.unsewn > 0 || (self.kept.surface(r).is_some() && matches!(tried.build, FaceBuild::Failed))
        };
        self.kept.ids().filter(|&r| self.report.faces.get(r).is_some_and(|tried| open(r, tried))).collect()
    }
}

/// Of the regions `wrong` the ones to mend now. A PLANE IS LOOKED AT AGAIN once its neighbours are right: its face is
/// wrong by a curve it shares with one of them more often than by itself - on a smooth handle, by the arc of a rounding
/// that made no face.
fn flat_ones_last(kept: &Partition, wrong: Vec<usize>) -> Vec<usize> {
    let round: Vec<usize> =
        wrong.iter().copied().filter(|&r| !matches!(kept.surface(r), Some(Surface::Plane(_)))).collect();
    if round.is_empty() { wrong } else { round }
}

/// The rounds of the area: a region whose face took a wrong share of its triangles' area has the borders drawn smooth
/// put back on the sides of the mesh, then is cut into smooth walls, and what no wall holds, or is wrong still after
/// the last round, is mesh.
fn walls_for_wrong_faces(round: &mut Round, asked: Asked<'_>) -> Result<(), Stopped> {
    let g = asked.g;
    for left in (0..=AREA_ROUNDS).rev() {
        g.heard()?;
        let mut kept = round.kept.clone();
        let mut wrong = round.wrong(g);
        if wrong.is_empty() {
            break;
        }
        if left > 0 {
            wrong = flat_ones_last(&kept, wrong);
        }
        let mut cut = false;
        for r in wrong {
            let smooth = round.due(g, r).moved.drawn > 0.0 && !kept.plain(r);
            if left == 0 {
                kept.set_surface(r, None);
            } else if smooth {
                kept.set_plain(r);
            } else {
                in_walls(g, &mut kept, r)?;
                cut = true;
            }
        }
        if cut {
            shortened(g, &mut kept)?;
        }
        *round = asked.round(apart(g, &kept)?)?;
    }
    Ok(())
}

/// The closing rounds: the regions at the unsewn sides of the shell, and those no face was made on, go back to the mesh
/// while fewer sides stay unsewn.
fn unsewn_back_to_mesh(round: &mut Round, asked: Asked<'_>) -> Result<(), Stopped> {
    for _ in 0..CLOSING_ROUNDS {
        let unsewn = round.report.unsewn();
        let back: Vec<usize> = round.open().into_iter().filter(|&r| round.kept.surface(r).is_some()).collect();
        if unsewn == 0 || back.is_empty() {
            break;
        }
        let mut kept = round.kept.clone();
        for r in back {
            kept.set_surface(r, None);
        }
        let next = asked.round(kept)?;
        if next.report.unsewn() >= unsewn {
            break;
        }
        *round = next;
    }
    Ok(())
}

/// THE SHELL CLOSES IN THE END. Where it is open still after the closing rounds, the regions round its open sides go
/// back to the mesh ring by ring, each round twice as many rings out, until it closes: a region left as mesh goes in as
/// its triangles, and a shell of triangles alone is as closed as the mesh is. A shell that stays open even so - the mesh
/// itself is broken there - is left as the closing rounds had it.
fn closed_by_mesh(round: &mut Round, asked: Asked<'_>) -> Result<(), Stopped> {
    let mut rings = 1;
    let mut kept = round.kept.clone();
    let mut open = round.open();
    while !open.is_empty() {
        for r in ringed(asked.g, &kept, open, rings)? {
            kept.set_surface(r, None);
        }
        let next = asked.round(kept.clone())?;
        open = next.open();
        if open.is_empty() {
            *round = next;
        } else if kept.ids().all(|r| kept.surface(r).is_none()) {
            break;
        }
        rings *= 2;
    }
    Ok(())
}

/// The regions `from` with `rings` rings of their neighbours; every region where none of those lies on a surface.
fn ringed(g: &Grower<'_>, kept: &Partition, from: Vec<usize>, rings: usize) -> Result<BTreeSet<usize>, Stopped> {
    let mut near: BTreeSet<usize> = from.iter().copied().collect();
    let mut front = from;
    for _ in 0..rings {
        g.heard()?;
        let around = front.iter().flat_map(|&r| kept.tris(r)).flat_map(|&t| g.around(t));
        let met: BTreeSet<usize> = around.filter_map(|t| kept.owner(t)).collect();
        front = met.into_iter().filter(|&r| near.insert(r)).collect();
        if front.is_empty() {
            break;
        }
    }
    let all_mesh = near.iter().all(|&r| kept.surface(r).is_none());
    Ok(if all_mesh { kept.ids().collect() } else { near })
}
