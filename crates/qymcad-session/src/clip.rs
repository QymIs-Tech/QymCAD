//! THE CLIPBOARD: what a copy or a cut takes, kept by the session and put back by a paste, which is a request of the edit door ([`qymcad_ops::PasteOp`]) built from what the clipboard
//! holds ([`SessionView::clipboard`](crate::SessionView::clipboard)).
//!
//! It is kept past the document it was taken from, a cut as a copy ([`Clip::left_behind`]): components as they are, a
//! sketch or its curves at the numbers their formulas stood at; a node, and a formula with no number, are let go in
//! words.
//!
//! - Components: each copied out of the document as a self-contained subtree ([`clone_subtree`]) with the names its
//!   references stand on; a component inside another one copied is carried by that one and not copied again. All of
//!   them are pasted by one request ([`Clip::paste_components`]), so a paste of several is one undo step. A cut keeps
//!   the originals until the paste lands, which takes them out in the same step.
//! - A sketch, copied or cut: its record, a copy laid on the plane it lay on in the component the paste names, a cut
//!   moved there ([`Clip::paste_sketch`], [`qymcad_ops::sketch_paste_request`]).
//! - A node: its command opened with its values as a new operation by the paste, while the document holds it as it
//!   was copied ([`Clip::node`]).
//! - Sketch geometry: copied by the one door of the operations ([`GeomClip::of`]): the curves picked, every point
//!   they stand on, and the constraints that tie only those, with the base point the copy is laid relative to. A cut
//!   keeps the originals until the paste lands ([`Clip::paste_geometry`], [`qymcad_ops::PasteGeometry::how`]).

use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_doc::{
    AnyId, ComponentKind, ComponentRec, DocView, Evaluation, Graft, Id, NoNumber, Node, Origin, Refusal, SketchRec,
    clone_subtree,
};
use qymcad_math::Point2;
use qymcad_notice::{Notice, Source};
use qymcad_ops::{
    ClipHow, ClipRequest, GeomClip, OpRequest, PasteComponents, PasteGeometry, PasteOp, SketchLanding, clip_refusal,
    sketch_paste_request,
};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::session::Session;

/// What the clipboard holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    /// Components, copied or cut: all pasted by one [`qymcad_ops::PasteOp::Components`] ([`Clip::paste_components`]).
    Components {
        /// The subtrees, in the order they were picked.
        grafts: Vec<Graft>,
        /// Copied or cut.
        how: ClipHow,
        /// Whether they were read from the document open now.
        from: Origin,
    },
    /// A sketch, copied or cut: pasted by [`Clip::paste_sketch`].
    Sketch {
        /// The sketch as it was taken.
        sketch: Box<SketchRec>,
        /// What the values of its document stood at then.
        values: Arc<Evaluation>,
        /// Copied or cut.
        how: ClipHow,
    },
    /// A node of a part's timeline: pasted by opening its command with its values as a new operation ([`Clip::node`]),
    /// as the released paste of a feature did.
    Feature {
        /// The node.
        node: Id<Node>,
        /// What it was when it was copied: a node of that number in another document, or changed since, is no paste.
        kind: Box<qymcad_doc::FeatureKind>,
    },
    /// Sketch geometry, copied or cut: pasted by [`qymcad_ops::PasteOp::Geometry`] ([`Clip::paste_geometry`]).
    Geometry {
        /// The curves, their points and the constraints among them.
        clip: GeomClip,
        /// What the values of their document stood at when they were taken.
        values: Arc<Evaluation>,
        /// Copied or cut.
        how: ClipHow,
    },
}

/// Why what the clipboard held is let go with the document it was taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LetGo {
    /// A sketch or curves with a formula that has no number: in another document it would read the names of that one.
    Numberless,
    /// An operation, which is opened where it stands.
    Operation,
}

impl Said for LetGo {
    fn phrase(&self) -> Phrase {
        match self {
            LetGo::Numberless => Phrase::new(key!("clip-let-go-numberless")),
            LetGo::Operation => Phrase::new(key!("clip-let-go-operation")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LetGo::Numberless => Tone::Warning,
            LetGo::Operation => Tone::Info,
        }
    }
}

impl Clip {
    /// THE CLIPBOARD ONCE THE DOCUMENT IT WAS TAKEN FROM CLOSES: what was cut is copied, its originals gone with the
    /// document they stood in. A record of the next document of the number of one of theirs is nothing of theirs: the
    /// components know they are of another; a sketch and its curves stand by themselves
    /// ([`SketchRec::leave_document`]) at the numbers they had when they were taken, and are let go where a formula of
    /// theirs has none; a node, which is opened where it stands, is let go.
    ///
    /// # Errors
    ///
    /// What cannot leave its document and is let go.
    pub(crate) fn left_behind(self) -> Result<Clip, LetGo> {
        let how = ClipHow::Copy;
        let numberless = |_: NoNumber| LetGo::Numberless;
        match self {
            Clip::Components { grafts, .. } => Ok(Clip::Components { grafts, how, from: Origin::OtherDocument }),
            Clip::Sketch { mut sketch, values, .. } => {
                sketch.leave_document(&values).map(|()| Clip::Sketch { sketch, values, how }).map_err(numberless)
            }
            Clip::Geometry { mut clip, values, .. } => {
                clip.leave_document(&values).map(|()| Clip::Geometry { clip, values, how }).map_err(numberless)
            }
            Clip::Feature { .. } => Err(LetGo::Operation),
        }
    }

    /// The node the clipboard holds, its command opened with its values for a new operation by the paste, while
    /// `view` holds it as it was copied. `None` when the clipboard holds anything else, or the node is gone or changed.
    #[must_use]
    pub fn node(&self, view: DocView<'_>) -> Option<Id<Node>> {
        let Clip::Feature { node, kind } = self else { return None };
        view.node(*node).filter(|record| record.kind == **kind).map(|_| *node)
    }

    /// The paste of the components the clipboard holds into the assembly `into`: ONE request holding every component,
    /// so the paste is one undo step and one undo takes all of them back. `None` when the clipboard holds no
    /// components.
    #[must_use]
    pub fn paste_components(&self, into: Id<ComponentRec>) -> Option<OpRequest> {
        match self {
            Clip::Components { grafts, how, from } => {
                let paste = PasteComponents { grafts: grafts.clone(), into, how: *how, from: *from };
                Some(OpRequest::Paste(PasteOp::Components(Box::new(paste))))
            }
            Clip::Sketch { .. } | Clip::Feature { .. } | Clip::Geometry { .. } => None,
        }
    }

    /// The paste of the sketch the clipboard holds where `landing` says in the document `view` shows
    /// ([`qymcad_ops::sketch_paste_request`]): a copy, or the cut sketch moved there, on the plane picked at the paste
    /// when one was. `None` when the clipboard holds no sketch, or there is nothing to paste.
    #[must_use]
    pub fn paste_sketch(&self, view: DocView<'_>, landing: &SketchLanding) -> Option<OpRequest> {
        match self {
            Clip::Sketch { sketch, how, .. } => sketch_paste_request(view, sketch, *how, landing),
            Clip::Components { .. } | Clip::Feature { .. } | Clip::Geometry { .. } => None,
        }
    }

    /// The paste of the sketch geometry the clipboard holds into the sketch `into`, its base point landing at `at`:
    /// copied or cut as it was taken, so a cut takes its originals out in the step of the paste. `None` when the
    /// clipboard holds no geometry.
    #[must_use]
    pub fn paste_geometry(&self, into: Id<SketchRec>, at: Point2) -> Option<OpRequest> {
        match self {
            Clip::Geometry { clip, how, .. } => {
                let paste = PasteGeometry { sketch: into, clip: clip.clone(), at, how: *how };
                Some(OpRequest::Paste(PasteOp::Geometry(paste)))
            }
            Clip::Components { .. } | Clip::Sketch { .. } | Clip::Feature { .. } => None,
        }
    }
}

/// What a request of the clipboard did.
#[derive(Clone, Debug, PartialEq)]
pub enum ClipOutcome {
    /// The clipboard holds it now.
    Held,
    /// The clipboard is empty.
    Cleared,
    /// It was refused, and why; the clipboard holds what it held.
    Refused(Refusal),
}

/// The released word of how a copy was taken: "copy" or "cut".
fn how_words(how: ClipHow) -> Arg {
    let word = match how {
        ClipHow::Copy => key!("action-copy"),
        ClipHow::Move => key!("action-cut"),
    };
    Arg::Phrase(Box::new(Phrase::new(word)))
}

/// What a request took, with what is said about it.
struct Taken {
    clip: Clip,
    said: Phrase,
}

impl Session {
    /// THE CLIPBOARD DOOR: takes a copy or a cut into the clipboard, or empties it. Never a step, never dirty.
    /// The request is judged first by the one check of the operations ([`clip_refusal`]), the one a tool that copies
    /// asks.
    pub fn clip(&mut self, request: ClipRequest) -> ClipOutcome {
        if let Some(refusal) = clip_refusal(&self.host.history.shown().view(), &request) {
            self.board.say(Notice::of(&refusal), Source::Document);
            return ClipOutcome::Refused(refusal);
        }
        let taken = match request {
            ClipRequest::Clear => {
                self.clipboard = None;
                return ClipOutcome::Cleared;
            }
            ClipRequest::Components { components, how } => self.clip_components(&components, how),
            ClipRequest::Sketch { sketch, how } => {
                let shown = self.host.history.shown();
                let values = Arc::clone(&shown.evaluation);
                shown
                    .view()
                    .sketch(sketch)
                    .map(|s| Taken {
                        clip: Clip::Sketch { sketch: Box::new(s.clone()), values, how },
                        said: Phrase::new(key!("clip-sketch")).with("how", how_words(how)),
                    })
                    .ok_or_else(|| Refusal::gone(AnyId::Sketch(sketch)))
            }
            ClipRequest::Node(id) => {
                let view = self.host.history.shown().view();
                view.node(id)
                    .map(|n| Taken {
                        clip: Clip::Feature { node: n.id, kind: Box::new(n.kind.clone()) },
                        said: Phrase::new(key!("session-clip-node")),
                    })
                    .ok_or_else(|| Refusal::gone(AnyId::Node(id)))
            }
            ClipRequest::Geometry(pick) => {
                let shown = self.host.history.shown();
                match shown.view().sketch(pick.sketch) {
                    None => Err(Refusal::gone(AnyId::Sketch(pick.sketch))),
                    Some(sketch) => GeomClip::of(sketch, &pick.entities, pick.base).map(|clip| {
                        let count = Arg::count(clip.entities.len());
                        let phrase = match pick.how {
                            ClipHow::Copy => Phrase::new(key!("session-clip-geometry")),
                            ClipHow::Move => Phrase::new(key!("session-clip-geometry-cut")),
                        };
                        let values = Arc::clone(&shown.evaluation);
                        Taken {
                            clip: Clip::Geometry { clip, values, how: pick.how },
                            said: phrase.with("count", count),
                        }
                    }),
                }
            }
        };
        match taken {
            Ok(Taken { clip, said }) => {
                self.clipboard = Some(clip);
                self.board.say(Notice { tone: Tone::Info, phrase: said }, Source::Document);
                ClipOutcome::Held
            }
            Err(refusal) => {
                self.board.say(Notice::of(&refusal), Source::Document);
                ClipOutcome::Refused(refusal)
            }
        }
    }

    /// Components copied out as subtrees, a component inside another one picked carried by that one.
    fn clip_components(&self, components: &[Id<ComponentRec>], how: ClipHow) -> Result<Taken, Refusal> {
        let shown = self.host.history.shown();
        let view = shown.view();
        let picked: BTreeSet<Id<ComponentRec>> = components.iter().copied().collect();
        let mut grafts = Vec::new();
        for component in components {
            let above = view.components().ancestry(*component);
            if above.iter().skip(1).any(|c| picked.contains(c)) {
                continue;
            }
            grafts.push(clone_subtree(&view, *component, self.host.derived.names(), &shown.evaluation)?);
        }
        if grafts.is_empty() {
            return Err(Refusal::gone_whole());
        }
        // the released words: one part or subassembly by its kind, several by their count
        let said = if let [one] = components {
            let kind = view.component(*one).map(|c| c.kind);
            let what = if kind == Some(ComponentKind::Assembly) { key!("node-subassembly") } else { key!("node-part") };
            Phrase::new(key!("clip-node")).with("what", Arg::Phrase(Box::new(Phrase::new(what))))
        } else {
            let count = Arg::count(components.len());
            Phrase::new(key!("clip-components")).with("n", count)
        };
        Ok(Taken {
            clip: Clip::Components { grafts, how, from: Origin::ThisDocument },
            said: said.with("how", how_words(how)),
        })
    }
}
