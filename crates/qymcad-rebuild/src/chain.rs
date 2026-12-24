//! The bodies of the timeline as the document states them, before anything is built: which node makes a body, which
//! bodies a node consumes, which body a tool meeting "the body of its part" meets, which body of another part a
//! mirrored part or an instance repeats. The one job owned here is THE consumed rule and THE part-body rule: the scene,
//! the export, the tools and the rebuild all read them from [`Chain`], so a body is never hidden by one reader and
//! shown by another.
//!
//! The part body above a node is the body of the part that the nodes above it left unconsumed, the latest made. A
//! node switched off passes its source body through (its own body is a copy of its source), so the nodes below it keep
//! building; a node past the rollback bar of its part makes nothing, the bars of other parts leaving it built.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    BarsAt, BodyBooleanFeature, BodyRef, Combine, ComponentRec, DocView, FeatureKind, Id, LoftResult, MoveKeeps, Node,
    NodeState, SurfaceReplaceFeature, Target, ThickenJoin, TrimFeature,
};

use crate::BodyKey;

/// Where a node stands for the rebuild.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Stand {
    /// Built.
    Active,
    /// Switched off by the person.
    Suppressed,
    /// Below the rollback bar.
    PastBar,
}

/// What the chain says about one node.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Link {
    /// The body a tool of the node meets, for a combine with the part body or a piece; the body of the part a
    /// datum's face, edge or vertex lies on.
    pub(crate) target: Option<BodyKey>,
    /// The bodies of another part the node repeats or mirrors, or the copies of a pattern of components repeat, in
    /// the order they were made, sheets left out. Reported behaviour: a clone of a part of several bodies copied the
    /// last alone.
    pub(crate) other: Vec<BodyKey>,
    /// The bodies the node consumes.
    pub(crate) consumes: Vec<BodyKey>,
    /// Whether the node makes a body.
    pub(crate) makes: Makes,
}

/// Whether a node makes a body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Makes {
    /// It makes its own body (slot 0, and the pieces after it).
    Body,
    /// It makes none: a sketch, a datum, a pattern of components, a node past the bar.
    #[default]
    Nothing,
}

/// The bodies of the whole timeline.
#[derive(Clone, Debug, Default)]
pub(crate) struct Chain {
    /// Where every node stands.
    pub(crate) stands: BTreeMap<Id<Node>, Stand>,
    /// What the chain says about every node.
    pub(crate) links: BTreeMap<Id<Node>, Link>,
    /// The body each part leaves at the end.
    pub(crate) part_bodies: BTreeMap<Id<ComponentRec>, BodyKey>,
    /// The node that consumes each consumed body.
    pub(crate) consumed: BTreeMap<BodyKey, Id<Node>>,
    /// The bodies made as sheets ([`makes_sheet`]): never the body of a part an operation lands on.
    sheets: BTreeSet<BodyKey>,
}

/// What a kind of node does with bodies, read from its record alone.
struct KindBodies {
    /// The target of its tool, when it combines with one.
    target: Option<Target>,
    /// The bodies it names and consumes.
    consumes: Vec<BodyRef>,
    /// Whether it makes a body.
    makes: Makes,
    /// The part whose body it repeats.
    other: Option<Id<ComponentRec>>,
    /// Whether it reads the body of its part for a face, an edge or a vertex (a datum on a face).
    on_part_body: OnPartBody,
}

/// Whether a node reads geometry of the body of its part without naming the body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OnPartBody {
    Reads,
    No,
}

/// The target of a combine, when the tool meets a body.
fn combine_target(combine: Combine) -> Option<Target> {
    match combine {
        Combine::NewBody => None,
        Combine::Add(target) | Combine::Cut(target) | Combine::Intersect(target) => Some(target),
    }
}

/// WHAT A BOOLEAN OF TWO BODIES IN `part` CONSUMES: each of its bodies made in that part. A body of another part taken
/// in context - its tool - stays in its part: it is read where that part stands, never taken away from it. Only the
/// boolean reads across parts so: a piece of another part made a part of its own (`Piece`) is taken away from the part
/// it came from. [`qymcad_doc::ToolMet`] keeps where the tool was met, not whose it is: the parts of the makers say
/// that.
fn boolean_consumes(view: DocView<'_>, f: &BodyBooleanFeature, part: Id<ComponentRec>) -> Vec<BodyRef> {
    [f.base, f.tool].into_iter().filter(|body| view.node(body.node).is_some_and(|maker| maker.part == part)).collect()
}

/// How the copies of a mirror or a pattern of a body stand.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CopiesStand {
    /// Each a new body beside the body copied.
    Apart,
    /// United with the body copied, or the image in its place.
    Joined,
}

/// WHAT A MIRROR OR A PATTERN OF A BODY CONSUMES: `source`, the body it copies, unless its copies of the whole body
/// stand apart as new bodies beside it - an image made a new body, copies made new bodies - which leave that body
/// standing. Copies of features are laid on the body and consume it whatever the record says.
fn copied_consumes(source: BodyRef, stand: CopiesStand, features: &[Id<Node>]) -> Vec<BodyRef> {
    if stand == CopiesStand::Apart && features.is_empty() { Vec::new() } else { vec![source] }
}

/// How the image of a mirror stands, as its record keeps it.
fn mirror_stand(keeps: qymcad_doc::MirrorKeeps) -> CopiesStand {
    match keeps {
        qymcad_doc::MirrorKeeps::Apart => CopiesStand::Apart,
        qymcad_doc::MirrorKeeps::Image | qymcad_doc::MirrorKeeps::Both => CopiesStand::Joined,
    }
}

/// How the copies of a pattern stand, as its record keeps them.
fn array_stand(keeps: qymcad_doc::ArrayKeeps) -> CopiesStand {
    match keeps {
        qymcad_doc::ArrayKeeps::Apart => CopiesStand::Apart,
        qymcad_doc::ArrayKeeps::United => CopiesStand::Joined,
    }
}

/// What `kind` does with bodies: THE consumed rule. A modifier consumes the body it changes; a boolean of two bodies,
/// a replacement and a stitch consume every input; a copy of faces, an offset surface, a patch and a thickened plate
/// left alone read their source and leave it; a thickening welded into a body consumes that body.
fn kind_bodies(view: DocView<'_>, kind: &FeatureKind, part: Id<ComponentRec>) -> KindBodies {
    let none = KindBodies {
        target: None,
        consumes: Vec::new(),
        makes: Makes::Nothing,
        other: None,
        on_part_body: OnPartBody::No,
    };
    let body = |target: Option<Target>, consumes: Vec<BodyRef>| KindBodies {
        target,
        consumes,
        makes: Makes::Body,
        other: None,
        on_part_body: OnPartBody::No,
    };
    match kind {
        FeatureKind::Sketch(_) => none,
        FeatureKind::CompPattern(pattern) => {
            KindBodies { other: view.comp_pattern(*pattern).map(|p| p.source), ..none }
        }
        FeatureKind::Plane(plane) => KindBodies {
            on_part_body: if view.plane(*plane).is_some_and(|p| crate::datum::plane_on_face(&p.def)) {
                OnPartBody::Reads
            } else {
                OnPartBody::No
            },
            ..none
        },
        FeatureKind::Point(point) => KindBodies {
            on_part_body: if view.point(*point).is_some_and(|p| crate::datum::point_on_vertex(&p.def)) {
                OnPartBody::Reads
            } else {
                OnPartBody::No
            },
            ..none
        },
        FeatureKind::Axis(axis) => KindBodies {
            on_part_body: if view.axis(*axis).is_some_and(|a| crate::datum::axis_on_body(&a.def)) {
                OnPartBody::Reads
            } else {
                OnPartBody::No
            },
            ..none
        },
        FeatureKind::Prism(f) => body(combine_target(f.combine), Vec::new()),
        FeatureKind::Revolve(f) => body(combine_target(f.combine), Vec::new()),
        FeatureKind::Sweep(f) => body(combine_target(f.combine), Vec::new()),
        FeatureKind::Primitive(f) => body(combine_target(f.combine), Vec::new()),
        FeatureKind::Loft(f) => match f.result {
            LoftResult::Solid(combine) => body(combine_target(combine), Vec::new()),
            LoftResult::Surface => body(None, Vec::new()),
        },
        FeatureKind::Fillet(f) => body(None, vec![f.source]),
        FeatureKind::Chamfer(f) => body(None, vec![f.source]),
        FeatureKind::Shell(f) => body(None, vec![f.source]),
        FeatureKind::Draft(f) => body(None, vec![f.source]),
        FeatureKind::Hole(f) => body(None, vec![f.source]),
        FeatureKind::Thread(f) => body(None, vec![f.source]),
        FeatureKind::Auger(f) => body(None, vec![f.source]),
        FeatureKind::PushFace(f) => body(None, vec![f.source]),
        FeatureKind::RemoveFace(f) => body(None, vec![f.source]),
        FeatureKind::SplitFace(f) => body(None, vec![f.source]),
        FeatureKind::SplitBody(f) => body(None, vec![f.source]),
        FeatureKind::Mirror(f) => body(None, copied_consumes(f.source, mirror_stand(f.keeps), &f.features)),
        FeatureKind::LinearArray(f) => body(None, copied_consumes(f.source, array_stand(f.keeps), &f.features)),
        FeatureKind::CircularArray(f) => body(None, copied_consumes(f.source, array_stand(f.keeps), &f.features)),
        // a copy moved leaves the body it reads where it was: it takes it in no more than a copy of faces does
        FeatureKind::Move(f) => match f.keeps {
            MoveKeeps::Moved => body(None, vec![f.source]),
            MoveKeeps::Both => body(None, Vec::new()),
        },
        FeatureKind::Piece(f) => body(None, vec![f.source]),
        FeatureKind::MeshSolid(f) => body(None, vec![f.source]),
        FeatureKind::MeshRecognised(f) => body(None, vec![f.source]),
        FeatureKind::Thicken(f) => match f.join {
            ThickenJoin::Alone => body(None, Vec::new()),
            ThickenJoin::Into(join) => body(None, vec![join]),
        },
        FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_) => body(None, Vec::new()),
        FeatureKind::SurfaceReplace(SurfaceReplaceFeature { source, surface, .. }) => {
            body(None, vec![*source, *surface])
        }
        FeatureKind::Stitch(f) => body(None, f.sheets.clone()),
        FeatureKind::Trim(TrimFeature { sheet, .. }) => body(None, vec![*sheet]),
        FeatureKind::BodyBoolean(f) => body(None, boolean_consumes(view, f, part)),
        FeatureKind::MirrorPart(f) => KindBodies { other: Some(f.source), ..body(None, Vec::new()) },
        FeatureKind::Instance(f) => KindBodies { other: Some(f.source), ..body(None, Vec::new()) },
    }
}

/// Whether a kind of node makes a sheet: faces copied out or moved off, a patch, a loft as a surface, a sheet trimmed.
/// A sheet stands beside the part's solid and is never the body an operation of the part lands on, as the released
/// program held (`active_body` passed over `is_sheet_body`). Reported behaviour: a boss on the top of a block whose top
/// was copied out as a sheet joined the sheet and produced nothing.
fn makes_sheet(kind: &FeatureKind) -> bool {
    match kind {
        FeatureKind::FaceCopy(_) | FeatureKind::OffsetSurface(_) | FeatureKind::Patch(_) | FeatureKind::Trim(_) => true,
        FeatureKind::Loft(f) => f.result == LoftResult::Surface,
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => false,
    }
}

/// The source body a switched-off node passes through: its first consumed body.
pub(crate) fn pass_through(link: &Link) -> Option<BodyKey> {
    link.consumes.first().copied()
}

/// The bodies standing in a part, in the order they were made: one a later node consumes is taken out where it stands,
/// not looked for among all of them - a part of thousands of bodies has as many nodes that consume one.
#[derive(Default)]
struct LiveBodies {
    /// The bodies by the turn each was made in.
    by_turn: BTreeMap<usize, BodyKey>,
    /// The turn of each.
    turns: BTreeMap<BodyKey, usize>,
}

impl LiveBodies {
    /// `body` made after the others.
    fn push(&mut self, body: BodyKey) {
        let turn = self.by_turn.last_key_value().map_or(0, |(last, _)| last.saturating_add(1));
        self.by_turn.insert(turn, body);
        self.turns.insert(body, turn);
    }

    /// `body` no longer standing.
    fn take_out(&mut self, body: BodyKey) {
        qymcad_math::work::did(qymcad_math::work::WorkKind::BodySought, 1);
        if let Some(turn) = self.turns.remove(&body) {
            self.by_turn.remove(&turn);
        }
    }

    /// The bodies in the order they were made.
    fn in_order(&self) -> impl DoubleEndedIterator<Item = BodyKey> + '_ {
        self.by_turn.values().copied()
    }
}

impl Chain {
    /// The chain of the document `view` shows.
    pub(crate) fn of(view: DocView<'_>) -> Chain {
        Chain::walked(view, BarsAt::AsSet)
    }

    /// The chain of the document walked with the rollback bars read as `bars`.
    fn walked(view: DocView<'_>, bars: BarsAt) -> Chain {
        let timeline = view.timeline();
        let mut chain = Chain::default();
        let mut live: BTreeMap<Id<ComponentRec>, LiveBodies> = BTreeMap::new();
        // the nodes the bars put aside, in one walk ([`qymcad_doc::Timeline::put_aside_by`])
        let aside = timeline.put_aside_by(bars);
        for node in timeline.in_order() {
            // the bar puts aside what builds; a sketch or a datum past it is laid as before it
            let stand = if aside.contains(&node.id) {
                Stand::PastBar
            } else {
                match node.state {
                    NodeState::Active => Stand::Active,
                    NodeState::Suppressed => Stand::Suppressed,
                }
            };
            chain.stands.insert(node.id, stand);
            if stand == Stand::PastBar {
                chain.links.insert(node.id, Link::default());
                continue;
            }
            let link = chain.link(view, node, &mut live);
            chain.links.insert(node.id, link);
        }
        for (part, bodies) in live {
            if let Some(last) = bodies.in_order().rev().find(|body| !chain.sheets.contains(body)) {
                chain.part_bodies.insert(part, last);
            }
        }
        chain
    }

    /// The link of one node, updating the live bodies of the parts.
    fn link(&mut self, view: DocView<'_>, node: &Node, live: &mut BTreeMap<Id<ComponentRec>, LiveBodies>) -> Link {
        let bodies = kind_bodies(view, &node.kind, node.part);
        let part_body = live.get(&node.part).and_then(|l| l.in_order().rev().find(|body| !self.sheets.contains(body)));
        let target = match bodies.target {
            Some(Target::PartBody) => part_body,
            Some(Target::Piece(piece)) => Some(BodyKey::from(piece)),
            None if bodies.on_part_body == OnPartBody::Reads => part_body,
            None => None,
        };
        // every solid body of the part; a part of sheets alone repeats its last sheet, as it always did
        let other: Vec<BodyKey> = bodies
            .other
            .and_then(|part| live.get(&part))
            .map(|l| {
                let solids: Vec<BodyKey> = l.in_order().filter(|body| !self.sheets.contains(body)).collect();
                if solids.is_empty() { l.in_order().next_back().into_iter().collect() } else { solids }
            })
            .unwrap_or_default();
        let mut consumes: Vec<BodyKey> = bodies.consumes.into_iter().map(BodyKey::from).collect();
        if bodies.target.is_some()
            && let Some(target) = target
        {
            consumes.insert(0, target);
        }
        for body in &consumes {
            self.consumed.entry(*body).or_insert(node.id);
            // a body lives in the part of the node that made it and in no other
            let maker = view.node(body.node).map(|maker| maker.part);
            if let Some(bodies) = maker.and_then(|part| live.get_mut(&part)) {
                bodies.take_out(*body);
            }
        }
        if bodies.makes == Makes::Body {
            live.entry(node.part).or_default().push(BodyKey::own(node.id));
            if makes_sheet(&node.kind) {
                self.sheets.insert(BodyKey::own(node.id));
            }
        }
        Link { target, other, consumes, makes: bodies.makes }
    }

    /// Where a node stands; a node the chain does not know stands past the bar.
    pub(crate) fn stand(&self, node: Id<Node>) -> Stand {
        self.stands.get(&node).copied().unwrap_or(Stand::PastBar)
    }

    /// What the chain says about a node.
    pub(crate) fn link_of(&self, node: Id<Node>) -> Option<&Link> {
        self.links.get(&node)
    }

    /// THE BODIES A FEATURE A PATTERN REPEATS STANDS BETWEEN: the body it passed on from (its first consumed; none for
    /// a feature that read no body) and the body it made. What the graph holds for the pattern and the pattern reads.
    pub(crate) fn feature_bodies(&self, feature: Id<Node>) -> FeatureBodies {
        FeatureBodies { before: self.link_of(feature).and_then(pass_through), after: BodyKey::own(feature) }
    }

    /// Whether a pattern may repeat `feature`: it makes a body. That it stands above the pattern is the check of the
    /// order of the timeline (a node never stands before what it reads).
    pub(crate) fn repeatable(&self, feature: Id<Node>) -> bool {
        self.link_of(feature).is_some_and(|link| link.makes == Makes::Body)
    }
}

/// The bodies a feature a pattern repeats stands between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FeatureBodies {
    /// The body it passed on from; `None` for a feature that read no body.
    pub(crate) before: Option<BodyKey>,
    /// The body it made.
    pub(crate) after: BodyKey,
}

/// The features a node repeats: those of a linear or circular pattern of features or of a mirror of features, none for
/// every other node.
pub(crate) fn repeated(kind: &FeatureKind) -> &[Id<Node>] {
    if let FeatureKind::Mirror(mirror) = kind {
        return &mirror.features;
    }
    if let FeatureKind::LinearArray(array) = kind {
        return &array.features;
    }
    if let FeatureKind::CircularArray(array) = kind {
        return &array.features;
    }
    &[]
}

/// THE BODY A PART LEAVES at the rollback bar, by the document alone: the body of the part the nodes above the bar
/// leave unconsumed, the latest made, as every reader of the chain takes it. What a new node of the part works on and
/// what a reopened pick on the part's body stands on, read whether anything is built yet or not. `None` for a part
/// whose nodes make no body.
#[must_use]
pub fn part_body_of(view: DocView<'_>, part: Id<ComponentRec>) -> Option<BodyKey> {
    Chain::of(view).part_bodies.get(&part).copied()
}

/// THE BODY THE NODE `node` HANDS ON when it does not build, by the document alone: the body a switched-off node passes
/// through ([`pass_through`]) - the body its tool meets for a combine with the body of its part, else the first body it
/// consumes - read with the bar at the end, so a node past the bar answers too. What a reader of the node reads in its
/// place once the node is deleted alone. `None` for a node that consumes no body: a base, a sketch, a datum, a copy of
/// faces left beside its source.
#[must_use]
pub fn passed_on(view: DocView<'_>, node: Id<Node>) -> Option<BodyKey> {
    Chain::walked(view, BarsAt::AtEnd).link_of(node).and_then(pass_through)
}

/// THE BODY A PART LEAVES AFTER THE NODE `node`, by the document alone, as [`part_body_of`] reads it at the bar: what a
/// node put in after `node` works on, the rollback bar read as standing after `node`. `None` for a part whose nodes up
/// to `node` make no body; for a `node` the timeline does not hold, the body the part leaves at its end.
#[must_use]
pub fn part_body_after(view: DocView<'_>, part: Id<ComponentRec>, node: Id<Node>) -> Option<BodyKey> {
    Chain::walked(view, BarsAt::After(node)).part_bodies.get(&part).copied()
}
