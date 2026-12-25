//! THE CHECK OF A PATH FOR CLASHES IS TOLD AS IT ENDED, over every way it ends: no clash is no word, a clash is its
//! words, a check still running is waited for, and one refused is said to be no check, with its reason.

use qymcad_cam::CamRefusal;
use qymcad_toolpath::BlockRefusal;

use super::*;

/// The answer of a check that found `found`.
fn answered(found: Vec<PathClash>) -> Seen<Arc<Clashes>> {
    Seen::Ready(Arc::new(Clashes { found, runs: Arc::new(OverlayList { items: Vec::new() }) }))
}

#[test]
fn a_check_that_gave_no_answer_is_never_told_as_a_clean_path() {
    assert!(matches!(check_said(answered(Vec::new())), Seen::Ready(None)), "a clean path says nothing");
    let clash = PathClash { kind: ClashKind::HolderInFixture, stretch: 0, until: 0, depth: 1.0 };
    let Seen::Ready(Some(said)) = check_said(answered(vec![clash])) else { panic!("a clash says nothing") };
    assert_eq!(said, Phrase::new(key!("cam-clash-holder-in-fixture")).with("n", Arg::count(1)));
    assert!(matches!(check_said(Seen::Waiting), Seen::Waiting), "a check still running is waited for");
    for block in [BlockRefusal::NoBox, BlockRefusal::NoCell] {
        let why = CamRefusal::Block { block }.phrase();
        let Seen::Ready(Some(said)) = check_said(Seen::Refused(why.clone())) else {
            panic!("a check refused by {block:?} is told as a clean path")
        };
        let wanted = Phrase::new(key!("cam-clash-unchecked")).with("why", Arg::Phrase(Box::new(why)));
        assert_eq!(said, wanted, "{block:?}");
    }
}
