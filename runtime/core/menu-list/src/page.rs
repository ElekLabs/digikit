//! [`Page`]: the one owner of the state of a page of the DIGIKIT menu that is no list of modules: the root, whose rows a list cursor picks from, and ABOUT, HEALTH and MEMORY, which a scroll view
//! reads. The behaviour is the component's, held in a dkcontrols [`Focus`] as the browser holds its own, so that its chords go to the view pool.

use dkcontrols::{
    Chord, ChordSink, Component, ComponentAction, ControlEvent, Focus, ListAction, ListCursor,
    RouteResult, Rows, ScrollAction, ScrollView, Sources,
};

#[cfg(test)]
mod tests;

/// The kind of a page; the numbers are `DKM_PAGE_*` of `dkm_pages.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PageKind {
    Menu = 0,
    Scroll = 1,
}

/// What an event did; the numbers are `DKM_PAGE_*` answers of `dkm_pages.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAnswer {
    Unhandled,
    Consumed,
    /// YES on row `n` of a menu.
    Picked(usize),
    /// NO: the page closes.
    Back,
}

struct Selectable(usize);

impl Rows for Selectable {
    fn count(&self) -> usize {
        self.0
    }

    fn selectable(&self, _row: usize) -> bool {
        true
    }
}

struct Detached;

impl ChordSink for Detached {
    fn set_chords(&mut self, _chords: &'static [Chord], _modal: bool) {}
}

pub struct Page {
    focus: Focus,
    rows: usize,
    view: *mut u8,
}

impl Page {
    pub fn new(kind: PageKind) -> Page {
        let mut focus = Focus::new(&mut Detached);
        let component = if kind == PageKind::Menu {
            Component::List(ListCursor::stock())
        } else {
            Component::Scroll(ScrollView::new())
        };
        focus.add(component, &mut Detached).ok();
        Page {
            focus,
            rows: 0,
            view: core::ptr::null_mut(),
        }
    }

    /// The view the chords go to, and the component's chords now. Safe to repeat.
    pub fn connect(&mut self, view: *mut u8, sink: &mut dyn ChordSink) {
        self.view = view;
        if let Some(id) = self.focus.focused() {
            self.focus.set(id, sink).ok();
        }
    }

    pub fn view(&self) -> *mut u8 {
        self.view
    }

    /// The page has `rows` rows and the screen holds `fit`: the draw says so on every frame. The cursor or the top stays, kept valid.
    pub fn set_rows(&mut self, rows: usize, fit: usize) {
        self.rows = rows;
        let Some(id) = self.focus.focused() else {
            return;
        };
        match self.focus.get_mut(id) {
            Some(Component::List(c)) => {
                c.set_count(rows);
                c.set_visible(fit);
            }
            Some(Component::Scroll(s)) => s.set_content(rows, fit),
            _ => {}
        }
    }

    /// The menu's rows changed: it has `rows` rows and its cursor goes to `row`.
    pub fn select(&mut self, rows: usize, row: usize) {
        self.rows = rows;
        let Some(id) = self.focus.focused() else {
            return;
        };
        if let Some(Component::List(c)) = self.focus.get_mut(id) {
            c.set_count(rows);
            c.select(row);
        }
    }

    /// The row the cursor of a menu is on.
    pub fn cursor(&self) -> usize {
        match self.focus.focused().and_then(|id| self.focus.get(id)) {
            Some(Component::List(c)) => c.selected(),
            _ => 0,
        }
    }

    /// The first row of a scroll page in the window.
    pub fn top(&self) -> usize {
        match self.focus.focused().and_then(|id| self.focus.get(id)) {
            Some(Component::Scroll(s)) => s.top(),
            _ => 0,
        }
    }

    /// One input event at the block clock reading `now`.
    pub fn input(&mut self, now: u32, event: &ControlEvent) -> PageAnswer {
        let rows = Selectable(self.rows);
        let sources = Sources::none().with_rows(&rows);
        let RouteResult::HandledBy(_, action) = self.focus.route(now, event, 0, &sources) else {
            return PageAnswer::Unhandled;
        };
        // one variant at a time: a `match` over them, and the derived `==` of `ComponentAction`, compile to a jump table in the code, which the ColdFire image check refuses
        if let ComponentAction::List(a) = action {
            if a == ListAction::Back {
                return PageAnswer::Back;
            }
            if let ListAction::Picked(row) = a {
                return PageAnswer::Picked(row);
            }
        } else if let ComponentAction::Scroll(a) = action {
            if a == ScrollAction::Back {
                return PageAnswer::Back;
            }
        }
        PageAnswer::Consumed
    }
}
