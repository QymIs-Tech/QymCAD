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

/// How far a channel of a pixel may stand from that of the colour of a role and still be drawn in it: the edges of a
/// line drawn smooth mix it with what lies behind.
const NEAR_COLOUR: u8 = 24;

impl Driver {
    /// THE COLOUR OF `role` in the scheme the program draws with ([`qymcad::harness::Harness::palette`]).
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program has quit.
    pub fn role_colour(&self, role: qymcad_scheme::Role) -> Result<egui::Color32, DriverError> {
        let rgb = self.harness().palette().map(|palette| palette.colour(role)).ok_or(DriverError::NotRunning)?;
        Ok(egui::Color32::from_rgb(rgb.r, rgb.g, rgb.b))
    }

    /// THE PIXELS OF THE PICTURE OF THE VIEW NEAR THE COLOUR OF ANY OF `roles` ([`CHECK_PICTURE`]): the moves of a
    /// path, the marks of a place drawn in them.
    ///
    /// # Errors
    /// [`DriverError::Picture`] when the raster refuses the picture.
    pub fn pixels_of(&mut self, roles: &[qymcad_scheme::Role]) -> Result<usize, DriverError> {
        let colours = roles.iter().map(|role| self.role_colour(*role)).collect::<Result<Vec<_>, _>>()?;
        let picture = self.picture(CHECK_PICTURE)?;
        let near = |a: u8, b: u8| a.abs_diff(b) <= NEAR_COLOUR;
        let drawn =
            |p: &qymcad_raster::Rgba8| colours.iter().any(|c| near(p.r, c.r()) && near(p.g, c.g()) && near(p.b, c.b()));
        Ok(picture.pixels().iter().filter(|p| drawn(p)).count())
    }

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
