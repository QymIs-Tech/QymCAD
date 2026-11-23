//! THE RULE A BLEND TAKES ITS EDGES BY: the edges picked (with every edge of a face picked), every edge of the body,
//! its outer (convex) edges or its inner (concave) edges. Every rule but the first is written as a description, so the
//! set follows the part: a boss added upstream brings its edges into "the outer edges", where a list of names stays as
//! it was. The edges where two sets of faces meet are the menu's to expand ([`qymcad_tool::Expansion`]), not a rule's.
//! The one job owned here: the mode, the slot of the edges, the query each choice writes and the way a recorded query
//! opens again. A rule over the body takes its body from the slot of the edges - an edge or a face of it clicked - so
//! the fields of the size stand at what was clicked, and Esc lets the clicks go as it does the edges picked.

use qymcad_doc::{BodyRef, Cardinality, Lean, TopoQuery, TopoRef};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    ChoiceKey, ChoicesLook, Condition, ModeIs, ModeKey, Need, OptionWords, Shown, SlotKey, SlotSpec, SwitchKey,
    ToolRead, ToolState, Wanted, usual,
};

use super::edges::edges_said;
use super::kit::{self, EdgesOrFaces, MANY, SlotDraft};
use super::taken::chain_taken;
use crate::common::{PartFault, body_of, builtin, put_body};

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
}

/// Which edges a rule takes: the ones picked, or the edges of the whole body, of one lean or of either.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Taken {
    Picked,
    Body { lean: Option<Lean> },
}

impl Taken {
    /// The query of the edges of the whole body this takes; none for the edges picked.
    fn query(self) -> Option<TopoQuery> {
        let every = TopoQuery::Adjacent { faces: Box::new(TopoQuery::Whole) };
        match self {
            Taken::Picked => None,
            Taken::Body { lean: None } => Some(every),
            Taken::Body { lean: Some(lean) } => Some(TopoQuery::Leaning { edges: Box::new(every), lean }),
        }
    }

    /// What wrote `query`: the edges of the whole body for the queries [`Taken::query`] writes, the edges picked for
    /// every other.
    fn of(query: &TopoQuery) -> Taken {
        let every = |q: &TopoQuery| matches!(q, TopoQuery::Adjacent { faces } if **faces == TopoQuery::Whole);
        match query {
            TopoQuery::Adjacent { faces } if **faces == TopoQuery::Whole => Taken::Body { lean: None },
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

impl Rule {
    /// The keys of the rule.
    pub(super) fn new() -> Result<Rule, PartFault> {
        Ok(Rule {
            group: ModeKey::new("edges-by")?,
            picked: ChoiceKey::new("edges-picked")?,
            every: ChoiceKey::new("edges-every")?,
            outer: ChoiceKey::new("edges-outer")?,
            inner: ChoiceKey::new("edges-inner")?,
        })
    }

    /// THE MODE "EDGES": picked on the first take, the rule last used after; a list, as the bar holds no row of four
    /// more.
    pub(super) fn mode(&self) -> qymcad_tool::ModeGroup {
        let mut group = kit::captioned(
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
        );
        group.look = ChoicesLook::List;
        group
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
        let Some(query) = self.taken(state.choice(&self.group)).query() else {
            return chain_taken(state, edges, tangent, read);
        };
        let Some(source) = state.values(edges).iter().find_map(body_of) else { return Vec::new() };
        let set = TopoRef { query, expect: Cardinality::AtLeastOne };
        read.facts
            .names_now(source, &set)
            .unwrap_or_default()
            .into_iter()
            .map(|name| qymcad_select::Picked {
                item: qymcad_doc::ItemRef::Body(source),
                sub: Some(qymcad_select::SubRef::edge(source, name)),
            })
            .collect()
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
        let Some(query) = self.taken(inputs.choice(&self.group)).query() else {
            return kit::edges_or_faces(inputs, edges, read);
        };
        let source = kit::body_in(inputs, edges)?;
        Ok(EdgesOrFaces { source, query })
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
        } else {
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
