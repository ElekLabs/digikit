//! One key script being played, with the behaviour the device runs for its component, and the story's block clock. A parameter page and a side panel are the `Focus` chain of `dkcontrols`
//! (what the `dk_focus` glue serves); the browser is the device's own `Browser` of `dkrt-menu-list`, driven through the C entry points of the MODULES view (`list_browser.rs`). A frame is a fresh
//! player over the first steps of the script, so a frame is a pure function of the script. A scenario proves the behaviours and the model; the C view's wiring of keys to them still needs its device test.
use super::c_types::*;
use super::list_browser::ListBrowser;
use super::shortcuts_page::{StoryPage, StoryShortcuts};
use super::story_cells::StoryCells;
use dkcontrols::{
    control_event, CellAction, CellPage, Chord, ChordSink, Component, ComponentAction, ComponentId,
    Focus, PanelSide, PeekAction, RouteResult, ScrollAction, ScrollView, SidePanel, ToggleAction,
    TrackToggle, CELLS_PER_PAGE,
};

const _: () = assert!(
    CELLS_PER_PAGE <= CELLS_MAX,
    "a toggle page reports its cells in `state.value`"
);

/// The view pool's copy of the chords is not a story's business.
struct NoSink;
impl ChordSink for NoSink {
    fn set_chords(&mut self, _chords: &'static [Chord], _modal: bool) {}
}

/// The behaviour of the script's component.
enum Behaviour {
    /// A component of a focus chain, focused.
    Focus(Box<Focus>, ComponentId),
    /// The MODULES browser.
    List(ListBrowser),
    /// A scroll view over the script's rows.
    Scroll(ScrollView),
    /// The SHORTCUTS page over its sample source.
    Shortcuts(StoryShortcuts),
}

pub struct Player {
    behaviour: Behaviour,
    /// The script's chord table, for its capture steps.
    chords: *const CChord,
    chord_count: u32,
    cells: StoryCells,
    now: u32,
    handled: bool,
    /// The cell whose value the page changed last, as the module records it (its selection).
    changed: i32,
    /// The taps of the page's own parameter page key: the module's page cycle counts them.
    page_taps: u32,
    /// TOGGLE: whether each cell, counted over all pages, is on. The caller owns it, as a screen owns the state of its cells (the behaviour only says which cell a key switches).
    lit: Vec<bool>,
}

impl Player {
    /// The component the script declares, focused, over its cells, with the clock at 0. A script the behaviours refuse (a bad cell, a feel nobody defined) panics: a story that cannot be played has no frame.
    pub fn new(script: &CScript) -> Player {
        let declared: &[CCell] = if script.cells.is_null() {
            &[]
        } else {
            // SAFETY: a script's cell table: `cell_count` entries, static in the story file
            unsafe { std::slice::from_raw_parts(script.cells, script.cell_count as usize) }
        };
        let cells = StoryCells::new(declared);
        let behaviour = if script.component == SCRIPT_LIST {
            Behaviour::List(ListBrowser::new(script))
        } else if script.component == SCRIPT_SCROLL {
            let mut view = ScrollView::new();
            view.set_content(script.scroll_rows as usize, script.scroll_fit as usize);
            Behaviour::Scroll(view)
        } else if script.component == SCRIPT_SHORTCUTS {
            Behaviour::Shortcuts(StoryShortcuts::new())
        } else if script.component == SCRIPT_SHORTCUTS_READ_ONLY {
            Behaviour::Shortcuts(StoryShortcuts::read_only())
        } else {
            let mut sink = NoSink;
            let mut focus = Box::new(Focus::new(&mut sink));
            let id = if script.component == SCRIPT_PANEL {
                let panel = SidePanel::new(script.has_left != 0, script.has_right != 0);
                focus.add(Component::Panel(panel), &mut sink)
            } else if script.component == SCRIPT_TOGGLE {
                focus.add(
                    Component::Toggle(TrackToggle::new(script.pages as usize)),
                    &mut sink,
                )
            } else if script.component == SCRIPT_CELLS {
                let page = if script.own_page_key >= NO_PAGE_KEY {
                    CellPage::new()
                } else {
                    CellPage::with_page_keys(script.own_page_key as u8)
                        .expect("a page key of a story script is 0 to 5")
                };
                focus.add_cells(page, &cells, &mut sink)
            } else {
                panic!(
                    "a story script of component {} has no behaviour",
                    script.component
                )
            }
            .expect("the component of a story script is declared");
            Behaviour::Focus(focus, id)
        };
        Player {
            behaviour,
            chords: script.chords,
            chord_count: if script.chords.is_null() {
                0
            } else {
                script.chord_count
            },
            cells,
            now: 0,
            handled: false,
            changed: -1,
            page_taps: 0,
            lit: if script.component == SCRIPT_TOGGLE {
                (0..script.pages as usize * CELLS_PER_PAGE)
                    .map(|n| n < u32::BITS as usize && script.on_mask >> n & 1 != 0)
                    .collect()
            } else {
                Vec::new()
            },
        }
    }

    /// The block clock reading the script has reached.
    pub fn now(&self) -> u32 {
        self.now
    }

    /// One step: an event routed to the focused component at the current clock reading, or the clock moving on.
    pub fn step(&mut self, step: &CStep) {
        if step.kind == STEP_ADVANCE {
            self.now = self.now.wrapping_add(step.blocks);
            if let Behaviour::Shortcuts(page) = &mut self.behaviour {
                page.tick();
            }
            return;
        }
        if step.kind == STEP_CAPTURE {
            let Behaviour::Shortcuts(page) = &mut self.behaviour else {
                panic!("only a SHORTCUTS script completes a chord");
            };
            // SAFETY: a script's chord table: `chord_count` entries, static in the story file
            let chords =
                unsafe { std::slice::from_raw_parts(self.chords, self.chord_count as usize) };
            page.complete(&chords[step.blocks as usize]);
            return;
        }
        if step.kind == STEP_ANSWER {
            let Behaviour::Shortcuts(page) = &mut self.behaviour else {
                panic!("only a SHORTCUTS script answers the stock confirm");
            };
            page.answer(step.blocks != 0);
            return;
        }
        assert!(
            step.kind == STEP_EVENT,
            "a story step is an event, an advance or a chord"
        );
        let e = &step.event;
        let result = match &mut self.behaviour {
            Behaviour::List(list) => {
                self.handled = list.input(self.now, e);
                return;
            }
            Behaviour::Scroll(view) => {
                let event = control_event(e.kind, e.control, e.flags, e.delta, e.coarse != 0)
                    .expect("the event of a story step is a key or an encoder turn");
                self.handled = view.handle(self.now, &event) != ScrollAction::Unhandled;
                return;
            }
            Behaviour::Shortcuts(page) => {
                self.handled = page.input(self.now, e);
                return;
            }
            Behaviour::Focus(focus, _) => {
                let event = control_event(e.kind, e.control, e.flags, e.delta, e.coarse != 0)
                    .expect("the event of a story step is a key or an encoder turn");
                focus.route(self.now, &event, 0, &self.cells)
            }
        };
        self.handled = matches!(result, RouteResult::HandledBy(..));
        // the module writes the value the page proposed
        if let RouteResult::HandledBy(
            _,
            ComponentAction::Cells(CellAction::Changed { cell, value }),
        ) = result
        {
            self.cells.set(cell, value);
            self.changed = cell as i32;
        } else if let RouteResult::HandledBy(
            _,
            ComponentAction::Toggle(ToggleAction::Toggle(cell)),
        ) = result
        {
            self.lit[cell] = !self.lit[cell];
            self.changed = cell as i32;
        } else if let RouteResult::HandledBy(
            _,
            ComponentAction::Cells(CellAction::PageKey(PeekAction::NextPage)),
        ) = result
        {
            self.page_taps += 1;
        }
    }

    /// The SHORTCUTS page the script played, for the draw that follows it (`None` for another component).
    pub fn into_shortcuts(self) -> Option<Box<StoryPage>> {
        match self.behaviour {
            Behaviour::Shortcuts(page) => Some(page.into_page()),
            _ => None,
        }
    }

    /// What the component shows now.
    pub fn state(&self) -> CState {
        let mut state = CState {
            now: self.now,
            handled: u32::from(self.handled),
            peeked: -1,
            changed: self.changed,
            page_taps: self.page_taps,
            panel: -1,
            ..CState::default()
        };
        match &self.behaviour {
            Behaviour::List(list) => {
                state.selected = list.cursor();
                // `value[row]`: the script's entry on each row, the order the browser shows them in
                for (row, slot) in state.value.iter_mut().enumerate() {
                    *slot = list.entry_of_row(row as u32);
                }
            }
            Behaviour::Scroll(view) => state.top = view.top() as u32,
            Behaviour::Shortcuts(page) => state.selected = page.cursor(),
            Behaviour::Focus(focus, id) => match focus.get(*id) {
                Some(Component::Cells(page)) => {
                    let count = dkcontrols::Cells::count(&self.cells);
                    state.page = page.page(count) as u32;
                    state.peeked = page.peeked(self.now, count).map_or(-1, |c| c as i32);
                    state.key_peek = u32::from(page.key_peeking());
                    for (i, slot) in state.value.iter_mut().enumerate().take(count) {
                        *slot = self.cells.value(i);
                    }
                }
                Some(Component::Toggle(toggle)) => {
                    state.page = toggle.page() as u32;
                    // `value[k]`: 1 when the cell the key `k` switches on this page is on
                    for (k, slot) in state.value.iter_mut().enumerate().take(CELLS_PER_PAGE) {
                        *slot = i32::from(self.lit[toggle.page() * CELLS_PER_PAGE + k]);
                    }
                }
                Some(Component::Panel(panel)) => {
                    state.panel =
                        panel
                            .open()
                            .map_or(-1, |side| if side == PanelSide::Left { 0 } else { 1 });
                }
                _ => {}
            },
        }
        state
    }
}

#[cfg(test)]
mod tests;
