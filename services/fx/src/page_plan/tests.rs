use super::*;

fn list(pages: &[u32]) -> PageList {
    let mut l = PageList::default();
    for &p in pages {
        assert!(l.push(p));
    }
    l
}

fn placed(routes: [Option<Route>; MAX_FX]) -> Placed {
    Placed {
        first: 33,
        slots: 4,
        routes,
    }
}

#[test]
fn an_effect_has_its_page_in_the_view_of_its_route() {
    let p = placed([
        Some(Route::Master),
        Some(Route::Send),
        None,
        Some(Route::Send),
    ]);
    let of = |view, stock: &[u32]| pages(view, &list(stock), &p).as_slice().to_vec();
    assert_eq!(of(EffectView::Key, &[12]), [12, 37]);
    assert_eq!(of(EffectView::Send, &[13, 14, 15]), [13, 14, 15, 34, 36]);
    assert_eq!(of(EffectView::Master, &[16, 17]), [16, 17, 33]);
}

#[test]
fn without_effects_every_view_shows_its_stock_pages() {
    let p = placed([None; MAX_FX]);
    for view in VIEWS {
        assert_eq!(pages(view, &list(&[12]), &p).as_slice(), [12]);
    }
}

/// Five stock pages and four master effects: the ninth page is left out.
#[test]
fn a_ninth_page_is_left_out() {
    let p = placed([Some(Route::Master); MAX_FX]);
    let shown = pages(EffectView::Master, &list(&[16, 17, 18, 19, 20]), &p);
    assert_eq!(shown.as_slice(), [16, 17, 18, 19, 20, 33, 34, 35]);
}
