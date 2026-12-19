//! THE FIGURE OF A PROFILE ROW: each part filled as its outline mirrored about one upright axis, the widths of the
//! parts in the proportion told - a shank narrower than the flutes and the holder under and over it is drawn
//! narrower, not bridged - the whole inside the panel; a figure with no width paints nothing.
//!
//! A module of `tests/declared.rs`: it draws a card of one profile row in the window of that target ([`Bench`]).

use egui::epaint::Mesh;
use qymcad_math::Point2;
use qymcad_tool::{ProfileLook, ProfilePart, ProfileRow};

use super::*;

/// A part of the figure upright: as wide from its axis as `half`, from `from` to `to` high.
#[derive(Clone, Copy)]
struct Upright {
    half: f64,
    from: f64,
    to: f64,
}

impl Upright {
    /// The part, drawn in the look `look`.
    fn part(self, look: ProfileLook) -> ProfilePart {
        let Upright { half, from, to } = self;
        let outline = vec![
            Point2 { x: 0.0, y: from },
            Point2 { x: half, y: from },
            Point2 { x: half, y: to },
            Point2 { x: 0.0, y: to },
        ];
        ProfilePart { outline, look }
    }
}

/// The meshes painted by a card of the one row `row`, and the room the panel had.
fn meshes_of(row: ProfileRow) -> Vec<Mesh> {
    let mut bench = Bench::new();
    bench.card = DeclaredCard { title: Phrase::new(key!("card-title")), rows: vec![UiRow::Profile(row)] };
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, bench.screen)), ..RawInput::default() };
    let output = bench.ctx.clone().run_ui(input, |ui| {
        let look = DeclaredLook {
            words: &bench.words,
            palette: &bench.palette,
            values: &Values,
            completion: Completion::Not,
            icons: &GearIcons,
            pointed: None,
            selected: &[],
            renaming: None,
            pictures: None,
        };
        let _answered = declared_card(ui, &bench.card, &look, &mut bench.state);
    });
    output.shapes.into_iter().filter_map(|clipped| meshes(clipped.shape)).flatten().collect()
}

/// The meshes of `shape`, of a mesh or of a list of shapes.
fn meshes(shape: Shape) -> Option<Vec<Mesh>> {
    match shape {
        Shape::Mesh(mesh) => Some(vec![std::sync::Arc::unwrap_or_clone(mesh)]),
        Shape::Vec(inner) => Some(inner.into_iter().filter_map(meshes).flatten().collect()),
        Shape::Noop
        | Shape::Circle(_)
        | Shape::Ellipse(_)
        | Shape::LineSegment { .. }
        | Shape::Path(_)
        | Shape::Rect(_)
        | Shape::Text(_)
        | Shape::QuadraticBezier(_)
        | Shape::CubicBezier(_)
        | Shape::Callback(_) => None,
    }
}

/// How wide a mesh is painted across, points.
fn across(mesh: &Mesh) -> f32 {
    let xs = mesh.vertices.iter().map(|vertex| vertex.pos.x);
    xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min)
}

#[test]
fn every_part_of_a_figure_is_filled_mirrored_about_one_axis_in_the_widths_told_inside_the_panel() {
    let parts = vec![
        Upright { half: 3.0, from: 0.0, to: 20.0 }.part(ProfileLook::Working),
        Upright { half: 2.0, from: 20.0, to: 40.0 }.part(ProfileLook::Plain),
        Upright { half: 10.0, from: 40.0, to: 60.0 }.part(ProfileLook::Holding),
    ];
    let drawn: Vec<Mesh> =
        meshes_of(ProfileRow { parts: parts.clone() }).into_iter().filter(|mesh| mesh.vertices.len() == 12).collect();
    assert_eq!(drawn.len(), parts.len(), "one fill a part, three bands of four corners each");
    let middle = |mesh: &Mesh| {
        let xs = mesh.vertices.iter().map(|vertex| vertex.pos.x);
        f32::midpoint(xs.clone().fold(f32::MIN, f32::max), xs.fold(f32::MAX, f32::min))
    };
    let axis = drawn.first().map(middle).expect("a part");
    let mut told_parts = parts.iter();
    for mesh in &drawn {
        let part = told_parts.next().expect("a part for every fill");
        assert!((middle(mesh) - axis).abs() < 0.01, "{:?} stands off the axis", part.look);
        let told = part.outline.iter().map(|at| at.x).fold(0.0, f64::max) / 10.0;
        let painted = f64::from(across(mesh) / drawn.last().map(across).expect("the holder"));
        assert!((painted - told).abs() < 0.01, "{:?}: {painted} of the holder's width, told {told}", part.look);
        let inside = mesh.vertices.iter().all(|vertex| Rect::from_min_size(Pos2::ZERO, SCREEN).contains(vertex.pos));
        assert!(inside, "{:?} is painted outside the window", part.look);
    }
}

#[test]
fn a_figure_with_no_width_paints_no_fill() {
    let flat = ProfileRow { parts: vec![Upright { half: 0.0, from: 0.0, to: 20.0 }.part(ProfileLook::Working)] };
    let none = ProfileRow { parts: Vec::new() };
    for row in [flat, none] {
        assert!(meshes_of(row.clone()).iter().all(|mesh| mesh.vertices.len() != 12), "{row:?} is filled");
    }
}
