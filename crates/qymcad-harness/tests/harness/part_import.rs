//! A file brought into a part by hand, as the released program's window scenarios brought one: the window of its
//! unit and scale, what the view shows while it asks and where the file lands, the unit kept for the next run, its
//! edges and its colours on the picture.

use std::fmt::Write as _;

use qymcad_harness::{Driver, KeyChoice};
use qymcad_phrase::key;

use crate::start;

/// The size of the pictures of the view the checks of shading and colour read, pixels: the released program's.
const LOOK: qymcad_raster::PixelSize = qymcad_raster::PixelSize { width: 700, height: 600 };

/// A cube of `side` from the origin as an ASCII STL file: twelve triangles, each wound counter-clockwise seen from
/// outside; every corner shared by three faces once the reader welds it.
fn cube_stl(side: f64) -> String {
    let corner = |x: f64, y: f64, z: f64| [x * side, y * side, z * side];
    let quads = [
        [corner(0.0, 0.0, 0.0), corner(0.0, 1.0, 0.0), corner(1.0, 1.0, 0.0), corner(1.0, 0.0, 0.0)],
        [corner(0.0, 0.0, 1.0), corner(1.0, 0.0, 1.0), corner(1.0, 1.0, 1.0), corner(0.0, 1.0, 1.0)],
        [corner(0.0, 0.0, 0.0), corner(1.0, 0.0, 0.0), corner(1.0, 0.0, 1.0), corner(0.0, 0.0, 1.0)],
        [corner(0.0, 1.0, 0.0), corner(0.0, 1.0, 1.0), corner(1.0, 1.0, 1.0), corner(1.0, 1.0, 0.0)],
        [corner(0.0, 0.0, 0.0), corner(0.0, 0.0, 1.0), corner(0.0, 1.0, 1.0), corner(0.0, 1.0, 0.0)],
        [corner(1.0, 0.0, 0.0), corner(1.0, 1.0, 0.0), corner(1.0, 1.0, 1.0), corner(1.0, 0.0, 1.0)],
    ];
    let mut lines = vec!["solid cube".to_owned()];
    for [a, b, c, d] in quads {
        for triangle in [[a, b, c], [a, c, d]] {
            lines.push("facet normal 0 0 0\nouter loop".to_owned());
            lines.extend(triangle.iter().map(|[x, y, z]| format!("vertex {x} {y} {z}")));
            lines.push("endloop\nendfacet".to_owned());
        }
    }
    lines.push("endsolid cube".to_owned());
    lines.join("\n") + "\n"
}

/// Three squares of 10 facing up in a row as an ASCII PLY whose faces carry colours: the first green, the other two
/// red, the colour before the corners as a print head's file writes it.
fn squares_ply() -> String {
    let mut text = String::from(
        "ply\nformat ascii 1.0\nelement vertex 8\nproperty float x\nproperty float y\nproperty float z\nelement face \
         3\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty uchar alpha\nproperty list uchar \
         int vertex_indices\nend_header\n",
    );
    for j in 0..2 {
        for i in 0..4 {
            let _written = writeln!(text, "{} {} 0", 10 * i, 10 * j);
        }
    }
    text.push_str("26 204 26 255 4 0 1 5 4\n204 26 26 255 4 1 2 6 5\n204 26 26 255 4 2 3 7 6\n");
    text
}

/// A file brought into a new document of `kind` through File, Import, the whole model framed by View, Fit.
pub(crate) fn brought_in(driver: &mut Driver, kind: qymcad_harness::NewDoc, name: &str, bytes: &[u8]) {
    driver.new_document(kind).expect("a new document");
    brought_beside(driver, name, bytes);
}

/// A file brought into the document open, beside what it holds, the whole model framed.
pub(crate) fn brought_beside(driver: &mut Driver, name: &str, bytes: &[u8]) {
    let path = driver.home().file(name);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder of the file");
    std::fs::write(&path, bytes).expect("the file is written");
    driver.import(&path).expect("the file comes in");
    // The window about how the file lands (its unit, its scale), where it comes up: taken as it stands, by Enter.
    let asked = driver.harness().read(|read| read.pending().is_some() || !read.dialogs().is_empty()).unwrap_or(false);
    if asked {
        driver.enter().expect("the landing is taken");
        driver.settle().expect("the file lands");
    }
    driver.menu(&[key!("menu-view"), key!("menu-fit-view")]).expect("the view is framed");
    driver.settle().expect("the view settles");
}

/// Green, as the painters give it: shading lifts all three channels, so what tells green apart is green standing well
/// above both others (the released program's green face came out [115, 216, 137] beside a red plate at
/// [176, 119, 133]).
fn greenish(pixel: qymcad_raster::Rgba8) -> bool {
    i32::from(pixel.g) > i32::from(pixel.r) + 60 && i32::from(pixel.g) > i32::from(pixel.b) + 60
}

/// How far a component of a normal of a face of the cube may lean off zero and still count as the face's own, as the
/// released program measured it: a corner lit along a diagonal leans by 1/sqrt(3) = 0.58 on three axes.
const ON_AXIS: f64 = 0.16;

/// What the card is given of a body's corners: how many corners its triangles have, how many points of their own
/// with a normal of their own those are, and how many lean along a diagonal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lit {
    corners: usize,
    points: usize,
    diagonal: usize,
}

/// The corners of the scene's bodies as the card takes them in smooth shading.
fn lit(driver: &mut Driver) -> Lit {
    let view = driver.view().expect("the program runs");
    let ask = qymcad_scene::BlockAsk {
        limits: qymcad_scene::BufferLimits { max_buffer_bytes: 1 << 28 },
        shading: qymcad_settings::FaceShading::Smooth,
    };
    let blocks = qymcad_scene::gpu_blocks(&view.scene, ask, &mut qymcad_scene::BlockCache::default());
    let mut points = std::collections::BTreeSet::new();
    let mut corners = 0;
    let mut diagonal = 0;
    for piece in &blocks.pieces {
        corners += piece.indices.len();
        for vertex in piece.vertices.iter() {
            let at = [vertex.at.x.to_bits(), vertex.at.y.to_bits(), vertex.at.z.to_bits()];
            let _ = points.insert((at, vertex.normal.bits));
            let normal = qymcad_math::unpack_direction(vertex.normal).map(qymcad_math::Unit3::get);
            let leaning = normal.map_or(0, |n| [n.x, n.y, n.z].iter().filter(|c| c.abs() > ON_AXIS).count());
            if leaning > 1 {
                diagonal += 1;
            }
        }
    }
    Lit { corners, points: points.len(), diagonal }
}

/// A MESH FROM A FILE KEEPS ITS EDGES SHARP: a cube from STL, its corners welded, each of the 36 corners of its 12
/// triangles lit by its face - 24 points with a normal of their own, none along a diagonal. Reported behaviour: light
/// smoothed over the welded corners of a print head from PLY drew streaks along its edges and fillets.
#[test]
fn a_mesh_from_a_file_keeps_its_edges_sharp() {
    let mut driver = start("part-mesh-sharp");
    brought_in(&mut driver, qymcad_harness::NewDoc::Part, "sharp.stl", cube_stl(10.0).as_bytes());
    let cube = lit(&mut driver);
    let told: Vec<String> = driver.harness().told().into_iter().map(|told| told.words).collect();
    driver.quit();
    assert_eq!(
        cube,
        Lit { corners: 36, points: 24, diagonal: 0 },
        "the cube's corners as the card takes them: {told:?}"
    );
}

/// The file of what the machine remembers under the home of `driver`, as text; empty where none was written.
fn machine_text(driver: &Driver) -> String {
    let mut folders = vec![driver.home().path().to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.file_name().is_some_and(|name| name == "machine.ron") {
                return std::fs::read_to_string(&path).unwrap_or_default();
            }
        }
    }
    String::new()
}

/// THE UNIT A FILE THAT NAMES NONE CAME IN AT IS KEPT BETWEEN RUNS: an STL brought in and its landing taken, the
/// machine's memory holds the unit for STL, read at the next start, as the released program kept it
/// (`import_scale.rs`). Measured before: the session remembered it for the run only, the machine's memory stayed
/// empty.
#[test]
fn the_unit_a_mesh_file_came_in_at_is_kept_for_the_next_run() {
    let mut driver = start("import-unit-kept");
    brought_in(&mut driver, qymcad_harness::NewDoc::Part, "cube.stl", cube_stl(10.0).as_bytes());
    driver.settle().expect("settled");
    let kept = machine_text(&driver);
    driver.quit();
    let units = kept.lines().skip_while(|line| !line.contains("import_units")).take(3).collect::<Vec<_>>().join(" ");
    assert!(units.contains("mm"), "the machine keeps no unit for the STL brought in: {units:?}");
}

/// The largest side of every body the view draws.
fn shown_sides(driver: &Driver) -> Vec<f64> {
    driver
        .harness()
        .read(|read| {
            read.derived()
                .bodies()
                .values()
                .map(|body| {
                    let size = body.built.mesh().bounds().size();
                    size.x.max(size.y).max(size.z)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// THE WINDOW OF THE SCALE STARTS IN THE UNIT REMEMBERED AND THE VIEW FOLLOWS IT: with centimetres remembered for STL,
/// a 10 mm cube brought in is shown at 100 mm while the window asks and Enter lands it there; a second one, the metre
/// pressed, is shown at 10 000 mm before any answer and lands there. Red before: the window started at 1 and showed
/// nothing of what was pressed, so Enter landed the first cube at 10 mm and the second stood at 100 mm when pressed.
#[test]
fn the_window_of_the_scale_starts_in_the_unit_remembered_and_the_view_follows_it() {
    let home = qymcad_harness::CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), "import-start-unit")
        .expect("a home of the check");
    let mut store = qymcad_settings::SettingsStore::open(qymcad_home::Home::under(home.path().to_path_buf())).store;
    let stl = qymcad_io::FormatId::Stl.format().name.to_owned();
    let _saved = store.remember(|machine| {
        machine.import_units = [(stl, qymcad_io::FileUnit::Centimetre.code().to_owned())].into();
    });
    let mut driver = Driver::start(qymcad_harness::Machine::of(home)).expect("the program starts");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    let path = driver.home().file("cube.stl");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder of the file");
    std::fs::write(&path, cube_stl(10.0)).expect("the file is written");
    let mut seen = Vec::new();
    let metre = KeyChoice { showing: key!("import-unit-cm"), choice: key!("import-unit-m") };
    for unit in [None, Some(metre)] {
        driver.import(&path).expect("the file comes in");
        driver.settle().expect("settled");
        if let Some(unit) = unit {
            driver.choose_key(unit).expect("the unit is chosen");
            driver.settle().expect("settled");
        }
        seen.push(shown_sides(&driver));
        driver.enter().expect("the landing is taken");
        driver.settle().expect("the file lands");
        seen.push(shown_sides(&driver));
    }
    driver.quit();
    let millimetres = |shown: &Vec<f64>| -> Vec<String> {
        let mut sides = shown.clone();
        sides.sort_by(f64::total_cmp);
        sides.iter().map(|side| format!("{side:.0}")).collect()
    };
    let seen: Vec<Vec<String>> = seen.iter().map(millimetres).collect();
    assert_eq!(
        seen,
        [["100"].as_slice(), &["100"], &["100", "10000"], &["100", "10000"]],
        "asked, landed, pressed, landed"
    );
}

/// A file whose faces carry colours, and the document it comes into.
struct Coloured {
    /// The file's name.
    name: &'static str,
    /// Its bytes.
    bytes: Vec<u8>,
    /// The document it is brought into.
    into: qymcad_harness::NewDoc,
}

/// A FILE'S COLOURS ARE DRAWN: a PLY whose faces carry colours (the first of three squares green, the part red) and a
/// STEP whose one face carries a colour of its own (the top of a red plate green) come in with them, green on the
/// picture where the green face is.
#[test]
fn a_file_brings_its_colours_onto_the_picture() {
    let step = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/assembly.step")).expect("the sample");
    let files = [
        Coloured { name: "squares.ply", bytes: squares_ply().into_bytes(), into: qymcad_harness::NewDoc::Part },
        Coloured { name: "assembly.step", bytes: step, into: qymcad_harness::NewDoc::Assembly },
    ];
    let mut faults = Vec::new();
    for file in files {
        let mut driver = start(&format!("part-colours-{}", file.name));
        brought_in(&mut driver, file.into, file.name, &file.bytes);
        let picture = driver.picture(LOOK).expect("a picture");
        let green = picture.pixels().iter().filter(|pixel| greenish(**pixel)).count();
        let told: Vec<String> = driver.harness().told().into_iter().map(|told| told.words).collect();
        driver.quit();
        if green <= 200 {
            faults.push(format!("{}: {green} green pixels; told {told:?}", file.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How the window about the units and the scale of a file is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScaleAnswer {
    /// Enter, as the file stands.
    Enter,
    /// The unit "cm" chosen, then Import.
    Centimetres,
    /// The factor 0.1 chosen, then Import.
    Tenth,
    /// Esc: nothing comes in.
    Escape,
}

/// THE UNITS AND THE SCALE OF A FILE ARE ASKED BEFORE IT LANDS: a cube of 10 from an STL, which names no unit, waits
/// in a window; Enter lands it as drawn (10 across), the unit "cm" at 100, the factor 0.1 at 1, and Esc lands nothing
/// and says the import was cancelled. Reported behaviour: the window was never shown, the file waited for an answer no
/// one could give, and nothing came in.
#[test]
fn the_scale_of_a_file_is_asked_before_it_lands() {
    let mut faults = Vec::new();
    for answer in [ScaleAnswer::Enter, ScaleAnswer::Centimetres, ScaleAnswer::Tenth, ScaleAnswer::Escape] {
        let mut driver = start(&format!("part-import-scale-{answer:?}"));
        driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
        let path = driver.home().file("cube.stl");
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        std::fs::write(&path, cube_stl(10.0)).expect("the file");
        driver.import(&path).expect("the file is read");
        let asked = driver.harness().dialog_open("import-scale");
        let pressed = match answer {
            ScaleAnswer::Enter => driver.enter(),
            ScaleAnswer::Centimetres => {
                let cm = KeyChoice { showing: key!("import-unit-mm"), choice: key!("import-unit-cm") };
                driver.choose_key(cm).and_then(|()| driver.press(key!("import-scale-import")))
            }
            ScaleAnswer::Tenth => driver
                .choose_in_list(qymcad_harness::ListChoice { showing: "1", choice: "0.1" })
                .and_then(|()| driver.press(key!("import-scale-import"))),
            ScaleAnswer::Escape => driver.escape(),
        };
        driver.settle().expect("the program settles");
        let view = driver.view().expect("the view");
        let across =
            qymcad_scene::scene_bounds(&view.scene, qymcad_scene::BoundsOf::All).map(|span| span.max.x - span.min.x);
        let cancelled = driver.say(key!("import-scale-cancelled"));
        let said = driver.harness().told().iter().any(|told| told.words == cancelled);
        let open = driver.harness().dialog_open("import-scale");
        driver.quit();
        let want = match answer {
            ScaleAnswer::Enter => Some(10.0),
            ScaleAnswer::Centimetres => Some(100.0),
            ScaleAnswer::Tenth => Some(1.0),
            ScaleAnswer::Escape => None,
        };
        let lands = match (across, want) {
            (Some(got), Some(want)) => (got - want).abs() < 1e-6,
            (None, None) => said,
            (Some(_), None) | (None, Some(_)) => false,
        };
        if !(asked && !open && pressed.is_ok() && lands) {
            faults.push(format!(
                "{answer:?}: asked {asked}, pressed {pressed:?}, across {across:?}, cancelled said {said}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The squares a side of the heavy sheet is cut into: 160 x 160 squares of two triangles each are 51 200 triangles,
/// past the 50 000 from which a mesh is heavy.
const HEAVY_SIDE: u16 = 160;

/// How the corners of a sheet stand off its plane.
#[derive(Clone, Copy)]
enum Sheet {
    /// On the plane.
    Flat,
    /// Each corner inside the edge up or down by `RIPPLE` or on the plane, in a pattern: a scan of a flat plate.
    Rippled,
    /// The same pattern by `STEEP_RIPPLE`: neighbouring triangles tilted 24 to 32 deg apart, a rough scan of a plate.
    Steep,
}

/// How far a corner of a rippled sheet stands off its plane, mm: under the 0.02 mm it is simplified within, above
/// the hundred-thousandth of the 14 mm diagonal of a sheet of 10 (0.00014 mm) it is held to unsimplified.
const RIPPLE: f32 = 0.01;

/// How far a corner of the steep sheet stands off its plane, mm: every triangle tilted past the 10 deg a region of a
/// recognition grows within, so the mesh as it came splits where the mesh made lighter lies flat.
const STEEP_RIPPLE: f32 = 0.15;

/// The side of the rippled sheet, squares: 200 triangles, light enough to be counted at once.
const RIPPLED_SIDE: u16 = 10;

/// A sheet of squares of 1 mm facing up, as a binary STL file: two triangles a square, 50 bytes a triangle.
struct SheetOf {
    /// Squares a side.
    side: u16,
    /// How its corners stand.
    sheet: Sheet,
}

/// A triangle by its corners, as the numbers of a mesh file.
pub(crate) type Corners = [[f32; 3]; 3];

/// The triangles `triangles` as a binary STL file.
pub(crate) fn binary_stl(triangles: &[Corners]) -> Vec<u8> {
    let mut bytes = vec![0u8; 80];
    bytes.extend(u32::try_from(triangles.len()).expect("a count of triangles").to_le_bytes());
    for corners in triangles {
        bytes.extend([0u8; 12]);
        bytes.extend(corners.iter().flatten().flat_map(|value| value.to_le_bytes()));
        bytes.extend([0u8, 0]);
    }
    bytes
}

/// The binary STL file of `of`.
fn sheet_stl(of: &SheetOf) -> Vec<u8> {
    let SheetOf { side, sheet } = *of;
    let corner = |i: u16, j: u16| {
        let inside = i > 0 && j > 0 && i < side && j < side;
        let z = match sheet {
            Sheet::Rippled if inside => RIPPLE * (f32::from((i * 7 + j * 13) % 3) - 1.0),
            Sheet::Steep if inside => STEEP_RIPPLE * (f32::from((i * 7 + j * 13) % 3) - 1.0),
            Sheet::Flat | Sheet::Rippled | Sheet::Steep => 0.0,
        };
        [f32::from(i), f32::from(j), z]
    };
    let square = |i: u16, j: u16| {
        let [a, b, c, d] = [corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)];
        [[a, b, c], [a, c, d]]
    };
    let triangles: Vec<Corners> = (0..side).flat_map(|j| (0..side).flat_map(move |i| square(i, j))).collect();
    binary_stl(&triangles)
}

/// A HEAVY MESH SAYS HOW MANY TRIANGLES IT HAS, as the released recognition warned of a mesh of 50 000 triangles and
/// more (`recognise-heavy`): a sheet of 51 200 triangles brought in by File, Import, the recognition taken and the
/// sheet clicked - the window says the warning with 51 200 in it.
#[test]
fn a_heavy_mesh_says_how_many_triangles_it_has() {
    let mut driver = start("import-heavy-mesh");
    brought_in(
        &mut driver,
        qymcad_harness::NewDoc::Part,
        "heavy.stl",
        &sheet_stl(&SheetOf { side: HEAVY_SIDE, sheet: Sheet::Flat }),
    );
    let recognise = driver.tool("part", qymcad_tool::code!("recognise")).expect("the recognition");
    driver.take(&recognise).expect("taken");
    let half = f64::from(HEAVY_SIDE) / 2.0;
    let middle = driver.on_screen(qymcad_math::Point3 { x: half, y: half, z: 0.0 }).expect("the sheet is seen");
    driver.click(middle).expect("the sheet clicked");
    driver.settle().expect("settled");
    let heavy = qymcad_phrase::Phrase::new(key!("recognise-heavy"))
        .with("n", qymcad_phrase::Arg::count(2 * u32::from(HEAVY_SIDE).pow(2)));
    let words = driver.harness().say(&heavy);
    let drawn = crate::sketch::words_drawn(&driver).iter().any(|drawn| drawn.contains(&words));
    let offered = simplify_offered(&driver);
    driver.quit();
    assert!(drawn, "the window does not say {words:?}");
    // a ten-thousandth of the sheet's 160 mm to 226 mm, kept to one figure: 0.02
    assert!(
        offered.is_some_and(|value| (value - 0.02).abs() < 1e-9),
        "the heavy sheet is offered {offered:?}, not 0.02"
    );
}

/// The number the field of the simplification of the recognition in hand stands at.
fn simplify_offered(driver: &Driver) -> Option<f64> {
    let key = qymcad_tool::FieldKey::of(qymcad_tool::code!("simplify"));
    driver.harness().held(|held| held.state.fields.get(&key).and_then(|entry| entry.text.trim().parse().ok())).flatten()
}

/// A LIGHT MESH IS OFFERED NO SIMPLIFICATION: the mesh of the block, twelve triangles, clicked with the recognition in
/// hand stands its simplification at 0.
#[test]
fn a_light_mesh_is_offered_no_simplification() {
    let mut driver = start("import-light-mesh");
    qymcad_harness::Fixture::MeshOfBlock.build(&mut driver).expect("the mesh of the block");
    let recognise = driver.tool("part", qymcad_tool::code!("recognise")).expect("the recognition");
    driver.take(&recognise).expect("taken");
    driver.click_aim(&qymcad_tool::Aim::Face(qymcad_math::Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the mesh");
    driver.settle().expect("settled");
    let offered = simplify_offered(&driver);
    driver.quit();
    assert!(offered.is_some_and(|value| value == 0.0), "the light mesh is offered {offered:?}, not 0");
}

/// THE RECOGNITION COUNTS WHAT ENTER BUILDS, within the simplification typed: a rippled sheet, its corners up to
/// 0.01 mm off its plane, clicked with the recognition in hand and 0.02 mm typed for its simplification - within that
/// the bar counts one plane, as Enter builds it. Reported behaviour: the count ran on the mesh as it came and at its
/// own tolerance, and said what Enter would not build.
#[test]
fn the_recognition_counts_within_the_simplification_typed() {
    let mut driver = start("import-rippled-sheet");
    let file = sheet_stl(&SheetOf { side: RIPPLED_SIDE, sheet: Sheet::Rippled });
    brought_in(&mut driver, qymcad_harness::NewDoc::Part, "rippled.stl", &file);
    let recognise = driver.tool("part", qymcad_tool::code!("recognise")).expect("the recognition");
    driver.take(&recognise).expect("taken");
    let half = f64::from(RIPPLED_SIDE) / 2.0;
    let middle = driver.on_screen(qymcad_math::Point3 { x: half, y: half, z: 0.0 }).expect("the sheet is seen");
    driver.click(middle).expect("the sheet clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::of(qymcad_tool::code!("simplify")), "0.02").expect("typed");
    driver.settle().expect("counted");
    let plane = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("recognise-planes")).with("n", qymcad_phrase::Arg::Count(1)));
    let drawn = crate::sketch::words_drawn(&driver);
    // nothing else counted: no free form and no region left mesh beside the plane
    let other = [key!("recognise-free"), key!("recognise-none")].map(|other| {
        let words = driver.harness().say(&qymcad_phrase::Phrase::new(other).with("n", qymcad_phrase::Arg::Count(1)));
        words.split(char::is_numeric).next().unwrap_or_default().to_owned()
    });
    let besides = drawn.iter().filter(|words| other.iter().any(|lead| words.starts_with(lead.as_str()))).count();
    driver.quit();
    assert!(drawn.contains(&plane) && besides == 0, "the bar says {drawn:?}, not {plane:?} alone");
}

/// A mesh file to be taken as it is.
struct AsItIs {
    name: &'static str,
    bytes: Vec<u8>,
}

/// A MESH TAKEN "AS IT IS" BECOMES A BODY OF ITS TRIANGLES, by the reporter's path: the file brought in, the
/// recognition taken, "As it is" chosen from its list, the mesh clicked, Enter - with no refusal on the way, no surface
/// looked for and one node of the triangles made. A closed cube, an open rippled sheet and the reporter's grip of 178
/// 032 triangles. Reported behaviour: "The tool gave a result of a kind it does not declare" on every mesh.
#[test]
fn a_mesh_taken_as_it_is_becomes_a_body() {
    let mut files = vec![
        AsItIs { name: "cube.stl", bytes: cube_stl(20.0).into_bytes() },
        AsItIs { name: "sheet.stl", bytes: sheet_stl(&SheetOf { side: RIPPLED_SIDE, sheet: Sheet::Rippled }) },
    ];
    match crate::private_samples::sample("grip.stl") {
        Some(path) => files.push(AsItIs { name: "grip.stl", bytes: std::fs::read(path).expect("the sample reads") }),
        None => eprintln!("PASSED OVER: grip.stl is not among the private samples"),
    }
    let mut faults = Vec::new();
    for AsItIs { name, bytes } in files {
        let mut driver = start(&format!("as-it-is-{name}"));
        brought_in(&mut driver, qymcad_harness::NewDoc::Part, name, &bytes);
        let recognise = driver.tool("part", qymcad_tool::code!("recognise")).expect("the recognition");
        driver.take(&recognise).expect("taken");
        driver
            .set_mode(&qymcad_tool::ModeIs {
                group: qymcad_tool::ModeKey::of(qymcad_tool::code!("way")),
                choice: qymcad_tool::ChoiceKey::of(qymcad_tool::code!("as-is")),
            })
            .expect("as it is");
        let middle = driver
            .harness()
            .read(|read| read.derived().bodies().values().find_map(|body| body.built.mesh().bounds().centre()))
            .expect("the session answers")
            .expect("the mesh stands");
        let spot = driver.on_screen(middle).expect("the mesh is seen");
        driver.click(spot).expect("the mesh clicked");
        driver.settle().expect("settled");
        let counting = driver.say(key!("recognise-counting"));
        if crate::sketch::words_drawn(&driver).iter().any(|words| words.contains(&counting)) {
            faults.push(format!("{name}: surfaces are looked for"));
        }
        driver.enter().expect("Enter");
        driver.settle().expect("made");
        if driver.tool_in_hand().is_some() {
            faults.push(format!("{name}: Enter left the tool in hand: {:?}", crate::sketch::words_drawn(&driver)));
        } else if let Err(error) = driver.last_node(Some(qymcad_doc::FeatureCode::MeshSolid)) {
            faults.push(format!("{name}: no body of the triangles ({error:?})"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How many faces the grip is recognised into - 89 measured, and its walls and roundings are over 40 - and the most of
/// them under a square millimetre: the marks drawn on it, three measured.
const GRIP_FACES: core::ops::RangeInclusive<usize> = 40..=130;
const GRIP_CRUMBS: usize = 12;

/// The area of the mesh of the grip, mm^2.
const GRIP_AREA: f64 = 14_096.0;

/// A SMOOTH HANDLE IS RECOGNISED INTO ITS WALLS, not into crumbs, by the reporter's path: the grip of 178 032 triangles
/// brought in, clicked with the recognition in hand, Enter at the simplification offered. Reported behaviour: 1 892
/// faces, 1 776 of them thinner than 0.3 mm - a rounding the kernel made no face on fell into a face a triangle, and
/// the borders in its grooves ran in teeth along the long triangles.
#[test]
fn a_smooth_handle_is_recognised_into_its_walls() {
    let Some(path) = crate::private_samples::sample("grip.stl") else {
        eprintln!("PASSED OVER: grip.stl is not among the private samples");
        return;
    };
    let mut driver = start("import-grip-recognised");
    brought_in(&mut driver, qymcad_harness::NewDoc::Part, "grip.stl", &std::fs::read(path).expect("the sample reads"));
    let recognise = driver.tool("part", qymcad_tool::code!("recognise")).expect("the recognition");
    driver.take(&recognise).expect("taken");
    let middle = driver
        .harness()
        .read(|read| read.derived().bodies().values().find_map(|body| body.built.mesh().bounds().centre()))
        .expect("the session answers")
        .expect("the mesh stands");
    let spot = driver.on_screen(middle).expect("the mesh is seen");
    driver.click(spot).expect("the mesh clicked");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("recognised");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::MeshRecognised)).expect("the handle recognised");
    let qymcad_doc::AnyId::Node(node) = made else { panic!("the recognition made {made:?}") };
    let areas: Vec<f64> = driver
        .harness()
        .read(|read| {
            let derived = read.derived();
            let outputs = derived.node(node).map(|done| done.outputs.clone()).unwrap_or_default();
            let bodies = outputs.iter().filter_map(|body| derived.body(*body));
            bodies.flat_map(|body| body.built.faces().iter().map(|face| face.face.area())).collect()
        })
        .unwrap_or_default();
    driver.quit();
    let area: f64 = areas.iter().sum();
    let crumbs = areas.iter().filter(|area| **area < 1.0).count();
    assert!(
        GRIP_FACES.contains(&areas.len()) && crumbs <= GRIP_CRUMBS && (area - GRIP_AREA).abs() < 0.01 * GRIP_AREA,
        "{} faces of {area} mm^2, {crumbs} of them under a square millimetre",
        areas.len()
    );
}

/// A sheet and a simplification it is recognised within, mm.
struct Within {
    sheet: Sheet,
    within: &'static str,
}

/// The sheets and simplifications the count is tried at: the rippled sheet at, past and well past its ripple of 0.01
/// mm, where its regions lie on planes within the distance and none is left mesh - the body built carries the
/// triangles of a region left mesh as faces of their own on planes, which its faces could not tell from a plane
/// recognised; the steep sheet at 0.3 mm, where the mesh as it came counts a free form beside the plane the lighter
/// mesh is (measured: one plane and one free form against one plane).
const SIMPLIFIED_WITHIN: [Within; 5] = [
    Within { sheet: Sheet::Rippled, within: "0.01" },
    Within { sheet: Sheet::Rippled, within: "0.015" },
    Within { sheet: Sheet::Rippled, within: "0.02" },
    Within { sheet: Sheet::Rippled, within: "0.05" },
    Within { sheet: Sheet::Steep, within: "0.3" },
];

/// THE RECOGNITION COUNTS ON THE MESH ENTER RECOGNISES, at every sheet and simplification of [`SIMPLIFIED_WITHIN`]: the
/// sheet clicked with the recognition in hand, the simplification typed, the count waited for, Enter - the surfaces
/// the bar counted are the kinds of the faces of the body Enter built, kind by kind. Reported behaviour: the count read
/// the mesh as it came while the build read it made lighter within the simplification, so the bar before Enter could
/// say what Enter did not build.
#[test]
fn the_recognition_counts_on_the_mesh_enter_recognises() {
    let mut faults = Vec::new();
    for (at, Within { sheet, within }) in SIMPLIFIED_WITHIN.iter().enumerate() {
        let file = sheet_stl(&SheetOf { side: RIPPLED_SIDE, sheet: *sheet });
        let mut driver = start(&format!("import-counted-as-built-{at}"));
        brought_in(&mut driver, qymcad_harness::NewDoc::Part, "rippled.stl", &file);
        let recognise = driver.tool("part", qymcad_tool::code!("recognise")).expect("the recognition");
        driver.take(&recognise).expect("taken");
        let half = f64::from(RIPPLED_SIDE) / 2.0;
        let middle = driver.on_screen(qymcad_math::Point3 { x: half, y: half, z: 0.0 }).expect("the sheet is seen");
        driver.click(middle).expect("the sheet clicked");
        driver.settle().expect("settled");
        driver.type_field(&qymcad_tool::FieldKey::of(qymcad_tool::code!("simplify")), within).expect("typed");
        let counted = counted_on_bar(&mut driver);
        driver.enter().expect("Enter");
        driver.settle().expect("recognised");
        let made = driver.last_node(Some(qymcad_doc::FeatureCode::MeshRecognised));
        let built = made.map(|made| kinds_built(&driver, made));
        driver.quit();
        match built {
            Ok(built) if built == counted => {}
            Ok(built) => faults.push(format!("within {within}: the bar counted {counted:?}, Enter built {built:?}")),
            Err(error) => faults.push(format!("within {within}: Enter recognised nothing ({error:?})")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What the bar of the recognition in hand counts once its count landed, waited for over at most
/// [`crate::part_bar::COUNT_WAIT`] settles: the phrases of the kinds found, in the bar's order.
fn counted_on_bar(driver: &mut Driver) -> Vec<qymcad_phrase::Phrase> {
    let counting = qymcad_phrase::Phrase::new(key!("recognise-counting"));
    let says = |driver: &Driver| driver.harness().held(|held| held.derived.bar_says.clone()).unwrap_or_default();
    let landed = |says: &[qymcad_phrase::Phrase]| !says.is_empty() && !says.contains(&counting);
    let mut waited = 0;
    while !landed(&says(driver)) && waited < crate::part_bar::COUNT_WAIT {
        driver.settle().expect("settled");
        waited += 1;
    }
    says(driver)
}

/// A kind of surface of a face as the bar of the recognition counts it.
struct CountedAs {
    /// The kind of the face, as the kernel reads it.
    kind: qymcad_kernel_port::SurfaceKind,
    /// The words of the bar counting it.
    words: qymcad_phrase::Key,
}

/// The kinds of the faces of the body the node `made` built, said as the bar of the recognition counts them, in its
/// order; a screw surface and a coil are free forms to the kernel, and the sheet has neither.
fn kinds_built(driver: &Driver, made: qymcad_doc::AnyId) -> Vec<qymcad_phrase::Phrase> {
    use qymcad_kernel_port::SurfaceKind;
    let qymcad_doc::AnyId::Node(node) = made else { return Vec::new() };
    let kinds: Vec<SurfaceKind> = driver
        .harness()
        .read(|read| {
            let derived = read.derived();
            let outputs = derived.node(node).map(|done| done.outputs.clone()).unwrap_or_default();
            outputs
                .iter()
                .filter_map(|body| derived.body(*body))
                .flat_map(|body| body.kinds.surfaces().values().copied())
                .collect()
        })
        .unwrap_or_default();
    [
        CountedAs { kind: SurfaceKind::Plane, words: key!("recognise-planes") },
        CountedAs { kind: SurfaceKind::Cylinder, words: key!("recognise-cylinders") },
        CountedAs { kind: SurfaceKind::Cone, words: key!("recognise-cones") },
        CountedAs { kind: SurfaceKind::Sphere, words: key!("recognise-spheres") },
        CountedAs { kind: SurfaceKind::Torus, words: key!("recognise-tori") },
        CountedAs { kind: SurfaceKind::Free, words: key!("recognise-free") },
    ]
    .into_iter()
    .filter_map(|counted| {
        let count = kinds.iter().filter(|kind| **kind == counted.kind).count();
        (count > 0).then(|| qymcad_phrase::Phrase::new(counted.words).with("n", qymcad_phrase::Arg::count(count)))
    })
    .collect()
}

/// A KEPT FILE OF A LONG NAME KEEPS ITS BUTTONS IN THE TREE: a cube brought in from a file of a name longer than the
/// tree is wide, the list of the kept files opened - both buttons of its row, bring in again and delete, stand inside
/// the tree, the name cut short before them. Reported behaviour: a long name neither wrapped nor was cut, and the
/// buttons of its row stood past the edge of the panel, out of reach until the panel was made wider.
#[test]
fn a_kept_file_of_a_long_name_keeps_its_buttons_in_the_tree() {
    let mut driver = start("import-long-name");
    let name = format!("{}.stl", "a_cube_brought_in_from_a_file_whose_name_runs_on_and_on".repeat(3));
    brought_in(&mut driver, qymcad_harness::NewDoc::Part, &name, cube_stl(10.0).as_bytes());
    let heading = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("tree-import-sources")).with("n", qymcad_phrase::Arg::count(1)));
    let header = driver.widgets(&heading).into_iter().find_map(|node| node.bounds).expect("the heading of the files");
    driver.click(header.center()).expect("the list of the kept files opened");
    driver.settle().expect("settled");
    let inside = |glyph: &str| {
        driver
            .widgets(glyph)
            .into_iter()
            .filter_map(|node| node.bounds)
            .any(|rect| rect.left() >= 0.0 && rect.right() <= crate::TREE_RIGHT && rect.top() > header.top())
    };
    let again = inside(egui_phosphor::regular::ARROW_CLOCKWISE);
    let delete = inside(egui_phosphor::regular::TRASH);
    driver.quit();
    assert!(again && delete, "the buttons of the row inside the tree: again {again}, delete {delete}");
}

/// THE STEP OF A FRAME COMES IN: `Rama.stp` (AP242, millimetres, 66 products, 57 solids), brought into a new
/// assembly through File, Import - the program does not refuse it, the assembly holds parts with bodies built, and the
/// one product that gives no face is named as not read.
/// Reported behaviour: STEP files that 0.1.1 imported, this one among them, were refused. A private sample: passed over
/// where it is not here.
#[test]
fn the_owners_step_of_a_frame_comes_in() {
    let Some(path) = crate::private_samples::sample("Rama.stp") else { return };
    let mut driver = start("import-rama");
    driver.new_document(qymcad_harness::NewDoc::Assembly).expect("a new assembly");
    driver.import(&path).expect("the file chosen");
    let asked = driver.harness().read(|read| read.pending().is_some() || !read.dialogs().is_empty()).unwrap_or(false);
    if asked {
        driver.enter().expect("the landing is taken");
        driver.settle().expect("the file lands");
    }
    let said = crate::part_profile::refusals(&driver);
    let parts = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components().store().iter().filter(|c| c.kind == qymcad_doc::ComponentKind::Part).count()
        })
        .unwrap_or(0);
    let bodies = driver.harness().read(|read| read.derived().bodies().len()).unwrap_or(0);
    // the product of the file that gave no face is named, not lost without a word
    let not_read = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("import-not-read")).with("list", qymcad_phrase::Arg::Text(String::new())),
    );
    let told: Vec<String> = driver.harness().told().into_iter().map(|told| told.words).collect();
    let named = told.iter().any(|words| words.starts_with(not_read.trim_end()));
    driver.quit();
    assert!(
        parts > 0 && bodies > 0 && named,
        "Rama.stp: {parts} parts, {bodies} bodies built, the empty product named {named}; said {said:?}, told {told:?}"
    );
}
