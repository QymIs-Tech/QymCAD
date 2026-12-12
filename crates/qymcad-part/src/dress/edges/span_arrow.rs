//! THE ARROWS OF THE SPAN OF AN EDGE: at the start of the span an arrow pointing back along the edge, at its end one
//! pointing on, each dragged along the edge it moves its share - a millimetre one over the edge's length of it - the
//! span of every edge at the first edge picked, each edge's own span at that edge while "Span per edge" is ticked. The
//! one job owned here: these arrows' specs and where they stand.

use qymcad_math::Relative;
use qymcad_tool::{
    Drives, FieldKey, HandleItem, HandleKey, HandleKind, HandlePlace, HandleRate, HandleSpec, Lit, SlotKey, ToolRead,
    ToolState,
};

use super::count_end::Counting;
use super::span::Span;
use crate::common::{PartFault, bare, element_of};

/// The arrows of the span: the start and the end of the span of every edge, and of each edge's own.
pub(super) struct SpanArrows {
    start: HandleKey,
    end: HandleKey,
    own_start: HandleKey,
    own_end: HandleKey,
}

/// One end of a span as an arrow: the handle, the field it drives, which value of it, and which way it points.
struct EndArrow<'a> {
    handle: &'a HandleKey,
    field: &'a FieldKey,
    item: HandleItem,
    way: Way,
}

/// Which way an arrow of a span points along its edge: back from the start, on from the end.
#[derive(Clone, Copy)]
enum Way {
    Back,
    On,
}

impl SpanArrows {
    /// The arrows of the span.
    pub(super) fn new() -> Result<SpanArrows, PartFault> {
        Ok(SpanArrows {
            start: HandleKey::new("span-start-arrow")?,
            end: HandleKey::new("span-end-arrow")?,
            own_start: HandleKey::new("edge-span-start-arrow")?,
            own_end: HandleKey::new("edge-span-end-arrow")?,
        })
    }

    /// The specs of the arrows of `span`: each laid only while the box shows the field it drives.
    pub(super) fn specs(&self, span: &Span) -> Vec<HandleSpec> {
        vec![
            HandleSpec::of_command(&self.start, HandleKind::Arrow, Drives::Field(span.start.clone())),
            HandleSpec::of_command(&self.end, HandleKind::Arrow, Drives::Field(span.end.clone())),
            HandleSpec::of_command(&self.own_start, HandleKind::Arrow, Drives::EachItem(span.own_start.clone())),
            HandleSpec::of_command(&self.own_end, HandleKind::Arrow, Drives::EachItem(span.own_end.clone())),
        ]
    }

    /// Where the arrows of `span` stand on the edges of `edges`: with "Span per edge", at each edge's own start and
    /// end; without it, at the start and the end of the span of every edge on the first edge picked. None while the
    /// span is off.
    pub(super) fn places(&self, span: &Span, edges: &SlotKey, at: Read<'_, '_>) -> Vec<HandlePlace> {
        let Read { state, read } = at;
        if state.lit(&span.switch) == Lit::Off {
            return Vec::new();
        }
        let per_edge = state.lit(&span.per_edge) == Lit::On;
        let mut places = Vec::new();
        for (item, value) in (0_u32..).zip(state.values(edges)) {
            let Some(element) = element_of(value) else { continue };
            let ends = if per_edge {
                let at = HandleItem::Item { at: item };
                [
                    EndArrow { handle: &self.own_start, field: &span.own_start, item: at, way: Way::Back },
                    EndArrow { handle: &self.own_end, field: &span.own_end, item: at, way: Way::On },
                ]
            } else if item == 0 {
                [
                    EndArrow { handle: &self.start, field: &span.start, item: HandleItem::Whole, way: Way::Back },
                    EndArrow { handle: &self.end, field: &span.end, item: HandleItem::Whole, way: Way::On },
                ]
            } else {
                break;
            };
            for end in ends {
                let number = state.item_input(end.field, item).and_then(|input| read.number(input).ok());
                let Some(share) = number else { continue };
                let edge = element.sub;
                // the share counted from the end the edge counts from, laid where the body walks it
                let counting = span.ends.counting(state, read, edge);
                let walked = Relative::of(counting.walked(share));
                let Some(on) = read.facts.edge_at(element.body, &bare(edge.name()), walked) else { continue };
                if on.length.mm <= 0.0 {
                    continue;
                }
                let per = 1.0 / on.length.mm;
                // the way the shares grow along the edge
                let growing = match counting {
                    Counting::FromStart => on.along,
                    Counting::FromEnd => on.along.reversed(),
                };
                // the arrow of the start points back: dragged its way, the start comes down
                let place = match end.way {
                    Way::Back => HandlePlace {
                        handle: end.handle.clone(),
                        at: on.at,
                        dir: growing.reversed(),
                        rate: HandleRate::Scaled { per: -per },
                        item: end.item,
                    },
                    Way::On => HandlePlace {
                        handle: end.handle.clone(),
                        at: on.at,
                        dir: growing,
                        rate: HandleRate::Scaled { per },
                        item: end.item,
                    },
                };
                places.push(place);
            }
        }
        places
    }
}

/// What the arrows read: the tool's state and the document.
#[derive(Clone, Copy)]
pub(super) struct Read<'s, 'r> {
    /// The state.
    pub(super) state: &'s ToolState,
    /// The document read.
    pub(super) read: &'s ToolRead<'r>,
}
