//! A sketch opened or left through the session's door: the one job owned here is turning the window's ask of a sketch
//! into the session's scope, the session being the one holder of which sketch is open.

use qymcad_notice::{Notice, Source};
use qymcad_session::{SketchScopeChange, SketchScoped};

use super::super::Program;

impl Program {
    /// A SKETCH OPENED OR LEFT through the session's door. The session holds which sketch is open - the program reads
    /// it there ([`World::sketch`]) and keeps no copy that could outlive a document opened or made new. Another sketch
    /// asked while one is open: the one open is left first, then the other entered, so the view turns to its sheet.
    /// Reported behaviour: a sketch was entered with the view left in 3D.
    pub(crate) fn sketch_scope(&mut self, change: SketchScopeChange) {
        let entering = match change {
            SketchScopeChange::Enter(sketch) => Some(sketch),
            SketchScopeChange::Leave => None,
        };
        match self.world.session.sketch_scope(change) {
            SketchScoped::Entered => {
                if let Some(said) =
                    entering.and_then(|sketch| super::super::said::entry_said(self.world.session.read().doc(), sketch))
                {
                    self.say(Notice { tone: qymcad_phrase::Tone::Info, phrase: said }, Source::Window);
                }
            }
            SketchScoped::AlreadyIn { sketch } => {
                if let Some(other) = entering.filter(|other| *other != sketch) {
                    let _left = self.world.session.sketch_scope(SketchScopeChange::Leave);
                    if self.world.session.read().sketch_scope().is_none() {
                        self.sketch_scope(SketchScopeChange::Enter(other));
                        return;
                    }
                }
            }
            SketchScoped::Folded { .. } | SketchScoped::LeftUnchanged | SketchScoped::Withdrawn => {}
        }
        self.left_bench();
    }
}
