//! The buttons of the rows of the lists of the panels, pressed as a person presses them: found by the words the row
//! shows and the glyph of the button on its line.

use egui::Pos2;

use crate::driver::Driver;
use crate::error::DriverError;

/// A button of a row of a list: the words the row shows and the glyph of the button.
#[derive(Clone, Copy, Debug)]
pub struct RowButton<'a> {
    /// The words of the row.
    pub words: &'a str,
    /// The glyph of its button.
    pub glyph: &'a str,
}

impl Driver {
    /// THE BUTTON SHOWING `glyph` ON THE LINE OF A ROW whose words stand at `row`, right of them: the cross, the swap
    /// of a row of a list of a panel, the one standing on that row's line and not on a neighbour's.
    #[must_use]
    pub fn button_on_row(&self, row: Pos2, glyph: &str) -> Option<Pos2> {
        self.harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.label.as_deref() == Some(glyph))
            .filter_map(|node| node.bounds)
            .find(|rect| rect.center().x > row.x && (rect.center().y - row.y).abs() < rect.height())
            .map(|rect| rect.center())
    }

    /// THE BUTTON OF THE ROW SHOWING ITS WORDS PRESSED, the program let come to rest: of the widgets showing them (a
    /// title, the path bar, a card may show them too), the one with that button on its line.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no row of those words has the button.
    pub fn press_row_button(&mut self, button: RowButton<'_>) -> Result<(), DriverError> {
        let rows = self.widgets(button.words).into_iter().filter_map(|node| node.bounds);
        let at = rows.map(|row| row.center()).find_map(|row| self.button_on_row(row, button.glyph));
        let at = at.ok_or_else(|| DriverError::NoSuchWords { words: button.words.to_owned() })?;
        self.click(at)?;
        self.settle()
    }
}
