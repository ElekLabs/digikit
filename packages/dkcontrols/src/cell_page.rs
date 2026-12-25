use crate::{
    checked_chords, CellAction, Cells, Chord, Control, ControlEvent, EventFlags, KnobMotion,
    PagePeek, PeekAction,
};

/// Cells per page: the encoders A to D.
pub const CELLS_PER_ENCODER_PAGE: usize = 4;
/// The parameter page keys of a device (`Control::Page` 0 to 5).
pub const PAGE_KEYS: u8 = dkrt_sdk::focus::FOCUS_PAGE_KEYS as u8;
/// How long the value of the cell turned last stays shown once the turning ends: the turning-ended countdown of the knob motion (finding 201: 40 settle steps, 4 s).
/// A digikit default: the stock peek display time is **[O]**.
pub const VALUE_PEEK_MS: u32 = 4000;

/// The motions are per encoder, not per cell: the speed ratchet and the lockout carry across a page change, like the physical encoder they model.
///
/// The behaviour of a parameter page of cells (the first user is mantra's knob page). Owns the page of cells shown, one [`KnobMotion`] per encoder and which cell shows
/// its value. The values, the kinds and the count of the cells are the caller's, read per event from [`Cells`].
///
/// - Encoders A to D turn the cells of the page; E to H and an encoder with no cell are consumed.
/// - LEFT and RIGHT move between pages of four cells, when there is more than one; at the ends they are consumed.
/// - The cell turned last shows its value until the turning has ended for [`VALUE_PEEK_MS`] (each knob motion counts the block clock readings it is given), or the page changes.
/// - YES, NO and PAGE are not the page's. The parameter page keys are not either, so the view pool closes the page and passes them on, unless the page is built
///   [`with_page_keys`](CellPage::with_page_keys).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellPage {
    page: usize,
    motions: [KnobMotion; CELLS_PER_ENCODER_PAGE],
    peek: Option<usize>,
    keys: Option<(PagePeek, u8)>,
}

impl CellPage {
    /// The chords this behaviour acts on (a test walks the key space against it). LEFT and RIGHT act only with more than one page of cells, a press and its release both (they travel together).
    pub const CHORDS: &'static [Chord] = checked_chords(&[
        Chord::group(Control::Data(0), 0, 0),
        Chord::new(Control::Left, EventFlags::DOWN, 0),
        Chord::new(Control::Right, EventFlags::DOWN, 0),
        Chord::new(Control::Left, 0, EventFlags::DOWN),
        Chord::new(Control::Right, 0, EventFlags::DOWN),
    ]);

    /// A page of cells on page 0 that leaves the parameter page keys unhandled.
    pub const fn new() -> CellPage {
        CellPage {
            page: 0,
            motions: [KnobMotion::new(); CELLS_PER_ENCODER_PAGE],
            peek: None,
            keys: None,
        }
    }

    /// A page of cells that handles its own parameter page key `own` as [`PagePeek`] does: a tap cycles, the hold peeks. Other page keys stay unhandled. `None` when
    /// `own` is not a page key (0 to [`PAGE_KEYS`] - 1).
    pub const fn with_page_keys(own: u8) -> Option<CellPage> {
        if own >= PAGE_KEYS {
            return None;
        }
        let mut page = CellPage::new();
        page.keys = Some((PagePeek::new(), own));
        Some(page)
    }

    /// The chords of this page: [`CHORDS`](CellPage::CHORDS), and with [`with_page_keys`](CellPage::with_page_keys) also its own page key (the key itself, not the key group: the
    /// other page keys are not the page's).
    pub fn chords(&self) -> &'static [Chord] {
        match self.keys {
            Some((_, own)) => WITH_PAGE_KEY
                .get(usize::from(own))
                .map_or(Self::CHORDS, |chords| &chords[..]),
            None => Self::CHORDS,
        }
    }

    /// The page of cells shown, 0 for the first, for `count` cells now: the page is pulled back when the cells shrank since the last event, so a draw never shows a page that is
    /// gone.
    pub const fn page(&self, count: usize) -> usize {
        let last = Self::pages(count) - 1;
        if self.page > last {
            last
        } else {
            self.page
        }
    }

    /// The pages `count` cells make (at least 1).
    pub const fn pages(count: usize) -> usize {
        if count == 0 {
            1
        } else {
            count.div_ceil(CELLS_PER_ENCODER_PAGE)
        }
    }

    /// The cell that shows its value instead of its label, if any, at the block clock reading `now` for `count` cells now (none when its cell is gone, or when its turning ended).
    pub fn peeked(&self, now: u32, count: usize) -> Option<usize> {
        match self.peek {
            Some(cell)
                if cell < count && self.motions[cell % CELLS_PER_ENCODER_PAGE].turning(now) =>
            {
                Some(cell)
            }
            _ => None,
        }
    }

    /// The parameter page key peek of [`with_page_keys`](CellPage::with_page_keys): whether the all-values peek is on.
    pub fn key_peeking(&self) -> bool {
        self.keys.is_some_and(|(peek, _)| peek.peeking())
    }

    /// Apply one event at the block clock reading `now` (`dk_time_blocks`).
    pub fn handle(&mut self, now: u32, event: &ControlEvent, cells: &dyn Cells) -> CellAction {
        let count = cells.count();
        let pages = Self::pages(count);
        self.fit(count);
        // if-let chains, not a `match`: a match on a control becomes a PC-relative jump table, which is not ColdFire code
        let control = event.control();
        if let Control::Data(encoder) = control {
            self.turn(now, usize::from(encoder), event, cells)
        } else if let (Control::Left, true) = (control, pages > 1) {
            self.step(event, self.page.checked_sub(1), pages)
        } else if let (Control::Right, true) = (control, pages > 1) {
            self.step(event, Some(self.page + 1), pages)
        } else if let Control::Page(key) = control {
            self.page_key(key, event)
        } else {
            CellAction::Unhandled
        }
    }

    fn turn(
        &mut self,
        now: u32,
        encoder: usize,
        event: &ControlEvent,
        cells: &dyn Cells,
    ) -> CellAction {
        let cell = self.page * CELLS_PER_ENCODER_PAGE + encoder;
        if encoder >= CELLS_PER_ENCODER_PAGE || cell >= cells.count() {
            return CellAction::Consumed;
        }
        let state = cells.cell(cell);
        // the range was checked when the cells were declared (`Focus::add_cells`); a range that changed since (the caller reads it per event) is refused here, nothing changed
        if !state.fits() {
            return CellAction::BadRange { cell };
        }
        let (min, max) = state.span();
        let value = self.motions[encoder].turn(
            now,
            &state.curve,
            event.delta(),
            event.coarse() || event.pushed(),
            state.value,
            min..=max,
        );
        if event.delta() != 0 {
            self.peek = Some(cell);
        }
        if value == state.value {
            CellAction::Consumed
        } else {
            CellAction::Changed { cell, value }
        }
    }

    /// The cells may have gone while the page was open: pull the page back, and the peek with it when its cell is gone.
    fn fit(&mut self, count: usize) {
        self.page = self.page.min(Self::pages(count) - 1);
        if self.peek.is_some_and(|cell| cell >= count) {
            self.peek = None;
        }
    }

    /// A press moves the page; its release is consumed with it (a press and its release travel together).
    fn step(&mut self, event: &ControlEvent, page: Option<usize>, pages: usize) -> CellAction {
        if !event.down() {
            return CellAction::Consumed;
        }
        self.go_to(page, pages)
    }

    fn go_to(&mut self, page: Option<usize>, pages: usize) -> CellAction {
        match page {
            Some(p) if p < pages => {
                self.page = p;
                self.peek = None;
                CellAction::PageChanged
            }
            _ => CellAction::Consumed,
        }
    }

    fn page_key(&mut self, key: u8, event: &ControlEvent) -> CellAction {
        match &mut self.keys {
            Some((peek, own)) => {
                let is_own = key == *own;
                if !is_own {
                    // another page key only disarms the cycle; it is the pool's (it repeats and ends a peek for itself)
                    if event.first_press() {
                        peek.handle(false, event);
                    }
                    return CellAction::Unhandled;
                }
                match peek.handle(is_own, event) {
                    // the press of the own key arms the cycle and is the page's: its tap acts on the release, and every other event of the key is consumed with it (the contract of `Chord`)
                    PeekAction::None => CellAction::Consumed,
                    action => CellAction::PageKey(action),
                }
            }
            None => CellAction::Unhandled,
        }
    }
}

const fn page_key_chords(own: u8) -> [Chord; 6] {
    [
        Chord::group(Control::Data(0), 0, 0),
        Chord::new(Control::Left, EventFlags::DOWN, 0),
        Chord::new(Control::Right, EventFlags::DOWN, 0),
        Chord::new(Control::Left, 0, EventFlags::DOWN),
        Chord::new(Control::Right, 0, EventFlags::DOWN),
        Chord::new(Control::Page(own), 0, 0),
    ]
}

const fn page_key_table() -> [[Chord; 6]; PAGE_KEYS as usize] {
    let mut table = [page_key_chords(0); PAGE_KEYS as usize];
    let mut own = 1;
    while own < PAGE_KEYS {
        table[own as usize] = page_key_chords(own);
        own += 1;
    }
    table
}

// the lists of a page that handles its own page key are as long as `page_key_chords` makes them
const _: () = assert!(6 <= dkrt_sdk::MAX_CHORDS);

/// The chords of a page that handles its own page key, one list per key.
static WITH_PAGE_KEY: [[Chord; 6]; PAGE_KEYS as usize] = page_key_table();

impl Default for CellPage {
    fn default() -> CellPage {
        CellPage::new()
    }
}

#[cfg(test)]
mod tests;
