use super::*;
use dkrt_sdk::SEL_CEIL;

fn head() -> [[u8; SEL_PATH]; SEL_V1_PATHS] {
    let mut h = [[0u8; SEL_PATH]; SEL_V1_PATHS];
    for (k, p) in h.iter_mut().enumerate() {
        p[0] = b'h';
        p[1] = b'0' + k as u8;
    }
    h
}

/// Tail paths `t00`, `t01`, ... laid out `SEL_PATH` bytes apart.
fn tail(n: usize) -> std::vec::Vec<u8> {
    let mut t = std::vec![0u8; SEL_PATH * n];
    for k in 0..n {
        t[SEL_PATH * k..SEL_PATH * k + 3].copy_from_slice(std::format!("t{k:02}").as_bytes());
    }
    t
}

unsafe fn text(p: *const u8) -> std::string::String {
    let mut n = 0;
    while *p.add(n) != 0 {
        n += 1;
    }
    std::string::String::from_utf8(core::slice::from_raw_parts(p, n).to_vec()).unwrap()
}

#[test]
fn a_path_comes_from_the_head_or_the_tail_by_its_index() {
    let (h, t) = (head(), tail(SEL_CEIL - SEL_V1_PATHS));
    let p = BootPaths::new(&h, t.as_ptr(), SEL_CEIL);
    assert_eq!(p.count(), SEL_CEIL.min(BOOT_ROWS));
    unsafe {
        assert_eq!(text(p.path(0).unwrap()), "h0");
        assert_eq!(text(p.path(SEL_V1_PATHS - 1).unwrap()), "h7");
        assert_eq!(text(p.path(SEL_V1_PATHS).unwrap()), "t00");
        assert_eq!(text(p.path(SEL_V1_PATHS + 3).unwrap()), "t03");
        assert_eq!(
            text(p.path(p.count() - 1).unwrap()),
            std::format!("t{:02}", p.count() - 1 - SEL_V1_PATHS)
        );
        assert!(p.path(p.count()).is_none(), "none at the count");
    }
}

#[test]
fn a_selection_with_no_tail_is_the_head_whatever_the_count_says() {
    let h = head();
    let p = BootPaths::new(&h, core::ptr::null(), 20);
    assert_eq!(
        p.count(),
        SEL_V1_PATHS,
        "a tail that could not be read leaves the head's paths"
    );
    unsafe {
        assert!(p.path(SEL_V1_PATHS).is_none());
        assert!(p.path(SEL_V1_PATHS - 1).is_some());
    }
}

#[test]
fn a_short_selection_counts_only_its_paths() {
    let h = head();
    assert_eq!(BootPaths::new(&h, core::ptr::null(), 3).count(), 3);
}
