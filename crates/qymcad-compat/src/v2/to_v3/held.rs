//! THE COPIES OF A PATTERN OF A RELEASED FILE HELD BY THEIR IMAGES: the released program laid the copies of a pattern
//! and let them be curves of their own; this build holds every point of a copy as the image of a point of its source
//! ([`qymcad_doc::PointImage`]). The step finds the images by where the copies stand: a point of a copy where the map
//! of an instance takes a point of the source, within the weld of 1e-4 mm. The ties among the copies become the
//! pattern's, and each round copy so found is tied to the radius of its source. A copy the released program let be
//! moved by hand finds no image and stays a curve of its own.

use std::collections::BTreeSet;

use qymcad_doc::{
    ConstraintKind, ConstraintRec, EntityRec, Id, PatternNumbers, PatternRec, PointImage, RowNumbers, SketchPointRec,
    TwinBy, pattern_maps, twin_in_source,
};
use qymcad_math::{Angle, Point2, Vec2};

use super::super::old::sketch::{PatternKind as OldPattern, Sketch};
use super::{Ctx, id};
use crate::refusal::UpgradeRefusal;

/// What a sketch is being converted with, for its patterns to find their images in.
pub(super) struct Converted<'a> {
    /// The points.
    pub(super) points: &'a [SketchPointRec],
    /// The curves.
    pub(super) entities: &'a [EntityRec],
    /// The constraints, which the ties of the radii join.
    pub(super) constraints: &'a mut Vec<ConstraintRec>,
}

/// Holds the copies of every pattern of `sketch` by the images their points stand at.
pub(super) fn hold_copies(
    cx: &mut Ctx<'_>,
    sketch: &Sketch,
    converted: Converted<'_>,
    patterns: &mut [PatternRec],
) -> Result<(), UpgradeRefusal> {
    let Converted { points, entities, constraints } = converted;
    let at = |p: Id<SketchPointRec>| points.iter().find(|q| q.id == p).map(|q| q.at);
    let curve = |e: Id<EntityRec>| entities.iter().find(|c| c.id == e);
    for old in &sketch.patterns {
        let Some(pattern) = patterns.iter_mut().find(|p| id(old.id).is_ok_and(|n| p.id == n)) else { continue };
        let maps = pattern_maps(&numbers(&old.kind));
        let by = TwinBy::of(&pattern.kind);
        let points_of = |curves: &[Id<EntityRec>]| -> Vec<Id<SketchPointRec>> {
            let mut all: Vec<_> = curves.iter().filter_map(|c| curve(*c)).flat_map(|e| e.kind.points()).collect();
            all.sort_unstable();
            all.dedup();
            all
        };
        let sources = points_of(&pattern.source);
        let copies = points_of(&pattern.copies);
        let mut taken = BTreeSet::new();
        for (instance, map) in (1u32..).zip(maps.iter().skip(1)) {
            for source in &sources {
                let Some(from) = at(*source) else { continue };
                let to = map.point(from);
                let found = copies
                    .iter()
                    .copied()
                    .filter(|q| !taken.contains(q) && *q != *source)
                    .find(|q| at(*q).is_some_and(|p: Point2| p.distance(to) <= qymcad_math::tol::WELD.mm));
                if let Some(image) = found {
                    taken.insert(image);
                    pattern.images.push(PointImage { source: *source, image, instance });
                }
            }
        }
        // a tie among the copies is the pattern's only where the source holds its twin: one laid by hand between two
        // copies holds what no image does, and stays the person's
        pattern.ties.extend(
            constraints
                .iter()
                .filter(|c| twin_in_source(&pattern.images, c, constraints.iter(), by).is_some())
                .map(|c| c.id),
        );
        let centres: Vec<Id<SketchPointRec>> =
            pattern.source.iter().filter_map(|e| curve(*e).and_then(|c| c.kind.round_centre())).collect();
        for image in pattern.images.iter().filter(|i| centres.contains(&i.source)) {
            // a tie of the copy to the radius of its source the released file holds already, either way round
            let laid = constraints.iter().find(|c| {
                matches!(c.kind, ConstraintKind::EqualRadius { first_centre, second_centre }
                    if (first_centre == image.source && second_centre == image.image)
                        || (first_centre == image.image && second_centre == image.source))
            });
            if let Some(laid) = laid {
                pattern.ties.push(laid.id);
                continue;
            }
            let tie = ConstraintRec {
                id: cx.fresh()?,
                kind: ConstraintKind::EqualRadius { first_centre: image.source, second_centre: image.image },
                dimension: None,
            };
            pattern.ties.push(tie.id);
            constraints.push(tie);
        }
    }
    Ok(())
}

/// The numbers a released pattern laid its copies by: the values it kept, which were its numbers.
fn numbers(kind: &OldPattern) -> PatternNumbers {
    // the counts the solve takes, past which it lays no image either
    let most = usize::try_from(qymcad_value::Limits::MAX_PATTERN_INSTANCES).unwrap_or(usize::MAX);
    let count = |c: u32| usize::try_from(c.max(1)).unwrap_or(1).min(most);
    match *kind {
        OldPattern::Linear { dx, dy, count: c1, dx2, dy2, count2 } => PatternNumbers::Linear {
            first: RowNumbers { count: count(c1), step: Vec2 { x: dx, y: dy } },
            second: (count2 > 1).then(|| RowNumbers { count: count(count2), step: Vec2 { x: dx2, y: dy2 } }),
        },
        OldPattern::Circular { cx, cy, count: c, total_deg } => PatternNumbers::Circular {
            centre: Point2 { x: cx, y: cy },
            count: count(c),
            total: Angle::degrees(total_deg),
        },
    }
}
