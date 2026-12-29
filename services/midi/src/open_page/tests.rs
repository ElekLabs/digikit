use super::*;
use std::collections::BTreeMap;

const COVER: u32 = 1;
const PAGE: u32 = 2;
const LED: u32 = 3;
const MENU: u32 = 4;

fn page(views: &[(u32, u32)]) -> Option<u32> {
    open_page(views.iter().copied(), COVER, |class| class == PAGE)
}

#[test]
fn the_page_is_below_the_cover_whatever_rests_between_them() {
    assert_eq!(
        page(&[(10, COVER), (11, LED), (12, PAGE), (13, LED)]),
        Some(12)
    );
    assert_eq!(
        page(&[(10, COVER), (11, LED), (12, LED), (13, PAGE)]),
        Some(13)
    );
}

#[test]
fn anything_over_the_cover_means_no_page_is_open() {
    assert_eq!(page(&[(9, MENU), (10, COVER), (12, PAGE)]), None);
    assert_eq!(page(&[]), None);
    assert_eq!(page(&[(10, COVER), (11, LED)]), None, "no page at all");
}

#[test]
fn a_class_derives_from_its_base_through_the_typeinfo_chain() {
    // vtable 0x100 -> info 0x1000 -> info 0x2000 -> info 0x3000 (no base); 0x300 is the vtable of the middle one
    let words = BTreeMap::from([
        (0x100 - 4, 0x1000),
        (0x1008, 0x2000),
        (0x2008, 0x3000),
        (0x300 - 4, 0x2000),
        (0x400 - 4, 0x4000),
    ]);
    let word = |a: u32| words.get(&a).copied();
    assert!(derives(0x300, 0x300, word));
    assert!(derives(0x100, 0x300, word));
    assert!(!derives(0x400, 0x300, word));
    assert!(!derives(0x300, 0x100, word));
}
