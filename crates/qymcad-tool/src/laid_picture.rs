//! A PICTURE OF WHAT A WORKBENCH LAYS, asked of the program: the shapes and bodies it keeps, the plate they stand on
//! and the marks it lays over them, framed whole from a standard view, drawn off the window's thread by the program's
//! one raster - the picture a workbench puts into a document it writes (the setup sheet of a machining). The one job
//! owned here: the door a workbench asks such a picture through ([`LaidPictures`], [`BenchView::picture`]); the
//! program implements it.

use std::sync::Arc;

use qymcad_phrase::Phrase;
use qymcad_raster::{Framing, OverlayList, Picture, PixelSize};

use crate::{BenchLaid, BenchView};

/// WHAT A PICTURE IS DRAWN OF: what is laid, the marks over it, how it is framed and its size. Equal keys mean equal
/// pictures: the workbench keys it by what it drew it from, as a value derived of the document is keyed.
#[derive(Clone, Debug)]
pub struct LaidPictureAsk {
    /// The key of the picture.
    pub key: u128,
    /// The shapes and bodies, each drawn where it stands, and the plate under them.
    pub laid: BenchLaid,
    /// The marks over them, in the world.
    pub overlays: OverlayList,
    /// How it is framed.
    pub framing: Framing,
    /// The size, pixels.
    pub size: PixelSize,
}

/// A picture asked: drawn, being drawn, or why not.
#[derive(Clone, Debug)]
pub enum LaidPictureSeen {
    /// Drawn.
    Ready(Arc<Picture>),
    /// Being drawn, or a shape of it is: asked again on a later frame.
    Waiting,
    /// Not drawn, in words.
    Refused(Phrase),
}

/// THE DOOR A WORKBENCH ASKS A PICTURE OF WHAT IT LAYS THROUGH: the first ask starts its drawing off the window's
/// thread and answers [`LaidPictureSeen::Waiting`]; an ask of the same key once drawn answers the picture.
pub trait LaidPictures {
    /// The picture `ask` names.
    fn picture(&self, ask: &LaidPictureAsk) -> LaidPictureSeen;
}

impl BenchView<'_> {
    /// The picture `ask` names ([`LaidPictures`]).
    #[must_use]
    pub fn picture(&self, ask: &LaidPictureAsk) -> LaidPictureSeen {
        self.pictures.picture(ask)
    }
}
