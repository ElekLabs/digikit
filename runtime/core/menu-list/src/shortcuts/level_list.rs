//! [`LevelList`]: the list of one level of the page, a dkcontrols [`Focus`] of one list component (the owner the C `dk_focus` serves to modules, held in Rust as the MODULES browser holds its own). It owns
//! that level's selected row, window and knob motion; the page keeps no cursor beside it.

use dkcontrols::{
    Chord, ChordSink, Component, ComponentAction, ComponentId, ControlEvent, Focus, ListAction,
    ListCursor, RouteResult, Rows, Sources,
};

/// The one component of the focus.
const LIST: ComponentId = ComponentId::new(0);

/// The rows of a level: modules or actions, none of them a header.
struct LevelRows(usize);

impl Rows for LevelRows {
    fn count(&self) -> usize {
        self.0
    }

    fn selectable(&self, _row: usize) -> bool {
        true
    }
}

/// Where the chords go while the list is built: nowhere, and [`LevelList::connect`] pushes them.
struct Detached;

impl ChordSink for Detached {
    fn set_chords(&mut self, _chords: &'static [Chord], _modal: bool) {}
}

pub(super) struct LevelList {
    focus: Focus<1, 0>,
}

impl LevelList {
    /// A list of `count` rows on the first, with a window of `shown` rows.
    pub(super) fn new(count: usize, shown: usize) -> LevelList {
        let mut focus = Focus::new(&mut Detached);
        let mut cursor = ListCursor::stock();
        cursor.set_visible(shown);
        cursor.set_count(count);
        // the one place of the focus is free: the add cannot fail
        focus.add(Component::List(cursor), &mut Detached).ok();
        LevelList { focus }
    }

    /// The list's chords to `sink`: while the list has the focus, no shortcut fires on a key it acts on.
    pub(super) fn connect(&mut self, sink: &mut dyn ChordSink) {
        self.focus.set(LIST, sink).ok();
    }

    fn cursor(&self) -> Option<&ListCursor> {
        match self.focus.get(LIST) {
            Some(Component::List(c)) => Some(c),
            _ => None,
        }
    }

    fn cursor_mut(&mut self) -> Option<&mut ListCursor> {
        match self.focus.get_mut(LIST) {
            Some(Component::List(c)) => Some(c),
            _ => None,
        }
    }

    pub(super) fn count(&self) -> usize {
        self.cursor().map_or(0, ListCursor::count)
    }

    pub(super) fn selected(&self) -> usize {
        self.cursor().map_or(0, ListCursor::selected)
    }

    /// The first row of the window.
    pub(super) fn top(&self) -> usize {
        self.cursor().map_or(0, ListCursor::top)
    }

    pub(super) fn set_count(&mut self, count: usize) {
        if let Some(c) = self.cursor_mut() {
            c.set_count(count);
        }
    }

    /// The rows the box holds now ([`ListCursor::set_visible`]).
    pub(super) fn set_shown(&mut self, rows: usize) {
        if let Some(c) = self.cursor_mut() {
            c.set_visible(rows);
        }
    }

    pub(super) fn select(&mut self, row: usize) {
        if let Some(c) = self.cursor_mut() {
            c.select(row);
        }
    }

    /// One input event at the block clock reading `now`; `Unhandled` for one the list leaves alone (a release whose press it did not take among them).
    pub(super) fn route(&mut self, now: u32, event: &ControlEvent) -> ListAction {
        let rows = LevelRows(self.count());
        let sources = Sources::none().with_rows(&rows);
        match self.focus.route(now, event, 0, &sources) {
            RouteResult::HandledBy(_, ComponentAction::List(action)) => action,
            _ => ListAction::Unhandled,
        }
    }
}
