//! The parameters of the document typed as a person types them, in the window of the parameters standing open: one
//! added in the empty row Add opens, one given another formula in its own row.

use egui::Rect;
use qymcad::harness::SeenNode;
use qymcad_phrase::key;

use crate::driver::Driver;
use crate::error::DriverError;

/// How far apart two fields stand and still count as one row of the table, points.
const SAME_ROW: f32 = 2.0;

/// A parameter as it is typed: its name and its formula.
#[derive(Clone, Copy, Debug)]
pub struct ParamTyped<'a> {
    /// The name.
    pub name: &'a str,
    /// The formula: a number, or an expression over other names.
    pub formula: &'a str,
}

/// The two fields of a row of the window.
#[derive(Clone, Copy, Debug)]
pub struct ParamFields {
    /// The field of the name.
    pub name: Rect,
    /// The field of the formula, right of it.
    pub formula: Rect,
}

impl ParamFields {
    /// Whether what stands at `at` is on the row of these fields.
    #[must_use]
    pub fn on_row(&self, at: Rect) -> bool {
        row_of(self.name)(at)
    }
}

/// Whether a thing stands on the row of the field `field`.
fn row_of(field: Rect) -> impl Fn(Rect) -> bool {
    move |at| (at.center().y - field.center().y).abs() < SAME_ROW
}

/// A field of the window: what it shows and where.
struct Shown {
    text: String,
    at: Rect,
}

/// The two fields of one row.
struct Row<'a> {
    name: &'a Shown,
    formula: &'a Shown,
}

impl Row<'_> {
    /// Where they stand.
    fn fields(&self) -> ParamFields {
        ParamFields { name: self.name.at, formula: self.formula.at }
    }
}

/// The rows among `fields`: every two fields standing alone on one line, the name left of the formula.
fn rows(fields: &[Shown]) -> Vec<Row<'_>> {
    let mut rows = Vec::new();
    for name in fields {
        let on_row = row_of(name.at);
        let line = |field: &&Shown| on_row(field.at);
        let mut on_line: Vec<&Shown> = fields.iter().filter(line).collect();
        on_line.sort_by(|a, b| a.at.left().total_cmp(&b.at.left()));
        if let [first, second] = on_line.as_slice()
            && std::ptr::eq(*first, name)
        {
            rows.push(Row { name: first, formula: second });
        }
    }
    rows
}

impl Driver {
    /// The fields of text standing in the window of the parameters; none when it is not open.
    fn param_window_fields(&self) -> Vec<Shown> {
        let Some(window) = self.window(&self.say(key!("win-params"))) else { return Vec::new() };
        let shown = |node: &SeenNode| Some(Shown { text: node.value.clone().unwrap_or_default(), at: node.bounds? });
        self.text_fields_in(window).filter_map(shown).collect()
    }

    /// THE EMPTY ROW ADD OPENED in the window of the parameters: the row whose name and formula are both empty.
    #[must_use]
    pub fn param_draft(&self) -> Option<ParamFields> {
        let fields = self.param_window_fields();
        let empty = |row: &Row<'_>| row.name.text.is_empty() && row.formula.text.is_empty();
        rows(&fields).iter().find(|row| empty(row)).map(Row::fields)
    }

    /// A PARAMETER ADDED in the window of the parameters: Add pressed, the name and the formula typed into the row it
    /// opens, each given by Enter.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the window is not open or Add opened no empty row.
    pub fn add_param(&mut self, param: &ParamTyped<'_>) -> Result<(), DriverError> {
        self.press(key!("win-add-param"))?;
        let words = self.say(key!("win-add-param"));
        let fields = self.param_draft().ok_or(DriverError::NoSuchWords { words })?;
        self.type_at(fields.name, param.name)?;
        self.type_at(fields.formula, param.formula)?;
        self.settle()
    }

    /// THE PARAMETER of the name given another formula in its row of the window of the parameters, given by Enter.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no row of the window shows the name.
    pub fn type_param(&mut self, param: &ParamTyped<'_>) -> Result<(), DriverError> {
        let fields = self.param_window_fields();
        let row = rows(&fields).iter().find(|row| row.name.text == param.name).map(Row::fields);
        let row = row.ok_or_else(|| DriverError::NoSuchWords { words: param.name.to_owned() })?;
        self.type_at(row.formula, param.formula)?;
        self.settle()
    }

    /// `text` typed over what the field at `field` shows and given by Enter.
    fn type_at(&mut self, field: Rect, text: &str) -> Result<(), DriverError> {
        self.type_over(field, text)?;
        self.enter()
    }
}
