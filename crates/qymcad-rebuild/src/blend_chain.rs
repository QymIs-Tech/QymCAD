//! THE EDGES A BLEND TAKES BEFORE IT IS BUILT: the edges of a body a fillet or a chamfer of the edges asked would
//! round, along their tangent chain or not, as the kernel lays the chain without a build - what a tool lights before
//! Enter. The one job owned here: asking it of the body a rebuild built, without waiting on a kernel a job holds.

use qymcad_doc::EdgeReach;
use qymcad_kernel_port::{Answer, NameId, Question};

use crate::translate::reach_of;
use crate::{AskAnswer, BodyKey, Derived, KernelHost, ShapeHeld};

/// A chain asked: the body, the edges asked of it, and how far along tangent edges the blend reaches.
#[derive(Clone, Debug)]
pub struct ChainAsk<'a> {
    /// The body.
    pub body: BodyKey,
    /// The edges asked.
    pub edges: &'a [NameId],
    /// How far along tangent edges the blend reaches.
    pub reach: EdgeReach,
}

/// What the kernel answered of a chain.
#[derive(Clone, Debug, PartialEq)]
pub enum ChainAnswer {
    /// Every edge the blend takes, each once.
    Takes(Vec<NameId>),
    /// A job holds the kernel, or the body is not in it yet: asked again on a later frame.
    Busy,
    /// The body was not built, or the kernel refused the question: nothing to light.
    Nothing,
}

/// THE EDGES A BLEND OF `ask.edges` OF `ask.body` TAKES, asked of the kernel when no job holds it: the body as the last
/// rebuild built it, held in the kernel.
#[must_use]
pub fn blend_chain(kernel: &KernelHost, derived: &Derived, ask: &ChainAsk<'_>) -> ChainAnswer {
    let Some(built) = derived.body(ask.body) else { return ChainAnswer::Nothing };
    // a body held as its blob only is not in the kernel until a rebuild loads it, which a light before Enter does not
    // ask for: nothing is lit rather than asked again for ever
    if built.shape == ShapeHeld::BlobOnly {
        return ChainAnswer::Nothing;
    }
    let Ok(key) = ask.body.kernel() else { return ChainAnswer::Nothing };
    let question = Question::BlendChain { body: key, edges: ask.edges.to_vec(), chain: reach_of(ask.reach) };
    match kernel.ask_if_free(&question) {
        AskAnswer::Answer(Answer::BlendChain(edges)) => ChainAnswer::Takes(edges),
        AskAnswer::Busy | AskAnswer::NotReady => ChainAnswer::Busy,
        AskAnswer::Answer(_) | AskAnswer::Refused(_) => ChainAnswer::Nothing,
    }
}
