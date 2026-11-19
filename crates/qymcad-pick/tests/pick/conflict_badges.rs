//! THE BADGES OF A SKETCH WHOSE CONSTRAINTS ARGUE: with the "show constraints" switch at conflicts only, the badges of
//! the constraints in conflict stand shown and every other badge is hidden; with no conflict that switch shows nothing,
//! and the switch at all shows every badge.

use qymcad_doc::{ConstraintRec, Id, IdAlloc};
use qymcad_pick::{
    BadgeAnchor, BadgeGlyph, BadgeRow, BadgeStanding, ConstraintBadges, LayoutId, ShowConstraints, Showing,
};

use crate::kit::Board;

/// A level badge at the origin and an upright one 30 along X standing as `standing`, laid under `show`: whether each
/// is shown, in that order.
fn shown(show: ShowConstraints, standing: BadgeStanding) -> Vec<Showing> {
    let mut ids = IdAlloc::past(1, None);
    let level: Id<ConstraintRec> = ids.fresh();
    let upright: Id<ConstraintRec> = ids.fresh();
    let rows = [
        BadgeRow {
            constraint: level,
            glyph: BadgeGlyph::Horizontal,
            anchor: BadgeAnchor::Beside(p!(0.0, 0.0)),
            standing: BadgeStanding::Plain,
        },
        BadgeRow {
            constraint: upright,
            glyph: BadgeGlyph::Vertical,
            anchor: BadgeAnchor::Beside(p!(30.0, 0.0)),
            standing,
        },
    ];
    let near = std::collections::BTreeSet::new();
    let badges = ConstraintBadges { layout: LayoutId { number: 2 }, rows: &rows, show, near: &near };
    badges.lay(&Board::new().sheet).badges().iter().map(|badge| badge.shown).collect()
}

#[test]
fn a_badge_in_conflict_stands_shown_with_only_conflicts_shown() {
    let seen = shown(ShowConstraints::ConflictsOnly, BadgeStanding::Conflict);
    assert_eq!(seen, [Showing::Hidden, Showing::Shown], "the level badge hidden, the arguing upright one shown");
}

#[test]
fn with_no_conflict_only_conflicts_shown_is_nothing_shown() {
    let seen = shown(ShowConstraints::ConflictsOnly, BadgeStanding::Plain);
    assert_eq!(seen, [Showing::Hidden, Showing::Hidden], "no badge stands shown with no conflict");
}

#[test]
fn every_badge_is_shown_with_all_shown() {
    let seen = shown(ShowConstraints::All, BadgeStanding::Plain);
    assert_eq!(seen, [Showing::Shown, Showing::Shown], "every badge stands shown");
}
