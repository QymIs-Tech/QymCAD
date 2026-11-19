//! THE TESSELLATION RULE, one table: the deflection a body of a box diagonal is drawn at, for every quality - a share
//! of its size, never finer than 0.002 mm, never coarser than 1 mm up to a 10 m diagonal and a ten-thousandth of the
//! diagonal past it, 0.5 mm for a diagonal that is not a positive number - and the order of the rule over sizes from
//! a micrometre to a kilometre: never coarser for a smaller body, never finer for a coarser quality.

use qymcad_kernel_port::GeomQuality;
use qymcad_math::Length;

/// One row: a quality, a diagonal, the deflection, all in mm.
struct Row {
    quality: GeomQuality,
    diagonal: f64,
    deflection: f64,
}

#[test]
fn every_quality_draws_every_size_at_its_deflection() {
    let row = |quality, diagonal, deflection| Row { quality, diagonal, deflection };
    let rows = [
        row(GeomQuality::Normal, f64::NAN, 0.5),
        row(GeomQuality::Normal, f64::INFINITY, 0.5),
        row(GeomQuality::Normal, -1.0, 0.5),
        row(GeomQuality::Normal, 0.0, 0.5),
        row(GeomQuality::Normal, 1e-3, 0.002),
        row(GeomQuality::Normal, 1.0, 0.002),
        row(GeomQuality::Normal, 100.0, 0.15),
        row(GeomQuality::Normal, 600.0, 0.9),
        row(GeomQuality::Normal, 1000.0, 1.0),
        row(GeomQuality::Normal, 10_000.0, 1.0),
        row(GeomQuality::Normal, 100_000.0, 10.0),
        row(GeomQuality::Normal, 1_000_000.0, 100.0),
        row(GeomQuality::Draft, 100.0, 0.6),
        row(GeomQuality::Draft, 1000.0, 1.0),
        row(GeomQuality::Draft, 1e-3, 0.002),
        row(GeomQuality::Fine, 100.0, 0.04),
        row(GeomQuality::Fine, 1.0, 0.002),
        row(GeomQuality::Fine, 1_000_000.0, 100.0),
        row(GeomQuality::Fine, f64::NAN, 0.5),
    ];
    let mut faults = Vec::new();
    for row in rows {
        let got = row.quality.deflection(Length::mm(row.diagonal)).mm;
        if (got - row.deflection).abs() > 1e-12 * row.deflection.max(1.0) {
            faults.push(format!("{:?} at {} mm: {got}, not {}", row.quality, row.diagonal, row.deflection));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_smaller_body_is_never_drawn_coarser_nor_a_finer_quality_coarser() {
    let sizes: Vec<f64> = (0..=180).map(|k| 10f64.powf(-3.0 + f64::from(k) / 20.0)).collect();
    let mut faults = Vec::new();
    for quality in [GeomQuality::Draft, GeomQuality::Normal, GeomQuality::Fine] {
        let at: Vec<f64> = sizes.iter().map(|d| quality.deflection(Length::mm(*d)).mm).collect();
        if let Some([before, after]) = at.windows(2).find(|w| w[1] < w[0]).map(|w| [w[0], w[1]]) {
            faults.push(format!("{quality:?}: a larger body drawn finer: {after} after {before}"));
        }
        if let Some(w) = sizes.iter().zip(&at).find(|(d, a)| **a > 1.0_f64.max(1e-4 * **d) || **a < 0.002) {
            faults.push(format!("{quality:?}: {} mm drawn at {} mm, past its bounds", w.0, w.1));
        }
    }
    for d in sizes {
        let [draft, normal, fine] =
            [GeomQuality::Draft, GeomQuality::Normal, GeomQuality::Fine].map(|q| q.deflection(Length::mm(d)).mm);
        if !(fine <= normal && normal <= draft) {
            faults.push(format!("{d} mm: fine {fine}, normal {normal}, draft {draft} out of order"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
