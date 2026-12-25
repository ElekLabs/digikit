//! The page rows of a module: their strings are the service's, and none of the firmware's words points into the service after its stop.
mod fixture;

use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::mem::FwMem;
use dkrt_abi::provider::Provider;
use dkrt_sdk::limits;
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_rows::rows_info::w;
use dkrt_test_support::contract::Lifecycle;
use dkrt_test_support::Driver;
use dkrt_test_support::FakeCore;
use dkrt_test_support::Provided;
pub use fixture::file::*;
use fixture::*;

/// A loaded module's page row names its page and title as `std::string` representations: the row's words are the address of the characters, and length, capacity and -1 stand before them.
/// The image's `mf_ensure` made the strings of the reserved rows before a module filled them; the service writes them with the row. Only a device with page rows has any.
#[test]
fn a_loaded_page_row_names_its_page_and_title_as_string_representations() {
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let mut with_rows = 0;
    for p in dkrt_abi::profiles::ALL.iter().filter(|p| p.has_dsp) {
        let f = fixture(p.id);
        let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
        assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
        let s = reg();
        let Some(k) = s
            .pages
            .consumers::<_, { limits::PAGE_ROWS }>(&l.core)
            .iter()
            .position(|o| *o == 1)
        else {
            continue;
        };
        with_rows += 1;
        let row = 0x60_0080 + 0x80 * k as u32;
        unsafe {
            let (name, title) = (l.core.rd(row), l.core.rd(row + 4));
            for (word, rep, text) in [
                (name, &s.s.rep_pname[k], &s.s.page_name[k]),
                (title, &s.s.rep_ptitle[k], &s.s.page_title[k]),
            ] {
                assert_eq!(
                    word,
                    DevAddr::of_ptr(rep.as_ptr()).get() + 12,
                    "the characters of the representation"
                );
                let n = text.iter().position(|b| *b == 0).unwrap();
                assert!(n > 0);
                let w = |i: usize| u32::from_be_bytes(rep[4 * i..4 * i + 4].try_into().unwrap());
                assert_eq!((w(0), w(1), w(2)), (n as u32, n as u32, 0xffff_ffff));
                assert_eq!(&rep[12..12 + n + 1], &text[..n + 1]);
            }
        }
        l.unload(0);
    }
    assert_eq!(with_rows, 1, "one device has page rows");
}

/// A service stop frees the service's buffers: after it no word of the firmware's memory points into the owner, though a machine row is still held as a MISSING placeholder (a
/// plain unload with the number in the sticky map). The table rewrites the held rows when it removes the service (`remove_owner`); on the device with page rows their name and
/// title go back to the image's static empty string with the rest of the row.
#[test]
fn a_service_stop_leaves_no_row_pointing_into_the_service_with_a_missing_row_held() {
    use dkrt_test_support::contract::locked;
    let _g = locked();
    for dev in dkrt_abi::profiles::ALL
        .iter()
        .filter(|p| p.has_dsp)
        .map(|p| p.id)
    {
        let f = fixture(dev);
        let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
        assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
        l.unload(0);
        assert_eq!(missing_row(&l.core), (true, true, true), "dev {dev}: held");
        let owner = l.driver.owner(&l.core).expect("the owner");
        let (lo, hi) = (owner.start, owner.end);
        let points_in = |core: &FakeCore| -> Vec<u32> {
            core.mem
                .borrow()
                .iter()
                .filter(|(_, v)| **v >= lo && **v < hi)
                .map(|(a, _)| *a)
                .collect()
        };
        assert!(
            !points_in(&l.core).is_empty(),
            "dev {dev}: the placeholder points into the service before the stop"
        );
        Provider::stop(&mut Machines::new(), &l.core);
        l.core
            .tables()
            .vacate(dkrt_test_support::SERVICE_PACKAGE, true);
        assert_eq!(
            points_in(&l.core),
            Vec::<u32>::new(),
            "dev {dev}: no firmware word points into the service after the stop"
        );
        // the service is down: no owner holds the MISSING row, so the table has rewritten it to its boot values (the own-DSP word included)
        let (name_empty, _, own_held) = missing_row(&l.core);
        assert!(
            name_empty && !own_held,
            "dev {dev}: the held row is back to its boot value"
        );
        if unsafe { dkrt_abi::mem::iw(dkrt_svc_rows::rows_info(&l.core), w::PG_ROWS) } != 0 {
            for k in 0..limits::PAGE_ROWS as u32 {
                let row = 0x60_0080 + 0x80 * k;
                assert_eq!(
                    unsafe { (l.core.rd(row), l.core.rd(row + 4)) },
                    (GAP_PAGE_REP, GAP_PAGE_REP),
                    "page row {k}: the image's static empty string"
                );
            }
        }
    }
}
