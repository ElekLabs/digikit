//! A page on screen, played over the real owner as SHOT's wave page draws it, with a block clock of the test's own: each draw asks the overview until the page has it (or has
//! heard a failure), then the window of its zoom. Data that arrives is on the page after one more draw, errors ask for none, and whatever a draw asks for, the page is drawn
//! again at most four times in a second.
use super::*;
use crate::peak_windows::BUSY_STEPS_MAX;
use crate::pool::table::{pool_add, pool_info, pool_set};
use crate::redraws::PERIOD_BLOCKS;
use dkrt_sdk::time::BLOCKS_PER_SECOND;
use dkrt_sdk::{E_BUSY, E_CHANGED, E_READ};

/// Most draws one change of the page may take.
const ROUNDS: u32 = 3;
/// The columns of the page's window.
const COLUMNS: u32 = 95;
/// Block time of one UI pass (60 a second).
const PASS: u32 = 25;
/// How long a page stays open with no input.
const SECONDS: u32 = 10;

std::thread_local! {
    static NOW: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The block clock a second on.
fn later() -> u32 {
    NOW.set(NOW.get() + BLOCKS_PER_SECOND);
    NOW.get()
}

/// An owner with one entry whose page is on screen.
trait Screen {
    /// `dk_sample_pool_peaks`.
    fn ask_overview(&mut self) -> i32;
    /// `dk_sample_pool_peaks_window` of the frames `[0, frames)`.
    fn ask_window(&mut self, frames: u32) -> i32;
    /// The owner's tick of a UI pass.
    fn pass(&mut self);
    /// The job task and the ends of the jobs, until nothing is left to do.
    fn run_jobs(&mut self);
    /// The file's tick at block clock `now`: is the page to be drawn again?
    fn redraw(&mut self, now: u32) -> bool;
}

/// A page open for [`SECONDS`] with no input, drawn once and then as often as it is asked: how often that was. No second holds more than four.
fn redrawn<S: Screen>(screen: &mut S, mut draw: impl FnMut(&mut S)) -> u32 {
    let start = later();
    draw(screen);
    let mut at = std::vec::Vec::new();
    for now in (start..start + SECONDS * BLOCKS_PER_SECOND).step_by(PASS as usize) {
        screen.pass();
        screen.run_jobs();
        if screen.redraw(now) {
            at.push(now);
            draw(screen);
        }
    }
    NOW.set(start + SECONDS * BLOCKS_PER_SECOND);
    for five in at.windows(5) {
        assert!(five[4] - five[0] >= BLOCKS_PER_SECOND, "{five:?}");
    }
    at.len() as u32
}

/// What the page keeps between its draws.
#[derive(Default)]
struct Page {
    /// The frames of the zoomed window; `None`: not zoomed, the overview only.
    zoom: Option<u32>,
    has_overview: bool,
    overview_failed: bool,
    /// What the last draw was told of the window.
    window: i32,
}

impl Page {
    fn zoomed(frames: u32) -> Self {
        Page {
            zoom: Some(frames),
            ..Page::default()
        }
    }

    /// `sample_view_update`, then `sample_view_window`.
    fn draw(&mut self, screen: &mut impl Screen) {
        if !self.has_overview && !self.overview_failed {
            let rc = screen.ask_overview();
            self.has_overview = rc > 0;
            self.overview_failed = rc <= 0 && rc != E_CHANGED && rc != E_BUSY;
        }
        if let Some(frames) = self.zoom {
            self.window = screen.ask_window(frames);
        }
    }

    /// Draw as an input makes the page draw, then as often as the service asks: how many draws that took.
    fn settle(&mut self, screen: &mut impl Screen) -> u32 {
        for draws in 1..=ROUNDS {
            self.draw(screen);
            screen.run_jobs();
            if !screen.redraw(later()) {
                return draws;
            }
        }
        panic!("the page is drawn again and again");
    }
}

/// A second window, asked only once the first one is there.
fn chained(screen: &mut impl Screen) {
    if screen.ask_window(900) > 0 {
        screen.ask_window(500);
    }
}

/// Two windows in each draw.
fn two_windows(screen: &mut impl Screen) {
    screen.ask_window(500);
    screen.ask_window(900);
}

// ---- the store backing (Syntakt): the overview and the window are jobs -------------------------------------------------------------

impl Screen for Store {
    fn ask_overview(&mut self) -> i32 {
        self.overview(0, self.tokens[0]).0
    }

    fn ask_window(&mut self, frames: u32) -> i32 {
        self.window(0, self.tokens[0], 0, frames, COLUMNS).0
    }

    fn pass(&mut self) {
        self.tick(1);
    }

    fn run_jobs(&mut self) {
        for _ in 0..10 * BUSY_STEPS_MAX {
            if self.core.jobs_queued() == 0 {
                return;
            }
            self.pump();
        }
        panic!("the jobs never ended");
    }

    fn redraw(&mut self, now: u32) -> bool {
        self.s.take_redraw(&self.core, now)
    }
}

/// Entry 0 on screen; entry 1 was loaded last, so the overview of entry 0 has to be counted.
fn syntakt() -> Store {
    let mut f = store(&[("a.nat", 40000, 2), ("b.nat", 700, 1)]);
    f.tick(2);
    f.redraw(later());
    f
}

#[test]
fn a_store_page_shows_each_arrival_after_one_more_draw() {
    let mut f = syntakt();
    let mut page = Page::zoomed(5000);
    assert_eq!(page.settle(&mut f), 2);
    assert!(page.has_overview);
    assert_eq!(page.window, COLUMNS as i32);
    for frames in [2000, 5000] {
        page.zoom = Some(frames);
        assert_eq!(page.settle(&mut f), 2, "{frames}");
        assert_eq!(page.window, COLUMNS as i32);
    }
    // nothing is asked when nothing arrived
    assert_eq!(page.settle(&mut f), 1);
    assert_eq!(redrawn(&mut f, |f| page.draw(f)), 0);
}

#[test]
fn a_store_page_of_a_slot_loaded_again_shows_the_new_sample() {
    let mut f = syntakt();
    Page::zoomed(500).settle(&mut f);
    add_file("c.nat", 900, 1);
    // SAFETY: NUL-terminated
    let rc = unsafe { pool_set(f.s.table, &f.core, f.handle, 0, c"c.nat".as_ptr().cast()) };
    assert_eq!(rc, 0);
    for _ in 0..400 {
        f.tick(1);
    }
    assert!(f.redraw(later()), "READY");
    let mut info = [0u8; 16];
    // SAFETY: 16 bytes
    let rc = unsafe { pool_info(f.s.table, &f.core, f.handle, 0, info.as_mut_ptr()) };
    assert_eq!(rc, 0);
    f.tokens[0] = u32::from_be_bytes([info[12], info[13], info[14], info[15]]);
    let mut page = Page::zoomed(500);
    assert_eq!(page.settle(&mut f), 2);
    assert!(page.has_overview);
    assert_eq!(page.window, COLUMNS as i32);
}

#[test]
fn a_store_page_asks_for_nothing_after_an_error_or_on_a_busy_store() {
    let mut f = syntakt();
    HOST.with(|h| h.borrow_mut().fail_from_sector = Some(0));
    let mut page = Page::zoomed(5000);
    assert_eq!(page.settle(&mut f), 1);
    // one read error: the next draw gets both
    HOST.with(|h| h.borrow_mut().fail_from_sector = None);
    assert_eq!(page.settle(&mut f), 2);
    assert!(page.has_overview);
    assert_eq!(page.window, COLUMNS as i32);

    let mut f = syntakt();
    HOST.with(|h| h.borrow_mut().busy_reads = u32::MAX);
    let mut page = Page::zoomed(5000);
    assert_eq!(page.settle(&mut f), 1);
    HOST.with(|h| h.borrow_mut().busy_reads = 0);
    assert_eq!(page.settle(&mut f), 2);
    assert!(page.has_overview);

    let mut f = syntakt();
    HOST.with(|h| h.borrow_mut().hash = 1);
    let mut page = Page::zoomed(5000);
    assert_eq!(page.settle(&mut f), 1);
    assert!(!page.has_overview);
}

#[test]
fn data_that_arrives_soon_after_a_redraw_waits_for_the_quarter_second() {
    let mut f = syntakt();
    f.ask_window(5000);
    f.run_jobs();
    // no clock reading: the flag waits for one
    assert!(!f.redraw(0));
    let start = later();
    assert!(f.redraw(start));
    f.ask_window(2000);
    f.run_jobs();
    assert!(!f.redraw(start + 10));
    assert!(!f.redraw(start + PERIOD_BLOCKS - 1));
    assert!(f.redraw(start + PERIOD_BLOCKS));
    assert!(!f.redraw(later()), "asked once");
}

/// Three entries; the last one holds the store's one overview.
fn syntakt_three() -> Store {
    let mut f = store(&[("a.nat", 40000, 2), ("b.nat", 700, 1), ("c.nat", 900, 1)]);
    f.tick(2);
    f.redraw(later());
    f
}

type Draw = fn(&mut Store);

/// Pages that replace what they just got: each is drawn again at the service's rate at most.
#[test]
fn a_store_page_is_drawn_again_four_times_a_second_at_most_whatever_it_asks() {
    let pages: [(&str, Draw); 5] = [
        ("chained windows", chained),
        ("two windows", two_windows),
        ("two overviews", |f| {
            f.overview(0, f.tokens[0]);
            f.overview(1, f.tokens[1]);
        }),
        ("three overviews", |f| {
            for entry in 0..3 {
                f.overview(entry, f.tokens[entry as usize]);
            }
        }),
        // this one comes to rest after one redraw
        ("an overview and another entry's window", |f| {
            f.overview(0, f.tokens[0]);
            f.window(1, f.tokens[1], 0, 500, COLUMNS);
        }),
    ];
    for (name, draw) in pages {
        let n = redrawn(&mut syntakt_three(), draw);
        assert!((1..=4 * SECONDS).contains(&n), "{name}: {n}");
    }
}

/// The overview starts again at each draw and takes the job from the window, whose end asks for the next draw: one bounded job after the other, at the service's rate.
#[test]
fn a_store_page_of_a_broken_file_is_drawn_again_four_times_a_second_at_most() {
    let mut f = syntakt();
    // the window reads the first sectors only, the overview the whole file
    HOST.with(|h| h.borrow_mut().fail_from_sector = Some(100));
    let mut page = Page::zoomed(5000);
    let n = redrawn(&mut f, |f| page.draw(f));
    assert!((2..=4 * SECONDS).contains(&n), "{n}");
}

#[test]
fn a_store_page_that_changes_its_pool_in_each_draw_is_drawn_again_four_times_a_second_at_most() {
    let mut f = syntakt();
    add_file("c.nat", 900, 1);
    let mut draws = 0;
    let n = redrawn(&mut f, |f| {
        draws += 1;
        let path = [c"b.nat", c"c.nat"][draws % 2];
        // SAFETY: NUL-terminated
        unsafe { pool_set(f.s.table, &f.core, f.handle, 1, path.as_ptr().cast()) };
    });
    assert!(n > 1, "each load asks: {n}");
}

// ---- the card backing (DT2, DN2): the adapter answers the overview at once, the window is a job --------------------------------------

std::thread_local! {
    /// What the adapter's `dkpool_peaks` answers, and what its window step ends with.
    static OVERVIEW: std::cell::Cell<i32> = const { std::cell::Cell::new(512) };
    static WINDOW: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

unsafe extern "C" fn card_peaks(_: *const Handle, _: *mut u8, _: u32) -> i32 {
    OVERVIEW.get()
}

unsafe extern "C" fn card_window(
    _: *const Handle,
    _: *const u8,
    _: u32,
    _: u32,
    _: u32,
    _: *mut i16,
    _: *mut u32,
) -> i32 {
    WINDOW.get()
}

unsafe extern "C" fn card_load(
    _: u32,
    _: *const dkrt_sdk::sample_tracks::FileId,
    _: *const u8,
    out: *mut Handle,
) -> i32 {
    *out = Handle {
        id: 1,
        token: 7,
        base_l: 0x1000,
        base_r: 0x2000,
        frames: 1000,
        rate: 48000,
        channels: 1,
    };
    0
}

unsafe extern "C" fn card_check(_: *const Handle) -> i32 {
    0
}

unsafe extern "C" fn card_room() -> u32 {
    1 << 20
}

struct Card {
    core: FakeCore,
    s: Box<Sut>,
    token: u32,
}

fn card() -> Card {
    ENDED.with(|e| e.borrow_mut().clear());
    let core = FakeCore::on_device(dkrt_abi::profiles::DT2.id);
    core.host.storage.add_file(
        dkrt_sdk::files::SAMPLES,
        b"SND/A",
        &native(1000, 1),
        0,
        [0; 32],
    );
    let t = table();
    PoolTable::reset(t, &core, true);
    let mut s = Box::new(samples(t));
    s.pool = Pool::new(Some(crate::pool::PoolFns {
        load: card_load,
        check: card_check,
        free_frames: card_room,
        peaks: Some(card_peaks),
        window_step: card_window,
        ..crate::pool::refusing()
    }));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    s.tracks.ready(4);
    let path = b"SND/A\0";
    // SAFETY: NUL-terminated
    assert_eq!(unsafe { pool_add(t, &core, 1, path.as_ptr()) }, 0);
    for _ in 0..50 {
        Ticker::<FakeCore>::tick(&mut *s, &core, tick_phase::EARLY);
        // SAFETY: the test's link writes are its own
        unsafe { core.link.borrow_mut().pump() };
    }
    let mut info = [0u8; 16];
    // SAFETY: 16 bytes
    assert_eq!(
        unsafe { pool_info(t, &core, 1, 0, info.as_mut_ptr()) },
        0,
        "READY"
    );
    assert!(s.take_redraw(&core, later()), "READY");
    let token = u32::from_be_bytes([info[12], info[13], info[14], info[15]]);
    Card { core, s, token }
}

impl Screen for Card {
    fn ask_overview(&mut self) -> i32 {
        let mut out = [0u8; 2048];
        // SAFETY: the buffer is a local
        let answer = unsafe { Answer::new(out.as_mut_ptr(), 2048) };
        self.s
            .peaks(&self.core, Entry::new(1, 0, self.token), answer)
    }

    fn ask_window(&mut self, frames: u32) -> i32 {
        let mut out = std::vec![0i16; 2 * COLUMNS as usize];
        let ask = WindowAsk::new(Entry::new(1, 0, self.token), 0, frames, COLUMNS);
        // SAFETY: the buffer is a local
        let answer = unsafe { Answer::new(out.as_mut_ptr().cast(), 4 * COLUMNS) };
        self.s.peaks_window(&self.core, ask, answer)
    }

    fn pass(&mut self) {
        Ticker::<FakeCore>::tick(&mut *self.s, &self.core, tick_phase::EARLY);
        // SAFETY: the test's link writes are its own
        unsafe { self.core.link.borrow_mut().pump() };
    }

    fn run_jobs(&mut self) {
        for _ in 0..10 * BUSY_STEPS_MAX {
            if self.core.jobs_queued() == 0 {
                return;
            }
            // SAFETY: the job's cells are the owner's own
            unsafe { self.core.job_pump() };
            for event in ENDED.with(|e| e.borrow_mut().drain(..).collect::<Vec<_>>()) {
                assert_eq!(event, PoolEvent::PeakDone);
                self.s.peak_done(&self.core);
            }
        }
        panic!("the jobs never ended");
    }

    fn redraw(&mut self, now: u32) -> bool {
        self.s.take_redraw(&self.core, now)
    }
}

#[test]
fn a_card_page_settles_however_its_answers_end() {
    for overview in [512, E_READ, E_CHANGED, E_BUSY] {
        for window in [0, E_READ, E_CHANGED, E_BUSY] {
            OVERVIEW.set(overview);
            WINDOW.set(window);
            let mut f = card();
            let mut page = Page::zoomed(1000);
            let case = std::format!("overview {overview}, window {window}");
            assert_eq!(
                page.settle(&mut f),
                if window == 0 { 2 } else { 1 },
                "{case}"
            );
            // an error is on the page at the next draw it makes of its own; a busy store is asked again
            assert_eq!(page.settle(&mut f), 1, "{case}");
            let want = match window {
                0 => COLUMNS as i32,
                E_BUSY => 0,
                error => error,
            };
            assert_eq!(page.window, want, "{case}");
            assert_eq!(Page::default().settle(&mut f), 1);
        }
    }
}

#[test]
fn a_card_entry_asks_once_when_it_is_ready() {
    // `card` took the one redraw of its load
    let mut f = card();
    assert_eq!(redrawn(&mut f, |_| {}), 0);
}

#[test]
fn a_card_page_is_drawn_again_four_times_a_second_at_most_whatever_it_asks() {
    OVERVIEW.set(512);
    WINDOW.set(0);
    let pages: [fn(&mut Card); 2] = [chained, two_windows];
    for draw in pages {
        let n = redrawn(&mut card(), draw);
        assert!(n > SECONDS, "the page does not come to rest: {n}");
    }
}
