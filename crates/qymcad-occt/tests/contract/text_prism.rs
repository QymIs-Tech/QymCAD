//! A TEXT OF THE PROGRAM'S FONT EXTRUDES: the outlines of its letters, laid as the sketch lays them - each loop a closed
//! run of straight pieces, a piece of no length where a loop repeats its start left out - are pushed into one sound
//! body per letter set, of their area times the height, the counter of a letter left a hole.

use qymcad_curve2::arrange::{Region, TaggedCurve, regions};
use qymcad_curve2::text::{TextSpec, label};
use qymcad_curve2::wire::{EdgeRole, encode};
use qymcad_kernel_port::{Combine, PrismAsk, PrismReach, Profiles, ToolEnds, ToolSpan, Work};
use qymcad_math::tol;
use qymcad_math::{Frame3, Length, Point2};

use super::fixture::{Ask, Kernel};
use super::invariant::{Neighbours, faults};

/// The body the text lands as.
const LETTERS: u64 = 1;

/// The height of an em and of the push, mm.
const EM: f64 = 20.0;
const PUSH: f64 = 3.0;

/// How far the volume may stand from the area of the letters times the push, as a share.
const VOLUME_SHARE: f64 = 1e-6;

fn font() -> Vec<u8> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
    std::fs::read(format!("{root}/assets/fonts/LiberationSans-Bold.ttf")).expect("the font of the program")
}

/// Whether `point` stands in a hole of a region other than `own` of `all`: the counter of a letter is a region of its
/// own, lying in the hole of the letter, and is no material.
fn in_a_counter(point: Point2, own: usize, all: &[Region<usize>]) -> bool {
    all.iter().enumerate().any(|(k, region)| k != own && region.holes.iter().any(|hole| hole.contains(point)))
}

#[test]
fn the_letters_of_a_text_push_into_one_sound_body_their_counters_left_holes() {
    let bytes = font();
    let spec = TextSpec { font: &bytes, face: 0, text: "IO", height: Length::mm(EM), origin: Point2::ORIGIN };
    let loops = label(&spec).expect("the font writes IO");
    let curves: Vec<TaggedCurve<usize>> = loops
        .iter()
        .enumerate()
        .flat_map(|(k, l)| l.curves.iter().map(move |c| TaggedCurve { curve: c.clone(), tag: k }))
        .collect();
    let found = regions(&curves, tol::WELD);
    let material: Vec<&Region<usize>> = found
        .list
        .iter()
        .enumerate()
        .filter(|(k, region)| region.outer.centroid().is_some_and(|c| !in_a_counter(c, *k, &found.list)))
        .map(|(_, region)| region)
        .collect();
    let area: f64 = material
        .iter()
        .map(|r| r.outer.signed_area().abs() - r.holes.iter().map(|h| h.signed_area().abs()).sum::<f64>())
        .sum();
    let wires = material.iter().map(|r| encode(&r.outer, &r.holes, &|_| EdgeRole::Positional)).collect();
    let reach = PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(PUSH), ends: ToolEnds::Kept });
    let work = Work::Prism(PrismAsk {
        profiles: Profiles { plane: Frame3::WORLD, regions: wires },
        reach,
        combine: Combine::NewBody,
    });
    let mut k = Kernel::new();
    let landed = k.apply(Ask::new_body(LETTERS, work)).expect("the letters push into a body");
    let mut found_faults = faults(&k, &landed, Neighbours::OneFacePerSurface);
    let volume = k.volume(LETTERS);
    let want = area * PUSH;
    if (volume - want).abs() > VOLUME_SHARE * want {
        found_faults.push(format!("the letters hold {volume:.6} mm^3, their area times the push {want:.6}"));
    }
    if material.len() != 2 {
        found_faults.push(format!("{} regions of material, not the I and the ring of the O", material.len()));
    }
    assert!(found_faults.is_empty(), "{}", found_faults.join("\n"));
}
