//! AN IMPORT SCALED AGAIN, wired: the node double-clicked found the file it came from and the factor it stands at, the
//! factors tried shown as one gesture of the session, kept as one step or dropped. The window is
//! [`crate::panels::rescale`].

use qymcad_doc::{FeatureField, FeatureKind, FeatureValue, Id, Node, SourceRec, ValueInput, ValueKey};
use qymcad_notice::{Notice, Source};
use qymcad_ops::{ImportScale, LandOp, OpRequest, RescaleImport};
use qymcad_session::{GestureStep, OpOutcome};
use qymcad_shell::{DialogId, ShellRequest};

use super::Program;
use crate::ask::RescaleAsk;
use crate::panels::rescale::RESCALE;

/// AN IMPORT ASKED TO BE SCALED AGAIN: the file, its name, the factor it stood at, the how-many-th asking it is, and
/// whether a factor has been tried yet.
#[derive(Clone, Debug)]
pub(crate) struct Rescaling {
    /// The embedded file every body of the import reads.
    source: Id<SourceRec>,
    /// Its name, as the window says it.
    pub(crate) file: String,
    /// The factor it stood at when asked.
    pub(crate) start: f64,
    /// The how-many-th asking it is.
    pub(crate) number: u64,
    /// Whether the gesture of the tries has begun.
    tried: Tried,
}

/// Whether a factor has been tried while the window asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tried {
    /// None yet: the import stands as it was.
    Not,
    /// The gesture of the tries stands open.
    Yes,
}

/// The file `node` reads, when it is an import of a solid or a piece of a mesh.
fn source_of(node: &Node) -> Option<Id<SourceRec>> {
    if let FeatureKind::Import(import) = &node.kind {
        Some(import.source)
    } else if let FeatureKind::MeshPiece(piece) = &node.kind {
        Some(piece.source)
    } else {
        None
    }
}

/// Whether `node` is a node a double click scales again rather than reopens in a tool.
pub(crate) fn rescaled(node: &Node) -> bool {
    source_of(node).is_some()
}

/// The request of the import of `source` at `factor`.
fn request(source: Id<SourceRec>, factor: f64) -> OpRequest {
    OpRequest::Land(LandOp::Rescale(RescaleImport { source, scale: ImportScale::Factor(ValueInput::Literal(factor)) }))
}

impl Program {
    /// What the window of an import scaled again asked.
    pub(crate) fn rescale(&mut self, ask: RescaleAsk) {
        match ask {
            RescaleAsk::Open(node) => self.rescale_open(node),
            RescaleAsk::Try(factor) => {
                let Some(asked) = &mut self.hand.rescaling else { return };
                let step = match asked.tried {
                    Tried::Not => GestureStep::Begin(request(asked.source, factor)),
                    Tried::Yes => GestureStep::Update(request(asked.source, factor)),
                };
                // a try counts once the session took it: a document being opened takes none, and a refusal is said
                match self.world.session.gesture(step) {
                    OpOutcome::Pending | OpOutcome::Done { .. } | OpOutcome::Unchanged => asked.tried = Tried::Yes,
                    OpOutcome::Busy => {}
                    OpOutcome::Refused(refusal) => self.say(Notice::of(&refusal), Source::Document),
                }
            }
            RescaleAsk::Keep(factor) => {
                let Some(asked) = self.hand.rescaling.take() else { return };
                match asked.tried {
                    Tried::Yes => {
                        let _updated = self.world.session.gesture(GestureStep::Update(request(asked.source, factor)));
                        let _kept = self.world.session.gesture(GestureStep::Finish);
                    }
                    Tried::Not => self.operation(&request(asked.source, factor)),
                }
            }
            RescaleAsk::Leave => self.rescale_leave(),
        }
    }

    /// The import left as it was: the factors tried dropped, the asking forgotten.
    fn rescale_leave(&mut self) {
        let Some(asked) = self.hand.rescaling.take() else { return };
        if asked.tried == Tried::Yes {
            let _dropped = self.world.session.gesture(GestureStep::Cancel);
        }
    }

    /// The window opened on the import `node` reads, at the factor it stands at; an asking still open is left first.
    fn rescale_open(&mut self, node: Id<Node>) {
        let before = self.hand.rescaling.as_ref().map_or(0, |asked| asked.number);
        self.rescale_leave();
        let read = self.world.session.read();
        let doc = read.doc();
        let Some(source) = doc.node(node).and_then(source_of) else { return };
        let file = doc.source(source).map(|record| record.file_name.clone()).unwrap_or_default();
        let key = ValueKey::Feature(FeatureValue { node, field: FeatureField::Scale });
        let start = read.state().evaluation.number(&key).unwrap_or(1.0);
        let number = before.wrapping_add(1).max(1);
        self.hand.rescaling = Some(Rescaling { source, file, start, number, tried: Tried::Not });
        self.hand.shell_asks.push(ShellRequest::Open(DialogId::new(RESCALE)));
    }
}
