//! THE OUTCOMES OF LONG WORKS KEPT, for every session of the factory: a fillet or a chamfer asked again of a body in
//! the same state with the same edges and sizes is answered with what it came to the first time, with no work of OCCT;
//! so is a solid made of the triangles of a mesh, asked again of the same mesh ([`KeptUnder`]).
//!
//! Two askers need it. A trial answers a value of a field, and Enter builds the same node from the same body again: a
//! fillet of 66 edges whose edges would not take together is 8.3 s of edges tried one by one. And a rebuild of the
//! whole document asks every blend again of bodies that did not change.
//!
//! The trial builds on a session of its own, holding copies of the part's bodies, and a rebuild on a wave builds in
//! parcels, each a session of its own: kept per session, the outcome of the trial never answered the Enter that
//! followed it. Measured on the cooler of the examples, a fillet R0.5 an edge of the body refuses: the trial 81.7 s,
//! the Enter after it 106.6 s more, where the released program answered the Enter from its kept outcomes in 0.18 s.
//! So the memory is the factory's and every session of it reads and writes it, under a lock held for a look and a
//! keep only, never for the work.
//!
//! The key of a blend is the input: the state of the source body (its solids and shells counted, every face, edge and
//! vertex by its label and the points laid on it, in an order of their own: `bridge::shape_state`) and the bytes of
//! what was asked. It is looked up by a digest and checked byte for byte on a hit, so a collision never lands a wrong
//! body; a body changed by a hair moves the points laid on it and is asked afresh. The kept body is the one the door
//! cleaned (pinched faces resolved, cracks taken out), a copy of its own, handed out as another copy: a kept body
//! shares nothing with a body of a document, and an answer lands with nothing left to clean.
//!
//! The solids of meshes are kept apart from the blends and bounded by their number: a solid of a face a triangle weighs
//! far more than its mesh, and a mesh of 175 000 triangles alone is heavier than all the blends kept.
//! Such a solid is kept with its triangles, the ones it is drawn by: 144 381 of them laid anew took 10 s.

use qymcad_kernel_port::{NameId, RefusalReason};
use qymcad_math::{Angle, Latest, Length, Point3, Relative};
use qymcad_mesh::Mesh;

use std::sync::{Arc, Mutex, PoisonError};

use crate::bridge::{self, Alone, Context, Refused, Shape, TrianglesHeld};
use crate::ops::Made;

/// How much is kept, in bytes of the inputs, the kept bodies counted as large as their sources: a copy of a body held
/// is some 2.5 times its blob in memory (measured on a propeller: 64 bodies of 0.1-0.5 MB, 74 MB more in the process).
/// 8 MB of inputs holds the blends of the propeller (seven a rebuild, 2.5 MB together) three rebuilds over.
const HELD_BYTES: usize = 8 << 20;

/// How many outcomes are kept at most: refusals weigh little, this bounds their number.
const HELD: usize = 256;

/// What a work was asked, as bytes in a fixed order: the kind, the edges in the order handed to the bridge, the
/// sizes by their bits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    /// The bytes.
    bytes: Vec<u8>,
}

impl Asked {
    /// A tag telling one part of the ask from another.
    #[must_use]
    pub(crate) fn tag(mut self, tag: u8) -> Asked {
        self.bytes.push(tag);
        self
    }

    /// A count.
    #[must_use]
    pub(crate) fn count(mut self, count: usize) -> Asked {
        self.bytes.extend(u64::try_from(count).unwrap_or(u64::MAX).to_le_bytes());
        self
    }

    /// A name.
    #[must_use]
    pub(crate) fn name(mut self, name: NameId) -> Asked {
        self.bytes.extend(name.bits().to_le_bytes());
        self
    }

    /// A number, by its bits: the one way a length, an angle or a share enters the key.
    fn bits(mut self, value: f64) -> Asked {
        self.bytes.extend(value.to_bits().to_le_bytes());
        self
    }

    /// A length, by its bits.
    #[must_use]
    pub(crate) fn length(self, length: Length) -> Asked {
        self.bits(length.mm)
    }

    /// An angle, by its bits.
    #[must_use]
    pub(crate) fn angle(self, angle: Angle) -> Asked {
        self.bits(angle.to_radians())
    }

    /// A share, by its bits.
    #[must_use]
    pub(crate) fn share(self, share: Relative) -> Asked {
        self.bits(share.share)
    }

    /// A point, by the bits of its coordinates.
    #[must_use]
    pub(crate) fn point(self, at: Point3) -> Asked {
        self.bits(at.x).bits(at.y).bits(at.z)
    }
}

/// The exact input of a blend and its digest.
#[derive(Clone)]
pub(crate) struct MemoKey {
    /// The blob of the source followed by the ask.
    input: Vec<u8>,
    /// The digest of `input`.
    digest: u64,
}

impl MemoKey {
    /// The key of `asked` of `source`: the state of `source` (`bridge::shape_state`), its elements by their labels and
    /// the points laid on them, in an order of their own; so a body built in one session and the same body loaded from
    /// its blob in another (a trial's copies), or built again on a copy a hit handed out, key alike.
    pub(crate) fn of(cx: &Context, source: &Shape, asked: Asked) -> Result<MemoKey, Refused> {
        let mut input = bridge::shape_state(cx, source)?;
        input.extend(asked.bytes);
        Ok(MemoKey::of_input(input))
    }

    /// The key of `asked` of the body whose state `self` keys (a key of nothing asked): the state read once serves
    /// the node's key and the keys of the roundings inside it.
    pub(crate) fn with(&self, asked: Asked) -> MemoKey {
        let mut input = self.input.clone();
        input.extend(asked.bytes);
        MemoKey::of_input(input)
    }

    /// The key of the bytes `input`.
    fn of_input(input: Vec<u8>) -> MemoKey {
        let mut hash = qymcad_math::Fnv64::new();
        hash.bytes(&input);
        let digest = hash.value();
        MemoKey { input, digest }
    }
}

/// WHAT THE OUTCOME OF A WORK IS KEPT UNDER: the exact input of a blend, or the mesh a solid is made of - its lists,
/// not a copy of them.
#[derive(Clone)]
pub(crate) enum KeptUnder {
    /// A blend.
    Blend(MemoKey),
    /// A solid of a mesh.
    Solid(Arc<Mesh>),
}

/// How many solids of meshes are kept: the one of the preview, for the Enter after it.
const SOLIDS: usize = 1;

/// A solid kept, or its refusal, and the mesh it was made of.
struct KeptSolid {
    /// The mesh.
    mesh: Arc<Mesh>,
    /// What it came to.
    outcome: Outcome,
}

impl KeptSolid {
    /// Whether the solid is the one of `mesh`: the same lists, or lists of the same corners and triangles.
    fn is_of(&self, mesh: &Mesh) -> bool {
        self.mesh.shares(mesh) || (self.mesh.vertices() == mesh.vertices() && self.mesh.triangles() == mesh.triangles())
    }
}

/// What a work came to: the body made, or why not.
enum Outcome {
    /// Made, its body a copy of its own.
    Made(Made),
    /// Refused.
    Refused(Refused),
}

impl Outcome {
    /// `outcome` as it is kept, its body copied; `None` for a stop, which is no outcome, and for a body that would not
    /// be copied.
    fn of(cx: &Context, outcome: &Result<Made, Refused>, held: TrianglesHeld) -> Option<Outcome> {
        match outcome {
            Ok(made) => copy_of(cx, made, held).ok().map(Outcome::Made),
            Err(refused) if matches!(refused.reason(), RefusalReason::Stopped) => None,
            Err(refused) => Some(Outcome::Refused(refused.clone())),
        }
    }

    /// The outcome handed out, its body a copy of its own; `None` when the body could not be copied.
    fn handed_out(&self, cx: &Context, held: TrianglesHeld) -> Option<Result<Made, Refused>> {
        match self {
            Outcome::Made(made) => copy_of(cx, made, held).ok().map(Ok),
            Outcome::Refused(refused) => Some(Err(refused.clone())),
        }
    }
}

/// An outcome kept under the input it answers.
struct Kept {
    /// The input.
    key: MemoKey,
    /// What it came to.
    outcome: Outcome,
}

/// The outcomes kept, the newest last, the exact boxes of the bodies a cut through all of them read, and the edges a
/// fillet tried alone.
#[derive(Default)]
pub(crate) struct BlendMemo {
    /// The outcomes.
    kept: Vec<Kept>,
    /// The solids of meshes.
    solids: Latest<KeptSolid, SOLIDS>,
    /// The exact boxes, by the blob of their body.
    boxes: Vec<KeptBox>,
    /// The roundings built on a body, by the state of the body.
    built: Vec<KeptBuilds>,
    /// How many times an edge was built alone, answers of the memory not counted.
    built_alone: u64,
    /// How many blends and solids of meshes the kernel worked out whole, built or refused, answers of the memory and
    /// stops not counted.
    built_whole: u64,
}

/// An exact box kept under the blob of its body.
struct KeptBox {
    key: MemoKey,
    exact: qymcad_math::Box3,
}

/// How many exact boxes are kept at most: a box is six numbers, its key the blob of its body.
const BOXES: usize = 16;

/// A copy of what a work made, its body a copy of its own with its triangles as `held` says.
fn copy_of(cx: &Context, made: &Made, held: TrianglesHeld) -> Result<Made, Refused> {
    Ok(Made {
        shape: made.shape.copy(cx, held)?,
        tool: made.tool,
        size: made.size,
        sliver: made.sliver,
        notes: made.notes.clone(),
        blend_edges: made.blend_edges.clone(),
        sites: made.sites.clone(),
        scale: made.scale,
    })
}

impl BlendMemo {
    /// What the blend of `key` came to the last time it was asked, checked byte for byte; `None` when it was not
    /// asked, or its kept body could not be copied.
    pub(crate) fn find(&self, cx: &Context, key: &MemoKey) -> Option<Result<Made, Refused>> {
        let kept = self.kept.iter().rev().find(|k| k.key.digest == key.digest && k.key.input == key.input)?;
        kept.outcome.handed_out(cx, TrianglesHeld::Dropped)
    }

    /// What the solid of `mesh` came to the last time it was asked; `None` when it is not kept.
    fn find_solid(&self, cx: &Context, mesh: &Mesh) -> Option<Result<Made, Refused>> {
        self.solids.iter().find(|kept| kept.is_of(mesh))?.outcome.handed_out(cx, TrianglesHeld::Carried)
    }

    /// What the solid of `mesh` came to kept, the oldest let go past [`SOLIDS`].
    fn keep_solid(&mut self, cx: &Context, mesh: Arc<Mesh>, outcome: &Result<Made, Refused>) {
        let Some(outcome) = Outcome::of(cx, outcome, TrianglesHeld::Carried) else { return };
        let _before = self.solids.take(|kept| kept.is_of(&mesh));
        self.solids.keep(KeptSolid { mesh, outcome });
    }

    /// `outcome` kept under `key`, the oldest let go past the budget. A stop is no outcome and is not kept; neither is
    /// a body heavier than the whole budget.
    pub(crate) fn keep(&mut self, cx: &Context, key: MemoKey, outcome: &Result<Made, Refused>) {
        if weight(&key) > HELD_BYTES {
            return;
        }
        let Some(outcome) = Outcome::of(cx, outcome, TrianglesHeld::Dropped) else { return };
        self.kept.retain(|k| k.key.input != key.input);
        self.kept.push(Kept { key, outcome });
        while self.kept.len() > HELD || self.kept.iter().map(|k| weight(&k.key)).sum::<usize>() > HELD_BYTES {
            self.kept.remove(0);
        }
    }
}

/// One edge tried alone at one radius.
struct EdgeTried {
    /// The edge.
    edge: NameId,
    /// The bits of the radius, mm.
    radius: u64,
    /// What it came to.
    alone: Alone,
}

/// A rounding of edges together at one radius, as OCCT built it.
struct GroupBuilt {
    /// The edges, in the order handed to the bridge.
    edges: Vec<NameId>,
    /// The bits of the radius, mm.
    radius: u64,
    /// What it came to, its body a copy of its own.
    outcome: Outcome,
}

/// The roundings built on a body in one state: edges alone (what each came to, no body) and edges together.
struct KeptBuilds {
    /// The state of the body (`MemoKey::of` with nothing asked).
    state: MemoKey,
    /// The edges tried alone, at their radii.
    tried: Vec<EdgeTried>,
    /// The groups built, the newest last.
    groups: Vec<GroupBuilt>,
}

/// How many states of bodies keep their roundings: a trial and the Enter after it, and a rebuild of the timeline, ask
/// the edges of a few bodies at most.
const BUILT_STATES: usize = 16;

/// How many groups a state keeps with their bodies: the group asked, its steps back, and the group of the edges that
/// take, of the last two clicks.
const GROUPS: usize = 8;

/// A rounding of edges together at a radius on a body.
#[derive(Clone, Copy)]
pub(crate) struct Group<'a> {
    /// The edges, in the order handed to the bridge.
    pub(crate) edges: &'a [NameId],
    /// The radius.
    pub(crate) radius: Length,
}

/// THE MEMORY OF A FACTORY - its blends, its solids of meshes and its recognitions of meshes -, shared by every session
/// it opens and every parcel of them.
#[derive(Clone, Default)]
pub(crate) struct SharedMemo {
    /// The memory, behind its lock.
    memo: Arc<Mutex<BlendMemo>>,
    /// The recognitions of meshes, a lock of their own.
    pub(crate) recognised: crate::recognise::Recognised,
}

impl std::fmt::Debug for SharedMemo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kept = self.memo.lock().unwrap_or_else(PoisonError::into_inner).kept.len();
        f.debug_struct("SharedMemo").field("kept", &kept).finish_non_exhaustive()
    }
}

impl SharedMemo {
    /// What the work of `under` came to the last time any session asked it (`BlendMemo::find`,
    /// `BlendMemo::find_solid`).
    pub(crate) fn find(&self, cx: &Context, under: &KeptUnder) -> Option<Result<Made, Refused>> {
        let memo = self.memo.lock().unwrap_or_else(PoisonError::into_inner);
        match under {
            KeptUnder::Blend(key) => memo.find(cx, key),
            KeptUnder::Solid(mesh) => memo.find_solid(cx, mesh),
        }
    }

    /// One blend, or solid of a mesh, more worked out whole by the kernel, the memory not having answered it.
    pub(crate) fn count_whole(&self) {
        self.memo.lock().unwrap_or_else(PoisonError::into_inner).built_whole += 1;
    }

    /// `outcome` kept under `under` (`BlendMemo::keep`, `BlendMemo::keep_solid`).
    pub(crate) fn keep(&self, cx: &Context, under: KeptUnder, outcome: &Result<Made, Refused>) {
        let mut memo = self.memo.lock().unwrap_or_else(PoisonError::into_inner);
        match under {
            KeptUnder::Blend(key) => memo.keep(cx, key, outcome),
            KeptUnder::Solid(mesh) => memo.keep_solid(cx, mesh, outcome),
        }
    }

    /// The exact box of a body of the blob of `key`, as any session asked it before (`BlendMemo::exact_box`).
    pub(crate) fn exact_box(&self, key: &MemoKey) -> Option<qymcad_math::Box3> {
        self.memo.lock().unwrap_or_else(PoisonError::into_inner).exact_box(key)
    }

    /// The exact box `exact` of a body of the blob of `key` kept (`BlendMemo::keep_box`).
    pub(crate) fn keep_box(&self, key: MemoKey, exact: qymcad_math::Box3) {
        self.memo.lock().unwrap_or_else(PoisonError::into_inner).keep_box(key, exact);
    }

    /// What `edge` came to rounded alone at `radius` on the body of `state`, as any session tried it before
    /// (`BlendMemo::alone`).
    pub(crate) fn alone(&self, state: &MemoKey, edge: NameId, radius: Length) -> Option<Alone> {
        self.memo.lock().unwrap_or_else(PoisonError::into_inner).alone(state, edge, radius)
    }

    /// What `edge` came to rounded alone at `radius` on the body of `state` kept, and the build counted
    /// (`BlendMemo::keep_alone`).
    pub(crate) fn keep_alone(&self, state: &MemoKey, edge: NameId, radius: Length, alone: Alone) {
        self.memo.lock().unwrap_or_else(PoisonError::into_inner).keep_alone(state, edge, radius, alone);
    }

    /// How many times an edge was built alone by the sessions of the factory, answers of the memory not counted.
    pub(crate) fn built_alone(&self) -> u64 {
        self.memo.lock().unwrap_or_else(PoisonError::into_inner).built_alone
    }

    /// How many blends and solids of meshes the sessions of the factory worked out whole, answers of the memory and
    /// stops not counted.
    pub(crate) fn built_whole(&self) -> u64 {
        self.memo.lock().unwrap_or_else(PoisonError::into_inner).built_whole
    }

    /// What `group` came to on the body of `state`, as any session built it before (`BlendMemo::group`).
    pub(crate) fn group(&self, cx: &Context, state: &MemoKey, group: Group<'_>) -> Option<Result<Shape, Refused>> {
        self.memo.lock().unwrap_or_else(PoisonError::into_inner).group(cx, state, group)
    }

    /// What `group` came to on the body of `state` kept (`BlendMemo::keep_group`).
    pub(crate) fn keep_group(&self, cx: &Context, state: &MemoKey, group: Group<'_>, built: &Result<Shape, Refused>) {
        self.memo.lock().unwrap_or_else(PoisonError::into_inner).keep_group(cx, state, group, built);
    }
}

impl BlendMemo {
    /// The roundings kept on a body of `state`, checked byte for byte.
    fn builds_of(&self, state: &MemoKey) -> Option<&KeptBuilds> {
        self.built.iter().rev().find(|k| k.state.digest == state.digest && k.state.input == state.input)
    }

    /// The roundings kept on a body of `state`, made the newest; a state not kept yet is kept, the oldest let go past
    /// [`BUILT_STATES`] or the budget. `None` for a state heavier than the whole budget.
    fn builds_for(&mut self, state: &MemoKey) -> Option<&mut KeptBuilds> {
        if weight(state) > HELD_BYTES {
            return None;
        }
        let kept = match self.built.iter().position(|k| k.state.digest == state.digest && k.state.input == state.input)
        {
            Some(at) => self.built.remove(at),
            None => KeptBuilds { state: state.clone(), tried: Vec::new(), groups: Vec::new() },
        };
        self.built.push(kept);
        while self.built.len() > BUILT_STATES || self.built.iter().map(|k| weight(&k.state)).sum::<usize>() > HELD_BYTES
        {
            self.built.remove(0);
        }
        self.built.last_mut()
    }

    /// WHAT AN EDGE CAME TO ROUNDED ALONE. A fillet whose edges do not take together tries each alone, and those that
    /// refuse again at shares of the radius; every edge added to it by a click asks all of them again of the same body
    /// (measured on the propeller of the private samples: ten edges R10, two refusing, 21 builds of OCCT a click).
    pub(crate) fn alone(&self, state: &MemoKey, edge: NameId, radius: Length) -> Option<Alone> {
        let radius = radius.mm.to_bits();
        self.builds_of(state)?.tried.iter().find(|t| t.edge == edge && t.radius == radius).map(|t| t.alone)
    }

    /// One build of an edge alone counted, and what it came to kept under the state of its body.
    pub(crate) fn keep_alone(&mut self, state: &MemoKey, edge: NameId, radius: Length, alone: Alone) {
        self.built_alone = self.built_alone.saturating_add(1);
        let Some(kept) = self.builds_for(state) else { return };
        let tried = EdgeTried { edge, radius: radius.mm.to_bits(), alone };
        kept.tried.retain(|t| t.edge != tried.edge || t.radius != tried.radius);
        kept.tried.push(tried);
    }

    /// WHAT A GROUP OF EDGES CAME TO, ROUNDED TOGETHER: the edges that take, rounded as a group once the others are
    /// told, are the group the node built before an edge was added (measured on the propeller: six edges of the blades
    /// R10, 145 ms a click, the same body each time); the body handed out is a copy of its own.
    pub(crate) fn group(&self, cx: &Context, state: &MemoKey, group: Group<'_>) -> Option<Result<Shape, Refused>> {
        let radius = group.radius.mm.to_bits();
        let kept = self.builds_of(state)?.groups.iter().rev().find(|g| g.radius == radius && g.edges == group.edges)?;
        match &kept.outcome {
            Outcome::Made(made) => made.shape.copy(cx, TrianglesHeld::Dropped).ok().map(Ok),
            Outcome::Refused(refused) => Some(Err(refused.clone())),
        }
    }

    /// What `group` came to kept under the state of its body, the oldest group of the state let go past [`GROUPS`]. A
    /// stop is no outcome and is not kept.
    pub(crate) fn keep_group(
        &mut self,
        cx: &Context,
        state: &MemoKey,
        group: Group<'_>,
        built: &Result<Shape, Refused>,
    ) {
        let outcome = match built {
            Ok(shape) => match shape.copy(cx, TrianglesHeld::Dropped) {
                Ok(copy) => Outcome::Made(Made::plain(copy)),
                Err(_) => return,
            },
            Err(refused) if matches!(refused.reason(), RefusalReason::Stopped) => return,
            Err(refused) => Outcome::Refused(refused.clone()),
        };
        let Some(kept) = self.builds_for(state) else { return };
        let radius = group.radius.mm.to_bits();
        kept.groups.retain(|g| g.radius != radius || g.edges != group.edges);
        kept.groups.push(GroupBuilt { edges: group.edges.to_vec(), radius, outcome });
        if kept.groups.len() > GROUPS {
            kept.groups.remove(0);
        }
    }
}

impl BlendMemo {
    /// THE EXACT BOX OF A BODY OF THE BLOB OF `key`, as asked of one before. The body a cut through all reads is built
    /// again by every rebuild, and its box (a search over every surface: 371 ms on the imported body of the private
    /// sample issue-4) is the same for the same blob. Checked byte for byte.
    pub(crate) fn exact_box(&self, key: &MemoKey) -> Option<qymcad_math::Box3> {
        self.boxes.iter().rev().find(|k| k.key.digest == key.digest && k.key.input == key.input).map(|k| k.exact)
    }

    /// The exact box `exact` of a body of the blob of `key` kept, the oldest let go past [`BOXES`] or the budget.
    pub(crate) fn keep_box(&mut self, key: MemoKey, exact: qymcad_math::Box3) {
        self.boxes.retain(|k| k.key.input != key.input);
        if weight(&key) > HELD_BYTES {
            return;
        }
        self.boxes.push(KeptBox { key, exact });
        while self.boxes.len() > BOXES || self.boxes.iter().map(|k| weight(&k.key)).sum::<usize>() > HELD_BYTES {
            self.boxes.remove(0);
        }
    }
}

/// What an outcome weighs: its input, and its body counted as large.
fn weight(key: &MemoKey) -> usize {
    key.input.len().saturating_mul(2)
}

#[cfg(test)]
mod tests;
