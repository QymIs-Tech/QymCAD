//! What a tool makes: the kind of its product, a set of kinds a tool lays one draft at a time, and the kind of a
//! change of the document.

use qymcad_doc::FeatureCode;
use qymcad_ops::{FeatureOp, OpRequest, StepDoes};
use qymcad_phrase::{Phrase, Said, Tone, key};

use crate::OpCode;

/// What a tool makes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ProductKind {
    /// A change of the document, of this kind.
    Operation(OpKind),
    /// A change of an add-on's own section, by this operation of the add-on.
    Section(OpCode),
    /// A change of the view only (a section): no step.
    View,
    /// A copy or a cut put on the clipboard: no step, the document changes only when a paste lands.
    Clip,
    /// Nothing (a measure): its readouts are its words.
    Nothing,
    /// Any one of these, a draft at a time (a drawing tool that lays a shape and, reopened, sets one of its sizes).
    Several(ProductSet),
}

/// The kinds a tool may make, two at least, each once, none of them several itself: made only by
/// [`ProductSet::of`], which checks it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProductSet {
    kinds: Vec<ProductKind>,
}

/// Why a set of kinds a tool makes is not one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProductSetFault {
    /// Fewer than two kinds: one kind is said as itself.
    TooFew,
    /// A kind named twice.
    Twice {
        /// The kind.
        kind: ProductKind,
    },
    /// A set inside a set.
    Nested,
}

impl Said for ProductSetFault {
    fn phrase(&self) -> Phrase {
        match self {
            ProductSetFault::TooFew => Phrase::new(key!("spec-product-set-too-few")),
            ProductSetFault::Twice { kind: _ } => Phrase::new(key!("spec-product-set-twice")),
            ProductSetFault::Nested => Phrase::new(key!("spec-product-set-nested")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ProductSetFault::TooFew | ProductSetFault::Twice { .. } | ProductSetFault::Nested => Tone::Error,
        }
    }
}

impl ProductSet {
    /// The set of `kinds`.
    ///
    /// # Errors
    ///
    /// [`ProductSetFault`] for fewer than two kinds, a kind named twice, a set inside the set.
    pub fn of(kinds: Vec<ProductKind>) -> Result<ProductSet, ProductSetFault> {
        if kinds.len() < 2 {
            return Err(ProductSetFault::TooFew);
        }
        for (at, kind) in kinds.iter().enumerate() {
            if let ProductKind::Several(_) = kind {
                return Err(ProductSetFault::Nested);
            }
            if kinds.iter().skip(at + 1).any(|other| other == kind) {
                return Err(ProductSetFault::Twice { kind: kind.clone() });
            }
        }
        Ok(ProductSet { kinds })
    }

    /// The kinds, in the order given.
    #[must_use]
    pub fn kinds(&self) -> &[ProductKind] {
        &self.kinds
    }
}

impl ProductKind {
    /// Every kind it stands for: itself, or each kind of its set.
    #[must_use]
    pub fn each(&self) -> &[ProductKind] {
        match self {
            ProductKind::Several(set) => set.kinds(),
            ProductKind::Operation(_)
            | ProductKind::Section(_)
            | ProductKind::View
            | ProductKind::Clip
            | ProductKind::Nothing => std::slice::from_ref(self),
        }
    }

    /// The kinds of request of the document it makes.
    #[must_use]
    pub fn operations(&self) -> Vec<OpKind> {
        self.each()
            .iter()
            .filter_map(|kind| match kind {
                ProductKind::Operation(op) => Some(*op),
                ProductKind::Section(_)
                | ProductKind::View
                | ProductKind::Clip
                | ProductKind::Nothing
                | ProductKind::Several(_) => None,
            })
            .collect()
    }

    /// Whether it changes the document or an add-on's section: an undo step per Apply.
    #[must_use]
    pub fn operates(&self) -> bool {
        self.each().iter().any(|kind| matches!(kind, ProductKind::Operation(_) | ProductKind::Section(_)))
    }
}

/// The kind of a request, as a spec names what its tool makes; one per family of requests, and the kind of node for a
/// node made or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpKind {
    /// The document's own properties.
    Doc,
    /// Parameters, values and names.
    Value,
    /// Sketches and what is drawn in them.
    Sketch,
    /// A timeline node of this kind made or changed.
    Feature(FeatureCode),
    /// A body: moved, made a part, deleted, its look, its references accepted.
    Body,
    /// The timeline as a list.
    Timeline,
    /// Components and what holds them.
    Assembly,
    /// Files brought in.
    Land,
    /// The clipboard put in.
    Paste,
}

impl OpKind {
    /// The kind of a request.
    #[must_use]
    pub fn of(request: &OpRequest) -> OpKind {
        match request {
            OpRequest::Doc(_) => OpKind::Doc,
            OpRequest::Value(_) => OpKind::Value,
            OpRequest::Sketch(_) => OpKind::Sketch,
            OpRequest::Feature(op) => match op {
                FeatureOp::Create(new) => OpKind::Feature(new.spec.code()),
                FeatureOp::Change(change) => OpKind::Feature(change.spec.code()),
                FeatureOp::NewDatum(new) => OpKind::Feature(new.shape.code()),
                FeatureOp::ChangeDatum(change) => OpKind::Feature(change.shape.code()),
                // A piece made a part makes a piece node, and a piece node reopened is changed by its kind's
                // change: one kind, so one tool makes and reopens it.
                FeatureOp::PieceToPart(_) => OpKind::Feature(FeatureCode::Piece),
                FeatureOp::MoveBody(_)
                | FeatureOp::DeleteBody(_)
                | FeatureOp::AcceptFoundByPlace(_)
                // a datum given by numbers where it stands is no product of a tool: its node is fixed, as a node's
                // references found by place are accepted
                | FeatureOp::DatumWhereItStands(_)
                | FeatureOp::SetBodyLook(_) => OpKind::Body,
            },
            OpRequest::Timeline(_) => OpKind::Timeline,
            OpRequest::Assembly(_) => OpKind::Assembly,
            OpRequest::Land(_) => OpKind::Land,
            OpRequest::Paste(_) => OpKind::Paste,
            OpRequest::Named(named) => OpKind::of(&named.request),
            // A batch is the change its first step asks; the steps after it are what that change takes along.
            OpRequest::Batch(batch) => match batch.steps.first().map(|step| &step.does) {
                Some(StepDoes::Request(request)) => OpKind::of(request),
                Some(StepDoes::MadeValue(_) | StepDoes::OnMade(_) | StepDoes::OnMadeBody(_)) | None => OpKind::Value,
            },
        }
    }
}
