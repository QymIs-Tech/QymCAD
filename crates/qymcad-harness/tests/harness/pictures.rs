//! THE PICTURE OF THE WINDOW IS THE PICTURE OF WHAT IT SHOWS: the block built in two runs of the program shows the same
//! picture of the window, past 0.2 % of its pixels none apart, and a tool taken makes it another.

use qymcad_harness::{Against, Driver, Fixture};
use qymcad_raster::Picture;
use qymcad_tool::code;

use crate::start;

/// The share of the pixels two pictures of one screen may differ in: the released comparison's.
const SAME_SHARE: f64 = 0.002;

/// The picture of the window as it stands, the program come to rest.
fn picture(driver: &mut Driver) -> Picture {
    driver.settle().expect("settled");
    driver.harness().window_picture().expect("a picture of the window").picture
}

/// The share of the pixels the picture got differs from the one wanted in; all of them where their sizes differ.
fn apart(pair: Against<&Picture>) -> f64 {
    let Against { want, got } = pair;
    if want.size() != got.size() {
        return 1.0;
    }
    let differ = want.pixels().iter().zip(got.pixels()).filter(|(a, b)| a != b).count();
    let total = want.pixels().len().max(1);
    let differ = u32::try_from(differ).unwrap_or(u32::MAX);
    let total = u32::try_from(total).unwrap_or(u32::MAX);
    f64::from(differ) / f64::from(total)
}

#[test]
fn two_runs_show_one_picture_and_a_tool_taken_makes_another() {
    let mut first = start("pictures-first");
    Fixture::Block.build(&mut first).expect("the block");
    let one = picture(&mut first);
    first.quit();
    let mut second = start("pictures-second");
    Fixture::Block.build(&mut second).expect("the block");
    let other = picture(&mut second);
    let sketch = second.tool("part", code!("sketch")).expect("the sketch tool");
    second.take(&sketch).expect("taken");
    let taken = picture(&mut second);
    second.quit();
    let same = apart(Against { want: &one, got: &other });
    let changed = apart(Against { want: &other, got: &taken });
    assert!(same <= SAME_SHARE, "two runs show pictures {:.3} % apart", same * 100.0);
    assert!(changed > SAME_SHARE, "a tool taken changed {:.3} % of the picture", changed * 100.0);
}
