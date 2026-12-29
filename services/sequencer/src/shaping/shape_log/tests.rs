use super::*;
use dkrt_test_support::{FakeCore, ServiceCall};

fn logs(core: &FakeCore) -> std::vec::Vec<(u16, u16, [u32; 5])> {
    core.calls()
        .into_iter()
        .filter_map(|c| match c {
            ServiceCall::Log { kind, flags, args } => Some((kind, flags, args)),
            _ => None,
        })
        .collect()
}

fn text(words: &[u32]) -> std::string::String {
    words
        .iter()
        .flat_map(|w| w.to_be_bytes())
        .take_while(|b| *b != 0)
        .map(char::from)
        .collect()
}

#[test]
fn a_refused_claim_names_the_track_and_the_owner_from_the_claimer() {
    let core = FakeCore::new();
    core.load_module(1, b"acme/shaper-and-more");
    ShapeLog::claim_refused(&core, 2, &ClaimConflict::new(5, 1));
    let [(kind, flags, args)] = logs(&core)[..] else {
        panic!("one record")
    };
    assert_eq!(kind, logk::SEQ_CLAIM_REFUSED);
    assert_eq!(flags & logk::F_ERROR, logk::F_ERROR);
    assert_eq!(flags >> logk::SOURCE_SHIFT, 2, "the claimer is the source");
    assert_eq!((args[0], args[1]), (5, 1));
    assert_eq!(text(&args[2..]), "acme/shaper-", "12 characters of the id");
}

#[test]
fn a_late_mask_names_the_track_the_count_and_the_owner() {
    let core = FakeCore::new();
    core.load_module(1, b"acme/shaper-x");
    ShapeLog::mask_late(&core, 3, 1, 4);
    let [(kind, flags, args)] = logs(&core)[..] else {
        panic!("one record")
    };
    assert_eq!(kind, logk::SEQ_MASK_LATE);
    assert_eq!(flags >> logk::SOURCE_SHIFT, 1);
    assert_eq!((args[0], args[1]), (3, 4));
    assert_eq!(text(&args[2..]), "acme/shaper-");
}
