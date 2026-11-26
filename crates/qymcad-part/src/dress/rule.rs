//! THE RULE A BLEND TAKES ITS EDGES BY: the edges picked (with every edge of a face picked), every edge of the body,
//! its outer (convex) edges or its inner (concave) edges. Every rule but the first is written as a description, so the
//! set follows the part: a boss added upstream brings its edges into "the outer edges", where a list of names stays as
//! it was. The edges where two sets of faces meet are the menu's to expand ([`qymcad_tool::Expansion`]), not a rule's.
//! The one job owned here: the mode, the slot of the edges, the query each choice writes and the way a recorded query
//! opens again. A rule over the body takes its body from the slot of the edges - an edge or a face of it clicked - so
//! the fields of the size stand at what was clicked, and Esc lets the clicks go as it does the edges picked.

use qymcad_doc::{BodyRef, Lean, TopoQuery};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    ChoiceKey, Condition, ModeIs, ModeKey, Need, OptionWords, Shown, SlotKey, SlotSpec, SwitchKey, ToolRead, ToolState,
    Wanted, usual,
};

use super::edges::edges_said;
use super::kit::{self, EdgesOrFaces, MANY, SlotDraft};
use super::taken::{chain_taken, named_now};
use crate::common::{PartFault, body_of, body_value, builtin, put_body};

/// THE SLOT OF THE EDGES, `key`: sharp edges and faces, many - the edges picked (every edge of a face picked), or,
/// under a rule over the body, what names the body.
pub(super) fn edges_slot(key: &SlotKey) -> SlotSpec {
    kit::slot(SlotDraft {
        key: key.clone(),
        ask: key!("hint-body-edges"),
        readout: key!("cmd-taken-edges"),
        kinds: vec![WantKind::SharpEdge, WantKind::Face],
        takes: MANY,
        need: Need::Required,
        shown: Shown::Always,
    })
}

/// The mode of the rule and its choices.
pub(super) struct Rule {
    group: ModeKey,
    picked: ChoiceKey,
    every: ChoiceKey,
    outer: ChoiceKey,
    inner: ChoiceKey,
    /// "On the faces picked": the rule takes the edges of the faces picked, not of the whole body.
    on_faces: SwitchKey,
    /// "On the features of the faces picked": the rule takes the edges of every face the features that made the faces
    /// picked made, and follows those features as they grow.
    on_features: SwitchKey,
}

/// What a rule over the body keeps to, by its two switches.
#[derive(Clone, Copy)]
struct Kept {
    faces: qymcad_tool::Lit,
    features: qymcad_tool::Lit,
}

impl Kept {
    /// Whether the rule keeps to something less than the whole body.
    fn narrowed(self) -> bool {
        self.faces == qymcad_tool::Lit::On || self.features == qymcad_tool::Lit::On
    }
}

/// Which edges a rule takes: the ones picked, or the edges of the whole body, of one lean or of either.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Taken {
    Picked,
    Body { lean: Option<Lean> },
}

/// The query of the edges of `scope` - the whole body, or the faces picked - a rule over the body of `lean` takes:
/// every edge, or the edges of the one lean.
fn rule_query(lean: Option<Lean>, scope: TopoQuery) -> TopoQuery {
    let every = TopoQuery::Adjacent { faces: Box::new(scope) };
    match lean {
        None => every,
        Some(lean) => TopoQuery::Leaning { edges: Box::new(every), lean },
    }
}

impl Taken {
    /// What wrote `query`: the edges of the whole body for the queries [`rule_query`] writes, the edges picked for
    /// every other. Every edge of the faces picked is the query the edges picked write for faces clicked, and takes
    /// the same edges: it opens as the edges picked, the faces in the slot.
    fn of(query: &TopoQuery) -> Taken {
        let every = |q: &TopoQuery| matches!(q, TopoQuery::Adjacent { faces } if scoped(faces));
        match query {
            TopoQuery::Adjacent { faces } if matches!(**faces, TopoQuery::Whole) || of_features(faces) => {
                Taken::Body { lean: None }
            }
            TopoQuery::Leaning { edges, lean } if every(edges) => Taken::Body { lean: Some(*lean) },
            TopoQuery::Pick(_)
            | TopoQuery::Picks(_)
            | TopoQuery::OfNode { .. }
            | TopoQuery::FromSource { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Leaning { .. }
            | TopoQuery::Adjacent { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::Union { .. }
            | TopoQuery::Minus { .. }
            | TopoQuery::Filter { .. } => Taken::Picked,
        }
    }
}

/// The faces the rule keeps to: with "On the features of the faces picked" ticked every face of each feature that made
/// a face picked in `held` on `source`; with "On the faces picked" ticked the faces picked - none while no face is
/// picked, as the switches promise the edges of faces - else the whole body.
fn scope_of(kept: Kept, held: &[qymcad_tool::SlotValue], source: BodyRef, read: &ToolRead<'_>) -> Option<TopoQuery> {
    let faces = || kit::picks_of(held, qymcad_doc::TopoKind::Face, source, read);
    if kept.features == qymcad_tool::Lit::On {
        let mut nodes: Vec<qymcad_doc::Id<qymcad_doc::Node>> =
            faces().iter().flat_map(|face| qymcad_doc::nodes_of_name(read.facts.names(), face.name)).collect();
        nodes.sort_unstable();
        nodes.dedup();
        let of = |node| TopoQuery::OfNode { node, roles: qymcad_doc::RoleFilter::Every };
        return balanced(nodes.into_iter().map(of).collect());
    }
    match kept.faces {
        qymcad_tool::Lit::On => {
            let faces = faces();
            (!faces.is_empty()).then_some(TopoQuery::Picks(faces))
        }
        qymcad_tool::Lit::Off => Some(TopoQuery::Whole),
    }
}

/// The union of `parts` as a balanced tree, its depth the logarithm of their count: a ladder of unions one deeper a
/// part reached the depth limit of the reader at 52 parts, and the document saved and would not open again; none of
/// no part.
fn balanced(mut parts: Vec<TopoQuery>) -> Option<TopoQuery> {
    while parts.len() > 1 {
        let mut paired = Vec::with_capacity(parts.len().div_ceil(2));
        let mut rest = parts.into_iter();
        while let Some(first) = rest.next() {
            paired.push(match rest.next() {
                Some(second) => TopoQuery::Union { first: Box::new(first), second: Box::new(second) },
                None => first,
            });
        }
        parts = paired;
    }
    parts.pop()
}

/// The nodes whose every face a scope of features `faces` names, in the order written.
pub(super) fn feature_nodes(faces: &TopoQuery) -> Vec<qymcad_doc::Id<qymcad_doc::Node>> {
    if let TopoQuery::OfNode { node, roles: qymcad_doc::RoleFilter::Every } = faces {
        return vec![*node];
    }
    if let TopoQuery::Union { first, second } = faces {
        return [feature_nodes(first), feature_nodes(second)].concat();
    }
    Vec::new()
}

/// The scope of features a rule over `query` keeps to, where it keeps to features.
pub(super) fn features_scope(query: &TopoQuery) -> Option<&TopoQuery> {
    let edges = if let TopoQuery::Leaning { edges, .. } = query { &**edges } else { query };
    let TopoQuery::Adjacent { faces } = edges else { return None };
    of_features(faces).then_some(&**faces)
}

/// Whether `faces` is a scope a rule writes: the whole body, faces picked, or the faces of features.
fn scoped(faces: &TopoQuery) -> bool {
    matches!(faces, TopoQuery::Whole | TopoQuery::Picks(_)) || of_features(faces)
}

/// Whether `faces` is the faces of features a rule writes: one node's every face, or the union of such.
fn of_features(faces: &TopoQuery) -> bool {
    match faces {
        TopoQuery::OfNode { node: _, roles: qymcad_doc::RoleFilter::Every } => true,
        TopoQuery::Union { first, second } => of_features(first) && of_features(second),
        TopoQuery::OfNode { node: _, roles: qymcad_doc::RoleFilter::Only(_) }
        | TopoQuery::Pick(_)
        | TopoQuery::Picks(_)
        | TopoQuery::FromSource { .. }
        | TopoQuery::Oriented { .. }
        | TopoQuery::Extreme { .. }
        | TopoQuery::Largest
        | TopoQuery::Whole
        | TopoQuery::Leaning { .. }
        | TopoQuery::Adjacent { .. }
        | TopoQuery::TangentChain { .. }
        | TopoQuery::Between { .. }
        | TopoQuery::Minus { .. }
        | TopoQuery::Filter { .. } => false,
    }
}

/// Whether a rule over `query` keeps to the faces of features.
fn features_of(query: &TopoQuery) -> bool {
    features_scope(query).is_some()
}

/// The faces a rule over `query` keeps to, where it keeps to faces picked; none over the whole body. Only a rule of
/// one lean keeps to faces in its record: every edge of the faces picked opens as the edges picked ([`Taken::of`]).
fn scope_faces(query: &TopoQuery) -> Option<&TopoQuery> {
    let TopoQuery::Leaning { edges, .. } = query else { return None };
    let TopoQuery::Adjacent { faces } = &**edges else { return None };
    matches!(**faces, TopoQuery::Picks(_)).then_some(&**faces)
}

/// Which faces a rule over every edge keeps to: those clicked, or every face of the features that made them.
#[derive(Clone, Copy, Debug)]
pub(super) enum RuleScope {
    Faces,
    Features,
}

impl Rule {
    /// THE SEQUENCE OF A CONTRACT under the rule "every edge" kept to `scope`: the mode and the switch set after the
    /// take, `clicks` made, and what follows.
    pub(super) fn every_on(
        &self,
        scope: RuleScope,
        clicks: Vec<qymcad_tool::Aim>,
        outcome: qymcad_tool::SequenceOutcome,
    ) -> qymcad_tool::SequenceCase {
        let key = match scope {
            RuleScope::Faces => self.on_faces.clone(),
            RuleScope::Features => self.on_features.clone(),
        };
        qymcad_tool::SequenceCase {
            fixture: None,
            mode: Some(ModeIs { group: self.group.clone(), choice: self.every.clone() }),
            switch: Some(qymcad_tool::SwitchIs { key, is: qymcad_tool::Lit::On }),
            clicks,
            outcome,
        }
    }

    /// The keys of the rule.
    pub(super) fn new() -> Result<Rule, PartFault> {
        Ok(Rule {
            group: ModeKey::new("edges-by")?,
            picked: ChoiceKey::new("edges-picked")?,
            every: ChoiceKey::new("edges-every")?,
            outer: ChoiceKey::new("edges-outer")?,
            inner: ChoiceKey::new("edges-inner")?,
            on_faces: SwitchKey::new("rule-on-faces")?,
            on_features: SwitchKey::new("rule-on-features")?,
        })
    }

    /// THE SWITCHES "ON THE FACES PICKED" AND "ON THE FEATURES OF THE FACES PICKED", off on a fresh take - the rule
    /// over the whole body clicked - and offered only under a rule, one at a time: on, the rule takes the edges of the
    /// faces clicked, or of every face of the features that made them, of their lean.
    pub(super) fn switches(&self) -> Vec<qymcad_tool::SwitchSpec> {
        // one of the two at a time: the other hides while one is ticked
        let switch = |key: &SwitchKey, other: &SwitchKey, word, hint| {
            let mut spec = kit::switch(key, word);
            spec.hint = Some(builtin(hint));
            spec.default = qymcad_tool::Lit::Off;
            spec.shown =
                Shown::When(Condition::All(vec![self.over_body(), Condition::Not(Box::new(kit::when_on(other)))]));
            spec
        };
        vec![
            switch(&self.on_faces, &self.on_features, key!("cmd-rule-on-faces"), key!("cmd-rule-on-faces-hint")),
            switch(&self.on_features, &self.on_faces, key!("cmd-rule-on-features"), key!("cmd-rule-on-features-hint")),
        ]
    }

    /// What the rule keeps to, the state of each of its two switches read by `lit`.
    fn kept(&self, lit: impl Fn(&SwitchKey) -> qymcad_tool::Lit) -> Kept {
        Kept { faces: lit(&self.on_faces), features: lit(&self.on_features) }
    }

    /// THE MODE "EDGES": picked on the first take, the rule last used after.
    pub(super) fn mode(&self) -> qymcad_tool::ModeGroup {
        crate::common::captioned(
            key!("cmd-edges-by"),
            kit::modes(
                &self.group,
                &self.picked,
                vec![
                    kit::choice(&self.picked, builtin(key!("cmd-edges-picked"))),
                    kit::choice(&self.every, builtin(key!("expand-every-edge"))),
                    kit::choice(&self.outer, builtin(key!("expand-convex-edges"))),
                    kit::choice(&self.inner, builtin(key!("expand-concave-edges"))),
                ],
            ),
        )
    }

    fn mode_is(&self, choice: &ChoiceKey) -> ModeIs {
        ModeIs { group: self.group.clone(), choice: choice.clone() }
    }

    /// The rule "every edge of the body", for a case of a contract.
    pub(super) fn choice_every(&self) -> ModeIs {
        self.mode_is(&self.every)
    }

    /// The rule "the outer edges", for a case of a contract.
    pub(super) fn choice_outer(&self) -> ModeIs {
        self.mode_is(&self.outer)
    }

    /// The rule "the inner edges", for a case of a contract.
    pub(super) fn choice_inner(&self) -> ModeIs {
        self.mode_is(&self.inner)
    }

    /// When a rule over the whole body is in force.
    fn over_body(&self) -> Condition {
        let is = |choice: &ChoiceKey| Condition::Mode(self.mode_is(choice));
        Condition::Any(vec![is(&self.every), is(&self.outer), is(&self.inner)])
    }

    /// When the edges are the ones picked - no rule over the body in force, a state that holds no rule too: the laws of
    /// single edges (a radius each, points along) hold only then.
    pub(super) fn by_picks(&self) -> Condition {
        Condition::Not(Box::new(self.over_body()))
    }

    /// `condition` while the edges are the ones picked: a law of single edges shown only then.
    pub(super) fn on_picks(&self, condition: Condition) -> Condition {
        Condition::All(vec![condition, self.by_picks()])
    }

    /// THE REACH OF A BLEND BY THIS RULE: a rule kept to the faces picked takes their edges and stops at their border,
    /// its ends cut there - no tangent edge of a face not picked runs it on (the edges a rule over faces names are its
    /// scope); else as the switch `tangent` says.
    pub(super) fn reach(&self, inputs: usual::Inputs<'_>, tangent: &SwitchKey) -> qymcad_doc::EdgeReach {
        let kept =
            self.taken(inputs.choice(&self.group)) != Taken::Picked && self.kept(|key| inputs.lit(key)).narrowed();
        if kept { qymcad_doc::EdgeReach::PickedOnly } else { super::edges::reach_of(inputs.lit(tangent)) }
    }

    /// THE SWITCH `tangent` OF THE BAR among `switches` hidden while the rule is kept to the faces picked, as it says
    /// nothing then ([`Rule::reach`]).
    pub(super) fn hide_tangent(&self, switches: &mut [qymcad_tool::SwitchSpec], tangent: &SwitchKey) {
        let narrowed = Condition::Any(vec![kit::when_on(&self.on_faces), kit::when_on(&self.on_features)]);
        let kept = Condition::All(vec![self.over_body(), narrowed]);
        for switch in switches.iter_mut().filter(|switch| switch.key == *tangent) {
            switch.shown = Shown::When(Condition::Not(Box::new(kept.clone())));
        }
    }

    /// Which edges the rule chosen in `state` takes.
    fn taken(&self, choice: Option<&ChoiceKey>) -> Taken {
        match choice {
            Some(c) if *c == self.every => Taken::Body { lean: None },
            Some(c) if *c == self.outer => Taken::Body { lean: Some(Lean::Convex) },
            Some(c) if *c == self.inner => Taken::Body { lean: Some(Lean::Concave) },
            _ => Taken::Picked,
        }
    }

    /// Whether the edges of `inputs` are the ones picked, as [`Rule::by_picks`] says.
    pub(super) fn picks_now(&self, inputs: usual::Inputs<'_>) -> bool {
        self.taken(inputs.choice(&self.group)) == Taken::Picked
    }

    /// THE STATE A RULE TURNED TO THE EDGES PICKED MOVES TO: the bodies a rule over the body held in `edges` - the body
    /// it was reopened on - let go, the edges and faces picked kept, so the slot waits for an edge to be clicked
    /// rather than reading a body as an edge. `None` for any other choice, or with no body held.
    pub(super) fn chose(&self, state: &ToolState, mode: &ModeIs, edges: &SlotKey) -> Option<ToolState> {
        if mode.group != self.group || mode.choice != self.picked {
            return None;
        }
        let held = state.values(edges);
        let kept: Vec<qymcad_tool::SlotValue> =
            held.iter().copied().filter(|value| crate::common::element_of(value).is_some()).collect();
        if kept.len() == held.len() {
            return None;
        }
        let mut next = state.clone();
        next.slots.insert(edges.clone(), qymcad_tool::SlotFill::of(kept));
        Some(next)
    }

    /// Whether the edges of `state` are the ones picked, as [`Rule::by_picks`] says.
    pub(super) fn picks_in(&self, state: &ToolState) -> bool {
        self.taken(state.choice(&self.group)) == Taken::Picked
    }

    /// THE EDGES LIT BEFORE ENTER beyond the clicks: under a rule over the body, every edge of the set it names, as the
    /// body stands now; of the edges picked, the tangent chain the kernel lays ([`chain_taken`]).
    pub(super) fn lit(
        &self,
        state: &ToolState,
        edges: &SlotKey,
        tangent: &SwitchKey,
        read: &ToolRead<'_>,
    ) -> Vec<qymcad_select::Picked> {
        let Taken::Body { lean } = self.taken(state.choice(&self.group)) else {
            return chain_taken(state, edges, tangent, read);
        };
        let Some(source) = state.values(edges).iter().find_map(body_of) else { return Vec::new() };
        let Some(scope) = scope_of(self.kept(|key| state.lit(key)), state.values(edges), source, read) else {
            return Vec::new();
        };
        named_now(source, rule_query(lean, scope), read)
    }

    /// THE EDGES THE RULE IN FORCE NAMES: the picks of `edges` as [`kit::edges_or_faces`] reads them, or every edge of
    /// the body they lie on whatever way it goes, or only its convex or its concave ones.
    ///
    /// # Errors
    ///
    /// [`Wanted::Slot`] for the slot of the edges left empty.
    pub(super) fn edges(
        &self,
        inputs: usual::Inputs<'_>,
        edges: &SlotKey,
        read: &ToolRead<'_>,
    ) -> Result<EdgesOrFaces, Wanted> {
        let Taken::Body { lean } = self.taken(inputs.choice(&self.group)) else {
            return kit::edges_or_faces(inputs, edges, read);
        };
        let source = kit::body_in(inputs, edges)?;
        let scope = scope_of(self.kept(|key| inputs.lit(key)), inputs.items(edges), source, read)
            .ok_or_else(|| Wanted::Slot(edges.clone()))?;
        Ok(EdgesOrFaces { source, query: rule_query(lean, scope) })
    }

    /// The edges a recorded `query` names put back: the rule it was written by in force and its body in the slot of
    /// the edges, or the picks as [`kit::put_edges_or_faces`] puts them.
    pub(super) fn read_back(&self, state: &mut ToolState, edges: &SlotKey, body: BodyRef, query: &TopoQuery) {
        let choice = match Taken::of(query) {
            Taken::Picked => &self.picked,
            Taken::Body { lean: None } => &self.every,
            Taken::Body { lean: Some(Lean::Convex) } => &self.outer,
            Taken::Body { lean: Some(Lean::Concave) } => &self.inner,
        };
        kit::set_mode(state, &self.group, choice);
        if *choice == self.picked {
            kit::put_edges_or_faces(state, edges, body, query);
        } else if features_of(query) {
            // the body stands in the slot with the query it recorded until the reopen, which reads the body as built,
            // puts one face of each feature in its place (`kit::described_named`): the rule keeps to them as on a click
            kit::set_switch(state, &self.on_faces, qymcad_tool::Lit::Off);
            kit::set_switch(state, &self.on_features, qymcad_tool::Lit::On);
            let _was = state
                .slots
                .insert(edges.clone(), qymcad_tool::SlotFill::described(vec![body_value(body)], query.clone()));
        } else if let Some(faces) = scope_faces(query) {
            kit::set_switch(state, &self.on_faces, qymcad_tool::Lit::On);
            crate::common::put_query(state, edges, body, faces, qymcad_doc::TopoKind::Face);
        } else {
            kit::set_switch(state, &self.on_faces, qymcad_tool::Lit::Off);
            put_body(state, edges, body);
        }
    }

    /// THE WORDS OF THE EDGES TAKEN: of a rule over the body, the set it names, which follows the part; of the edges
    /// picked in `edges`, as [`edges_said`] reads them.
    pub(super) fn said(&self, state: &ToolState, edges: &SlotKey) -> Option<OptionWords> {
        let what = match self.taken(state.choice(&self.group)) {
            Taken::Picked => return edges_said(state, edges),
            Taken::Body { lean: None } => key!("expand-every-edge"),
            Taken::Body { lean: Some(Lean::Convex) } => key!("expand-convex-edges"),
            Taken::Body { lean: Some(Lean::Concave) } => key!("expand-concave-edges"),
        };
        let what = Arg::Phrase(Box::new(Phrase::new(what)));
        usual::slot_said(state, edges, Phrase::new(key!("expand-described")).with("what", what))
    }
}
