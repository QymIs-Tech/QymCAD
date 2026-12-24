# qymcad-math

Layer: 0 base

## Owns
The geometry algebra of the program and its shared numerical engines: one type per geometric meaning and one function per job. Points, displacements and directions in the plane and in space (`Point2`, `Vec2`, `Unit2`, `Point3`, `Vec3`, `Unit3`) with their products, lengths, distances and interpolation; numbers that carry their meaning (`Length`, `Angle`, `Volume`, `Relative`); rotations, rigid placements and general affine maps (`Rotation3`, `Placement`, `Affine3`, `Matrix3`), including the three turns a person types and the split of a file's scaled or mirrored map; planes, axis lines and frames (`Plane`, `AxisLine`, `Frame3`) with the one rule for the axes of a plane and the frame a sketch is seated on; boxes in the plane and in space (`Box2`, `Box3`). It owns every tolerance of the program (`tol`, each with the reason for its value) and the numerical engines the solvers, the curves and the mesh fitting share: the sparse Cholesky solve, least squares, rank with dependent rows and free columns, the row-space part of a step, symmetric 3x3 eigenvectors, the Levenberg-Marquardt engine, the least of a function of one variable by golden sections, the fits of planes, circles, spheres and of the axis a family of lines meets, the B-spline basis functions, and the measurement case table of one item or a pair. It also owns the small shared values a base layer must hold: the value of the least (or the greatest) measure among values offered one by one (`Best`), the one colour type (`Rgb`), the written-down FNV-1a hashes, the packing of a direction into 32 bits and the one narrowing of a number to single precision. It also counts the work done on a thread by kind (`work`: points posed to a sketch solve, parts worked, curves handed to the contours, curves of a sketch built and laid as lines of the view, pairs of boxes tried, records walked by a pass over a sketch, runs and steps of the Levenberg-Marquardt engine and the entries of their Jacobians, entries eliminated for a rank, entries of a dense factorisation, lanes a solve was spread over, the blends and copies of the kernel, the cells of a block tried against a cutter, the tables of the colours of faces laid, the triangles and edges of a body read to light what a selection or a tool lights), where the work is done, so a check reads how much a step did instead of how long it took.

## Doors
- `work::did`, `work::done_here`, `work::WorkKind`, `WorkKind::ALL`, `work::WorkDone`, `WorkDone::of`, `WorkDone::since`, `WorkDone::plus` - count work of a kind on this thread where it is done; read what a step did as the reading after it since the one before
- `work::counted`, `work::Counted` - run a closure and answer what it answered with the work it did on this thread
- `work::took_over` - count on this thread the work another thread did for it, as a map spreading its items hands it back
- `WorkDone::grown_past`, `work::Grown` - the kinds of which one work did more than a bound times another, with both amounts
- `work::measures_time` - whether this run holds work to the clock: the tier of time (`QYMCAD_TIER=time`) of a release build; a check of time below it passes over
- `Vec2`, `Point2`, `Unit2`, `Vec3`, `Point3`, `Unit3` - points, displacements and unit directions; `Vec3::unit` refuses a displacement too short to have a direction, and a direction read from a file is checked the same way, one of no length reading as +X in the plane and +Z in space
- `Vec2::dot`, `Vec2::cross`, `Vec2::left`, `Vec2::heading`, `Vec2::at_heading`, `Vec2::turn_to`, `Vec2::angle_to`, `Vec3::dot`, `Vec3::cross`, `Vec3::angle_to`, `Vec3::turn_about`, `Unit3::any_perpendicular`, `Unit3::reversed` - products, the quarter turn left, the heading angle and the unit displacement at one, the turn and the angle between two displacements (about an axis in space), a square direction
- `Point2::distance`, `Point3::distance`, `Point2::lerp`, `Point3::lerp`, `Point3::at`, `Point3::flat`, `Point2::same_bits` - the distance of two points, the point a share of the way, a sketch point lifted to a height, a point of space seen from above, whether two points are one to the bit
- `golden_least`, `Bracket`, `Tried` - the least of a function of one variable over a run of it by golden sections, with what was read beside it
- `each_once` - a list with every thing once, where it first comes, in a time that grows with the list
- `Best::least`, `Best::most`, `Best::offer`, `Best::offer_with`, `Best::beats`, `Best::measure`, `Best::found`, `Wanted` - of values offered one by one with their measures, the one measured least (or most) so far, the first of two alike staying; a value made only when it wins
- `hull`, `ring_area`, `ring_holds`, `odd_crossings` - the convex outline of points in the plane; a ring of points: its signed area, whether a point lies inside it, the parity of crossings over chosen edges
- `Length::mm`, `Angle::degrees`, `Angle::radians`, `Angle::signed`, `Volume::mm3`, `Relative::of`, `Relative::of_length` - numbers that carry their meaning; `bare` - a field a file may leave out, read with no mark of an option around it; `PlaneAxis::of` - a coordinate of a point along an axis of the plane
- `Volume::stands_within` - the one test of two volumes held the same within a share of the second: a body rebuilt as the file kept it, the copy of a part against its body now
- `Rotation3::about`, `Rotation3::of_vector`, `Rotation3::from_axes`, `Rotation3::nearest`, `Rotation3::from_turns`, `Rotation3::turns`, `XyzTurns` - a rotation about an axis, from a rotation vector, from frame axes, the nearest proper rotation of a matrix, and the three turns about X, Y, Z a person types
- `ArcSteps`, `ArcSteps::points` - an arc in space round an axis through a centre laid as points in equal steps: the one way a turn round a centre becomes a line of points
- `Placement::shift`, `Placement::about_line`, `Placement::of_turns_and_shift` (the three turns a person types and a shift), `Placement::then`, `Placement::inverse`, `Placement::point`, `Placement::direction`, `Placement::same_as` - a rigid placement: build, compose, invert, apply, compare
- `Placement::from_rows`, `Placement::rows`, `PlacementRows` - the twelve stored numbers of a placement, a hand-written or drifted rotation repaired to the nearest proper one, a saved one kept bit for bit
- `Affine3::IDENTITY`, `Affine3::scale`, `Affine3::from_rows`, `Affine3::then`, `Affine3::point`, `Affine3::handedness`, `Affine3::split`, `AffineRows`, `AffineParts`, `Handedness` - a general map a file brings (scale, shear, mirror), and its split into a rigid placement and the rest
- `Matrix3::apply`, `Matrix3::after`, `Matrix3::determinant` - a general 3x3 linear map
- `Plane::depth`, `Plane::project`, `Plane::holds`, `Plane::moved`, `AxisLine::nearest`, `AxisLine::distance`, `AxisLine::moved`, `AxisLine::span_of`, `AxisSpan`, `AxisSpan::length` - a point against a plane or a line, whether two planes are one, a plane and a line carried by a placement, the stretch of a line points fall on
- `Frame3::from_normal`, `Frame3::world_aligned`, `SeatRule`, `SeatRule::held_on`, `Frame3::seated`, `Frame3::from_axes`, `Frame3::turn_from_default`, `Frame3::seat_turned` - the one rule for the in-plane axes of a normal, the released rule of a seat, the rule a sketch is seated by (as the face is seen from outside, its X held as made, or the released one) and the frame it gives, the seat on a datum plane turned as the datum is, a frame from a hint
- `Frame3::lift`, `Frame3::project`, `Frame3::depth`, `Frame3::placement`, `Frame3::moved` - 2D coordinates of a frame's plane to space and back, a frame carried by a placement
- `Box2::of_points`, `Box2::with`, `Box2::union`, `Box2::common`, `Box2::grown` (by a margin on every side), `Box2::meets`, `Box2::size`, `Box2::centre`, `Box2::corners`, `Span2::centre`, `Span2::corners` (counter-clockwise from the lower one), `Box3::of_points`, `Box3::placed` (a box carried by a placement: the box of its eight corners), `Box3::with`, `Box3::union`, `Box3::meets`, `Span3::union`, `Span3::corners`, `Span3::centre`, `Span3::shifted`, `Span3::grown` (by a margin on every side), `Span3::gap_from_above` (how far apart two boxes stand seen from above, below zero overlapping), `Span3::corners_off` (how far the corners of another box stand from its own), `Span3::holds`, `Span3::is_whole` (finite numbers, corners in order: what a span read from a file must hold), `Box3::centre`, `Box3::diagonal` - boxes in the plane and in space, whether two boxes meet within a gap, the eight corners of a box; an empty box is its own state
- `tol` - every tolerance constant of the program, each with its reason, e.g. `tol::SAME_POINT`, `tol::WELD`, `tol::SKETCH_WELD` (the weld of a sketch's regions), `tol::PARALLEL`, `tol::WALLS_ONE_WAY`, `tol::REBUILT_WITHIN` (a body rebuilt standing as the file kept it)
- `tol::touch_for_radius`, `tol::sag_for_radius`, `tol::sag_on_screen` - the touch distance of curves and the sag a curve is laid with, by radius, and the sag a curve is drawn with at the scale of a view, never finer than `tol::SAG_DRAWN_MIN`
- `linalg::solve_spd` - a symmetric positive definite sparse system, by Cholesky
- `linalg::least_squares`, `linalg::Equations` - the least-norm least-squares solution through the SVD
- `linalg::rank`, `linalg::rank_with`, `linalg::rank_count`, `linalg::RankCuts`, `linalg::RankReport` - the rank of a set of rows, the rows that follow from the others and the columns free to move
- `linalg::row_space_part`, `linalg::row_space_parts` - the part of a step in the row space of a Jacobian
- `linalg::symmetric_eigen`, `linalg::Eigen3` - eigenvalues and eigenvectors of a symmetric 3x3 matrix
- `linalg::SparseRows`, `linalg::DenseMatrix` - the matrices the engines take, a Jacobian written entry by entry
- `lm::minimise`, `lm::Residuals`, `lm::LmSettings`, `lm::Damping`, `lm::Clock`, `lm::NoDeadline` - the Levenberg-Marquardt engine shared by the sketch solver, the assembly solver and the mesh fitting
- `lm::norm` - the one length of a vector of numbers (residuals, steps), its squares summed in order
- `fit::plane`, `fit::circle_about`, `fit::sphere`, `fit::line_met_by` - the fits of a plane, a circle about an axis, a sphere, and the one line a family of lines meets (the axis of a surface of revolution)
- `fit::rms` - the root mean square of misses
- `fit::mean`, `fit::scatter` - the running mean of points and the scatter of vectors (the sum of `v v^T`), the steps of every fit
- `Groups`, `Joined` - the one union-find: places joined into groups, each named by its lowest place
- `Latest`, `Latest::keep`, `Latest::take` - the last values kept, a memory of answers worked out before: the one kept longest ago let go past a count
- `basis::functions`, `basis::SpanAt` - the B-spline basis functions of degree at most three at one parameter
- `measure::one`, `measure::pair`, `measure::Item`, `measure::ItemPair`, `measure::Measured` - measure one item (length, diameter) or a pair (distance, angle) by the case table
- `measure::Segment3::nearest`, `measure::Circle3::nearest` - the point of an edge nearest a point: held between the ends of a segment, out to the rim of a circle
- `Rgb` - the one colour type of the program
- `Fnv64`, `Fnv128`, `digest_of_file`, `spread` - the hashes of bytes whose value is written down, the same on every machine and release: of short keys, of a whole file read in lanes of eight bytes, and the bits of a hash spread over all of it
- `Bits128`, `Bits128::of`, `Bits128::get` - 128 bits written as two halves of 64, for a file whose format holds no integer of 128 bits
- `pack_direction`, `unpack_direction`, `PackedDirection` - a direction packed into 32 bits for meshes and the graphics card
- `single` - the one narrowing of a number to single precision

## Must not
- depend on any crate above the base layer; the only crate it reads is `qymcad-phrase`
- depend on egui, eframe, wgpu, `qymcad-words` or the kernel
- hold a bare `f64` for an angle or a length where `Angle` or `Length` exists, or a second tolerance outside `tol`
- start a thread or hold a global
