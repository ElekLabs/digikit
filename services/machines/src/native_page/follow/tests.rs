use super::*;

#[derive(Default)]
struct FakeVoice {
    selected: Option<u32>,
    selects: u32,
    clears: u32,
    sounding: bool,
}
impl Voice for FakeVoice {
    fn select(&mut self, track: u32) {
        self.selected = Some(track);
        self.selects += 1;
    }
    fn clear(&mut self) {
        self.selected = None;
        self.clears += 1;
    }
    fn sounding(&mut self, track: u32) -> bool {
        self.sounding && self.selected == Some(track)
    }
}

#[derive(Default)]
struct FakeScreen {
    top: bool,
    shows: Option<u32>,
    redraws: u32,
}
impl Screen for FakeScreen {
    fn on_top(&mut self, _: usize) -> bool {
        self.top
    }
    fn asking(&mut self, _: usize) -> Option<u32> {
        self.shows
    }
    fn invalidate(&mut self, _: usize) {
        self.redraws += 1;
    }
}

fn asking(track: u32) -> (Follow, FakeVoice, FakeScreen) {
    let mut f = Follow::new();
    let mut v = FakeVoice::default();
    f.drawn(7, 9, Some(track), &mut v);
    (
        f,
        v,
        FakeScreen {
            top: true,
            shows: Some(track),
            redraws: 0,
        },
    )
}

#[test]
fn a_page_that_asks_selects_its_track_once() {
    let (mut f, mut v, _) = asking(3);
    f.drawn(7, 9, Some(3), &mut v);
    assert_eq!((v.selected, v.selects), (Some(3), 1));
    f.drawn(7, 9, Some(4), &mut v);
    assert_eq!((v.selected, v.selects), (Some(4), 2));
}

#[test]
fn a_page_that_does_not_ask_clears_and_costs_nothing() {
    let (mut f, mut v, mut s) = asking(3);
    f.drawn(7, 9, None, &mut v);
    assert_eq!((v.selected, v.clears), (None, 1));
    f.drawn(7, 9, None, &mut v);
    assert_eq!(v.clears, 1);
    v.sounding = true;
    for t in 1..1000 {
        f.tick(t * PERIOD_BLOCKS, &mut v, &mut s);
    }
    assert_eq!(s.redraws, 0);
}

#[test]
fn it_redraws_every_period_while_sounding_and_once_after() {
    let (mut f, mut v, mut s) = asking(0);
    f.tick(1000, &mut v, &mut s);
    assert_eq!(s.redraws, 0);
    v.sounding = true;
    f.tick(1000 + 10, &mut v, &mut s);
    assert_eq!(s.redraws, 0, "inside the period");
    for k in 1..=4 {
        f.tick(1000 + k * PERIOD_BLOCKS, &mut v, &mut s);
    }
    assert_eq!(s.redraws, 4);
    v.sounding = false;
    f.tick(1000 + 5 * PERIOD_BLOCKS, &mut v, &mut s);
    assert_eq!(s.redraws, 5, "the last redraw");
    f.tick(1000 + 6 * PERIOD_BLOCKS, &mut v, &mut s);
    assert_eq!(s.redraws, 5);
}

#[test]
fn it_stops_when_the_page_left_the_screen() {
    let (mut f, mut v, mut s) = asking(2);
    v.sounding = true;
    s.shows = None;
    f.tick(500, &mut v, &mut s);
    assert_eq!((s.redraws, v.selected), (0, None));
    s.shows = Some(2);
    f.tick(900, &mut v, &mut s);
    assert_eq!(
        s.redraws, 0,
        "not followed until the next draw selects again"
    );
}

#[test]
fn it_stops_when_another_view_is_on_top() {
    let (mut f, mut v, mut s) = asking(2);
    v.sounding = true;
    s.top = false;
    f.tick(500, &mut v, &mut s);
    assert_eq!((s.redraws, v.selected), (0, None));
}

#[test]
fn no_counter_no_redraw() {
    let (mut f, mut v, mut s) = asking(1);
    v.sounding = true;
    f.tick(0, &mut v, &mut s);
    assert_eq!(s.redraws, 0);
}

#[test]
fn the_counter_wraps() {
    let (mut f, mut v, mut s) = asking(1);
    v.sounding = true;
    f.tick(u32::MAX - 10, &mut v, &mut s);
    f.tick(PERIOD_BLOCKS, &mut v, &mut s);
    assert_eq!(s.redraws, 2);
}
