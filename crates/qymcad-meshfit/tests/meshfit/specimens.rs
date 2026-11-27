//! Generated meshes of known surfaces: a box, and solids of revolution laid ring by ring from a profile, every
//! triangle wound outward.

use core::f64::consts::{PI, TAU};
use core::sync::atomic::{AtomicUsize, Ordering};

use qymcad_kernel_port::KindCounts;
use qymcad_math::{Box3, Point3, Vec3};
use qymcad_mesh::{Mesh, MeshRefusal, Triangle};
use qymcad_meshfit::{FaceBuild, FaceTrial, FaceTrialReport, FaceTried, RecognisedFace, Recognition, Stop};

/// A mesh as lists, before it is made a [`Mesh`]: what the corrupting rows of the tables work on.
#[derive(Clone, Debug, Default)]
pub(crate) struct Soup {
    pub(crate) points: Vec<Point3>,
    pub(crate) triangles: Vec<[u32; 3]>,
}

/// A count as a float.
pub(crate) fn real(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::from(u32::MAX), f64::from)
}

impl Soup {
    /// The mesh of the lists.
    pub(crate) fn mesh(&self) -> Result<Mesh, MeshRefusal> {
        Mesh::new(self.points.clone(), self.triangles.iter().map(|t| Triangle::from(*t)).collect())
    }

    pub(crate) fn point(&mut self, p: Point3) -> u32 {
        self.points.push(p);
        u32::try_from(self.points.len() - 1).unwrap_or(u32::MAX)
    }

    pub(crate) fn corner(&self, index: u32) -> Point3 {
        usize::try_from(index).ok().and_then(|slot| self.points.get(slot).copied()).unwrap_or(Point3::ORIGIN)
    }

    /// Every corner moved by up to `amount` along each axis, by a sequence seeded with where it stands: the same mesh on
    /// every run, and one move for every copy of a corner.
    pub(crate) fn noisy(mut self, amount: f64) -> Soup {
        // THE NOISE OF A CORNER COMES FROM WHERE IT STANDS, not from its number, as a text file rounds a coordinate:
        // the corner a box's two faces each hold a copy of is moved alike in both. Noise drawn by the number moved the
        // two copies of an edge's corner up to 1.6e-4 mm apart on a box of 45 mm, past the weld of 4.6e-5 mm, and
        // every edge of the box stood open.
        for p in &mut self.points {
            let mut seed =
                p.x.to_bits() ^ p.y.to_bits().rotate_left(21) ^ p.z.to_bits().rotate_left(42) ^ 0x2545_f491_4f6c_dd1d;
            let mut next = || {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let high = u32::try_from(seed >> 40).unwrap_or(0);
                f64::from(high) / f64::from(1_u32 << 24) * 2.0 - 1.0
            };
            let shift = Vec3 { x: amount * next(), y: amount * next(), z: amount * next() };
            p.x += shift.x;
            p.y += shift.y;
            p.z += shift.z;
        }
        self
    }

    /// Every triangle with corners of its own, each moved by a few nanometres: a triangle soup as an STL brings it,
    /// which only a tolerant weld joins.
    pub(crate) fn unwelded(&self) -> Soup {
        let mut out = Soup::default();
        for t in &self.triangles {
            let mut corners = [0_u32; 3];
            for (slot, index) in corners.iter_mut().zip(t) {
                let p = self.corner(*index);
                let jitter = 1e-9 * (real(out.points.len() % 13) - 6.0);
                *slot = out.point(Point3 { x: p.x + jitter, y: p.y - jitter, z: p.z + jitter / 2.0 });
            }
            out.triangles.push(corners);
        }
        out
    }

    /// The diagonal of the box of the corners.
    pub(crate) fn diagonal(&self) -> f64 {
        Box3::of_points(self.points.iter().copied()).diagonal()
    }

    /// The signed volume: positive when the triangles face out.
    fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|t| {
                let [first, second, third] = t.map(|i| self.corner(i).to_vec());
                first.dot(second.cross(third)) / 6.0
            })
            .sum()
    }

    /// The soup turned inside out where its consistent winding faces in.
    fn outward(mut self) -> Soup {
        if self.volume() < 0.0 {
            for t in &mut self.triangles {
                t.swap(1, 2);
            }
        }
        self
    }

    /// Every triangle of a convex solid turned to face away from `centre`.
    fn away_from(mut self, centre: Point3) -> Soup {
        let corners: Vec<[Point3; 3]> = self.triangles.iter().map(|t| t.map(|i| self.corner(i))).collect();
        for (t, [first, second, third]) in self.triangles.iter_mut().zip(corners) {
            let middle = Point3::from_vec((first.to_vec() + second.to_vec() + third.to_vec()) * (1.0 / 3.0));
            if (second - first).cross(third - first).dot(middle - centre) < 0.0 {
                t.swap(1, 2);
            }
        }
        self
    }
}

/// A circle cut into chords: its radius and the most a chord may stand off it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Chordal {
    pub(crate) radius: f64,
    pub(crate) deflection: f64,
}

/// The segments a full turn of radius `radius` is cut into for a chord deflection of `deflection`, six at the least.
pub(crate) fn segments(turn: Chordal) -> usize {
    let Chordal { radius, deflection } = turn;
    let step = 2.0 * (1.0 - deflection / radius).clamp(-1.0, 1.0).acos();
    let needed = TAU / step;
    (6..=720).find(|count| real(*count) >= needed).unwrap_or(720)
}

/// A point of a profile: distance from the Z axis and height.
#[derive(Clone, Copy, Debug)]
pub(crate) struct At {
    pub(crate) reach: f64,
    pub(crate) height: f64,
}

/// Whether a profile closes on itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ends {
    Open,
    Closed,
}

/// The solid of the profile turned about Z in `around` segments. A profile point on the axis is one corner; a closed
/// profile (the torus) joins its last ring to its first.
pub(crate) fn revolve(profile: &[At], around: usize, ends: Ends) -> Soup {
    let mut soup = Soup::default();
    let rings: Vec<Vec<u32>> = profile
        .iter()
        .map(|at| {
            if at.reach.abs() < 1e-12 {
                vec![soup.point(Point3 { x: 0.0, y: 0.0, z: at.height })]
            } else {
                (0..around)
                    .map(|step| {
                        let angle = TAU * real(step) / real(around);
                        soup.point(Point3 { x: at.reach * angle.cos(), y: at.reach * angle.sin(), z: at.height })
                    })
                    .collect()
            }
        })
        .collect();
    let bands = if ends == Ends::Closed { rings.len() } else { rings.len() - 1 };
    for band in 0..bands {
        let low = &rings[band];
        let high = &rings[(band + 1) % rings.len()];
        for step in 0..around {
            let next = (step + 1) % around;
            let low_here = low[step % low.len()];
            let low_next = low[next % low.len()];
            let high_next = high[next % high.len()];
            let high_here = high[step % high.len()];
            if low_here != low_next {
                soup.triangles.push([low_here, low_next, high_next]);
            }
            if high_next != high_here {
                soup.triangles.push([low_here, high_next, high_here]);
            }
        }
    }
    soup.outward()
}

/// The profile through `points` in turn, each run cut into `steps`, no point repeated.
fn path(points: &[At], steps: usize) -> Vec<At> {
    let mut out: Vec<At> = points.first().copied().into_iter().collect();
    for pair in points.windows(2) {
        for step in 1..=steps {
            let share = real(step) / real(steps);
            out.push(At {
                reach: pair[0].reach + (pair[1].reach - pair[0].reach) * share,
                height: pair[0].height + (pair[1].height - pair[0].height) * share,
            });
        }
    }
    out
}

/// The radius of the generated cylinder.
pub(crate) const CYLINDER_RADIUS: f64 = 10.0;
/// The height of the generated cylinder.
pub(crate) const CYLINDER_HEIGHT: f64 = 30.0;
/// The base radius and the height of the generated cone.
pub(crate) const CONE_RADIUS: f64 = 10.0;
pub(crate) const CONE_HEIGHT: f64 = 20.0;
/// The radius of the generated ball.
pub(crate) const SPHERE_RADIUS: f64 = 15.0;
/// The radii of the generated torus.
pub(crate) const TORUS_MAJOR: f64 = 20.0;
pub(crate) const TORUS_MINOR: f64 = 5.0;

/// A cylinder of radius 10 and height 30 along Z.
pub(crate) fn cylinder(deflection: f64) -> Soup {
    let r = CYLINDER_RADIUS;
    let corners = [
        At { reach: 0.0, height: 0.0 },
        At { reach: r, height: 0.0 },
        At { reach: r, height: CYLINDER_HEIGHT },
        At { reach: 0.0, height: CYLINDER_HEIGHT },
    ];
    revolve(&path(&corners, 4), segments(Chordal { radius: r, deflection }), Ends::Open)
}

/// A cone of base radius 10 and height 20, its tip up.
pub(crate) fn cone(deflection: f64) -> Soup {
    let corners = [
        At { reach: 0.0, height: 0.0 },
        At { reach: CONE_RADIUS, height: 0.0 },
        At { reach: 0.0, height: CONE_HEIGHT },
    ];
    revolve(&path(&corners, 6), segments(Chordal { radius: CONE_RADIUS, deflection }), Ends::Open)
}

/// A ball of radius 15 about the origin.
pub(crate) fn sphere(deflection: f64) -> Soup {
    let around = segments(Chordal { radius: SPHERE_RADIUS, deflection });
    let half = around / 2;
    let profile: Vec<At> = (0..=half)
        .map(|step| {
            let angle = -PI / 2.0 + PI * real(step) / real(half);
            let reach = if step == 0 || step == half { 0.0 } else { SPHERE_RADIUS * angle.cos() };
            At { reach, height: SPHERE_RADIUS * angle.sin() }
        })
        .collect();
    revolve(&profile, around, Ends::Open)
}

/// A torus of radii 20 and 5 about Z.
pub(crate) fn torus(deflection: f64) -> Soup {
    let tube = segments(Chordal { radius: TORUS_MINOR, deflection });
    let profile: Vec<At> = (0..tube)
        .map(|step| {
            let angle = TAU * real(step) / real(tube);
            At { reach: TORUS_MAJOR + TORUS_MINOR * angle.cos(), height: TORUS_MINOR * angle.sin() }
        })
        .collect();
    revolve(&profile, segments(Chordal { radius: TORUS_MAJOR + TORUS_MINOR, deflection }), Ends::Closed)
}

/// One face of the box: a corner and the two axes it spans.
struct Side {
    origin: Point3,
    first: Axis,
    second: Axis,
}

/// An axis of the box.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Axis {
    X,
    Y,
    Z,
}

/// The size of the generated box along each axis.
pub(crate) const BOX_X: f64 = 40.0;
pub(crate) const BOX_Y: f64 = 20.0;
pub(crate) const BOX_Z: f64 = 10.0;

fn moved(p: Point3, axis: Axis, share: f64) -> Point3 {
    match axis {
        Axis::X => Point3 { x: p.x + BOX_X * share, ..p },
        Axis::Y => Point3 { y: p.y + BOX_Y * share, ..p },
        Axis::Z => Point3 { z: p.z + BOX_Z * share, ..p },
    }
}

/// A box of 40 x 20 x 10 from the origin, every face a grid of `cells` x `cells` squares cut in two.
pub(crate) fn cuboid(cells: u32) -> Soup {
    let at = |x: f64, y: f64, z: f64| Point3 { x, y, z };
    let sides = [
        Side { origin: at(0.0, 0.0, 0.0), first: Axis::X, second: Axis::Y },
        Side { origin: at(0.0, 0.0, BOX_Z), first: Axis::X, second: Axis::Y },
        Side { origin: at(0.0, 0.0, 0.0), first: Axis::X, second: Axis::Z },
        Side { origin: at(0.0, BOX_Y, 0.0), first: Axis::X, second: Axis::Z },
        Side { origin: at(0.0, 0.0, 0.0), first: Axis::Y, second: Axis::Z },
        Side { origin: at(BOX_X, 0.0, 0.0), first: Axis::Y, second: Axis::Z },
    ];
    let mut soup = Soup::default();
    let count = f64::from(cells);
    for side in sides {
        let mut grid = Vec::new();
        for row in 0..=cells {
            for column in 0..=cells {
                let p = moved(
                    moved(side.origin, side.first, f64::from(row) / count),
                    side.second,
                    f64::from(column) / count,
                );
                grid.push(soup.point(p));
            }
        }
        let corner = |row: u32, column: u32| {
            usize::try_from(row * (cells + 1) + column).ok().and_then(|slot| grid.get(slot).copied()).unwrap_or(0)
        };
        for row in 0..cells {
            for column in 0..cells {
                soup.triangles.push([corner(row, column), corner(row + 1, column), corner(row + 1, column + 1)]);
                soup.triangles.push([corner(row, column), corner(row + 1, column + 1), corner(row, column + 1)]);
            }
        }
    }
    soup.away_from(at(BOX_X / 2.0, BOX_Y / 2.0, BOX_Z / 2.0))
}

/// The counts of a specimen of planes, cylinders, cones, spheres and tori.
pub(crate) struct Expected {
    pub(crate) plane: u32,
    pub(crate) cylinder: u32,
    pub(crate) cone: u32,
    pub(crate) sphere: u32,
    pub(crate) torus: u32,
}

impl From<Expected> for KindCounts {
    fn from(e: Expected) -> KindCounts {
        KindCounts {
            plane: e.plane,
            cylinder: e.cylinder,
            cone: e.cone,
            sphere: e.sphere,
            torus: e.torus,
            ..KindCounts::default()
        }
    }
}

/// A stop that says yes from its `at`-th question on, and counts the questions.
pub(crate) struct Counting {
    asks: AtomicUsize,
    at: usize,
}

impl Counting {
    pub(crate) fn never() -> Counting {
        Counting { asks: AtomicUsize::new(0), at: usize::MAX }
    }

    pub(crate) fn at(at: usize) -> Counting {
        Counting { asks: AtomicUsize::new(0), at }
    }

    pub(crate) fn asks(&self) -> usize {
        self.asks.load(Ordering::SeqCst)
    }
}

impl Stop for Counting {
    fn asked(&self) -> bool {
        self.asks.fetch_add(1, Ordering::SeqCst) + 1 >= self.at
    }
}

/// A trial that builds every face exactly on its region and sews them all: what a kernel says of a sound
/// recognition, so the rounds change nothing.
pub(crate) struct Exact;

impl FaceTrial for Exact {
    fn try_faces(&self, recognition: &Recognition, _: &dyn Stop) -> FaceTrialReport {
        let faces = recognition
            .faces
            .iter()
            .map(|face| match face {
                RecognisedFace::Surface(face) => {
                    FaceTried { build: FaceBuild::Built { area: face.region_area }, unsewn: 0 }
                }
                RecognisedFace::Mesh(_) => FaceTried { build: FaceBuild::Failed, unsewn: 0 },
            })
            .collect();
        FaceTrialReport { faces }
    }
}

/// A generated specimen: its name, its mesh lists, and what it must be found to be.
pub(crate) struct Specimen {
    pub(crate) name: String,
    pub(crate) soup: Soup,
    pub(crate) expected: KindCounts,
}

/// The coarse and the fine deflection of the matrix, mm.
const DEFLECTIONS: [f64; 2] = [0.1, 0.02];

/// The noises of the matrix as shares of the diagonal: none, and a fifth of the distance tolerance (1e-5 of the
/// diagonal), as a text STL rounds its corners.
const NOISES: [f64; 2] = [0.0, 2e-6];

/// Every specimen at every deflection and noise.
pub(crate) fn matrix() -> Vec<Specimen> {
    let mut out = Vec::new();
    for deflection in DEFLECTIONS {
        for noise in NOISES {
            let cells = if deflection > 0.05 { 2 } else { 5 };
            let made = [
                Specimen {
                    name: "box".into(),
                    soup: cuboid(cells),
                    expected: counts(Expected { plane: 6, cylinder: 0, cone: 0, sphere: 0, torus: 0 }),
                },
                Specimen {
                    name: "cylinder".into(),
                    soup: cylinder(deflection),
                    expected: counts(Expected { plane: 2, cylinder: 1, cone: 0, sphere: 0, torus: 0 }),
                },
                Specimen {
                    name: "cone".into(),
                    soup: cone(deflection),
                    expected: counts(Expected { plane: 1, cylinder: 0, cone: 1, sphere: 0, torus: 0 }),
                },
                Specimen {
                    name: "sphere".into(),
                    soup: sphere(deflection),
                    expected: counts(Expected { plane: 0, cylinder: 0, cone: 0, sphere: 1, torus: 0 }),
                },
                Specimen {
                    name: "torus".into(),
                    soup: torus(deflection),
                    expected: counts(Expected { plane: 0, cylinder: 0, cone: 0, sphere: 0, torus: 1 }),
                },
            ];
            for specimen in made {
                let amount = noise * specimen.soup.diagonal();
                out.push(Specimen {
                    name: format!("{} at {deflection}, noise {noise}", specimen.name),
                    soup: specimen.soup.noisy(amount),
                    expected: specimen.expected,
                });
            }
        }
    }
    out
}

fn counts(expected: Expected) -> KindCounts {
    KindCounts::from(expected)
}
