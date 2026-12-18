//! What `CardProviders` makes of the `services/` listing of the card: a long folder, a busy store or any other listing error never flags a need that a
//! service on the card may meet; a whole listing flags the need that no file meets.
use super::card_providers::CardProviders;
use crate::package::loader::card_listing::CAND_MAX;
use crate::package::loader::discover::fake::{cards, FakeCards};
use dkheader::{name_hash, HardNeeds, Need};
use dkrt_sdk::DkrtStoreEntry;

fn hard_needs(name: &str) -> HardNeeds {
    let need = Need {
        service: name_hash(name),
        min_version: 0,
        hard: true,
    };
    HardNeeds::of(&[need], &[]).unwrap()
}

fn card_of(names: &[std::string::String]) -> FakeCards {
    cards(
        names
            .iter()
            .map(|n| (std::format!("services/{n}.dks"), std::vec![0u8; 8]))
            .collect(),
    )
}

fn read(card: &mut FakeCards) -> CardProviders {
    let mut buf = [const { unsafe { core::mem::zeroed::<DkrtStoreEntry>() } }; CAND_MAX + 1];
    unsafe { CardProviders::read(card, &mut buf) }
}

#[test]
fn a_folder_past_the_listing_limit_flags_no_need() {
    // the service the module needs is the 33rd file: the listing cannot say it is missing
    let names: std::vec::Vec<_> = (0..CAND_MAX + 1).map(|k| std::format!("s{k:02}")).collect();
    let last = names.last().unwrap().clone();
    let p = read(&mut card_of(&names));
    assert!(!p.leaves_unmet(&hard_needs(&last), &[]));
}

#[test]
fn a_complete_listing_flags_a_need_no_file_meets() {
    let p = read(&mut card_of(&["a".into(), "b".into()]));
    assert!(p.leaves_unmet(&hard_needs("fx"), &[]));
    assert!(!p.leaves_unmet(&hard_needs("a"), &[]));
}

#[test]
fn a_busy_store_lists_the_modules_and_flags_no_need() {
    let mut card = card_of(&["a".into()]);
    card.busy = true;
    let p = read(&mut card);
    assert!(!p.leaves_unmet(&hard_needs("fx"), &[]));
}

#[test]
fn a_card_without_the_folder_is_a_complete_empty_listing() {
    let p = read(&mut cards(std::vec![]));
    assert!(p.leaves_unmet(&hard_needs("fx"), &[]));
}

#[test]
fn a_listing_error_other_than_busy_flags_no_need() {
    let mut card = card_of(&["a".into()]);
    card.list_error = Some(dkrt_sdk::E_READ);
    let p = read(&mut card);
    assert!(!p.leaves_unmet(&hard_needs("fx"), &[]));
}

#[test]
fn exactly_the_listing_limit_is_a_complete_listing() {
    let names: std::vec::Vec<_> = (0..CAND_MAX).map(|k| std::format!("s{k:02}")).collect();
    let p = read(&mut card_of(&names));
    assert!(p.leaves_unmet(&hard_needs("fx"), &[]));
    assert!(!p.leaves_unmet(&hard_needs(&names[CAND_MAX - 1]), &[]));
}
