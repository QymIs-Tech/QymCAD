//! THE WORLD PLACEMENT OF EVERY COMPONENT, kept: each composed once from the world placement of its parent, and,
//! from the poses of a revision before, composed again only for the components written since or named as moved,
//! with every component they hold. The one job owned here: the world placements of all the components of a revision
//! at once, the same walk [`super::world_by`] makes for one. Measured on the sample frame (66 components, a part of
//! it dragged by the gizmo in eight steps): the solve and the scene walked the chain of every component on every
//! frame, 7 770 placements composed against 296 for the drag of a lone part.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_math::Placement;
use qymcad_math::work::{WorkKind, did};

use super::Placements;
use crate::records::ComponentRec;
use crate::{DocView, Id, Store, Written};

/// The world placement of every component of a revision under one set of placements, and the store of components it
/// was composed over. Empty where nothing was composed: a reader then walks the chain itself.
#[derive(Clone, Debug, Default)]
pub struct WorldPoses {
    /// The components the poses were composed over, as they stood.
    store: Option<Store<ComponentRec>>,
    /// The world placement of each component whose chain of parents reaches a root.
    worlds: BTreeMap<Id<ComponentRec>, Placement>,
}

/// What the poses are composed for: the revision and the placements of its components.
#[derive(Clone, Copy)]
pub struct WorldAsk<'a> {
    /// The revision.
    pub view: DocView<'a>,
    /// Where each component stands in its parent.
    pub placements: &'a dyn Placements,
    /// The components whose placement may have changed since the poses before without a write of their record (a
    /// solve moved them): each is composed again with everything it holds.
    pub moved: &'a BTreeSet<Id<ComponentRec>>,
}

impl PartialEq for WorldPoses {
    /// Two keepings are alike when they hold the same placements, whichever store they were composed over.
    fn eq(&self, other: &WorldPoses) -> bool {
        self.worlds == other.worlds
    }
}

impl WorldPoses {
    /// THE WORLD PLACEMENTS OF `ask.view`, caught up from `before`: where the log of the components reaches back to
    /// the store `before` was composed over, only the components written since and those of `ask.moved`, with all
    /// they hold, are composed again; else every component.
    #[must_use]
    pub fn caught_up(before: &WorldPoses, ask: WorldAsk<'_>) -> WorldPoses {
        let now = ask.view.components().store();
        let written = match &before.store {
            Some(base) => now.written_since(base),
            None => Written::Unknown,
        };
        let again = match written {
            Written::Nothing => ask.moved.clone(),
            Written::Ids(ids) => ids.union(ask.moved).copied().collect(),
            Written::Unknown => return WorldPoses::of(ask),
        };
        let mut worlds = before.worlds.clone();
        let held = holding(ask.view, &again);
        for id in &held {
            worlds.remove(id);
        }
        for id in &held {
            fill(&mut worlds, ask, *id);
        }
        WorldPoses { store: Some(now.clone()), worlds }
    }

    /// The world placements of every component of `ask.view`, each composed once.
    #[must_use]
    pub fn of(ask: WorldAsk<'_>) -> WorldPoses {
        let store = ask.view.components().store();
        let mut worlds = BTreeMap::new();
        for component in store.iter() {
            fill(&mut worlds, ask, component.id);
        }
        WorldPoses { store: Some(store.clone()), worlds }
    }

    /// The world placement of `component` as composed, for `view` only where it holds the very components the poses
    /// were composed over; `None` otherwise, or for a component not placed.
    #[must_use]
    pub fn world(&self, view: &DocView<'_>, component: Id<ComponentRec>) -> Option<Placement> {
        let store = self.store.as_ref()?;
        if !store.shares(view.components().store()) {
            return None;
        }
        self.worlds.get(&component).copied()
    }

    /// Every world placement composed, by component.
    #[must_use]
    pub fn all(&self) -> &BTreeMap<Id<ComponentRec>, Placement> {
        &self.worlds
    }
}

/// The components of `view` in `roots` or standing in one of them, at any depth ([`crate::ComponentTree::ancestry`]).
fn holding(view: DocView<'_>, roots: &BTreeSet<Id<ComponentRec>>) -> BTreeSet<Id<ComponentRec>> {
    if roots.is_empty() {
        return BTreeSet::new();
    }
    let components = view.components();
    let mut held = roots.clone();
    held.extend(
        components
            .store()
            .iter()
            .filter(|component| components.ancestry(component.id).iter().any(|id| roots.contains(id)))
            .map(|component| component.id),
    );
    held
}

/// `component`'s world placement put into `worlds`, with those of its parents not there yet: the chain walked up to
/// the first parent placed (or the top), then composed down, one placement each. A chain that loops, or meets a
/// parent gone, places none of it.
fn fill(worlds: &mut BTreeMap<Id<ComponentRec>, Placement>, ask: WorldAsk<'_>, component: Id<ComponentRec>) {
    let components = ask.view.components();
    let mut chain: Vec<&ComponentRec> = Vec::new();
    let mut at = Some(component);
    let mut steps = components.store().len();
    let mut base = Placement::IDENTITY;
    while let Some(id) = at {
        if let Some(placed) = worlds.get(&id) {
            base = *placed;
            break;
        }
        let Some(record) = components.get(id) else { return };
        chain.push(record);
        at = record.parent;
        let Some(fewer) = steps.checked_sub(1) else { return };
        steps = fewer;
    }
    for record in chain.into_iter().rev() {
        base = ask.placements.placement_of(record).then(base);
        did(WorkKind::PoseComposed, 1);
        worlds.insert(record.id, base);
    }
}
