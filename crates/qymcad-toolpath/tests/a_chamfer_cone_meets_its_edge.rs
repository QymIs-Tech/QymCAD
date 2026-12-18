//! A CHAMFER CONE MEETS ITS EDGE: over a table of cones (60, 90 and 120 deg, sharp and with a flat point), widths and
//! offsets of the point, the cut a chamfer asks puts the flank of the cone at the top the width asked in from the edge,
//! and at the wall at the foot of the chamfer, the point the offset asked under that foot; a chamfer as wide as the
//! flanks of the cone is cut, and a hair wider refused.

use qymcad_math::Length;
use qymcad_toolpath::{ChamferAsk, ChamferCut, ConeSize};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// How close a flank stands to where it is asked, mm.
const NEAR: f64 = 1e-9;

/// How far from its axis the flank of `cone` stands `height` above its point.
fn flank_at(cone: ConeSize, height: f64) -> f64 {
    cone.tip.mm / 2.0 + height / kit::rise(cone)
}

/// A chamfer of `width`, the point `tip_offset` under its foot, mm.
#[derive(Clone, Copy)]
struct Asked {
    width: f64,
    tip_offset: f64,
}

fn asked(sizes: Asked) -> ChamferAsk {
    ChamferAsk { width: Length::mm(sizes.width), tip_offset: Length::mm(sizes.tip_offset) }
}

#[test]
fn the_flank_stands_the_width_in_at_the_top_and_at_the_wall_the_offset_above_the_point() {
    for degrees in [60.0, 90.0, 120.0] {
        for tip in [0.0, 0.5] {
            for width in [0.2, 1.0, 1.7] {
                for tip_offset in [0.0, 0.3] {
                    let cone = ConeSize { tip: Length::mm(tip), ..kit::cone(degrees) };
                    let what =
                        format!("{degrees} deg, a point {tip} across, {width} wide, the point {tip_offset} under");
                    let cut: ChamferCut = match cone.chamfer(asked(Asked { width, tip_offset })) {
                        Ok(cut) => cut,
                        Err(refusal) => panic!("{what}: refused {refusal:?}"),
                    };
                    let at_top = flank_at(cone, cut.depth.mm) - cut.off.mm;
                    assert!((at_top - width).abs() < NEAR, "{what}: the flank {at_top} in from the edge at the top");
                    let at_wall = (cut.off.mm - cone.tip.mm / 2.0) * kit::rise(cone);
                    assert!((at_wall - tip_offset).abs() < NEAR, "{what}: the flank meets the wall {at_wall} up");
                    let foot = cut.depth.mm - tip_offset;
                    assert!(
                        (foot - width * kit::rise(cone)).abs() < NEAR,
                        "{what}: the foot of the chamfer {foot} deep"
                    );
                }
            }
        }
    }
}

#[test]
fn a_chamfer_as_wide_as_the_flank_is_cut_and_a_hair_wider_is_refused() {
    for degrees in [60.0, 90.0, 120.0] {
        let cone = kit::cone(degrees);
        let whole = cone.flank().mm / kit::rise(cone);
        assert!(
            cone.chamfer(asked(Asked { width: whole, tip_offset: 0.0 })).is_ok(),
            "{degrees} deg: the whole flank refused"
        );
        assert!(
            cone.chamfer(asked(Asked { width: whole + 0.01, tip_offset: 0.0 })).is_err(),
            "{degrees} deg: past the flank cut"
        );
    }
}
