use super::page_result;
use crate::about::{PROBLEMS, PROBLEM_BYTES, ROWS};
use crate::gauge::{LABEL_BYTES, VALUE_BYTES};
use crate::page::PageKind;
use crate::root::{self, RootAction};

/// The `DKM_*` numbers are written once, in C; the Rust answers must be the same.
#[test]
fn the_numbers_are_the_ones_of_the_header() {
    let header = include_str!("../../../../../apps/digikit-menu/src/dkm_pages.h");
    for (name, value) in [
        ("DKM_PAGE_MENU", PageKind::Menu as u32),
        ("DKM_PAGE_SCROLL", PageKind::Scroll as u32),
        ("DKM_PAGE_UNHANDLED", page_result::UNHANDLED),
        ("DKM_PAGE_CONSUMED", page_result::CONSUMED),
        ("DKM_PAGE_PICKED", page_result::PICKED),
        ("DKM_PAGE_BACK", page_result::BACK),
        ("DKM_ROOT_SAFE", RootAction::Safe as u32),
        ("DKM_ROOT_ABOUT", RootAction::About as u32),
        ("DKM_ROOT_HEALTH", RootAction::Health as u32),
        ("DKM_ROOT_MEMORY", RootAction::Memory as u32),
        ("DKM_ROOT_MODULES", RootAction::Modules as u32),
        ("DKM_ROOT_ROWS", root::ROWS as u32),
        ("DKM_ROOT_TEXT", root::TEXT_BYTES as u32),
        ("DKM_ABOUT_PROBLEMS", PROBLEMS as u32),
        ("DKM_ABOUT_PROBLEM", PROBLEM_BYTES as u32),
        ("DKM_ABOUT_ROWS", ROWS as u32),
        ("DKM_ABOUT_LABEL", crate::about::LABEL_BYTES as u32),
        ("DKM_ABOUT_VALUE", crate::about::VALUE_BYTES as u32),
        ("DKM_GAUGE_LABEL", LABEL_BYTES as u32),
        ("DKM_GAUGE_VALUE", VALUE_BYTES as u32),
    ] {
        let rest = header
            .split(&[name, " ="].concat())
            .nth(1)
            .unwrap_or_else(|| panic!("{name} is not in dkm_pages.h"));
        let number: u32 = rest
            .trim_start()
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(number, value, "{name}");
    }
}
