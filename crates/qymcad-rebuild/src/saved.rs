//! The bodies a file of an earlier schema kept, and how the first rebuild of the opened file tells where it makes them
//! otherwise. The one job owned here is "compare the bodies a run makes with the ones the file kept": a body whose
//! volume stands off, a body the file kept and the run does not make, a body the run makes beside the ones the file
//! kept of its node.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{Id, Node};
use qymcad_math::{Volume, tol};

use crate::{BodyDerived, BodyKey, Derived, NodeDerived, NodeOutcome, Sheetness};

/// THE VOLUMES OF THE BODIES A FILE OF AN EARLIER SCHEMA KEPT, by body: what the first rebuild of the opened file
/// compares the bodies it makes with ([`crate::Rebuilder::compare_with`]). A body is compared once, by the first run
/// that builds its node.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedBodies {
    volumes: BTreeMap<BodyKey, Volume>,
}

/// How a body the first rebuild made stands off the one the file kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BodyChange {
    /// Its volume stands past [`tol::REBUILT_WITHIN`] off the volume of the mesh the file kept.
    Volume {
        /// The volume of the mesh the file kept.
        saved: Volume,
        /// The volume of the body made now.
        now: Volume,
    },
    /// The file kept it and the node makes it no more.
    Gone {
        /// The volume of the mesh the file kept.
        saved: Volume,
    },
    /// The node makes it beside the bodies the file kept of it.
    Added {
        /// The volume of the body made now.
        now: Volume,
    },
}

/// One body of a node made otherwise than the file kept it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Otherwise {
    /// The body.
    pub key: BodyKey,
    /// How.
    pub change: BodyChange,
}

impl SavedBodies {
    /// The volumes of the meshes of the solid bodies `shown` holds: the derived data a file of an earlier schema shows
    /// until its rebuild lands ([`Derived::shown_until_rebuilt`]).
    #[must_use]
    pub fn of(shown: &Derived) -> SavedBodies {
        let mut volumes = BTreeMap::new();
        for key in shown.bodies().keys() {
            if let Some(body) = shown.bodies().get(key)
                && body.sheet == Sheetness::Solid
            {
                volumes.insert(*key, Volume::mm3(body.built.mesh().volume()));
            }
        }
        SavedBodies { volumes }
    }

    /// Every body of a node `derived` built that it makes otherwise than the file kept it, by body: what the first
    /// rebuild of the opened file says at those nodes.
    #[must_use]
    pub fn otherwise_in(&self, derived: &Derived) -> Vec<Otherwise> {
        self.otherwise(derived.nodes(), derived.bodies())
    }

    /// Every body of a node built in `nodes` that `bodies` makes otherwise than the file kept it, by body.
    pub(crate) fn otherwise(
        &self,
        nodes: &BTreeMap<Id<Node>, NodeDerived>,
        bodies: &BTreeMap<BodyKey, BodyDerived>,
    ) -> Vec<Otherwise> {
        let built = |node: Id<Node>| nodes.get(&node).is_some_and(|n| matches!(n.outcome, NodeOutcome::Built));
        let solid = |body: &&BodyDerived| body.sheet == Sheetness::Solid;
        let kept_of: BTreeSet<Id<Node>> = self.volumes.keys().map(|key| key.node).collect();
        let mut out = Vec::new();
        for key in self.volumes.keys().filter(|key| built(key.node)) {
            let Some(saved) = self.volumes.get(key).copied() else { continue };
            // a body no longer solid is no more the solid the file kept
            match bodies.get(key).filter(solid) {
                None => out.push(Otherwise { key: *key, change: BodyChange::Gone { saved } }),
                Some(body) => {
                    let now = Volume::mm3(body.built.mesh().volume());
                    let within = tol::REBUILT_WITHIN.share * saved.mm3.abs().max(f64::MIN_POSITIVE);
                    if (now.mm3 - saved.mm3).abs() > within {
                        out.push(Otherwise { key: *key, change: BodyChange::Volume { saved, now } });
                    }
                }
            }
        }
        for key in bodies.keys().filter(|key| built(key.node) && kept_of.contains(&key.node)) {
            if self.volumes.contains_key(key) {
                continue;
            }
            let Some(body) = bodies.get(key).filter(solid) else { continue };
            out.push(Otherwise {
                key: *key,
                change: BodyChange::Added { now: Volume::mm3(body.built.mesh().volume()) },
            });
        }
        out
    }

    /// The bodies left to compare after a run that derived `derived`: those of the nodes it did not settle (not
    /// reached, stopped). A node it built is compared; a node it refused, switched off or left below the bar is never
    /// compared with the file later, when an edit of the person's builds it.
    #[must_use]
    pub(crate) fn past(&self, derived: &Derived) -> SavedBodies {
        let settled = |node: &Id<Node>| {
            derived
                .nodes()
                .get(node)
                .is_some_and(|n| !matches!(n.outcome, NodeOutcome::Unbuilt { cause: crate::UnbuiltCause::Stopped }))
        };
        let mut volumes = self.volumes.clone();
        volumes.retain(|key, _| !settled(&key.node));
        SavedBodies { volumes }
    }
}
