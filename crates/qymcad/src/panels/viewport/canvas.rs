//! WHAT THE VIEW IS DRAWN BY: the graphics card or the raster of the processor, and what becomes of a picture refused.
//! The one job owned here: the change from the card to the processor when the card is lost, told to the journal, to
//! the program and to the person.

use qymcad_diag::Lifecycle;
use qymcad_gpu::Health;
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

    /// The canvas to draw on.
    pub(super) fn frame(&mut self) -> &mut dyn FrameCanvas {
        match self {
            ViewCanvas::Card(card) => card.as_mut(),
            ViewCanvas::Processor(raster) => raster.as_mut(),
        }
    }

    /// Whether the card drawing the view still draws, a loss told to `lifecycle`, where the next start reads it; the
    /// processor always does.
    fn health(&self, lifecycle: &Lifecycle) -> Health {
        match self {
            ViewCanvas::Card(card) => card.renderer().report_to(lifecycle),
            ViewCanvas::Processor(_) => Health::Ready,
        }
    }
}

impl ViewPanel {
    /// THE CARD OF THE VIEW ASKED AFTER before a frame is drawn: lost, the processor draws this very frame. The picture
    /// kept of the frames before is let go with the card: where nothing in the view changes no frame is drawn anew, and
    /// the picture kept is a texture of a renderer that is gone with the window it was made for. What is to be said.
    pub(super) fn card_heard(&mut self, world: &World) -> Option<Ask> {
        match self.canvas.health(&world.lifecycle) {
            Health::Ready => None,
            Health::Lost(_) => Some(self.card_let_go()),
        }
    }

    /// The card lost let go, the processor drawing the view from now on; what is to be said of it.
    fn card_let_go(&mut self) -> Ask {
        self.canvas = ViewCanvas::processor(self.threads.clone());
        // what the processor may refuse is not said yet
        self.refused = false;
        Ask::CardLost(Notice::of(&PictureRefused::Card { trouble: CardTrouble::DeviceLost }))
    }

    /// WHAT IS SAID AND DONE OF A PICTURE REFUSED: the first refusal is said, those after it are not. A card lost comes
    /// back with the next start alone: the processor draws the view from the next frame on, and that is said whatever
    /// was refused before it.
    pub(super) fn not_drawn(&mut self, refused: &PictureRefused, world: &World, ctx: &egui::Context) -> Option<Ask> {
        if *refused == (PictureRefused::Card { trouble: CardTrouble::DeviceLost }) {
            // the canvas is let go now, and with it the word of what became of the card
            let _told = self.canvas.health(&world.lifecycle);
            ctx.request_repaint();
            return Some(self.card_let_go());
        }
        let before = std::mem::replace(&mut self.refused, true);
        (!before).then(|| Ask::Say(Notice::of(refused)))
    }
}
