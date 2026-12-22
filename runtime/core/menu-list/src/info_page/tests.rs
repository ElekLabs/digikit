use super::{InfoPage, ROWS_ON_SCREEN};
use crate::{Category, Fit, InfoFacts, ModuleEntry};
use dkcontrols::{Control, ControlEvent, EventFlags};
use dkheader::category;

fn press(c: Control) -> ControlEvent {
    ControlEvent::key(c, EventFlags::from_bits(EventFlags::DOWN))
}

fn opened() -> InfoPage {
    let entry = ModuleEntry::new("m", "m", Category::of(category::FX).unwrap());
    let facts = InfoFacts {
        author: "dk",
        version: Some(1 << 16),
        size: "212K",
        dsp: "DSP 1%",
        cpu: "CPU 1%",
        needs: "DK-OSC",
        fit: Fit::Fits,
    };
    let mut p = InfoPage::new();
    p.open(&entry, &facts);
    p
}

#[test]
fn the_first_down_moves_the_top_and_it_stops_at_count_minus_fit() {
    let mut p = opened();
    let max = p.count() - ROWS_ON_SCREEN;
    assert!(max > 0);
    p.input(0, &press(Control::Down));
    assert_eq!(p.top(), 1);
    for _ in 0..20 {
        p.input(0, &press(Control::Down));
    }
    assert_eq!(p.top(), max);
}

#[test]
fn up_stops_at_the_first_row() {
    let mut p = opened();
    p.input(0, &press(Control::Down));
    for _ in 0..5 {
        p.input(0, &press(Control::Up));
    }
    assert_eq!(p.top(), 0);
}

#[test]
fn a_page_with_no_more_rows_than_fit_never_scrolls() {
    let mut p = opened();
    p.count = ROWS_ON_SCREEN;
    p.top.set_count(1);
    p.input(0, &press(Control::Down));
    assert_eq!(p.top(), 0);
}
