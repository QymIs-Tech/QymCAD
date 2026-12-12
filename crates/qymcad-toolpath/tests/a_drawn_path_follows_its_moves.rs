//! THE TOOLPATH DRAWN FOLLOWS ITS MOVES over every shape, side, direction, lead and sag of the kit: the runs join end
//! to end, together they are the moves laid one after another, a run changes where the kind of motion changes, every
//! point of an arc stands on its circle, and none stands above the clearance or below the bottom.

use qymcad_math::{Length, Point2, Point3, tol};
use qymcad_toolpath::{Direction, Motion, RunKind, Side, Start};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// The sags the path is drawn at: the finest a curve is laid at, one between, and the coarsest.
const SAGS: [Length; 3] = [tol::SAG_MIN, Length::mm(0.01), tol::SAG_MAX];

#[test]
fn the_runs_of_a_drawn_path_are_its_moves_laid_one_after_another() {
    let heights = kit::heights();
    for shape in kit::shapes() {
        let chains = [shape.chain.clone()];
        for side in [Side::Outside, Side::Inside] {
            for direction in [Direction::Climb, Direction::Conventional] {
                for lead in kit::every_lead() {
                    let what = format!("{} {side:?} {direction:?} {}", shape.name, lead.name);
                    let path = kit::job(&chains, side, direction, lead.leads).toolpath().expect(&what);
                    for sag in SAGS {
                        let runs = path.drawn(sag);
                        assert!(!runs.is_empty(), "{what}: nothing drawn");
                        // the moves laid one after another, and where their kind changes
                        let mut laid: Vec<Point3> = Vec::new();
                        let mut kinds: Vec<RunKind> = Vec::new();
                        for leg in path.legs() {
                            let Some(points) = leg.laid(sag) else { continue };
                            let skip = usize::from(!laid.is_empty());
                            laid.extend(points.into_iter().skip(skip));
                            let kind = RunKind::of(leg.step.kind());
                            if kinds.last() != Some(&kind) {
                                kinds.push(kind);
                            }
                            let Start::At(from) = leg.start else { continue };
                            if let Motion::Arc { arc, .. } = leg.step.motion() {
                                let circle = arc.curve(from).expect("an arc move is an arc");
                                let points = leg.laid(sag).expect("a move from where the one before ended");
                                let to = leg.step.to();
                                for p in &points {
                                    let flat = Point2 { x: p.x, y: p.y };
                                    let off = flat.distance(circle.centre) - circle.radius;
                                    assert!(off.abs() <= tol::WELD.mm, "{what}: a point of an arc stands {off} off");
                                    // Z runs with the share of the turn passed
                                    let z = from.z + (to.z - from.z) * circle.share_of(flat);
                                    assert!((p.z - z).abs() <= tol::WELD.mm, "{what}: a point of an arc at Z {}", p.z);
                                }
                                // the arc is laid within the sag: the middle of every chord stands at most it inside
                                for pair in points.windows(2) {
                                    let middle = Point2 {
                                        x: f64::midpoint(pair[0].x, pair[1].x),
                                        y: f64::midpoint(pair[0].y, pair[1].y),
                                    };
                                    let inside = circle.radius - middle.distance(circle.centre);
                                    assert!(
                                        inside <= sag.mm + tol::WELD.mm,
                                        "{what}: a chord of an arc {inside} off it"
                                    );
                                }
                            }
                        }
                        let drawn: Vec<RunKind> = runs.iter().map(|run| run.kind).collect();
                        assert_eq!(drawn, kinds, "{what}: the runs change where the motion changes");
                        let mut joined: Vec<Point3> = Vec::new();
                        for pair in runs.windows(2) {
                            assert_eq!(pair[0].points.last(), pair[1].points.first(), "{what}: the runs part");
                        }
                        for run in &runs {
                            assert!(run.points.len() >= 2, "{what}: a run of one point");
                            let skip = usize::from(!joined.is_empty());
                            joined.extend(run.points.iter().copied().skip(skip));
                        }
                        assert_eq!(joined, laid, "{what}: the runs are not the moves laid");
                        for p in &joined {
                            assert!(
                                p.z <= heights.clearance() + tol::WELD.mm && p.z >= heights.bottom() - tol::WELD.mm,
                                "{what}: a point at Z {}",
                                p.z
                            );
                        }
                    }
                }
            }
        }
    }
}
