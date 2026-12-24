//! A MESH SAYS HOW FINELY IT WAS MADE: the chord deflection a mesh was cut at is read off the mesh itself - how far its
//! triangles stand from the surface they were cut from - not from the size of the part. A ball and a cylinder meshed at
//! 0.1 to 0.003 read within the bulk of their true sag; a block, all corners and planes, reads none.

use qymcad_kernel_port::NeverStop;
use qymcad_math::Point3;
use qymcad_meshfit::prepare_report;

use crate::shapes::{GridCube, gridded_cube};
use crate::specimens::{CYLINDER_RADIUS, SPHERE_RADIUS, Soup, cylinder, sphere};

/// The deflections the meshes are cut at, mm.
const DEFLECTIONS: [f64; 4] = [0.1, 0.03, 0.01, 0.003];

/// The share of the triangles whose sag the true sag is read at, in twentieths: the bulk, not the few at a ball's pole
/// that stand twice as far as the rest.
const BULK_OF_20: usize = 19;

/// How far the deflection read may stand from the true sag, as shares of it: a tessellation holds its sag under the
/// deflection and reaches it where the curve is widest.
const LEAST: f64 = 0.3;
const MOST: f64 = 1.5;

/// The surface a mesh was cut from.
#[derive(Clone, Copy)]
enum Cut {
    /// A ball about the origin.
    Ball { radius: f64 },
    /// A cylinder along Z.
    Upright { radius: f64 },
}

impl Cut {
    /// How far `q` stands off the surface.
    fn off(self, q: Point3) -> f64 {
        match self {
            Cut::Ball { radius } => (radius - q.to_vec().length()).abs(),
            Cut::Upright { radius } => (radius - q.x.hypot(q.y)).abs(),
        }
    }
}

/// The true sag of `soup` off `cut` as its bulk has it: per triangle the farthest of its middle and the middles of its
/// sides; a flat cap of the cylinder stands on no curve and is passed over.
fn true_sag(soup: &Soup, cut: Cut) -> f64 {
    let mut sags: Vec<f64> = soup
        .triangles
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| soup.corner(i).to_vec());
            if matches!(cut, Cut::Upright { .. }) && (a.z - b.z).abs() < 1e-9 && (a.z - c.z).abs() < 1e-9 {
                return None;
            }
            let at = |wa: f64, wb: f64| Point3::from_vec(a * wa + b * wb + c * (1.0 - wa - wb));
            let worst = [at(1.0 / 3.0, 1.0 / 3.0), at(0.5, 0.5), at(0.5, 0.0), at(0.0, 0.5)]
                .into_iter()
                .map(|q| cut.off(q))
                .fold(0.0, f64::max);
            (worst > 0.0).then_some(worst)
        })
        .collect();
    sags.sort_by(f64::total_cmp);
    sags[(sags.len() * BULK_OF_20 / 20).min(sags.len() - 1)]
}

/// A mesh cut from a surface, and its name in a fault.
struct Row {
    name: &'static str,
    soup: Soup,
    cut: Cut,
}

#[test]
fn the_chord_deflection_is_read_off_the_mesh() {
    let mut faults = Vec::new();
    for deflection in DEFLECTIONS {
        let rows = [
            Row { name: "a ball", soup: sphere(deflection), cut: Cut::Ball { radius: SPHERE_RADIUS } },
            Row { name: "a cylinder", soup: cylinder(deflection), cut: Cut::Upright { radius: CYLINDER_RADIUS } },
        ];
        for Row { name, soup, cut } in rows {
            let read = prepare_report(&soup.mesh().expect("a mesh"), &NeverStop).expect("not stopped").deflection.mm;
            let truth = true_sag(&soup, cut);
            if !(read > LEAST * truth && read < MOST * truth) {
                faults.push(format!(
                    "{name} meshed at {deflection}: the mesh stands {truth} off its surface, reads {read}"
                ));
            }
        }
    }
    let block = gridded_cube(GridCube { cells: 4, push: 0.0, dent: 0.0 });
    let read = prepare_report(&block.mesh().expect("a mesh"), &NeverStop).expect("not stopped").deflection.mm;
    if read != 0.0 {
        faults.push(format!("a block has no curve and reads a deflection of {read}"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
