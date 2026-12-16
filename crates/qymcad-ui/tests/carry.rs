//! The zone a carried row lands in, by the share of the height of the row under the pointer, for a list that takes
//! drops between rows only and one that takes them into a row too: the whole height is walked.

use qymcad_ops::DropZone;
use qymcad_ui::{Drops, zone_at};

/// A row 20 points high standing from y = 100.
fn row() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(200.0, 20.0))
}

/// A share of the height of the row and the zone a drop there lands in.
struct Case {
    share: f32,
    want: DropZone,
}

/// The zone at `share` of the height of the row.
fn zone(share: f32, drops: Drops) -> Option<DropZone> {
    let rect = row();
    zone_at(rect, rect.top() + share * rect.height(), drops)
}

#[test]
fn a_list_of_rows_only_takes_a_drop_before_or_after_by_the_half_of_the_row() {
    for case in [
        Case { share: 0.0, want: DropZone::Before },
        Case { share: 0.05, want: DropZone::Before },
        Case { share: 0.49, want: DropZone::Before },
        Case { share: 0.5, want: DropZone::After },
        Case { share: 0.95, want: DropZone::After },
        Case { share: 1.0, want: DropZone::After },
    ] {
        assert_eq!(zone(case.share, Drops::Between), Some(case.want), "share {}", case.share);
    }
}

#[test]
fn a_list_that_takes_a_row_into_another_lands_it_there_in_the_wide_middle() {
    for case in [
        Case { share: 0.0, want: DropZone::Before },
        Case { share: 0.24, want: DropZone::Before },
        Case { share: 0.26, want: DropZone::Onto },
        Case { share: 0.5, want: DropZone::Onto },
        Case { share: 0.74, want: DropZone::Onto },
        Case { share: 0.76, want: DropZone::After },
        Case { share: 1.0, want: DropZone::After },
    ] {
        assert_eq!(zone(case.share, Drops::BetweenAndInto), Some(case.want), "share {}", case.share);
    }
}

#[test]
fn a_pointer_past_the_row_counts_as_its_nearest_edge() {
    let rect = row();
    for drops in [Drops::Between, Drops::BetweenAndInto] {
        assert_eq!(zone_at(rect, rect.top() - 50.0, drops), Some(DropZone::Before), "{drops:?} above");
        assert_eq!(zone_at(rect, rect.bottom() + 50.0, drops), Some(DropZone::After), "{drops:?} below");
    }
}
