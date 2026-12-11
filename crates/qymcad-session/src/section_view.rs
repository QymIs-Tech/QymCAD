//! THE VIEW OF ANOTHER SECTION OF THE PROGRAM. A section worked in beside the CAD (an add-on: the Machining) shows
//! what it lays and frames it; leaving it for the CAD gives back the view the CAD was left in, as closing a sketch
//! gives back the 3D view. The one job owned here: the view of the CAD put aside on entering such a section and given
//! back on leaving it, through the views the view state keeps ([`KeepReason::Section`]).

use qymcad_view::{Applied, KeepReason};

use crate::session::Session;

/// A section of the program entered or left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionView {
    /// A section is entered from the CAD: its view is put aside, once.
    Entered,
    /// The CAD is worked in again: the view put aside comes back.
    Left,
}

impl Session {
    /// THE VIEW OF THE CAD PUT ASIDE OR GIVEN BACK as another section is entered or left. Never a step, never dirty;
    /// entering again while the view is put aside keeps the first one, and leaving with none put aside changes nothing.
    pub fn section_view(&mut self, change: SectionView) -> Applied {
        let view = &mut self.host.view;
        let kept = view.kept.iter().any(|kept| kept.reason == KeepReason::Section);
        match change {
            SectionView::Entered if kept => Applied::Unchanged,
            SectionView::Entered => {
                let shown = view.view;
                view.enter(KeepReason::Section, shown);
                Applied::Changed
            }
            SectionView::Left => view.leave(KeepReason::Section),
        }
    }
}
