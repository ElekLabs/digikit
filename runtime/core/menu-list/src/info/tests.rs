extern crate std;

use super::{rows, Fit, InfoFacts, InfoRow, MAX_ROWS};
use crate::{Category, ModuleEntry, Pending};
use dkheader::category;
use std::string::String;
use std::vec::Vec;

fn facts() -> InfoFacts<'static> {
    InfoFacts {
        author: "dk",
        version: Some(1 << 16 | 2 << 8 | 10),
        size: "212K",
        dsp: "DSP 12%",
        cpu: "CPU 1%",
        needs: "",
        fit: Fit::Fits,
        result: "",
        traced: false,
    }
}

fn page(e: &ModuleEntry, f: &InfoFacts) -> Vec<(String, String)> {
    let mut out = [InfoRow::BLANK; MAX_ROWS];
    let n = rows(e, f, &mut out);
    out[..n]
        .iter()
        .map(|r| (r.label.into(), r.value().into()))
        .collect()
}

fn fx() -> ModuleEntry<'static> {
    ModuleEntry::new("dk/reverb", "reverb", Category::of(category::FX).unwrap())
}

fn value(page: &[(String, String)], label: &str) -> Option<String> {
    page.iter().find(|r| r.0 == label).map(|r| r.1.clone())
}

#[test]
fn a_page_has_the_facts_in_a_fixed_order() {
    let p = page(&fx(), &facts());
    let labels: Vec<_> = p.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(
        labels,
        ["KIND", "VERSION", "AUTHOR", "SIZE", "DSP", "CPU", "FITS", "STATUS"]
    );
    assert_eq!(value(&p, "VERSION").unwrap(), "1.2.10");
    assert_eq!(
        value(&p, "KIND").unwrap(),
        Category::of(category::FX).unwrap().word()
    );
    assert_eq!(value(&p, "FITS").unwrap(), "YES");
    assert_eq!(value(&p, "STATUS").unwrap(), "NOT LOADED");
}

#[test]
fn a_fact_the_menu_lacks_reads_as_dashes() {
    let mut f = facts();
    f.author = "";
    f.version = None;
    f.dsp = "";
    let p = page(&fx(), &f);
    assert_eq!(value(&p, "AUTHOR").unwrap(), "--");
    assert_eq!(value(&p, "VERSION").unwrap(), "--");
    assert_eq!(value(&p, "DSP").unwrap(), "--");
}

#[test]
fn needs_is_a_row_only_when_the_module_has_some() {
    let mut f = facts();
    assert!(value(&page(&fx(), &f), "NEEDS").is_none());
    f.needs = "DK-OSC";
    let p = page(&fx(), &f);
    assert_eq!(value(&p, "NEEDS").unwrap(), "DK-OSC");
    // the two rows a boot adds are not there
    assert_eq!(p.len(), MAX_ROWS - 2);
}

#[test]
fn the_boot_result_and_a_trace_build_follow_the_status() {
    let mut f = facts();
    (f.needs, f.result, f.traced) = ("DK-OSC", "REFUSED FULL CPU", true);
    let p = page(&fx(), &f);
    assert_eq!(value(&p, "RESULT").unwrap(), "REFUSED FULL CPU");
    assert_eq!(value(&p, "TRACE").unwrap(), "YES");
    assert_eq!(p.len(), MAX_ROWS);
}

#[test]
fn the_fit_verdict_gives_the_reason_a_module_does_not_fit() {
    let mut f = facts();
    f.fit = Fit::Wont("DSP 400K > 254K FREE");
    assert_eq!(
        value(&page(&fx(), &f), "FITS").unwrap(),
        "NO: DSP 400K > 254K FREE"
    );
    f.fit = Fit::NotCompatible("");
    assert_eq!(value(&page(&fx(), &f), "FITS").unwrap(), "NOT COMPATIBLE");
    f.fit = Fit::NotCompatible("BUILT FOR 0.19.0");
    assert_eq!(
        value(&page(&fx(), &f), "FITS").unwrap(),
        "NO: BUILT FOR 0.19.0"
    );
}

#[test]
fn an_unknown_fit_takes_back_a_yes_and_no_other_answer() {
    let row = |fit| {
        let mut f = facts();
        f.fit = fit;
        value(&page(&fx(), &f), "FITS").unwrap()
    };
    assert_eq!(row(Fit::of(0, "", false)), "YES");
    assert_eq!(row(Fit::of(0, "", true)), "UNKNOWN");
    assert_eq!(
        row(Fit::of(1, "CPU 2K > 1K FREE", true)),
        "NO: CPU 2K > 1K FREE"
    );
    assert_eq!(row(Fit::of(2, "", true)), "NOT COMPATIBLE");
}

#[test]
fn the_status_row_has_the_words_of_the_list() {
    let mut e = fx();
    e.loaded = true;
    assert_eq!(value(&page(&e, &facts()), "STATUS").unwrap(), "LOADED");
    e.pending = Pending::Unload;
    assert_eq!(value(&page(&e, &facts()), "STATUS").unwrap(), "WILL UNLOAD");
}

#[test]
fn a_value_longer_than_its_room_is_cut_not_overrun() {
    let mut f = facts();
    f.fit = Fit::Wont(
        "01234567890123456789012345678901234567890123456789012345678901234567890123456789",
    );
    let v = value(&page(&fx(), &f), "FITS").unwrap();
    assert_eq!(v.len(), super::VALUE_MAX);
}
