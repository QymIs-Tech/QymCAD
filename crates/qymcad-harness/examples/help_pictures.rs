//! THE PICTURES OF THE HELP of a tool at work: each state named here reached through the window as a person reaches it,
//! by a tool driven through the ordinary use its own contract holds (the point `Result`: its fixture, its picks,
//! applied) or by a fixture and the clicks of the article, and the 3D view drawn by the raster and written as PNG into
//! `docs/help/img/` under the name the article shows it by. Run with the names of the pictures to draw only those. Not
//! a check: a state that cannot be reached is printed, and the run goes on.

use std::io::Write as _;
use std::path::Path;

use qymcad_doc::AnyId;
use qymcad_harness::{CheckHome, Driver, Fixture, Machine, Only, PointAnswer, Tier, run_contract_only};
use qymcad_math::Point3;
use qymcad_tool::{Aim, ContractPoint, FieldKey, code};

/// One picture: its name in the help and how its state is reached from a fresh program.
struct Shot {
    picture: &'static str,
    reach: fn(&mut Driver) -> Result<(), String>,
}

/// The top of the first block of [`Fixture::TwoBlocksInAssembly`].
const FIRST_TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

const SHOTS: &[Shot] = &[
    Shot { picture: "assembly-external-refs", reach: neighbours_top_extruded },
    Shot { picture: "part-split-face", reach: |d| used(d, "part", code!("split-face")) },
    Shot { picture: "part-trim", reach: |d| used(d, "part", code!("trim")) },
    Shot { picture: "part-recognise", reach: |d| used(d, "part", code!("recognise")) },
    Shot { picture: "part-offset-surface", reach: |d| used(d, "part", code!("offset-surface")) },
    Shot { picture: "part-move-body", reach: |d| used(d, "part", code!("gizmo-step")) },
    Shot { picture: "sketch-select", reach: |d| Fixture::RectangleSidePicked.build(d).map_err(said) },
];

fn main() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = root.join("docs/help/img");
    let homes = root.join("target/qymcad-help-pictures");
    std::fs::create_dir_all(&homes).map_err(said)?;
    let only: Vec<String> = std::env::args().skip(1).collect();
    // what is written goes to the standard output as the report of the run
    let mut stdout = std::io::stdout().lock();
    for shot in SHOTS {
        if !only.is_empty() && !only.iter().any(|name| name == shot.picture) {
            continue;
        }
        let home = CheckHome::under(&homes, shot.picture).map_err(said)?;
        let mut driver = Driver::start(Machine::of(home)).map_err(said)?;
        match (shot.reach)(&mut driver).and_then(|()| driver.write_picture(&out, shot.picture).map_err(said)) {
            Ok(path) => drop(writeln!(stdout, "{}: {}", shot.picture, path.display())),
            Err(why) => drop(writeln!(stdout, "{}: not drawn: {why}", shot.picture)),
        }
        driver.quit();
    }
    Ok(())
}

/// The tool `tool` of the workbench `bench` driven by its contract's ordinary use.
fn used(driver: &mut Driver, bench: &'static str, tool: qymcad_tool::Code) -> Result<(), String> {
    let id = driver.tool(bench, tool).map_err(said)?;
    let contract = driver
        .harness()
        .contracts()
        .into_iter()
        .find(|contract| contract.tool == id)
        .ok_or(format!("no contract of {bench}:{}", id.tool.as_str()))?;
    let report = run_contract_only(driver, &contract, &Only { tier: Tier::Fast, points: vec![ContractPoint::Result] });
    let ran = report.points.iter().any(|point| {
        point.point == ContractPoint::Result
            && !matches!(point.answer, PointAnswer::PassedOver | PointAnswer::Skipped { .. })
    });
    if ran { Ok(()) } else { Err(format!("the ordinary use did not run: {:?}", report.gaps)) }
}

/// Two blocks in an assembly, the second stepped into with its neighbours in context, its extrusion taken and the top
/// of the first clicked, 5 and Enter: the extrusion of the second stands on a face of the first by an external
/// reference, the first shown beside it in context.
fn neighbours_top_extruded(driver: &mut Driver) -> Result<(), String> {
    Fixture::TwoBlocksInAssembly.build(driver).map_err(said)?;
    let second = driver.root_parts().map_err(said)?.get(1).copied().ok_or("no second block")?;
    driver.open_row(AnyId::Component(second)).map_err(said)?;
    let switch = driver.say(qymcad_phrase::key!("wb-in-context"));
    driver.press_words(&switch).map_err(said)?;
    driver.settle().map_err(said)?;
    let extrude = driver.tool("part", code!("extrude")).map_err(said)?;
    driver.take(&extrude).map_err(said)?;
    driver.click_aim(&Aim::Face(FIRST_TOP)).map_err(said)?;
    driver.settle().map_err(said)?;
    driver.type_field(&FieldKey::of(code!("length")), "5").map_err(said)?;
    driver.enter().map_err(said)?;
    driver.settle().map_err(said)
}

fn said(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}
