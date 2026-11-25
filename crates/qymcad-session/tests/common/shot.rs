//! The derived data of a bench as a comparison reads it: every body by its faces, volume, edges and the node that
//! consumed it, and the outcome of every node; and the differences of two such shots in words.

use super::*;

/// One derived body as a comparison reads it.
#[derive(Clone, Debug)]
pub(crate) struct BodyShot {
    pub(crate) faces: Vec<NameId>,
    pub(crate) volume: f64,
    pub(crate) edges: Vec<NameId>,
    pub(crate) consumed: Option<Id<Node>>,
}

/// The derived data as a comparison reads it: every body and the outcome of every node.
#[derive(Clone, Debug)]
pub(crate) struct Shot {
    pub(crate) bodies: BTreeMap<BodyKey, BodyShot>,
    pub(crate) nodes: BTreeMap<Id<Node>, String>,
    /// The outcome of every node by its kind and what it keeps standing, not the words of its refusal: a refusal of the
    /// released kernel names its edges and the radius they take in its own words.
    pub(crate) standing: BTreeMap<Id<Node>, String>,
}

impl Shot {
    /// Every way `other` differs from this one, in words; empty when they are the same derived data: how they stand
    /// ([`Shot::standing_differences`]), and the volume, the faces and the edges of every body and the words of every
    /// node's outcome.
    pub(crate) fn differences(&self, other: &Shot) -> Vec<String> {
        let mut said = self.standing_differences(other);
        for (key, mine) in &self.bodies {
            let Some(theirs) = other.bodies.get(key) else { continue };
            if (mine.volume - theirs.volume).abs() > SAME_VOLUME * mine.volume.abs().max(1.0) {
                said.push(format!("{key:?}: volume {} against {}", mine.volume, theirs.volume));
            }
            let sorted = |names: &[NameId]| {
                let mut names = names.to_vec();
                names.sort();
                names
            };
            if sorted(&mine.faces) != sorted(&theirs.faces) {
                said.push(format!("{key:?}: faces {:?} against {:?}", mine.faces, theirs.faces));
            }
            if sorted(&mine.edges) != sorted(&theirs.edges) {
                said.push(format!("{key:?}: edges {:?} against {:?}", mine.edges, theirs.edges));
            }
        }
        if self.nodes != other.nodes {
            said.push(format!("the words of node outcomes {:?} against {:?}", self.nodes, other.nodes));
        }
        said
    }

    /// Every way `other` stands otherwise than this one: the same bodies, each consumed by the same node, and every
    /// node of the same kind of outcome keeping the same - the volumes, the faces and the edges of the bodies and the
    /// words of a refusal not compared. A file of the released program opens on the bodies its kernel kept, named and
    /// refused in its words; the first rebuild builds and names them in this build's.
    pub(crate) fn standing_differences(&self, other: &Shot) -> Vec<String> {
        let mut said = Vec::new();
        let keys = |shot: &Shot| shot.bodies.keys().copied().collect::<Vec<_>>();
        if keys(self) != keys(other) {
            said.push(format!("bodies {:?} against {:?}", keys(self), keys(other)));
        }
        for (key, mine) in &self.bodies {
            let Some(theirs) = other.bodies.get(key) else { continue };
            if mine.consumed != theirs.consumed {
                said.push(format!("{key:?}: consumed by {:?} against {:?}", mine.consumed, theirs.consumed));
            }
        }
        if self.standing != other.standing {
            said.push(format!("node outcomes {:?} against {:?}", self.standing, other.standing));
        }
        said
    }
}

/// The outcome of a node by its kind and what it keeps standing.
fn standing_of(outcome: &NodeOutcome) -> String {
    match outcome {
        NodeOutcome::Failed { kept, .. } => format!("Failed {kept:?}"),
        other @ (NodeOutcome::Built | NodeOutcome::Unbuilt { .. } | NodeOutcome::Suppressed | NodeOutcome::PastBar) => {
            format!("{other:?}")
        }
    }
}

impl Bench {
    /// The whole derived data in the words a comparison reads.
    pub(crate) fn shot(&self) -> Shot {
        let derived = self.derived();
        let bodies = derived
            .bodies()
            .iter()
            .map(|(key, body)| {
                let shot = BodyShot {
                    faces: body.built.faces().iter().map(|f| f.name).collect(),
                    volume: body.built.mesh().volume(),
                    edges: body.lines.iter().map(|l| l.name).collect(),
                    consumed: body.consumed_by,
                };
                (*key, shot)
            })
            .collect();
        let nodes = derived.nodes().iter().map(|(id, node)| (*id, format!("{:?}", node.outcome))).collect();
        let standing = derived.nodes().iter().map(|(id, node)| (*id, standing_of(&node.outcome))).collect();
        Shot { bodies, nodes, standing }
    }
}
