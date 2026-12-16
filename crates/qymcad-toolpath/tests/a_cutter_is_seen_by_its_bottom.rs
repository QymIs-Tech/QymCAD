//! A CUTTER AS THE STOCK SEES IT: its bottom at its edge stands as high as the sizes of its kind say, and the outline it
//! is drawn by lies on that bottom.

use qymcad_math::{Angle, Length, tol};
use qymcad_toolpath::{
    Bottom, BullNoseSize, ConeSize, CutterShape, DrillSize, FlatEndMillSize, RoundTipSize, TwistDrillSize,
};

/// A cutter of 6 mm, how high the edge of its bottom stands, and how far from the axis its bottom is level.
struct Seen {
    shape: CutterShape,
    edge: f64,
    level: f64,
}

/// One cutter of every kind.
fn kinds() -> Vec<Seen> {
    let diameter = Length::mm(6.0);
    let flute_length = Length::mm(20.0);
    let round = RoundTipSize { diameter, flutes: 2, flute_length };
    let cone = |included: f64, tip: f64| ConeSize {
        diameter,
        included: Angle::degrees(included),
        tip: Length::mm(tip),
        flutes: 2,
    };
    let drill = TwistDrillSize { diameter, tip_angle: Angle::degrees(118.0), flute_length };
    vec![
        Seen {
            shape: CutterShape::FlatEnd(FlatEndMillSize { diameter, flutes: 2, flute_length }),
            edge: 0.0,
            level: 3.0,
        },
        Seen { shape: CutterShape::BallEnd(round), edge: 3.0, level: 0.0 },
        Seen {
            shape: CutterShape::BullNose(BullNoseSize { size: round, corner: Length::mm(1.0) }),
            edge: 1.0,
            level: 2.0,
        },
        // a cone of 90 deg rises a millimetre a millimetre
        Seen { shape: CutterShape::VBit(cone(90.0, 0.0)), edge: 3.0, level: 0.0 },
        Seen { shape: CutterShape::Chamfer(cone(90.0, 1.0)), edge: 2.5, level: 0.5 },
        // 3 mm over the tangent of 59 deg
        Seen { shape: CutterShape::Drill(DrillSize { size: drill, flutes: 2 }), edge: 1.802_581_857, level: 0.0 },
    ]
}

#[test]
fn the_bottom_of_every_cutter_rises_from_its_level_part_to_its_edge() {
    for Seen { shape, edge, level } in kinds() {
        let cutter = shape.swept();
        assert!((cutter.radius.mm - 3.0).abs() < tol::VALUE, "{shape:?}");
        assert!(cutter.over(level).abs() < tol::VALUE, "{shape:?}: {}", cutter.over(level));
        assert!((cutter.over(3.0) - edge).abs() < tol::VALUE, "{shape:?}: {}", cutter.over(3.0));
        let halfway = cutter.over(f64::midpoint(level, 3.0));
        assert!(if edge > 0.0 { halfway > 0.0 && halfway < edge } else { halfway <= 0.0 }, "{shape:?}: {halfway}");
    }
}

#[test]
fn the_outline_of_every_cutter_goes_from_the_axis_along_its_bottom_up_to_its_height_and_back() {
    for Seen { shape, .. } in kinds() {
        let cutter = shape.swept();
        let outline = cutter.outline(Length::mm(15.0));
        let [first, bottom @ .., up, last] = outline.as_slice() else { panic!("{shape:?}: {outline:?}") };
        assert!(first.x.abs() < tol::VALUE && first.y.abs() < tol::VALUE, "{shape:?}: {first:?}");
        assert!((up.x - 3.0).abs() < tol::VALUE && (up.y - 15.0).abs() < tol::VALUE, "{shape:?}: {up:?}");
        assert!(last.x.abs() < tol::VALUE && (last.y - 15.0).abs() < tol::VALUE, "{shape:?}: {last:?}");
        assert!(bottom.iter().all(|at| (at.y - cutter.over(at.x)).abs() < tol::VALUE), "{shape:?}: {bottom:?}");
        // drawn, it stands off the true bottom by no more than half a hundredth of its corner; a flat and a cone exactly
        let corner = if let Bottom::Rounded { corner } = cutter.bottom { corner.mm } else { 0.0 };
        for pair in outline[..=bottom.len()].windows(2) {
            let [low, high] = [pair[0], pair[1]];
            for share in [0.25, 0.5, 0.75] {
                let chord = low.lerp(high, share);
                let off = (chord.y - cutter.over(chord.x)).abs();
                let length = low.distance(high).max(f64::MIN_POSITIVE);
                // the gap up, seen square to the chord
                let aside = off * (high.x - low.x).abs() / length;
                assert!(aside <= 0.005 * corner + tol::VALUE, "{shape:?}: {aside} off its bottom at {chord:?}");
            }
        }
        assert!(bottom.last().is_some_and(|at| (at.x - 3.0).abs() < tol::VALUE), "{shape:?}: {bottom:?}");
        assert!(outline.windows(2).all(|pair| pair[0].y <= pair[1].y + tol::VALUE), "{shape:?}: {outline:?}");
    }
}
