//! A SETUP CUT FROM THE BOTTOM: its stock grows toward the spindle under the part, its zero stands on the bottom of the
//! stock as the part turned over shows it, and its Z runs up from there.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, brought, span};
use qymcad_cam::{Margins, MarginsAsked, Setup, SetupSide, Stock, ZeroAt};
use qymcad_math::{Length, Point3, Vec3, tol};

#[test]
fn a_setup_from_the_bottom_stands_its_zero_on_the_bottom_of_the_stock_turned_over() {
    let part = span(Point3::ORIGIN, Vec3 { x: 30.0, y: 20.0, z: 12.0 });
    let Brought { section, parts } = brought(&[part]);
    let mut faults = Vec::new();
    // the top margin grows the stock toward the spindle: over the top from the top, under the bottom from the bottom
    let margins = Margins::new(MarginsAsked { side: Length::mm(2.0), top: Length::mm(4.0) }).expect("margins");
    for side in SetupSide::ALL {
        let setup = Setup { stock: Stock::AroundParts(margins), side, ..Setup::of(parts.clone()) };
        let stock = common::stock_of(section.measured(&setup).expect("it measures"));
        let toward = |toward_bottom: f64, toward_top: f64| match side {
            SetupSide::Top => toward_top,
            SetupSide::Bottom => toward_bottom,
        };
        let bottom = part.min.z - toward(4.0, 0.0);
        let top = part.max.z + toward(0.0, 4.0);
        if (stock.min.z - bottom).abs() > tol::SAME_POINT.mm || (stock.max.z - top).abs() > tol::SAME_POINT.mm {
            faults.push(format!("{side:?}: the stock {stock:?} is not grown toward the spindle"));
        }
    }
    for zero in ZeroAt::ALL {
        let top = Setup { zero, ..Setup::of(parts.clone()) };
        let bottom = Setup { side: SetupSide::Bottom, ..top.clone() };
        let up = section.measured(&top).expect("from the top");
        let down = section.measured(&bottom).expect("from the bottom");
        // the zero of the bottom is the zero of the top seen turned over about X: the same X, the Y mirrored across the
        // stock, on the bottom
        let stock = common::stock_of(down);
        let wanted = Point3 { x: up.zero.x, y: stock.min.y + stock.max.y - up.zero.y, z: stock.min.z };
        if down.zero.distance(wanted) > tol::SAME_POINT.mm {
            faults.push(format!("{zero:?}: from the bottom the zero stands at {:?}, not {wanted:?}", down.zero));
        }
        // the top of the part is the far side of the stock from below, the bottom the face toward the spindle
        let far = down.in_setup(Point3 { z: stock.max.z, ..down.zero });
        if far.z > -(stock.max.z - stock.min.z) + tol::SAME_POINT.mm || down.stock_top().abs() > tol::SAME_POINT.mm {
            faults.push(format!("{zero:?}: the setup's Z does not run up from the bottom: {far:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
