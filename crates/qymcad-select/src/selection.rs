//! The selection and its one door: [`Selection::apply`] with a [`SelectionChange`].
//!
//! The selection keeps the picked things in the order they were picked (a tool that takes two bodies takes them in
//! that order) and the anchor a range in the tree runs from. Nothing else writes it: a place turns its click into a
//! change by [`crate::selection_op`], and the session drops what a change of topology took away by
//! [`Selection::revalidate`].

use std::collections::HashSet;

use qymcad_math::each_once;

use crate::{Picked, PlacedPick};

mod revalidate;

pub use revalidate::{DropReason, Dropped};

/// What the person has selected.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// The picked things, each once, in the order they were picked.
    items: Vec<Picked>,
    /// The same things, to ask whether one is picked without walking them.
    held: HashSet<Picked>,
    /// Where a range runs from: the thing picked last by a plain click or a toggle.
    anchor: Option<Picked>,
    /// Where on a thing selected the click that picked it stood, for the things whose place means something.
    places: Vec<PlacedPick>,
}

/// How a change treats the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SelectionOp {
    /// The items become the selection.
    Replace,
    /// The items join the selection; those already in it stay where they are.
    Add,
    /// Each item leaves the selection when it is in it, and joins it when it is not.
    Toggle,
    /// The run of rows from the anchor to the last item becomes the selection.
    Range,
    /// The selection empties; the items of the change are not read.
    Clear,
}

impl SelectionOp {
    /// Every operation, for the tables that must cover them all.
    pub const ALL: [SelectionOp; 5] =
        [SelectionOp::Replace, SelectionOp::Add, SelectionOp::Toggle, SelectionOp::Range, SelectionOp::Clear];
}

/// One change of the selection: an operation and the things it applies to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionChange {
    /// How the change treats the selection.
    pub op: SelectionOp,
    /// The things clicked or taken by a frame, in order.
    pub items: Vec<Picked>,
    /// Where on them the click stood, for the things whose place means something (a line clicked at its middle).
    pub places: Vec<PlacedPick>,
}

impl SelectionChange {
    /// A change of `op` over `items`, with no place on any of them.
    #[must_use]
    pub fn of(op: SelectionOp, items: Vec<Picked>) -> SelectionChange {
        SelectionChange { op, items, places: Vec::new() }
    }
}

/// The order of the rows of a place, which a range is cut from. The tree gives its rows as they are shown; a place
/// without rows gives none, and a range there picks the last item alone.
pub trait RowOrder {
    /// The rows, top to bottom.
    fn rows(&self) -> &[Picked];
}

/// The order of a place that has no rows: the 3D view, the sheet of a sketch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoRows;

impl RowOrder for NoRows {
    fn rows(&self) -> &[Picked] {
        &[]
    }
}

impl Selection {
    /// The picked things, in the order they were picked.
    #[must_use]
    pub fn items(&self) -> &[Picked] {
        &self.items
    }

    /// Where a range runs from.
    #[must_use]
    pub fn anchor(&self) -> Option<Picked> {
        self.anchor
    }

    /// Whether `picked` is selected.
    #[must_use]
    pub fn contains(&self, picked: &Picked) -> bool {
        self.held.contains(picked)
    }

    /// Whether nothing is selected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Where on the things selected the clicks that picked them stood, for those whose place means something.
    pub fn places(&self) -> impl Iterator<Item = &PlacedPick> {
        self.places.iter().filter(|placed| self.contains(&placed.picked))
    }

    /// Changes the selection: the one door. `order` is read only by [`SelectionOp::Range`].
    ///
    /// A range whose anchor or last item is not among the rows of `order` picks the last item alone and makes it the
    /// anchor, as a plain click would: a run between rows that are not shown together has no meaning.
    pub fn apply(&mut self, change: SelectionChange, order: &dyn RowOrder) {
        let SelectionChange { op, items, places } = change;
        // a thing clicked again forgets where it was clicked before; the place of this click is kept below
        if !self.places.is_empty() {
            let clicked: HashSet<Picked> = items.iter().copied().collect();
            self.places.retain(|placed| !clicked.contains(&placed.picked));
        }
        match op {
            SelectionOp::Replace => {
                self.places = Vec::new();
                self.anchor = items.last().copied();
                self.hold(each_once(items));
            }
            SelectionOp::Add => {
                self.add(&items);
                if let Some(last) = items.last() {
                    self.anchor = Some(*last);
                }
            }
            SelectionOp::Toggle => {
                if let Some(last) = items.last() {
                    self.anchor = Some(*last);
                }
                let turned = each_once(items);
                let leaving: HashSet<Picked> = turned.iter().copied().filter(|picked| self.contains(picked)).collect();
                let stay: Vec<Picked> =
                    self.items.iter().chain(&turned).copied().filter(|picked| !leaving.contains(picked)).collect();
                self.hold(stay);
            }
            SelectionOp::Range => {
                if let Some(last) = items.last() {
                    self.range_to(*last, order.rows());
                }
            }
            SelectionOp::Clear => {
                self.hold(Vec::new());
                self.anchor = None;
            }
        }
        let held = &self.held;
        self.places.retain(|placed| held.contains(&placed.picked));
        self.places.extend(places.into_iter().filter(|placed| held.contains(&placed.picked)));
    }

    /// The selection holding `items`, each once, and nothing else.
    fn hold(&mut self, items: Vec<Picked>) {
        self.held = items.iter().copied().collect();
        self.items = items;
    }

    /// Adds every item not yet selected, in order.
    fn add(&mut self, items: &[Picked]) {
        for picked in items {
            if self.held.insert(*picked) {
                self.items.push(*picked);
            }
        }
    }

    /// Selects the run of `rows` from the anchor to `last`, either way; the anchor stays.
    fn range_to(&mut self, last: Picked, rows: &[Picked]) {
        let from = self.anchor.and_then(|anchor| rows.iter().position(|row| *row == anchor));
        let to = rows.iter().position(|row| *row == last);
        let run = match (from, to) {
            (Some(from), Some(to)) => rows.get(from.min(to)..=from.max(to)),
            (None | Some(_), None) | (None, Some(_)) => None,
        };
        if let Some(run) = run {
            self.hold(each_once(run.iter().copied()));
        } else {
            self.hold(vec![last]);
            self.anchor = Some(last);
        }
    }
}
