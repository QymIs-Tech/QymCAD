//! THE PICTURE OF THE VIEW A CHECK LOOKS AT: drawn by the raster from the scene the window shows (the program's door
//! for checks), turned into PNG by the raster's own encoder ([`Picture::png`]) and written under the home of the
//! check, where a person opens it.

use std::path::{Path, PathBuf};

use qymcad_raster::{Picture, PixelSize};

use crate::driver::Driver;
use crate::error::DriverError;

/// The size of the pictures a check draws, pixels: big enough to tell a hole from a fillet by eye, small enough that
/// a picture after every step of a chain costs little.
pub const CHECK_PICTURE: PixelSize = PixelSize { width: 640, height: 400 };

/// The folder of the home of a check the pictures are written in.
const PICTURES: &str = "pictures";

impl Driver {
    /// DRAW THE VIEW AND WRITE IT AS PNG under the home of the check as `<name>.png`; the path written is answered.
    ///
    /// # Errors
    /// [`DriverError::Picture`] when the raster refuses the picture or its encoding; [`DriverError::Folder`] when the
    /// file cannot be written.
    pub fn save_picture(&mut self, name: &str) -> Result<PathBuf, DriverError> {
        let folder = self.home().file(PICTURES);
        self.write_picture(&folder, name)
    }

    /// DRAW THE VIEW AND WRITE IT AS PNG into `folder` as `<name>.png`, the folder made where it is missing; the path
    /// written is answered.
    ///
    /// # Errors
    /// [`DriverError::Picture`] when the raster refuses the picture or its encoding; [`DriverError::Folder`] when the
    /// folder or the file cannot be written.
    pub fn write_picture(&mut self, folder: &Path, name: &str) -> Result<PathBuf, DriverError> {
        let picture = self.picture(CHECK_PICTURE)?;
        let png = picture.png().map_err(|refused| DriverError::Picture { refused })?;
        std::fs::create_dir_all(folder)
            .map_err(|error| DriverError::Folder { path: folder.to_path_buf(), kind: error.kind() })?;
        let path = folder.join(format!("{name}.png"));
        std::fs::write(&path, png).map_err(|error| DriverError::Folder { path: path.clone(), kind: error.kind() })?;
        Ok(path)
    }
}

/// WHETHER A PICTURE IS ONE COLOUR all over: a view that drew nothing of a scene that shows something.
#[must_use]
pub fn blank(picture: &Picture) -> bool {
    let mut pixels = picture.pixels().iter();
    let Some(first) = pixels.next() else { return true };
    pixels.all(|pixel| pixel == first)
}
