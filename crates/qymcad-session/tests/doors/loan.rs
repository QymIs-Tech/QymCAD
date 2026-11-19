//! The view a tool borrows: whatever the tool shows meanwhile, giving it back returns the view from before the tool.

use qymcad_session::{Lent, ViewLoan};
use qymcad_view::View;

use crate::bench::Bench;

/// Every first loan, followed by a second one, gives back exactly the view from before the first; giving back twice
/// gives nothing; a sketch with no plane (one taken back) lends nothing and leaves the view.
#[test]
fn a_view_lent_to_a_tool_comes_back_as_it_was() {
    let mut bench = Bench::new("loan");
    let sketch = bench.sketch();
    bench.square(sketch, 10.0);
    bench.settle();
    let before = bench.session.read().view().view;
    for first in [ViewLoan::Borrow, ViewLoan::SheetOf(sketch)] {
        assert_eq!(bench.session.lend_view(first), Lent::Borrowed, "{first:?}");
        if first != ViewLoan::Borrow {
            assert!(matches!(bench.session.read().view().view, View::Flat(_)), "the sheet is shown flat");
        }
        assert_eq!(bench.session.lend_view(ViewLoan::SheetOf(sketch)), Lent::Borrowed);
        assert_eq!(bench.session.lend_view(ViewLoan::GiveBack), Lent::GivenBack);
        assert_eq!(bench.session.read().view().view, before, "after {first:?}");
        assert_eq!(bench.session.lend_view(ViewLoan::GiveBack), Lent::NothingLent);
    }
    let gone = bench.sketch();
    let _undone = bench.session.undo();
    bench.settle();
    assert_eq!(bench.session.lend_view(ViewLoan::SheetOf(gone)), Lent::NoSheet { sketch: gone });
    assert_eq!(bench.session.read().view().view, before);
    assert!(bench.session.read().view().kept.is_empty(), "nothing put aside");
}

/// What the sheet of `sketch` shows once the sketch is entered: whether every point of `rim` stands in the viewport,
/// and its scale.
struct Entered {
    /// Every point asked stands on screen.
    whole: bool,
    /// The scale of the sheet, px/mm.
    scale: f64,
}

/// Enters `sketch` and reads its sheet against `rim`.
fn entered(bench: &mut Bench, sketch: qymcad_doc::Id<qymcad_doc::SketchRec>, rim: &[qymcad_math::Point2]) -> Entered {
    let _entered = bench.session.sketch_scope(qymcad_session::SketchScopeChange::Enter(sketch));
    bench.settle();
    let View::Flat(sheet) = bench.session.read().view().view else { panic!("GUARD: the sketch is shown on its sheet") };
    let whole = rim.iter().all(|p| sheet.viewport.contains(sheet.project(*p)));
    Entered { whole, scale: sheet.scale.px_per_mm }
}

/// The eight points of the rim of a circle about `centre` of `radius`.
fn rim_of(centre: qymcad_math::Point2, radius: f64) -> Vec<qymcad_math::Point2> {
    (0..8)
        .map(|k| {
            let angle = std::f64::consts::FRAC_PI_4 * f64::from(k);
            qymcad_math::Point2 { x: centre.x + radius * angle.cos(), y: centre.y + radius * angle.sin() }
        })
        .collect()
}

/// A SKETCH ENTERED SHOWS ITS CIRCLES WHOLE, AND A SMALL FIGURE NOT BLOWN UP: a circle of radius 150 about (60, 40) -
/// the sketch entered shows all of its rim; a circle of radius 10 about the origin with a line across it from (-20, 0)
/// to (20, 0) - shown whole at 4 px/mm at the most, as an empty sketch opens. Reported behaviour: entering a sketch
/// with a circle the view went to its centre point, not to the circle, and a circle of 10 mm filled the screen.
#[test]
fn a_sketch_entered_shows_its_circles_whole_and_a_small_figure_not_blown_up() {
    let mut faults = Vec::new();
    let mut bench = Bench::new("sketch-entered-whole");
    let big = bench.sketch();
    let centre = qymcad_math::Point2 { x: 60.0, y: 40.0 };
    bench.circle(big, crate::bench::Circle { centre, radius: 150.0 });
    bench.settle();
    if !entered(&mut bench, big, &rim_of(centre, 150.0)).whole {
        faults.push("the circle of radius 150 is not shown whole".to_owned());
    }
    let _left = bench.session.sketch_scope(qymcad_session::SketchScopeChange::Leave);
    bench.settle();
    let small = bench.sketch();
    bench.circle(small, crate::bench::Circle { centre: qymcad_math::Point2::ORIGIN, radius: 10.0 });
    let across = qymcad_ops::LineBy {
        from: qymcad_ops::Spot::At(qymcad_math::Point2 { x: -20.0, y: 0.0 }),
        to: qymcad_ops::Spot::At(qymcad_math::Point2 { x: 20.0, y: 0.0 }),
    };
    let _line = bench.draw(small, qymcad_ops::Shape::Line(across));
    bench.settle();
    let shown = entered(&mut bench, small, &rim_of(qymcad_math::Point2::ORIGIN, 10.0));
    if !shown.whole || shown.scale > 4.0 + 1e-9 {
        faults.push(format!("the small figure shown whole {} at {} px/mm", shown.whole, shown.scale));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
