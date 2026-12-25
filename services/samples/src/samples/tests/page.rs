//! A page on screen, played over the real owner as SHOT's wave page draws it: each draw asks the overview until the page has it (or has
//! heard a failure), then the window of its zoom. The jobs run to their end, and the page is drawn again when the owner asks for it.
//! However a job ends, the draws stop after a few rounds, and a success is on the page after one more draw.
use super::*;
use crate::peak_windows::BUSY_STEPS_MAX;
use crate::pool::table::{pool_add, pool_info, pool_set};
use dkrt_sdk::{E_BUSY, E_CHANGED, E_READ};

/// Most draws one change of the page may take.
const ROUNDS: u32 = 3;
/// The columns of the page's window.
const COLUMNS: u32 = 95;

/// An owner with one entry whose page is on screen.
trait Screen {
    /// `dk_sample_pool_peaks`.
    fn ask_overview(&mut self) -> i32;
    /// `dk_sample_pool_peaks_window` of the frames `[0, frames)`.
    fn ask_window(&mut self, frames: u32) -> i32;
    /// The job task and the ends of the jobs, until nothing is left to do.
    fn run_jobs(&mut self);
    /// The file's tick: is the page to be drawn again?
    fn redraw(&mut self) -> bool;
}

/// What the page keeps between its draws.
#[derive(Default)]
struct Page {
    /// The frames of the zoomed window; `None`: not zoomed, the overview only.
    zoom: Option<u32>,
    /// A second window, asked before the zoomed one in each draw.
    other: Option<u32>,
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
        if let Some(frames) = self.other {
            screen.ask_window(frames);
        }
        if let Some(frames) = self.zoom {
            self.window = screen.ask_window(frames);
        }
    }

    /// Draw as an input makes the page draw, then as often as the owner asks: how many draws that took. `before` runs before each draw.
    fn settle_with<S: Screen>(&mut self, screen: &mut S, mut before: impl FnMut()) -> u32 {
        for draws in 1..=ROUNDS {
            before();
            self.draw(screen);
            screen.run_jobs();
            if !screen.redraw() {
                return draws;
            }
        }
        panic!("the page is drawn again and again");
    }

    fn settle(&mut self, screen: &mut impl Screen) -> u32 {
        self.settle_with(screen, || {})
    }
}

// ---- the store backing (Syntakt): the overview and the window are jobs -------------------------------------------------------------

impl Screen for Store {
    fn ask_overview(&mut self) -> i32 {
        self.overview(0, self.tokens[0]).0
    }

    fn ask_window(&mut self, frames: u32) -> i32 {
        self.window(0, self.tokens[0], 0, frames, COLUMNS).0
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

    fn redraw(&mut self) -> bool {
        self.s.take_redraw(&self.core)
    }
}

/// Entry 0 on screen; entry 1 was loaded last, so the overview of entry 0 has to be counted.
fn syntakt() -> Store {
    let mut f = store(&[("a.nat", 40000, 2), ("b.nat", 700, 1)]);
    f.tick(2);
    f.redraw();
    f
}

#[test]
fn a_store_page_shows_both_answers_at_its_second_draw() {
    let mut f = syntakt();
    let mut page = Page::zoomed(5000);
    assert_eq!(page.settle(&mut f), 2);
    assert!(page.has_overview);
    assert_eq!(page.window, COLUMNS as i32);
}

#[test]
fn a_store_page_shows_each_zoom_at_its_second_draw() {
    let mut f = syntakt();
    let mut page = Page::zoomed(5000);
    page.settle(&mut f);
    for frames in [2000, 5000] {
        page.zoom = Some(frames);
        assert_eq!(page.settle(&mut f), 2, "{frames}");
        assert_eq!(page.window, COLUMNS as i32);
    }
    // the same zoom again is there at once
    assert_eq!(page.settle(&mut f), 1);
    assert_eq!(page.window, COLUMNS as i32);
}

#[test]
fn a_store_page_that_asks_two_windows_in_each_draw_settles() {
    let mut f = syntakt();
    let mut page = Page::zoomed(5000);
    page.other = Some(2000);
    assert_eq!(page.settle(&mut f), 2);
    assert_eq!(page.settle(&mut f), 1);
}

#[test]
fn a_store_page_of_a_slot_loaded_again_shows_the_new_sample() {
    let mut f = syntakt();
    let mut page = Page::zoomed(500);
    page.settle(&mut f);
    add_file("c.nat", 900, 1);
    // SAFETY: NUL-terminated
    let rc = unsafe { pool_set(f.s.table, &f.core, f.handle, 0, c"c.nat".as_ptr().cast()) };
    assert_eq!(rc, 0);
    for _ in 0..400 {
        f.tick(1);
    }
    assert!(f.redraw(), "READY");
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

/// The overview starts again at each draw and takes the job, and with it the window: the page is as it is without any redraw.
#[test]
fn a_store_page_whose_overview_cannot_be_read_settles() {
    let mut f = syntakt();
    // the window reads the first sectors only, the overview the whole file
    HOST.with(|h| h.borrow_mut().fail_from_sector = Some(100));
    let mut page = Page::zoomed(5000);
    assert_eq!(page.settle(&mut f), 2);
    assert_eq!(page.settle(&mut f), 1);
    assert!(!page.has_overview && !page.overview_failed);
    assert_eq!(page.window, 0);
}

#[test]
fn a_store_page_gets_its_overview_at_the_draw_after_one_read_error() {
    for zoom in [None, Some(5000)] {
        let mut f = syntakt();
        HOST.with(|h| h.borrow_mut().fail_from_sector = Some(0));
        let mut page = Page {
            zoom,
            ..Page::default()
        };
        assert_eq!(page.settle(&mut f), 1, "an error asks for no draw");
        HOST.with(|h| h.borrow_mut().fail_from_sector = None);
        assert_eq!(page.settle(&mut f), 2);
        assert!(page.has_overview);
        if zoom.is_some() {
            assert_eq!(page.window, COLUMNS as i32);
        }
    }
}

#[test]
fn a_store_page_of_a_replaced_file_settles() {
    let mut f = syntakt();
    HOST.with(|h| h.borrow_mut().hash = 1);
    let mut page = Page::zoomed(5000);
    assert_eq!(page.settle(&mut f), 1);
    assert_eq!(page.settle(&mut f), 1);
    assert!(!page.has_overview);
    assert_eq!(Page::default().settle(&mut f), 1);
}

#[test]
fn a_store_page_whose_overview_stays_busy_settles() {
    let mut f = syntakt();
    let mut page = Page::zoomed(5000);
    // the reads of one job, taken by the overview, which each draw starts first
    let busy = || HOST.with(|h| h.borrow_mut().busy_reads = BUSY_STEPS_MAX + 1);
    assert_eq!(page.settle_with(&mut f, busy), 2);
    assert!(!page.has_overview);
    // the next input asks again, and the store answers
    HOST.with(|h| h.borrow_mut().busy_reads = 0);
    assert_eq!(page.settle(&mut f), 2);
    assert!(page.has_overview);
    assert_eq!(page.window, COLUMNS as i32);
}

#[test]
fn a_store_page_on_a_busy_store_settles_and_gets_both_at_a_later_draw() {
    let mut f = syntakt();
    HOST.with(|h| h.borrow_mut().busy_reads = u32::MAX);
    let mut page = Page::zoomed(5000);
    assert_eq!(page.settle(&mut f), 1);
    assert_eq!(Page::default().settle(&mut f), 1);
    HOST.with(|h| h.borrow_mut().busy_reads = 0);
    assert_eq!(page.settle(&mut f), 2);
    assert!(page.has_overview);
    assert_eq!(page.window, COLUMNS as i32);
}

#[test]
fn a_store_page_without_a_zoom_shows_its_overview_at_the_second_draw() {
    let mut f = syntakt();
    let mut page = Page::default();
    assert_eq!(page.settle(&mut f), 2);
    assert!(page.has_overview);
}

/// A page that asks what `draw` asks, drawn by its inputs: each input's draws stop, and after the first one no draw asks for another.
fn settles(f: &mut Store, mut draw: impl FnMut(&mut Store)) {
    for input in 0..6 {
        let mut draws = 1;
        loop {
            draw(f);
            f.run_jobs();
            if !f.redraw() {
                break;
            }
            draws += 1;
            assert!(draws <= ROUNDS, "the page is drawn again and again");
        }
        assert!(input == 0 || draws == 1, "input {input}: {draws} draws");
    }
}

/// Three entries; the last one holds the store's one overview.
fn syntakt_three() -> Store {
    let mut f = store(&[("a.nat", 40000, 2), ("b.nat", 700, 1), ("c.nat", 900, 1)]);
    f.tick(2);
    f.redraw();
    f
}

#[test]
fn a_store_page_with_the_overviews_of_two_or_three_entries_settles() {
    for entries in [&[0, 1][..], &[0, 1, 2]] {
        let mut f = syntakt_three();
        settles(&mut f, |f| {
            for &entry in entries {
                f.overview(entry, f.tokens[entry as usize]);
            }
        });
    }
}

#[test]
fn a_store_page_with_an_overview_and_a_window_of_another_entry_settles() {
    let mut f = syntakt_three();
    settles(&mut f, |f| {
        f.overview(0, f.tokens[0]);
        f.window(1, f.tokens[1], 0, 500, COLUMNS);
    });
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
    s.take_redraw(&core);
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

    fn redraw(&mut self) -> bool {
        self.s.take_redraw(&self.core)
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
fn a_card_page_with_two_windows_in_each_draw_settles() {
    OVERVIEW.set(512);
    WINDOW.set(0);
    let mut f = card();
    let mut page = Page::zoomed(1000);
    page.other = Some(500);
    assert_eq!(page.settle(&mut f), 2);
}
