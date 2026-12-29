use super::*;
use crate::native_page::source_pages::SourcePages;
use dkrt_abi::profiles::ST;
use dkrt_test_support::FakeCore;

/// A source view on the Syntakt: it shows `track`, and every track holds type `ty`.
struct View {
    served: bool,
    page: u32,
    track: u32,
    ty: i32,
}
impl SourceView for View {
    fn served(&self) -> bool {
        self.served
    }
    fn page(&self) -> u32 {
        self.page
    }
    fn machine(&self) -> TrackMachine {
        TrackMachine::of(&core(), self.track, self.ty)
    }
    fn track_type(&self, _: u32) -> i32 {
        self.ty
    }
}

fn core() -> FakeCore {
    FakeCore::on_device(ST.id)
}

/// The page code of a module: a code on each of its pages that names the page, none for a stock type.
fn page_code(ty: i32, page: u32) -> Option<i32> {
    (ty >= ST.dyn_type_first as i32).then_some(40 + page as i32)
}

/// The codes of the knob for the view's own track and for the same track as one more of a multi-track edit (the view then shows track 0).
fn codes(track: u32, ty: i32, page: u32) -> (i32, i32) {
    let view = |shown| View {
        served: true,
        page,
        track: shown,
        ty,
    };
    (
        SourceKnob::code(&view(track), page_code),
        SourceKnob::multi_code(&core(), &view(0), track, page_code),
    )
}

#[test]
fn our_type_has_its_page_codes_on_track_7_and_no_parameter_from_track_8_on() {
    let ours = ST.dyn_type_first as i32;
    let skip = SourcePages::SKIP;
    for page in [0, 1] {
        let code = 40 + page as i32;
        assert_eq!(codes(7, ours, page), (code, code), "page {page}");
        assert_eq!(codes(8, ours, page), (skip, skip), "page {page}");
    }
}

#[test]
fn a_stock_type_keeps_the_stock_lookup_and_is_left_out_of_a_later_page() {
    let stock = TrackMachine::STOCK;
    for track in [7, 8] {
        assert_eq!(codes(track, 1, 0), (stock, stock), "track {track}");
        assert_eq!(
            codes(track, 1, 1),
            (stock, SourcePages::SKIP),
            "track {track}"
        );
    }
}

#[test]
fn a_view_that_is_not_served_is_left_to_the_stock_lookup() {
    let view = View {
        served: false,
        page: 0,
        track: 8,
        ty: ST.dyn_type_first as i32,
    };
    let none = |_, _| -> Option<i32> { panic!("no page is asked") };
    assert_eq!(SourceKnob::code(&view, none), TrackMachine::STOCK);
    assert_eq!(
        SourceKnob::multi_code(&core(), &view, 8, none),
        TrackMachine::STOCK
    );
}
