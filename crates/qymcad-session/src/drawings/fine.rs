//! The drawings of copies asked within a length of their faces: what a cut over a surface is laid over. The one job
//! owned here: which of them are kept. A drawing of the view is one of a copy and is kept for the document; one within
//! a length is heavier - 28 thousand triangles at 0.01 mm for a housing of 150 mm with rounded pockets, 120 thousand
//! for a free face of its size - and every length typed asks another. So one still being drawn that nobody asks for any
//! more is stopped, and of those drawn the ones asked longest ago are let go once they are too many together.

use std::collections::BTreeMap;

use qymcad_jobs::JobId;
use qymcad_math::Length;
use qymcad_ops::ShapeDrawn;

use super::Wanted;
use crate::seat::{Asked, JobSeat};

#[cfg(test)]
mod tests;

/// How many rounds of asking a drawing may go unasked before it is taken for let go: a frame asks every one it needs,
/// and a tool, a row of the plan and the simulation may ask theirs in frames next to one another.
const ROUNDS_UNASKED: u64 = 3;
/// How many triangles the drawings kept hold together before the oldest unasked is let go: about 120 MB of corners,
/// normals and triangles, the copies of a setup of many parts at two lengths each.
const TRIANGLES_KEPT: usize = 4_000_000;

/// A shape and the length its drawing is within.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct FineKey {
    digest: u128,
    /// The bits of the length, mm: equal lengths are one drawing.
    within: u64,
}

impl FineKey {
    /// The key of the shape `digest` within `within`.
    pub(super) fn of(digest: u128, within: Length) -> FineKey {
        FineKey { digest, within: within.mm.to_bits() }
    }
}

/// Where a drawing within a length stands, as its keeping reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands {
    /// Asked, not answered yet.
    Waiting,
    /// Answered: how many triangles it holds, none for a refusal, which is kept so it is said once.
    Answered { triangles: usize },
}

impl Stands {
    /// The triangles held.
    fn triangles(self) -> usize {
        match self {
            Stands::Waiting => 0,
            Stands::Answered { triangles } => triangles,
        }
    }
}

/// When a drawing was asked last, and where it stands.
#[derive(Clone, Copy, Debug)]
struct FineAsked {
    round: u64,
    stands: Stands,
}

/// The drawings within a length, and when each was asked last.
#[derive(Default)]
pub(super) struct FineSeat {
    pub(super) seat: JobSeat<FineKey, Wanted, ShapeDrawn>,
    asked: BTreeMap<FineKey, FineAsked>,
    /// The round of asking going on: a tick ends it where anything was asked in it, so no drawing grows old while the
    /// view shows something else.
    round: u64,
}

impl FineSeat {
    /// The answer for `wanted` under `key`: what landed, or that it waits.
    pub(super) fn answer(&mut self, key: FineKey, wanted: impl FnOnce() -> Wanted) -> ShapeDrawn {
        let answer = match self.seat.answer(key, wanted) {
            Asked::Landed(answer) => answer,
            Asked::Waiting => ShapeDrawn::Waiting,
        };
        let stands = match &answer {
            ShapeDrawn::Waiting => Stands::Waiting,
            ShapeDrawn::Drawn(drawn) => Stands::Answered { triangles: drawn.built.mesh().triangles().len() },
            ShapeDrawn::Refused(_) | ShapeDrawn::Unfinished => Stands::Answered { triangles: 0 },
        };
        self.asked.insert(key, FineAsked { round: self.round, stands });
        answer
    }

    /// THE DRAWINGS NOBODY ASKS FOR LET GO, and the jobs of theirs for the tick to stop: every one waited for by
    /// nobody, and of those drawn the ones asked longest ago while all of them hold more than [`TRIANGLES_KEPT`]. One
    /// asked in the last rounds is never let go, however many there are: it would be drawn again at the next frame.
    pub(super) fn take_unasked(&mut self) -> Vec<JobId> {
        if !self.asked.values().any(|one| one.round == self.round) {
            return Vec::new();
        }
        self.round += 1;
        for key in unasked(&self.asked, self.round) {
            self.asked.remove(&key);
            self.seat.forget(&key);
        }
        self.seat.take_forgotten()
    }
}

/// THE DRAWINGS OF `asked` TO LET GO as the round `round` begins ([`FineSeat::take_unasked`]).
fn unasked(asked: &BTreeMap<FineKey, FineAsked>, round: u64) -> Vec<FineKey> {
    let mut old: Vec<FineAsked> = asked.values().copied().filter(|one| one.round + ROUNDS_UNASKED < round).collect();
    old.sort_by_key(|one| one.round);
    // the drawings asked in the round `last` or before go: as many of the oldest as bring the rest under the most
    let mut held: usize = asked.values().map(|one| one.stands.triangles()).sum();
    let mut last: Option<u64> = None;
    for one in old {
        if held <= TRIANGLES_KEPT {
            break;
        }
        held -= one.stands.triangles();
        last = Some(one.round);
    }
    asked
        .iter()
        .filter(|(_, one)| match one.stands {
            Stands::Waiting => one.round + ROUNDS_UNASKED < round,
            Stands::Answered { .. } => last.is_some_and(|last| one.round <= last),
        })
        .map(|(key, _)| *key)
        .collect()
}
