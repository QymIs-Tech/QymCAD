//! The change contract: the key table covers every kind of place with every pair of keys once and reads as declared;
//! every operation changes the items and the anchor as it says; a run of clicks in each kind of place follows its
//! rows.

use qymcad_doc::{AnyId, IdAlloc, ItemRef, SketchRec};
use qymcad_select::{
    Modifiers, NoRows, Picked, PlaceKind, RowOrder, SELECTION_KEYS, Selection, SelectionChange, SelectionOp,
    selection_op,
};

/// Five sketches to pick, standing as the rows of a tree from first to fifth.
struct Rows {
    first: Picked,
    second: Picked,
    third: Picked,
    fourth: Picked,
    fifth: Picked,
    all: Vec<Picked>,
}

impl RowOrder for Rows {
    fn rows(&self) -> &[Picked] {
        &self.all
    }
}

fn rows() -> Rows {
    let mut ids = IdAlloc::past(1, None);
    let mut sketch = || Picked::whole(ItemRef::Record(AnyId::Sketch(ids.fresh::<SketchRec>())));
    let [first, second, third, fourth, fifth] = [sketch(), sketch(), sketch(), sketch(), sketch()];
    Rows { first, second, third, fourth, fifth, all: vec![first, second, third, fourth, fifth] }
}

/// The first rows only: a range to a row past them has no run.
struct FirstRows<'r> {
    rows: &'r [Picked],
}

impl RowOrder for FirstRows<'_> {
    fn rows(&self) -> &[Picked] {
        self.rows
    }
}

#[test]
fn the_key_table_has_one_row_for_every_place_and_pair_of_keys() {
    for place in PlaceKind::ALL {
        for keys in Modifiers::ALL {
            let count = SELECTION_KEYS.iter().filter(|row| row.place == place && row.keys == keys).count();
            assert_eq!(count, 1, "{place:?} with {keys:?}");
        }
    }
    assert_eq!(SELECTION_KEYS.len(), PlaceKind::ALL.len() * Modifiers::ALL.len());
}

/// What a place does for each pair of keys, in the order of [`Modifiers::ALL`].
struct Declared {
    place: PlaceKind,
    ops: [SelectionOp; 4],
}

#[test]
fn the_key_table_reads_as_declared_for_each_place() {
    let declared = [
        Declared {
            place: PlaceKind::Tree,
            ops: [SelectionOp::Replace, SelectionOp::Range, SelectionOp::Toggle, SelectionOp::Range],
        },
        Declared {
            place: PlaceKind::Viewport,
            ops: [SelectionOp::Replace, SelectionOp::Add, SelectionOp::Toggle, SelectionOp::Add],
        },
        Declared {
            place: PlaceKind::Sheet,
            ops: [SelectionOp::Replace, SelectionOp::Toggle, SelectionOp::Replace, SelectionOp::Toggle],
        },
        Declared {
            place: PlaceKind::List,
            ops: [SelectionOp::Replace, SelectionOp::Add, SelectionOp::Add, SelectionOp::Add],
        },
    ];
    for Declared { place, ops } in declared {
        for (keys, op) in Modifiers::ALL.into_iter().zip(ops) {
            assert_eq!(selection_op(place, keys), op, "{place:?} with {keys:?}");
        }
    }
    for row in SELECTION_KEYS {
        assert_eq!(selection_op(row.place, row.keys), row.op, "{row:?}");
    }
}

/// One change applied to a selection made by a plain pick of `before` (its last item is the anchor).
struct Case {
    why: &'static str,
    before: Vec<Picked>,
    change: SelectionChange,
    order: Order,
    items: Vec<Picked>,
    anchor: Option<Picked>,
}

/// Which rows the change reads.
#[derive(Clone, Copy)]
enum Order {
    /// Every row.
    All,
    /// The first three rows.
    First,
    /// No rows.
    None,
}

fn change(op: SelectionOp, items: &[Picked]) -> SelectionChange {
    SelectionChange::of(op, items.to_vec())
}

fn cases(r: &Rows) -> Vec<Case> {
    let Rows { first, second, third, fourth, fifth, all: _ } = *r;
    vec![
        Case {
            why: "replace takes the items once each, the last is the anchor",
            before: vec![first, second],
            change: change(SelectionOp::Replace, &[third, third, fourth]),
            order: Order::None,
            items: vec![third, fourth],
            anchor: Some(fourth),
        },
        Case {
            why: "a replace with nothing is a click on nothing",
            before: vec![first, second],
            change: change(SelectionOp::Replace, &[]),
            order: Order::None,
            items: vec![],
            anchor: None,
        },
        Case {
            why: "add keeps what is there and appends what is not",
            before: vec![first, second],
            change: change(SelectionOp::Add, &[second, third]),
            order: Order::None,
            items: vec![first, second, third],
            anchor: Some(third),
        },
        Case {
            why: "toggle takes away what is there and adds what is not",
            before: vec![first, second],
            change: change(SelectionOp::Toggle, &[second, third]),
            order: Order::None,
            items: vec![first, third],
            anchor: Some(third),
        },
        Case {
            why: "a range runs down from the anchor, which stays",
            before: vec![second],
            change: change(SelectionOp::Range, &[fourth]),
            order: Order::All,
            items: vec![second, third, fourth],
            anchor: Some(second),
        },
        Case {
            why: "a range runs up from the anchor in the order of the rows",
            before: vec![fourth],
            change: change(SelectionOp::Range, &[second]),
            order: Order::All,
            items: vec![second, third, fourth],
            anchor: Some(fourth),
        },
        Case {
            why: "a range to a row not shown picks it alone",
            before: vec![second],
            change: change(SelectionOp::Range, &[fifth]),
            order: Order::First,
            items: vec![fifth],
            anchor: Some(fifth),
        },
        Case {
            why: "a range where there are no rows picks the last item alone",
            before: vec![second],
            change: change(SelectionOp::Range, &[third]),
            order: Order::None,
            items: vec![third],
            anchor: Some(third),
        },
        Case {
            why: "clear empties and forgets the anchor, whatever the items",
            before: vec![first, second],
            change: change(SelectionOp::Clear, &[third]),
            order: Order::None,
            items: vec![],
            anchor: None,
        },
    ]
}

#[test]
fn every_operation_changes_the_items_and_the_anchor_as_it_says() {
    let r = rows();
    let first = FirstRows { rows: r.all.get(..3).expect("three rows") };
    let all_cases = cases(&r);
    let mut faults = Vec::new();
    for op in SelectionOp::ALL {
        if !all_cases.iter().any(|case| case.change.op == op) {
            faults.push(format!("{op:?} has no case"));
        }
    }
    for case in all_cases {
        let mut selection = Selection::default();
        selection.apply(change(SelectionOp::Replace, &case.before), &NoRows);
        let order: &dyn RowOrder = match case.order {
            Order::All => &r,
            Order::First => &first,
            Order::None => &NoRows,
        };
        selection.apply(case.change, order);
        if selection.items() != case.items.as_slice() || selection.anchor() != case.anchor {
            faults.push(format!("{}: items {:?}, anchor {:?}", case.why, selection.items(), selection.anchor()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A click on `picked` with `keys` held.
struct Click {
    picked: Picked,
    keys: Modifiers,
}

/// Clicks in one place and the selection they leave.
struct ClickRun {
    place: PlaceKind,
    clicks: Vec<Click>,
    expected: Vec<Picked>,
}

#[test]
fn a_run_of_clicks_in_each_place_follows_its_rows() {
    let r = rows();
    let click = |picked: Picked, keys: Modifiers| Click { picked, keys };
    let runs = [
        ClickRun {
            place: PlaceKind::Tree,
            clicks: vec![
                click(r.first, Modifiers::NONE),
                click(r.third, Modifiers::SHIFT),
                click(r.second, Modifiers::COMMAND),
            ],
            expected: vec![r.first, r.third],
        },
        ClickRun {
            place: PlaceKind::Viewport,
            clicks: vec![
                click(r.first, Modifiers::NONE),
                click(r.third, Modifiers::SHIFT),
                click(r.first, Modifiers::COMMAND),
            ],
            expected: vec![r.third],
        },
        // the sheet: Shift on a thing selected lets it go, as the released sketch did
        ClickRun {
            place: PlaceKind::Sheet,
            clicks: vec![
                click(r.first, Modifiers::NONE),
                click(r.third, Modifiers::SHIFT),
                click(r.first, Modifiers::SHIFT),
            ],
            expected: vec![r.third],
        },
        ClickRun {
            place: PlaceKind::List,
            clicks: vec![
                click(r.first, Modifiers::NONE),
                click(r.second, Modifiers::COMMAND),
                click(r.second, Modifiers::SHIFT),
            ],
            expected: vec![r.first, r.second],
        },
    ];
    for ClickRun { place, clicks, expected } in runs {
        let mut selection = Selection::default();
        for Click { picked, keys } in clicks {
            let op = selection_op(place, keys);
            selection.apply(SelectionChange::of(op, vec![picked]), &r);
        }
        assert_eq!(selection.items(), expected.as_slice(), "{place:?}");
    }
}

/// WHATEVER IS PICKED AND HOWEVER OFTEN IT IS NAMED, EACH THING STANDS ONCE: every pair of changes by lists that name a
/// thing twice leaves what sets of the same things leave, in the order picked, and the selection says it holds exactly
/// what it lists.
#[test]
fn every_pair_of_changes_holds_each_thing_once_and_says_what_it_lists() {
    let Rows { first, second, third, .. } = rows();
    let lists = [
        vec![],
        vec![first],
        vec![second, second],
        vec![first, second, first],
        vec![third, first, second],
        vec![second, third, third, second],
    ];
    let ops = [SelectionOp::Replace, SelectionOp::Add, SelectionOp::Toggle];
    for (one, other) in ops.iter().flat_map(|one| ops.iter().map(move |other| (*one, *other))) {
        for (before, after) in lists.iter().flat_map(|before| lists.iter().map(move |after| (before, after))) {
            let mut selection = Selection::default();
            selection.apply(change(SelectionOp::Replace, &[third, second]), &NoRows);
            let mut meant = vec![third, second];
            for (op, items) in [(one, before), (other, after)] {
                selection.apply(change(op, items), &NoRows);
                let stood = meant.clone();
                let mut named = Vec::new();
                for item in items {
                    if !named.contains(item) {
                        named.push(*item);
                    }
                }
                match op {
                    SelectionOp::Replace => meant = named,
                    SelectionOp::Toggle => {
                        meant.retain(|held| !named.contains(held));
                        meant.extend(named.into_iter().filter(|item| !stood.contains(item)));
                    }
                    SelectionOp::Add | SelectionOp::Range | SelectionOp::Clear => {
                        meant.extend(named.into_iter().filter(|item| !stood.contains(item)));
                    }
                }
                assert_eq!(selection.items(), meant, "{one:?} {before:?}, then {other:?} {after:?}");
                for item in [first, second, third] {
                    assert_eq!(selection.contains(&item), meant.contains(&item), "{item:?} told held");
                }
            }
        }
    }
}
