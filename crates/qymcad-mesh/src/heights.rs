//! A field of heights made a closed mesh: what is left of a block of material cut from above, drawn. The one job owned
//! here: level places merged into rectangles, the steps between places into walls, every field closed down to its
//! bottom by itself, so a field is laid with no look at the ones beside it.

use qymcad_math::{Point2, Point3};
use qymcad_value::{CellSide, real};

use crate::{Mesh, MeshRefusal, Triangle};

/// A FIELD OF HEIGHTS: one for every square cell of a grid, over a common bottom. A cell at the bottom holds nothing:
/// the field is open through there.
#[derive(Clone, Copy, Debug)]
pub struct HeightField<'a> {
    /// The heights row by row, [`HeightField::stride`] a row; one missing or no number stands at the bottom.
    pub heights: &'a [f32],
    /// How many heights are kept a row, those past [`HeightField::columns`] not read.
    pub stride: usize,
    /// The cells along X.
    pub columns: usize,
    /// The cells along Y.
    pub rows: usize,
    /// The side of a cell.
    pub cell: CellSide,
    /// The lower corner of the first cell.
    pub corner: Point2,
    /// Where the field ends: a cell of the last column or row reaching past it is drawn up to there.
    pub far: Point2,
    /// The bottom.
    pub bottom: f32,
}

/// A cell of the field by its column and row.
#[derive(Clone, Copy, Debug)]
struct Cell {
    column: usize,
    row: usize,
}

/// A rectangle of cells: from a column and a row up to others, these not among them.
#[derive(Clone, Copy, Debug)]
struct Cells {
    left: usize,
    right: usize,
    low: usize,
    high: usize,
}

/// The heights on the two sides of a line of the grid, looking along it.
#[derive(Clone, Copy, Debug)]
struct Step {
    left: f32,
    right: f32,
}

/// A piece of a line of the grid with one step all along it, from its start to its finish.
#[derive(Clone, Copy, Debug)]
struct Wall {
    start: Point2,
    finish: Point2,
    step: Step,
}

/// Cells of a side of the grid that stand one after another, the last not among them, and the step beside them.
#[derive(Clone, Copy, Debug)]
struct Run {
    from: usize,
    past: usize,
    step: Step,
}

/// The corners and the triangles written so far.
#[derive(Default)]
struct Faces {
    verts: Vec<Point3>,
    triangles: Vec<Triangle>,
}

impl Faces {
    /// Four corners in turn, counter-clockwise seen from outside.
    fn quad(&mut self, corners: [Point3; 4]) -> Result<(), MeshRefusal> {
        let count = self.verts.len();
        let first = u32::try_from(count).map_err(|_| MeshRefusal::TooManyVertices { count })?;
        self.verts.extend(corners);
        self.triangles.push(Triangle::from([first, first + 1, first + 2]));
        self.triangles.push(Triangle::from([first, first + 2, first + 3]));
        Ok(())
    }

    /// A wall, its face to the lower side: walked from its start on the height of the right and back on that of the
    /// left, it turns over by itself where the left is the lower.
    fn wall(&mut self, wall: Wall) -> Result<(), MeshRefusal> {
        let Wall { start, finish, step: Step { left, right } } = wall;
        self.quad([raised(start, right), raised(finish, right), raised(finish, left), raised(start, left)])
    }
}

impl Step {
    /// Whether both sides stand at one height, to the bit.
    fn is_level(self) -> bool {
        self.left.total_cmp(&self.right).is_eq()
    }

    /// Whether two steps are one, to the bit.
    fn same(self, other: Step) -> bool {
        self.left.total_cmp(&other.left).is_eq() && self.right.total_cmp(&other.right).is_eq()
    }
}

/// The point over `at` at the height `z`.
fn raised(at: Point2, z: f32) -> Point3 {
    Point3::at(at, f64::from(z))
}

/// The runs of one step along `count` cells, those with no step between their sides left out.
fn runs(count: usize, step: impl Fn(usize) -> Step) -> Vec<Run> {
    let mut found: Vec<Run> = Vec::new();
    for at in 0..count {
        let own = step(at);
        match found.last_mut() {
            Some(last) if last.step.same(own) => last.past = at + 1,
            _ => found.push(Run { from: at, past: at + 1, step: own }),
        }
    }
    found.retain(|run| !run.step.is_level());
    found
}

impl Mesh {
    /// A FIELD OF HEIGHTS as a closed mesh: its tops and its floor in rectangles of level cells, a wall at every step
    /// and around the field down to its bottom, each facing out. Fields laid side by side each close by themselves:
    /// one of them changed is laid again alone. A field with every cell at the bottom is a mesh with no triangle.
    ///
    /// The surface closes with no gap, but its rectangles meet along parts of their sides and share no corner: it is
    /// made to be drawn and measured, not to be read by the sides its triangles share.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal`] for a height or a corner past where a mesh reaches, or more corners than it counts.
    pub fn of_heights(field: &HeightField<'_>) -> Result<Mesh, MeshRefusal> {
        let mut faces = Faces::default();
        let solid = |at: Cell| Some(field.at(at)).filter(|height| *height > field.bottom);
        for cells in field.rectangles(solid) {
            let top = field.at(Cell { column: cells.left, row: cells.low });
            faces.quad(field.corners(cells).map(|at| raised(at, top)))?;
        }
        for cells in field.rectangles(|at| solid(at).map(|_| field.bottom)) {
            let [a, b, c, d] = field.corners(cells).map(|at| raised(at, field.bottom));
            faces.quad([a, d, c, b])?;
        }
        for wall in field.walls() {
            faces.wall(wall)?;
        }
        Mesh::new(faces.verts, faces.triangles)
    }
}

impl HeightField<'_> {
    /// The height over a cell; the bottom for one off the field.
    fn at(&self, at: Cell) -> f32 {
        let Cell { column, row } = at;
        if column >= self.columns || row >= self.rows {
            return self.bottom;
        }
        self.heights.get(row * self.stride + column).copied().unwrap_or(self.bottom).max(self.bottom)
    }

    /// The X of the line before the column `column`.
    fn x(&self, column: usize) -> f64 {
        (self.corner.x + real(column) * self.cell.size()).min(self.far.x)
    }

    /// The Y of the line before the row `row`.
    fn y(&self, row: usize) -> f64 {
        (self.corner.y + real(row) * self.cell.size()).min(self.far.y)
    }

    /// The cells `height` answers one height for, in rectangles as long and then as high as they go; a cell it answers
    /// none for is in no rectangle.
    fn rectangles(&self, height: impl Fn(Cell) -> Option<f32>) -> Vec<Cells> {
        let columns = self.columns;
        // what is left to take: a cell taken answers nothing
        let mut left_over: Vec<Option<f32>> = (0..columns * self.rows)
            .map(|place| height(Cell { column: place % columns, row: place / columns }))
            .collect();
        let mut found = Vec::new();
        for place in 0..left_over.len() {
            let Some(own) = left_over.get(place).copied().flatten() else { continue };
            let same = |held: &Option<f32>| held.is_some_and(|held| held.total_cmp(&own).is_eq());
            let low = place / columns;
            let left = place % columns;
            let row_from = |row: usize| left_over.get(row * columns + left..(row + 1) * columns).unwrap_or_default();
            let wide = row_from(low).iter().take_while(|held| same(held)).count();
            let whole = |row: &usize| row_from(*row).iter().take(wide).all(same);
            let high = low + (low..self.rows).take_while(whole).count();
            for row in low..high {
                let from = row * columns + left;
                left_over.iter_mut().skip(from).take(wide).for_each(|held| *held = None);
            }
            found.push(Cells { left, right: left + wide, low, high });
        }
        found
    }

    /// The corners of a rectangle of cells, counter-clockwise from above.
    fn corners(&self, cells: Cells) -> [Point2; 4] {
        let low = self.y(cells.low);
        let high = self.y(cells.high);
        let left = self.x(cells.left);
        let right = self.x(cells.right);
        [
            Point2 { x: left, y: low },
            Point2 { x: right, y: low },
            Point2 { x: right, y: high },
            Point2 { x: left, y: high },
        ]
    }

    /// Every wall: along the lines between columns, up, then along the lines between rows, to the right.
    fn walls(&self) -> Vec<Wall> {
        let mut found = Vec::new();
        for line in 0..=self.columns {
            let before = line.checked_sub(1);
            let step = |row: usize| Step {
                left: before.map_or(self.bottom, |column| self.at(Cell { column, row })),
                right: self.at(Cell { column: line, row }),
            };
            let at = |row: usize| Point2 { x: self.x(line), y: self.y(row) };
            found.extend(runs(self.rows, step).into_iter().map(|run| Wall {
                start: at(run.from),
                finish: at(run.past),
                step: run.step,
            }));
        }
        for line in 0..=self.rows {
            let before = line.checked_sub(1);
            let step = |column: usize| Step {
                left: self.at(Cell { column, row: line }),
                right: before.map_or(self.bottom, |row| self.at(Cell { column, row })),
            };
            let at = |column: usize| Point2 { x: self.x(column), y: self.y(line) };
            found.extend(runs(self.columns, step).into_iter().map(|run| Wall {
                start: at(run.from),
                finish: at(run.past),
                step: run.step,
            }));
        }
        found
    }
}
