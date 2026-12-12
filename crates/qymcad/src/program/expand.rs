//! THE EXPANSION OF A PICK, wired: an item of the menu of the view ([`qymcad_tool::expansions`]) built into its
//! description by the tool crate's door ([`qymcad_tool::Expansion::query`]), found on the body as it was last built by
//! the rebuild's one resolver ([`qymcad_rebuild::Derived::resolve`]), and the elements found given to the slot of the
//! tool in hand ([`ToolEvent::Described`]), so they light at once and the bar counts them. The seam between two faces
//! waits for its second face: the next click on a face of the same body is its second side, not a pick of the tool.

use qymcad_doc::{Cardinality, Picked as TopoPick, TopoKind, TopoRef};
use qymcad_notice::{Notice, Source};
use qymcad_ops::DerivedFacts;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_rebuild::BodyKey;
use qymcad_select::{Picked, SubRef};
use qymcad_tool::{DescribedFill, ExpandOn, Expansion, SlotKey, ToolEvent, ToolId};

use super::Program;
use crate::ask::ExpandAsk;

/// The expansion in work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Expanding {
    /// The item last given to a tool: the menu marks it while that tool is in hand.
    Given {
        /// The tool.
        tool: ToolId,
        /// The item.
        item: Expansion,
    },
    /// A seam waiting for its second face.
    Second {
        /// The first face.
        first: SubRef,
        /// The slot it fills.
        into: SlotKey,
    },
}

impl Program {
    /// AN ITEM OF THE MENU CHOSEN: the seam waits for its second face; any other item is found and given to the tool.
    pub(crate) fn expand(&mut self, ask: ExpandAsk) {
        if ask.item.needs_second() {
            self.hand.expanding = Some(Expanding::Second { first: ask.on, into: ask.into });
            let phrase = Phrase::new(key!("expand-between-pick-second"));
            self.say(Notice { tone: Tone::Info, phrase }, Source::Tool);
            return;
        }
        self.give(ask.item, &ask.on, None, ask.into);
    }

    /// THE SECOND FACE OF A SEAM: a click on a face of the body of the first while a seam waits is taken as its second
    /// side and not given to the tool, and Esc gives the seam up; whether the event was taken so.
    pub(crate) fn second_face_taken(&mut self, event: &ToolEvent) -> bool {
        let Some(Expanding::Second { first, into }) = self.hand.expanding.clone() else { return false };
        if *event == ToolEvent::Esc {
            self.hand.expanding = None;
            return true;
        }
        let ToolEvent::Pick(pick) = event else { return false };
        let Some(second) = pick.on.picked().and_then(|picked| picked.sub) else { return false };
        if second.kind() != TopoKind::Face || second.body() != first.body() || second == first {
            return false;
        }
        self.hand.expanding = None;
        self.give(Expansion::Between, &first, Some(&second), into);
        true
    }

    /// The description of `item` found on the body and given to the slot `into` of the tool in hand.
    fn give(&mut self, item: Expansion, on: &SubRef, second: Option<&SubRef>, into: SlotKey) {
        // a description is found on a body of the CAD: what a workbench lays offers none
        let Some(body) = on.body() else { return };
        let read = self.world.session.read();
        let facts = read.facts();
        let seen = |sub: &SubRef| TopoPick { name: sub.name(), seen: facts.seen_place(body, sub.name()) };
        // the node that made the face picked, by the one door of the nodes of a name
        let node = facts
            .names()
            .face_name(on.name())
            .and_then(|_| qymcad_doc::nodes_of_name(facts.names(), on.name()).into_iter().next())
            .filter(|node| read.doc().node(*node).is_some());
        let built = ExpandOn { picked: seen(on), second: second.map(seen), node };
        let Some(query) = item.query(&built) else { return };
        let reference = TopoRef { query: query.clone(), expect: Cardinality::AtLeastOne };
        let found = match read.derived().resolve(&reference, BodyKey::from(body)) {
            Ok(found) => found,
            Err(refusal) => {
                self.say(Notice::of(&refusal), Source::Tool);
                return;
            }
        };
        let kind = item.gives().kind;
        let items: Vec<Picked> = found
            .into_iter()
            .map(|name| match kind {
                TopoKind::Edge => SubRef::edge(body, name),
                TopoKind::Face | TopoKind::Vertex => SubRef::face(body, name),
            })
            .map(Picked::element)
            .collect();
        let taken = Arg::count(items.len());
        self.tool_event(ToolEvent::Described(DescribedFill { slot: into, items, query: Some(query) }));
        if let Some(tool) = self.hand.tools.held_tool().cloned() {
            self.hand.expanding = Some(Expanding::Given { tool, item });
        }
        let phrase = Phrase::new(key!("expand-taken"))
            .with("what", Arg::Phrase(Box::new(Phrase::new(item.words()))))
            .with("n", taken);
        self.say(Notice { tone: Tone::Info, phrase }, Source::Tool);
    }

    /// The item the menu marks: the one last given to the tool in hand.
    pub(crate) fn expanded(&self) -> Option<Expansion> {
        match &self.hand.expanding {
            Some(Expanding::Given { tool, item }) if self.hand.tools.held_tool() == Some(tool) => Some(*item),
            Some(Expanding::Given { .. } | Expanding::Second { .. }) | None => None,
        }
    }
}
