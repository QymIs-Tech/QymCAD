//! A change of the document a plugin asks for, from the package's `op-request` to the program's [`OpRequest`].
//!
//! Carried here: the document's properties, the values and their names, and the timeline as a list - the families
//! whose shapes have settled. The sketch, feature and assembly families of the package are refused as not carried
//! by this host yet ([`RequestMiss::NotCarried`]), never guessed at.

use qymcad_doc::{BarAt, Name, NodePlace, NodeState, Units};
use qymcad_ops::{
    Cascade, DeleteNode, DocOp, GiveName, MetaChange, NewParam, NodeStateChange, OpRequest, RenameRec, Reorder,
    SetFill, SetValue, TimelineOp, ValueOp,
};
use qymcad_value::{Ident, Rename};

use super::{id, value_input_in, value_key_in};
use crate::bindings::wit_req;

/// Why a plugin's request did not translate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RequestMiss {
    /// A value of it is not one: an id of no kind, a name that is not a name, a formula that does not parse.
    Bad,
    /// A family this host does not carry yet.
    NotCarried,
}

/// The program's request of a plugin's.
pub(crate) fn request_in(request: &wit_req::OpRequest) -> Result<OpRequest, RequestMiss> {
    match request {
        wit_req::OpRequest::Doc(op) => Ok(OpRequest::Doc(doc_op(op))),
        wit_req::OpRequest::Value(op) => value_op(op).map(OpRequest::Value).ok_or(RequestMiss::Bad),
        wit_req::OpRequest::Timeline(op) => timeline_op(op).map(OpRequest::Timeline).ok_or(RequestMiss::Bad),
        wit_req::OpRequest::Sketch(_) | wit_req::OpRequest::Feature(_) | wit_req::OpRequest::Assembly(_) => {
            Err(RequestMiss::NotCarried)
        }
    }
}

fn doc_op(op: &wit_req::DocOp) -> DocOp {
    match op {
        wit_req::DocOp::SetMeta(meta) => DocOp::SetMeta(MetaChange {
            title: meta.title.clone(),
            author: meta.author.clone(),
            version: meta.version.clone(),
            comment: meta.comment.clone(),
        }),
        wit_req::DocOp::SetUnits(units) => DocOp::SetUnits(match units {
            wit_req::Units::Millimetre => Units::Millimetre,
            wit_req::Units::Inch => Units::Inch,
        }),
    }
}

fn value_op(op: &wit_req::ValueOp) -> Option<ValueOp> {
    let ident = |text: &str| Ident::new(text).ok();
    Some(match op {
        wit_req::ValueOp::AddParam(param) => {
            ValueOp::AddParam(NewParam { name: ident(&param.name)?, value: value_input_in(&param.value).ok()? })
        }
        wit_req::ValueOp::RemoveParam(param) => ValueOp::RemoveParam(id(param.raw)?),
        wit_req::ValueOp::RenameName(rename) => {
            ValueOp::RenameName(Rename { from: ident(&rename.from)?, to: ident(&rename.to)? })
        }
        wit_req::ValueOp::SetValue(set) => {
            ValueOp::SetValue(SetValue { key: value_key_in(&set.key)?, input: value_input_in(&set.input).ok()? })
        }
        wit_req::ValueOp::NameValue(give) => {
            ValueOp::NameValue(GiveName { key: value_key_in(&give.key)?, name: ident(&give.name)? })
        }
        wit_req::ValueOp::UnnameValue(name) => ValueOp::UnnameValue(ident(name)?),
    })
}

/// Where a plugin moves the rollback bar, which names no part: after a node into the bar of its part, at the start or
/// the end into the bars of every part.
pub(crate) fn bar_in(bar: wit_req::RollbackBar) -> Option<BarAt> {
    Some(match bar {
        wit_req::RollbackBar::AtStart => BarAt::StartOfEvery,
        wit_req::RollbackBar::After(node) => BarAt::After(id(node.raw)?),
        wit_req::RollbackBar::AtEnd => BarAt::EndOfEvery,
    })
}

fn timeline_op(op: &wit_req::TimelineOp) -> Option<TimelineOp> {
    Some(match op {
        wit_req::TimelineOp::SetBar(bar) => TimelineOp::SetBar(bar_in(*bar)?),
        wit_req::TimelineOp::SetState(change) => TimelineOp::SetState(NodeStateChange {
            node: id(change.node.raw)?,
            state: match change.state {
                wit_req::NodeState::Active => NodeState::Active,
                wit_req::NodeState::Suppressed => NodeState::Suppressed,
            },
        }),
        wit_req::TimelineOp::Reorder(reorder) => TimelineOp::Reorder(Reorder {
            node: id(reorder.node.raw)?,
            to: match reorder.to {
                wit_req::NodePlace::AtBar => NodePlace::AtBar,
                wit_req::NodePlace::After(node) => NodePlace::After(id(node.raw)?),
            },
        }),
        wit_req::TimelineOp::Rename(rename) => TimelineOp::Rename(RenameRec {
            beside: Vec::new(),
            id: id(rename.node.raw)?,
            name: Name::Given(rename.name.clone()),
        }),
        wit_req::TimelineOp::Delete(delete) => TimelineOp::Delete(DeleteNode {
            node: id(delete.node.raw)?,
            dependents: match delete.dependents {
                wit_req::Cascade::Alone => Cascade::Alone,
                wit_req::Cascade::WithDependents => Cascade::WithDependents,
            },
        }),
        wit_req::TimelineOp::SetFill(fill) => TimelineOp::SetFill(SetFill {
            node: id(fill.node.raw)?,
            profiles: fill.profiles.iter().map(|contour| id(contour.raw)).collect::<Option<_>>()?,
        }),
    })
}
