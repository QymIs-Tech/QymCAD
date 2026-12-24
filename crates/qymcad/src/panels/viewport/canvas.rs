//! WHAT THE VIEW IS DRAWN BY: the graphics card or the raster of the processor, and what becomes of a picture refused.
//! The one job owned here: the change from the card to the processor when the card is lost, told to the journal, to
//! the program and to the person.

use qymcad_diag::Lifecycle;
use qymcad_notice::Notice;
use qymcad_raster::{CardTrouble, CpuRenderer, PictureRefused};
use qymcad_threads::ThreadBudget;
use qymcad_viewport::{FrameCanvas, OverlaysDrawn, PictureCanvas};

use super::ViewPanel;
use crate::ask::Ask;
use crate::program::World;

/// THE RENDERER OF THE VIEW, as the area draws through it.
pub(super) enum ViewCanvas {
    /// The graphics card: it draws the marks a body may hide; the window paints the rest over its picture.
    Card(Box<PictureCanvas<qymcad_gpu::GpuRenderer>>),
    /// The processor's raster: it draws every mark into its picture.
    Processor(Box<PictureCanvas<CpuRenderer>>),
}

impl ViewCanvas {
    /// The raster of the processor, on `threads`.
    pub(super) fn processor(threads: ThreadBudget) -> ViewCanvas {
        ViewCanvas::Processor(Box::new(PictureCanvas::new(CpuRenderer::new(threads), OverlaysDrawn::InPicture)))
    }

    /// The canvas to draw on; a card lost since the last call is told to `lifecycle`, where the next start reads it.
    pub(super) fn told_to(&mut self, lifecycle: &Lifecycle) -> &mut dyn FrameCanvas {
        match self {
            ViewCanvas::Card(card) => {
                let _health = card.renderer_mut().report_to(lifecycle);
                card.as_mut()
            }
            ViewCanvas::Processor(raster) => raster.as_mut(),
        }
    }
}

impl ViewPanel {
    /// WHAT IS SAID AND DONE OF A PICTURE REFUSED: the first refusal is said, those after it are not. A card lost comes
    /// back with the next start alone: the processor draws the view from the next frame on, and that is said whatever
    /// was refused before it.
    pub(super) fn not_drawn(&mut self, refused: &PictureRefused, world: &World, ctx: &egui::Context) -> Option<Ask> {
        let said = Notice::of(refused);
        if *refused == (PictureRefused::Card { trouble: CardTrouble::DeviceLost }) {
            // the canvas is let go now, and with it the word of what became of the card
            let _told = self.canvas.told_to(&world.lifecycle);
            self.canvas = ViewCanvas::processor(self.threads.clone());
            // what the processor may refuse is not said yet
            self.refused = false;
            ctx.request_repaint();
            return Some(Ask::CardLost(said));
        }
        let before = std::mem::replace(&mut self.refused, true);
        (!before).then_some(Ask::Say(said))
    }
}
