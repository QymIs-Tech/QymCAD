//! A ROW OF THE TREE CARRIED AND DROPPED, on the one carry of a row ([`qymcad_ui::RowCarry`]).
//!
//! Only a component and a node of the timeline are carried. Let go, the rows that move are the selection where the
//! taken row is picked, else the row alone, and the drop becomes the one request the operations name for it
//! ([`qymcad_ops::drop_request`]): one step of the history, or nothing when it changes nothing. Esc gives the carry
//! up, and the person is told.

use qymcad_doc::{AnyId, DocView, ItemRef, Name};
use qymcad_notice::Notice;
use qymcad_ops::TreeDrop;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_select::Selection;
use qymcad_ui::{CarryNews, Drops, LaidRow, Landed, RowCarry};

use crate::ask::Ask;

/// THE CARRY of the tree, and the drop let go, kept until the panel asks for it.
#[derive(Default)]
pub(super) struct Carry {
    carry: RowCarry<AnyId>,
    dropped: Option<Let>,
}

/// The rows let go on a row.
struct Let {
    moving: Vec<AnyId>,
    landed: Landed<AnyId>,
}

impl Carry {
    /// A row whose drag began is taken, its words `name` following the pointer; only a component, a node of the
    /// timeline and a sketch are carried.
    pub(super) fn started(&mut self, response: &egui::Response, id: AnyId, name: &str) {
        if matches!(id, AnyId::Component(_) | AnyId::Node(_) | AnyId::Sketch(_)) {
            self.carry.take(response, id, name);
        }
    }

    /// THE CARRY FOLLOWED over the rows `laid` this frame: let go, the drop is kept for [`Carry::dropped`]; given up,
    /// the person is told.
    pub(super) fn follow(
        &mut self,
        ui: &mut egui::Ui,
        laid: &[LaidRow<AnyId>],
        selection: &Selection,
        asks: &mut Vec<Ask>,
    ) {
        match self.carry.follow(ui, laid, Drops::BetweenAndInto) {
            CarryNews::Nothing | CarryNews::LetGoOutside(_) => {}
            CarryNews::GivenUp => {
                asks.push(Ask::Say(Notice { tone: Tone::Info, phrase: Phrase::new(key!("row-carry-given-up")) }));
            }
            CarryNews::Landed(landed) => {
                let picked = selection.contains(&qymcad_select::Picked::whole(ItemRef::Record(landed.taken)));
                let moving = if picked {
                    selection
                        .items()
                        .iter()
                        .filter_map(|item| if let ItemRef::Record(id) = item.item { Some(id) } else { None })
                        .collect()
                } else {
                    vec![landed.taken]
                };
                self.dropped = Some(Let { moving, landed });
            }
        }
    }

    /// The request of the drop made this frame, once. A subassembly it makes is named as the released window named
    /// every such subassembly ("Subassembly").
    pub(super) fn dropped(&mut self, doc: DocView<'_>, words: &qymcad_words::Words) -> Option<Ask> {
        let Let { moving, landed } = self.dropped.take()?;
        let group_name = Name::Given(words.say_key(key!("tree-group-name")));
        let drop = TreeDrop { moving, target: landed.aim.target, zone: landed.aim.zone, group_name };
        qymcad_ops::drop_request(doc, &drop).map(Ask::Operation)
    }
}
