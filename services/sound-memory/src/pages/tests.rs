use super::*;

const BASE: u32 = 0x8053_1000;

fn pages(total: u32) -> Pages {
    Pages::new(BASE, total * PAGE_BYTES as u32).unwrap()
}

fn run(start: u32, count: u32) -> Extent {
    Extent { start, count }
}

#[test]
fn only_an_aligned_range_above_the_stock_writes_and_inside_the_alias_is_taken() {
    let p = Pages::new(BASE, 0x0ff8_0000).unwrap();
    assert_eq!((p.total(), p.address(0)), (65_408, 0x1014_c400));
    for (base, bytes) in [
        (0x8052_0000, 4096),
        (BASE + 2, 4096),
        (BASE, 0),
        (BASE, 100),
        (0x9fff_f000, 8192),
    ] {
        assert!(Pages::new(base, bytes).is_none(), "{base:#x} {bytes}");
    }
}

#[test]
fn runs_are_taken_first_fit_and_given_back_as_one() {
    let mut p = pages(30);
    assert_eq!(
        [p.take(10), p.take(10), p.take(10)],
        [Some(0), Some(10), Some(20)]
    );
    assert_eq!(p.take(1), None);
    p.put(run(0, 10));
    p.put(run(20, 10));
    assert_eq!((p.take(11), p.longest([].into_iter())), (None, 10));
    assert_eq!(p.longest([run(10, 10)].into_iter()), 30);
    p.put(run(10, 10));
    assert_eq!(p.take(30), Some(0));
}
