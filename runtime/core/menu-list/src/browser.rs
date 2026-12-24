//! [`Browser`]: the one owner of the state behind the MODULES browser view: the list model and the focus over its screens.
//!
//! The screens of the view are components of one dkcontrols [`Focus`], the same owner the C `dk_focus` serves to modules: the list of modules, the left panel (SORT and FILTER), the right panel (LOAD
//! or UNLOAD and INFO) and the INFO page. Which screen is open is which component has the focus; the cursors and the scroll position are the components' own. The browser keeps what no component
//! decides: the module model, the pages of the left panel and what a pick means, and the INFO rows.

use crate::actions::{Action, ActionsPanel};
use crate::info::InfoFacts;
use crate::info_page::InfoPage;
use crate::panel::{Choice, LeftPanel, Show};
use crate::{BrowserAction, ModuleEntry, ModuleList};
use dkcontrols::{
    Chord, ChordSink, Component, ComponentAction, ComponentId, Control, ControlEvent, Focus,
    ListAction, ListCursor, PanelAction, PanelSide, RouteResult, Rows, ScrollAction, ScrollView,
    SidePanel, Sources,
};

#[cfg(test)]
mod tests;

/// The components of the browser's focus, in the order they are added.
const LIST: ComponentId = ComponentId::new(0);
const LEFT: ComponentId = ComponentId::new(1);
const RIGHT: ComponentId = ComponentId::new(2);
const INFO: ComponentId = ComponentId::new(3);

/// The rows of the list the focus reads on every event: the visible modules, none of them a header.
struct ModuleRows(usize);

impl Rows for ModuleRows {
    fn count(&self) -> usize {
        self.0
    }

    fn selectable(&self, _row: usize) -> bool {
        true
    }
}

/// The keys and turns a locked list takes and does nothing with: the ones it moves, picks, leaves and opens by. Transport and the rest go on.
fn held_by_lock(control: Control) -> bool {
    control == Control::Up
        || control == Control::Down
        || control == Control::Left
        || control == Control::Right
        || control == Control::Yes
        || control == Control::No
        || control == Control::LevelPush
        || control == Control::Level
        || matches!(control, Control::EncoderClick(_) | Control::Data(_))
}

/// Where the chords go while the browser has no view to push them to (it is built before the view opens): nowhere, and [`Browser::connect`] pushes the current list.
struct Detached;

impl ChordSink for Detached {
    fn set_chords(&mut self, _chords: &'static [Chord], _modal: bool) {}
}

/// Whether the list holds every module file of the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listing {
    Whole,
    /// The card has modules that the list does not hold.
    Cut,
    /// The card was not counted: the list may not hold them all.
    Unknown,
}

impl Listing {
    /// What the bar says of it, empty for nothing.
    fn notice(self) -> &'static str {
        // compares, not a `match`: see [`crate::capi`]
        if self == Listing::Cut {
            "NOT ALL SHOWN"
        } else if self == Listing::Unknown {
            "MAY NOT SHOW ALL"
        } else {
            ""
        }
    }
}

/// The list of modules and the stock list behaviour on it. The view draws from the browser's queries and changes it only through these verbs; the cursor is the list component of the focus (the
/// stock feel of keys, repeats and the level encoder), and it stays on the same module when the entries or the sort and filter change. The left panel offers the sort and the filter; its choices
/// are applied here, to the one list. The right panel offers LOAD or UNLOAD and INFO for the module under the cursor; the INFO page takes the keys while it is open.
pub struct Browser {
    list: ModuleList<'static>,
    focus: Focus,
    panel: LeftPanel,
    actions: ActionsPanel,
    info: InfoPage,
    /// While an apply runs the list is read-only.
    locked: bool,
    /// What the bar says whether a filter is on or not (safe mode), empty for nothing.
    notice: &'static str,
    listing: Listing,
    /// The view the chords of the focus go to (null before [`connect`](Self::connect)).
    view: *mut u8,
}

impl Browser {
    /// Writes an empty browser into `slot` (see [`ModuleList::init`]).
    ///
    /// # Safety
    /// `slot` is valid for writes and aligned.
    pub unsafe fn init(slot: *mut Browser) {
        ModuleList::init(core::ptr::addr_of_mut!((*slot).list));
        let mut focus = Focus::new(&mut Detached);
        for component in [
            Component::List(ListCursor::stock()),
            Component::Panel(SidePanel::new(PanelSide::Left)),
            Component::Panel(SidePanel::new(PanelSide::Right)),
            Component::Scroll(ScrollView::new()),
        ] {
            focus.add(component, &mut Detached).ok();
        }
        core::ptr::addr_of_mut!((*slot).focus).write(focus);
        core::ptr::addr_of_mut!((*slot).panel).write(LeftPanel::new());
        core::ptr::addr_of_mut!((*slot).actions).write(ActionsPanel::new());
        core::ptr::addr_of_mut!((*slot).info).write(InfoPage::new());
        core::ptr::addr_of_mut!((*slot).locked).write(false);
        core::ptr::addr_of_mut!((*slot).notice).write("");
        core::ptr::addr_of_mut!((*slot).listing).write(Listing::Whole);
        core::ptr::addr_of_mut!((*slot).view).write(core::ptr::null_mut());
    }

    /// The view the chords go to, and the chords of the component that has the focus now. Safe to repeat.
    pub fn connect(&mut self, view: *mut u8, sink: &mut dyn ChordSink) {
        self.view = view;
        if let Some(id) = self.focus.focused() {
            self.move_focus(id, sink);
        }
    }

    /// The view of [`connect`](Self::connect), null before it.
    pub fn view(&self) -> *mut u8 {
        self.view
    }

    fn move_focus(&mut self, id: ComponentId, sink: &mut dyn ChordSink) {
        // the four components are added in `init`: a move to one of them cannot fail
        self.focus.set(id, sink).ok();
    }

    fn list_cursor(&self) -> Option<&ListCursor> {
        match self.focus.get(LIST) {
            Some(Component::List(c)) => Some(c),
            _ => None,
        }
    }

    fn list_mut(&mut self) -> Option<&mut ListCursor> {
        match self.focus.get_mut(LIST) {
            Some(Component::List(c)) => Some(c),
            _ => None,
        }
    }

    fn panel_of(&self, id: ComponentId) -> Option<&SidePanel> {
        match self.focus.get(id) {
            Some(Component::Panel(p)) => Some(p),
            _ => None,
        }
    }

    fn show_panel(&mut self, id: ComponentId, show: Show) {
        if let Some(Component::Panel(p)) = self.focus.get_mut(id) {
            p.show(show.count, show.row);
        }
    }

    fn scroll_mut(&mut self) -> Option<&mut ScrollView> {
        match self.focus.get_mut(INFO) {
            Some(Component::Scroll(s)) => Some(s),
            _ => None,
        }
    }

    /// Replaces the entries; the cursor follows the module it was on.
    pub fn rebuild(&mut self, entries: &[ModuleEntry<'static>]) {
        self.rebuild_with(entries.len(), |i| entries[i]);
    }

    /// [`rebuild`](Self::rebuild) over `count` entries that `entry` makes one at a time.
    pub fn rebuild_with(&mut self, count: usize, entry: impl Fn(usize) -> ModuleEntry<'static>) {
        let row = self.list.rebuild_with(count, entry, self.cursor());
        self.reselect(row);
    }

    /// The one place the list's cursor is set after the rows changed: the rows there are now, the cursor on `row`.
    fn reselect(&mut self, row: usize) {
        let count = self.list.visible_count();
        if let Some(c) = self.list_mut() {
            c.set_count(count);
            c.select(row);
        }
    }

    /// The number of rows shown.
    pub fn count(&self) -> usize {
        self.list.visible_count()
    }

    /// The row the cursor is on (0 when there is no row).
    pub fn cursor(&self) -> usize {
        self.list_cursor().map_or(0, ListCursor::selected)
    }

    /// The rows the boxes hold now: the draw of the list and the draw of an open panel report them on every frame, so a FUNC move steps by what the screen shows.
    pub fn set_shown(&mut self, list_rows: usize, panel_rows: usize) {
        if let Some(c) = self.list_mut() {
            c.set_visible(list_rows);
        }
        for id in [LEFT, RIGHT] {
            if let Some(Component::Panel(p)) = self.focus.get_mut(id) {
                p.set_visible(panel_rows);
            }
        }
    }

    /// One input event at the block clock reading `now`: the focused screen's (the INFO page, a panel, or the list: `Picked` is YES released on a row, `Back` NO released). A move of the focus pushes
    /// the new component's chords to `sink`.
    pub fn input(
        &mut self,
        now: u32,
        event: &ControlEvent,
        sink: &mut dyn ChordSink,
    ) -> BrowserAction {
        if self.locked && held_by_lock(event.control()) {
            return BrowserAction::Consumed;
        }
        let rows = ModuleRows(self.list.visible_count());
        let sources = Sources::none().with_rows(&rows);
        let RouteResult::HandledBy(id, action) = self.focus.route(now, event, 0, &sources) else {
            return self.unhandled(event);
        };
        // compares, not a `match`: a match over the variants compiles to a jump table in the code section, which the ColdFire image check refuses
        if id == LIST {
            self.list_input(event, action, sink)
        } else if id == LEFT {
            self.left_input(event, action, sink)
        } else if id == RIGHT {
            self.right_input(action, sink)
        } else {
            self.info_input(action, sink)
        }
    }

    /// Makes the list read-only (an apply runs): its keys are taken and do nothing, every other key goes on. An open panel or page closes. Safe to repeat.
    pub fn set_locked(&mut self, locked: bool, sink: &mut dyn ChordSink) {
        self.locked = locked;
        if locked && self.focus.focused() != Some(LIST) {
            self.move_focus(LIST, sink);
        }
    }

    /// The text the bar at the foot shows before the filter's, empty for none.
    pub fn set_notice(&mut self, notice: &'static str) {
        self.notice = notice;
    }

    /// Whether the bar says that modules are missing from the list.
    pub fn set_listing(&mut self, listing: Listing) {
        self.listing = listing;
    }

    /// An event no component took. The INFO page is modal over the list: YES, the sides and the encoder keys are taken and do nothing.
    fn unhandled(&self, event: &ControlEvent) -> BrowserAction {
        let control = event.control();
        let modal = control == Control::Yes
            || control == Control::LevelPush
            || control == Control::Left
            || control == Control::Right
            || matches!(control, Control::EncoderClick(_));
        if self.info_open() && modal {
            BrowserAction::Consumed
        } else {
            BrowserAction::Unhandled
        }
    }

    fn list_input(
        &mut self,
        event: &ControlEvent,
        action: ComponentAction,
        sink: &mut dyn ChordSink,
    ) -> BrowserAction {
        let ComponentAction::List(action) = action else {
            return BrowserAction::Consumed;
        };
        if action == ListAction::Moved {
            BrowserAction::Moved
        } else if action == ListAction::Back {
            BrowserAction::Back
        } else if let ListAction::Picked(row) = action {
            BrowserAction::Picked(row)
        } else if matches!(action, ListAction::Adjusted(_)) && event.first_press() {
            // LEFT and RIGHT would adjust an item, and a module has no value: they open the panels
            self.open_side(event.control(), sink);
            BrowserAction::Consumed
        } else {
            BrowserAction::Consumed
        }
    }

    /// LEFT opens the left panel; RIGHT opens the right panel when a row is under the cursor.
    fn open_side(&mut self, control: Control, sink: &mut dyn ChordSink) {
        if control == Control::Left {
            let show = self.panel.reset(&self.list);
            self.show_panel(LEFT, show);
            self.move_focus(LEFT, sink);
        } else if control == Control::Right {
            if let Some(e) = self.list.visible(self.cursor()) {
                self.actions.show(e.ticked(), e.settings);
                self.show_panel(
                    RIGHT,
                    Show {
                        count: self.actions.count(),
                        row: 0,
                    },
                );
                self.move_focus(RIGHT, sink);
            }
        }
    }

    fn left_input(
        &mut self,
        event: &ControlEvent,
        action: ComponentAction,
        sink: &mut dyn ChordSink,
    ) -> BrowserAction {
        let ComponentAction::Panel(action) = action else {
            return BrowserAction::Consumed;
        };
        if action == PanelAction::Leave {
            // NO on a page below the first goes back one page; on the first page it leaves the panel
            let back = if event.control() == Control::No {
                self.panel.back(&self.list)
            } else {
                None
            };
            match back {
                Some(show) => self.show_panel(LEFT, show),
                None => self.move_focus(LIST, sink),
            }
            BrowserAction::Consumed
        } else if let PanelAction::Picked(row) = action {
            let pick = self.panel.pick(row, &self.list);
            if let Some(show) = pick.show {
                self.show_panel(LEFT, show);
            }
            if let Some(choice) = pick.choice {
                self.apply(choice);
                return BrowserAction::Changed;
            }
            BrowserAction::Consumed
        } else {
            BrowserAction::Consumed
        }
    }

    fn right_input(&mut self, action: ComponentAction, sink: &mut dyn ChordSink) -> BrowserAction {
        let ComponentAction::Panel(action) = action else {
            return BrowserAction::Consumed;
        };
        if let PanelAction::Picked(row) = action {
            // a chosen action leaves the panel, as a stock action does
            self.move_focus(LIST, sink);
            let cursor = self.cursor();
            let chosen = self.actions.action(row);
            if chosen == Action::Toggle {
                BrowserAction::Picked(cursor)
            } else if chosen == Action::Settings {
                BrowserAction::SettingsWanted(cursor)
            } else {
                BrowserAction::InfoWanted(cursor)
            }
        } else {
            if action == PanelAction::Leave {
                self.move_focus(LIST, sink);
            }
            BrowserAction::Consumed
        }
    }

    fn info_input(&mut self, action: ComponentAction, sink: &mut dyn ChordSink) -> BrowserAction {
        if action == ComponentAction::Scroll(ScrollAction::Back) {
            self.move_focus(LIST, sink);
        }
        BrowserAction::Consumed
    }

    fn apply(&mut self, choice: Choice) {
        let row = self.cursor();
        let row = if let Choice::Sort(key) = choice {
            self.list.set_sort(key, row)
        } else if let Choice::Toggle(c) = choice {
            self.list.toggle_category(c, row)
        } else {
            self.list.clear_filter(row)
        };
        self.reselect(row);
    }

    /// The side of the open panel, if one is.
    pub fn panel_side(&self) -> Option<PanelSide> {
        let focused = self.focus.focused()?;
        self.panel_of(focused).map(SidePanel::side)
    }

    /// Whether a side panel is open.
    pub fn panel_open(&self) -> bool {
        self.panel_side().is_some()
    }

    fn left_open(&self) -> bool {
        self.panel_side() == Some(PanelSide::Left)
    }

    fn open_panel(&self) -> Option<&SidePanel> {
        self.panel_of(self.focus.focused()?)
    }

    /// Whether the open panel's rows have check marks (the right panel's never do).
    pub fn panel_checks(&self) -> bool {
        self.left_open() && self.panel.has_checks()
    }

    pub fn panel_count(&self) -> usize {
        self.open_panel().map_or(0, SidePanel::count)
    }

    pub fn panel_selected(&self) -> usize {
        self.open_panel().map_or(0, SidePanel::selected)
    }

    /// The first panel row in the window.
    pub fn panel_top(&self) -> usize {
        self.open_panel().map_or(0, SidePanel::top)
    }

    /// The text of panel row `i` into `out`; returns its length.
    pub fn panel_item(&self, i: usize, out: &mut [u8]) -> usize {
        if self.left_open() {
            return self.panel.item(&self.list, i, out);
        }
        let word = self.actions.word(i).as_bytes();
        let n = word.len().min(out.len());
        out[..n].copy_from_slice(&word[..n]);
        n
    }

    pub fn panel_checked(&self, i: usize) -> bool {
        self.left_open() && self.panel.checked(&self.list, i)
    }

    /// Opens the INFO page of `entry` over the list from `facts` (the view gathers them after [`BrowserAction::InfoWanted`]), scrolled to the top, and gives it the focus. Opening again replaces
    /// the page. The list, the cursor and the panels stay as they were.
    pub fn open_info(&mut self, entry: &ModuleEntry, facts: &InfoFacts, sink: &mut dyn ChordSink) {
        self.info.open(entry, facts);
        let count = self.info.count();
        if let Some(view) = self.scroll_mut() {
            view.set_content(count, view.fit());
            view.to_top();
        }
        self.move_focus(INFO, sink);
    }

    pub fn info_open(&self) -> bool {
        self.focus.focused() == Some(INFO)
    }

    pub fn info_count(&self) -> usize {
        if self.info_open() {
            self.info.count()
        } else {
            0
        }
    }

    /// The first row of the page in the window.
    pub fn info_top(&self) -> usize {
        match self.focus.get(INFO) {
            Some(Component::Scroll(s)) => s.top(),
            _ => 0,
        }
    }

    /// The INFO page is `lines` on the screen (a row whose value wraps takes more than one) and the screen holds `fit`: the view says so on every draw, from its layout.
    pub fn set_info_lines(&mut self, lines: usize, fit: usize) {
        if let Some(view) = self.scroll_mut() {
            view.set_content(lines, fit);
        }
    }

    /// The label and the value of INFO row `i`, each into its buffer; returns the lengths, or none past the last row.
    pub fn info_row(&self, i: usize, label: &mut [u8], value: &mut [u8]) -> Option<(usize, usize)> {
        let row = self.info.row(i)?;
        let copy = |from: &str, to: &mut [u8]| {
            let n = from.len().min(to.len());
            to[..n].copy_from_slice(&from.as_bytes()[..n]);
            n
        };
        Some((copy(row.label, label), copy(row.value(), value)))
    }

    /// The module on `row` (the cursor's, for the view that opens its INFO).
    pub fn entry(&self, row: usize) -> Option<&ModuleEntry<'static>> {
        self.list.visible(row)
    }

    /// The bar's text into `out`: without a notice the filter's alone (the bar's style labels it), with one or more the notices and then `  FILTER: ` and the filter's (the view draws that bar
    /// with no label); 0 bytes when there is none of them and the bar is not shown.
    pub fn bar_text(&self, out: &mut [u8]) -> usize {
        let mut n = 0;
        let mut put = |part: &[u8], n: &mut usize| {
            for &b in part {
                if *n < out.len() {
                    out[*n] = b;
                    *n += 1;
                }
            }
        };
        for notice in [self.notice, self.listing.notice()] {
            if !notice.is_empty() {
                if n > 0 {
                    put(b"  ", &mut n);
                }
                put(notice.as_bytes(), &mut n);
            }
        }
        if n == 0 {
            return self.list.filter_bar(out);
        }
        let mut filter = [0u8; 64];
        let len = self.list.filter_bar(&mut filter);
        if len > 0 {
            put(b"  FILTER: ", &mut n);
            put(&filter[..len], &mut n);
        }
        n
    }

    /// Whether the filter leaves no row on a card that has modules.
    pub fn is_empty_result(&self) -> bool {
        self.list.is_empty_result()
    }

    /// The index, in the entries given to [`rebuild`](Self::rebuild), of the module on `row`.
    pub fn entry_index(&self, row: usize) -> Option<usize> {
        self.list.entry_index(row)
    }
}
