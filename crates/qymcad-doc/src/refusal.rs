//! The one refusal type of every operation of the program.
//!
//! A refusal says that a request was not carried out, why, and where; nothing changed. It is returned by every check
//! (a field on a keystroke, a pick, a preview, Apply, the rebuild's own check) and reaches the person through
//! [`Said`]. Causes owned by lower layers keep their own typed enums ([`ExprError`], [`LimitError`],
//! [`KernelRefusal`]); causes owned by higher layers (the inputs of one operation, a file reader) arrive as a
//! [`Notice`], already a phrase with its tone, because this crate cannot name their types.

use qymcad_kernel_port::KernelRefusal;
use qymcad_phrase::{Arg, Measure, Notice, Phrase, Precision, Said, Tone, key};
use qymcad_value::{Code, ExprError, Ident, IdentError, LimitError};

use crate::{AnyId, DimensionKind, DimensionValue, DocView, Fault, IdTaken, ValueKey};

/// A request that was not carried out.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    /// Why.
    pub cause: RefusalCode,
    /// What it is about.
    pub at: RefusalPlace,
}

impl Refusal {
    /// A request refused in the words of `phrase`, with the tone of a refusal, about `at`: the one way a refusal of a
    /// layer this crate cannot name is put as a phrase.
    #[must_use]
    pub fn said(phrase: Phrase, at: RefusalPlace) -> Refusal {
        Refusal { cause: RefusalCode::Said(Notice { tone: Tone::Refusal, phrase }), at }
    }

    /// A request refused for the typed cause `said` of a layer this crate cannot name, in its words and tone, about
    /// `at`: THE one way such a cause becomes a refusal.
    #[must_use]
    pub fn told(said: &dyn Said, at: RefusalPlace) -> Refusal {
        Refusal { cause: RefusalCode::Said(Notice::of(said)), at }
    }

    /// A request refused in the words of `phrase`, with the tone of information, about `at`: what the person asked is
    /// not done, and the words tell what to do instead rather than name a fault (a second anchor of a joint on the part
    /// of the first, a click of the text tool on a label standing there, a plane given outright reopened).
    #[must_use]
    pub fn informed(phrase: Phrase, at: RefusalPlace) -> Refusal {
        Refusal { cause: RefusalCode::Said(Notice { tone: Tone::Info, phrase }), at }
    }

    /// A refusal by the structure of the document, placed at `record`: the one way it is said.
    #[must_use]
    pub fn structure(reason: StructureRefusal, record: AnyId) -> Refusal {
        Refusal { cause: RefusalCode::Structure(reason), at: RefusalPlace::Record(record) }
    }

    /// The refusal that what a request names is gone, placed at the request as a whole (a gesture no longer open, an
    /// embedded file, a sample): no record stands for it.
    #[must_use]
    pub fn gone_whole() -> Refusal {
        Refusal { cause: RefusalCode::Structure(StructureRefusal::Gone), at: RefusalPlace::Whole }
    }

    /// The refusal that `record` is gone from the document, placed at it.
    #[must_use]
    pub fn gone(record: AnyId) -> Refusal {
        Refusal::structure(StructureRefusal::Gone, record)
    }

    /// Whether the refusal says that what it names is gone from the document, rather than why it cannot be done now.
    #[must_use]
    pub fn is_gone(&self) -> bool {
        matches!(self.cause, RefusalCode::Structure(StructureRefusal::Gone))
    }

    /// Whether the refusal is of the name given with a value (taken, or no name), not of the value: said with the
    /// caption of the name row, and framed on that row.
    #[must_use]
    pub fn of_name(&self) -> bool {
        matches!(self.cause, RefusalCode::Value(ValueRefusal::NameTaken { .. } | ValueRefusal::BadName(_)))
    }

    /// What the refusal says under the pointer past its words: a taken name, why two values cannot share one, as the
    /// released name row said (`sk-driver-name-taken-hint`); none for any other refusal, whose words say all.
    #[must_use]
    pub fn hint(&self) -> Option<Phrase> {
        let taken = matches!(self.cause, RefusalCode::Value(ValueRefusal::NameTaken { .. }));
        taken.then(|| Phrase::new(key!("sk-driver-name-taken-hint")))
    }
}

/// Why a request was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum RefusalCode {
    /// A typed value was refused.
    Value(ValueRefusal),
    /// The structure of the document does not allow it (a cycle, a part where an assembly is needed).
    Structure(StructureRefusal),
    /// The kernel refused the body work.
    Kernel(KernelRefusal),
    /// The result would break an invariant of the document (found by [`crate::Document::audit`]).
    Broken {
        /// The faults the result would have.
        faults: Vec<Fault>,
    },
    /// A cause owned by a higher layer: the inputs of one operation, a file reader.
    Said(Notice),
}

/// Who holds a name a value cannot take ([`ValueRefusal::NameTaken`]).
#[derive(Clone, Debug, PartialEq)]
pub enum NameHolder {
    /// A value of the document, by where it lives: the path of its record ([`crate::path_phrase`]), or the words of a
    /// parameter of the document, as the released refusal named the owner of the name ("is already taken by: ...").
    /// Boxed: a phrase is several times the size of every other cause of a refusal.
    Value(Box<Phrase>),
    /// Another value of the same request, given the name too.
    Request,
}

/// A refusal of a typed value.
#[derive(Clone, Debug, PartialEq)]
pub enum ValueRefusal {
    /// The formula does not parse or does not evaluate.
    Expr(ExprError),
    /// The number is outside the field's limits.
    Limit(LimitError),
    /// The number is outside the limits of a dimension of a sketch: said in the words of the dimension's kind (an
    /// angle between two lines its opening, an angle through three points short of a whole turn, a length above zero
    /// up to the longest a sketch takes), as the released box of a dimension said it.
    DimensionLimit {
        /// The kind of the dimension.
        kind: DimensionKind,
        /// The limit passed.
        limit: LimitError,
    },
    /// The formula reads itself through a chain of names.
    Circle {
        /// The chain, first name repeated at the end: `a -> b -> a`.
        chain: Vec<Ident>,
    },
    /// The formula reads a name that has no value.
    NameWithoutValue {
        /// The name.
        name: Ident,
    },
    /// The name is not a valid name.
    BadName(IdentError),
    /// The name is already given to another value.
    NameTaken {
        /// The name.
        name: Ident,
        /// Who holds it.
        holder: NameHolder,
    },
    /// No value is stored under the key (the record is gone).
    NoSuchValue,
    /// The lower limit of a joint slot would stand above its upper limit.
    CrossedLimits {
        /// The lower limit.
        min: f64,
        /// The upper limit.
        max: f64,
    },
    /// A plain number typed for the drive of a joint slot stands outside both limits of the slot, from `min` to `max`;
    /// a slot with one limit says it as [`ValueRefusal::Limit`]. A formula's result is never refused for it, the solve
    /// holds the joint at the limit it passes.
    DriveOutsideLimits {
        /// The lower limit.
        min: f64,
        /// The upper limit.
        max: f64,
    },
    /// A parameter keeps its name: the name is its record's, and the parameter is removed rather than unnamed.
    ParamKeepsName {
        /// The name.
        name: Ident,
    },
    /// The value is one its record cannot stand without (a length, a count): only a drive or a limit of a joint slot,
    /// and a size or a turn of a sketch item left to the geometry, may be cleared.
    NotClearable,
}

/// A refusal by the structure of the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StructureRefusal {
    /// The move would make a component its own ancestor.
    Cycle,
    /// The target is a part; an assembly is needed.
    PartTarget,
    /// The root assembly cannot be moved, deleted or reparented.
    Root,
    /// What the record reads stands past the rollback bar, or the move would take what stands built past it.
    PastTheBar,
    /// The record is used by others and the request did not ask to take them along.
    InUse {
        /// The records that use it.
        users: Vec<AnyId>,
    },
    /// The new order would put a node before something it reads.
    OrderBreaksInputs,
    /// The record no longer exists.
    Gone,
    /// A record was put in under an id its store already holds: a fault of the operation that built it, refused
    /// rather than overwriting the other record ([`crate::IdTaken`]).
    IdTaken {
        /// The id already in use.
        raw: u64,
    },
}

/// What a refusal is about, so the UI can mark the right field, row or node.
#[derive(Clone, Debug, PartialEq)]
pub enum RefusalPlace {
    /// A typed value.
    Value(ValueKey),
    /// An input of the request in hand, by the name of its slot in the tool's description.
    Input(InputSlot),
    /// A record of the document.
    Record(AnyId),
    /// The request as a whole.
    Whole,
}

/// The name of an input slot of a request: a field key, a pick slot, a mode. Declared by the tool's description;
/// opaque here. A [`Code`], not a literal, so a slot a plugin declares at run time is named as a built-in one is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InputSlot {
    /// The slot's code in the tool's description.
    pub code: Code,
}

impl Said for Refusal {
    fn phrase(&self) -> Phrase {
        match &self.cause {
            RefusalCode::Value(v) => v.phrase(),
            RefusalCode::Structure(s) => s.phrase(),
            RefusalCode::Kernel(k) => k.phrase(),
            RefusalCode::Broken { faults } => {
                Phrase::new(key!("refused-would-break-document")).with("count", Arg::count(faults.len()))
            }
            RefusalCode::Said(s) => s.phrase.clone(),
        }
    }

    fn tone(&self) -> Tone {
        match &self.cause {
            RefusalCode::Value(_) | RefusalCode::Broken { .. } => Tone::Refusal,
            RefusalCode::Structure(s) => s.tone(),
            RefusalCode::Kernel(k) => k.tone(),
            RefusalCode::Said(s) => s.tone,
        }
    }
}

impl ValueRefusal {
    /// This refusal placed at the value of `key`: the one way a refusal of a value is said beside it.
    #[must_use]
    pub fn at(self, key: ValueKey) -> Refusal {
        self.placed(RefusalPlace::Value(key))
    }

    /// This refusal placed at the request as a whole: a value that has no key yet.
    #[must_use]
    pub fn whole(self) -> Refusal {
        self.placed(RefusalPlace::Whole)
    }

    /// This refusal placed at `at`: an input of a tool, a record.
    #[must_use]
    pub fn placed(self, at: RefusalPlace) -> Refusal {
        Refusal { cause: RefusalCode::Value(self), at }
    }

    /// The refusal as a dimension of `kind` says it: a number outside the limits in the words of the dimension's kind,
    /// any other refusal as it stands.
    #[must_use]
    pub fn of_dimension(self, kind: DimensionKind) -> ValueRefusal {
        if let ValueRefusal::Limit(limit) = self { ValueRefusal::DimensionLimit { kind, limit } } else { self }
    }

    /// The refusal of the number under `key` in the words of what holds it: a dimension's in the words of its kind,
    /// any other as it stands.
    #[must_use]
    pub fn of_key(self, view: &DocView<'_>, key: &ValueKey) -> ValueRefusal {
        let ValueKey::Dimension(DimensionValue { sketch, constraint }) = key else { return self };
        let held = view.sketch(*sketch).and_then(|s| s.constraints.get(*constraint));
        match held.and_then(|c| c.kind.dimension_kind()) {
            Some(kind) => self.of_dimension(kind),
            None => self,
        }
    }
}

/// The words of a number a dimension of `kind` does not take: an angle between two
/// lines out of (0; 180) deg, an angle through three points out of (0; 360) deg, a length of nought or less, or past
/// the longest a sketch takes, with that length.
fn dimension_limit(kind: DimensionKind, limit: LimitError) -> Phrase {
    match (kind, limit) {
        (DimensionKind::AngleLines, _) => Phrase::new(key!("sk-angle-range")),
        (DimensionKind::Angle, _) => Phrase::new(key!("sk-angle-range-3pt")),
        (
            DimensionKind::Distance
            | DimensionKind::Diameter
            | DimensionKind::DistancePL
            | DimensionKind::EdgeDistance
            | DimensionKind::CurveDistance
            | DimensionKind::ArcLength,
            LimitError::Above(range),
        ) => Phrase::new(key!("sk-dim-too-large")).with("max", Arg::length(range.max())),
        (
            DimensionKind::Distance
            | DimensionKind::Diameter
            | DimensionKind::DistancePL
            | DimensionKind::EdgeDistance
            | DimensionKind::CurveDistance
            | DimensionKind::ArcLength,
            LimitError::Below(_) | LimitError::Zero | LimitError::NotWhole | LimitError::NotFinite,
        ) => Phrase::new(key!("sk-dim-must-be-positive")),
    }
}

impl Said for ValueRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            ValueRefusal::Expr(e) => e.phrase(),
            ValueRefusal::Limit(l) => l.phrase(),
            ValueRefusal::DimensionLimit { kind, limit } => dimension_limit(*kind, *limit),
            ValueRefusal::Circle { chain } => Phrase::new(key!("value-reads-itself"))
                .with("chain", Arg::Text(chain.iter().map(Ident::as_str).collect::<Vec<_>>().join(" -> "))),
            ValueRefusal::NameWithoutValue { name } => {
                Phrase::new(key!("value-name-without-value")).with("name", Arg::Text(name.as_str().to_owned()))
            }
            ValueRefusal::BadName(e) => e.phrase(),
            ValueRefusal::NameTaken { name, holder: NameHolder::Value(place) } => Phrase::new(key!("par-name-taken"))
                .with("name", Arg::Text(name.as_str().to_owned()))
                .with("where", Arg::Phrase(place.clone())),
            ValueRefusal::NameTaken { name, holder: NameHolder::Request } => {
                Phrase::new(key!("value-name-taken")).with("name", Arg::Text(name.as_str().to_owned()))
            }
            ValueRefusal::NoSuchValue => Phrase::new(key!("value-gone")),
            ValueRefusal::CrossedLimits { min, max } => Phrase::new(key!("value-limits-crossed"))
                .with("min", Arg::Number(Measure { value: *min, precision: Precision::Hundredths }))
                .with("max", Arg::Number(Measure { value: *max, precision: Precision::Hundredths })),
            ValueRefusal::DriveOutsideLimits { min, max } => Phrase::new(key!("value-drive-outside-limits"))
                .with("min", Arg::Number(Measure { value: *min, precision: Precision::Hundredths }))
                .with("max", Arg::Number(Measure { value: *max, precision: Precision::Hundredths })),
            ValueRefusal::ParamKeepsName { name } => {
                Phrase::new(key!("value-param-keeps-name")).with("name", Arg::Text(name.as_str().to_owned()))
            }
            ValueRefusal::NotClearable => Phrase::new(key!("value-not-clearable")),
        }
    }

    fn tone(&self) -> Tone {
        Tone::Refusal
    }
}

impl Said for StructureRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            StructureRefusal::Cycle => Phrase::new(key!("structure-cycle")),
            StructureRefusal::PartTarget => Phrase::new(key!("structure-part-target")),
            StructureRefusal::Root => Phrase::new(key!("structure-root")),
            StructureRefusal::PastTheBar => Phrase::new(key!("structure-past-the-bar")),
            StructureRefusal::InUse { users } => {
                Phrase::new(key!("structure-in-use")).with("count", Arg::count(users.len()))
            }
            StructureRefusal::OrderBreaksInputs => Phrase::new(key!("structure-order-breaks-inputs")),
            StructureRefusal::Gone => Phrase::new(key!("structure-gone")),
            StructureRefusal::IdTaken { raw } => IdTaken { raw: *raw }.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            StructureRefusal::Cycle
            | StructureRefusal::PartTarget
            | StructureRefusal::Root
            | StructureRefusal::PastTheBar
            | StructureRefusal::InUse { .. }
            | StructureRefusal::OrderBreaksInputs
            | StructureRefusal::Gone => Tone::Refusal,
            StructureRefusal::IdTaken { .. } => Tone::Error,
        }
    }
}
