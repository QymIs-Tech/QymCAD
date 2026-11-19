//! THE NUMBERS THE 3D VIEW IS DRAWN WITH: the floor, the shading of ghosts and of the selection, the widths of the
//! edges and the lift of a line towards the eye. The one job owned here: name each number once, with the reason that
//! chose it, so the processor's raster and the graphics card read the same value and their pictures agree.

/// The numbers of the floor: the grid of the plane Z = 0 and the world axes, round what is looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloorNumbers {
    /// The finest step of the grid, mm, before it is made coarser: its lines 9 to 45 points apart at the target.
    pub first_step_mm: f64,
    /// The closest the lines of the finest level stand at the target, points.
    pub step_floor_points: f64,
    /// Each level of the grid is this many times coarser than the one before.
    pub level_ratio: f64,
    /// How many levels of the grid.
    pub levels: u32,
    /// The width of a line of the grid, logical points.
    pub line_points: f64,
    /// The width of the axes X and Y on the floor, logical points.
    pub axis_points: f64,
    /// The width of the Z axis, logical points.
    pub axis_z_points: f64,
    /// A level of the grid is gone at this many points between its lines. At 9 and 18 the levels far off stood so
    /// close the floor read as a ripple; at 12 and 30 they do not.
    pub fade_gone_points: f64,
    /// A level of the grid is whole at this many points between its lines; see [`FloorNumbers::fade_gone_points`].
    pub fade_whole_points: f64,
    /// The grid fades out as the ray comes within this sine of level (0.7 deg): there a pixel spans more of the plane
    /// than any level can show.
    pub grazing: f64,
    /// The axes X and Y fade in from level over this sine.
    pub axis_level: f64,
    /// How far the floor reaches, in half diagonals of the view at the target; the axes X and Y go on to twice as far.
    pub reach: f64,
    /// The grid is whole to this share of the floor's reach and gone at it.
    pub whole_to: f64,
    /// The Z axis is gone at this share of the floor's reach, about a third of the frame: standing up the whole reach
    /// it ran to the top of the frame.
    pub z_reach: f64,
    /// The coverage of the finest lines: quieter than the coarser ones.
    pub minor_alpha: f32,
    /// The coverage of the coarser lines.
    pub major_alpha: f32,
}

/// The numbers of the shading of a body beyond its light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadeNumbers {
    /// A selected body is lifted this share of the way towards the palette's brightest colour after its light: it
    /// reads as taken whole, unlike the orange of a selected face.
    pub hot_lift: f32,
    /// A ghost keeps this share of its own lit colour; the rest is the colour the scheme leads ghosts towards
    /// (darkness on a dark canvas, the canvas itself on a light one).
    pub ghost_own: f32,
}

/// The numbers of the lines in the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineNumbers {
    /// A line in the model is brought this many pixels' worth towards the eye before its depth is compared: an edge
    /// lies exactly where its two faces meet, and without the lift every other pixel of it lost the depth test to
    /// them.
    pub lift_px: f64,
    /// The width of an edge with nothing marked on it, logical points.
    pub edge_points: f64,
    /// The width of a picked edge, logical points: thick enough to be told from its neighbours at a glance.
    pub picked_edge_points: f64,
}

/// The numbers of the depth test of the overlays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthNumbers {
    /// A fill of a face lies on the face's own triangles: its depth equals theirs up to the rounding of `f32`, and it
    /// is taken as standing in front within this share of it.
    pub fill_slack: f32,
}

/// Every number the 3D view is drawn with that both renderers read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewNumbers {
    /// The floor.
    pub floor: FloorNumbers,
    /// The shading.
    pub shade: ShadeNumbers,
    /// The lines.
    pub lines: LineNumbers,
    /// The depth test of the overlays.
    pub depth: DepthNumbers,
}

/// THE NUMBERS OF THE 3D VIEW, read by the processor's raster and by the graphics card.
pub const VIEW_NUMBERS: ViewNumbers = ViewNumbers {
    floor: FloorNumbers {
        first_step_mm: 10.0,
        step_floor_points: 9.0,
        level_ratio: 5.0,
        levels: 4,
        line_points: 1.0,
        axis_points: 1.6,
        axis_z_points: 1.8,
        fade_gone_points: 12.0,
        fade_whole_points: 30.0,
        grazing: 0.012,
        axis_level: 0.01,
        reach: 3.0,
        whole_to: 0.35,
        z_reach: 0.15,
        minor_alpha: 170.0 / 255.0,
        major_alpha: 230.0 / 255.0,
    },
    shade: ShadeNumbers { hot_lift: 0.4, ghost_own: 0.25 },
    lines: LineNumbers { lift_px: 1.5, edge_points: 1.0, picked_edge_points: 2.6 },
    depth: DepthNumbers { fill_slack: 1e-5 },
};
