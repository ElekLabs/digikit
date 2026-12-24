use crate::cells::{BadCell, CCellsView};
use crate::chord_push::ChordPush;
use crate::list::CRows;
use crate::route::{CEvent, CRoute, Sources as CSources};
use crate::state::FocusState;
use crate::{CCells, Host};
use dkcontrols::{
    CellAction, CellPage, Cells, Component, ComponentAction, ComponentId, FocusError, NoCells,
    RouteResult, Rows, Sources,
};

/// What `dk_focus_add_cells`, `dk_focus_peeked_cell` and the like return for a refused call or nothing to report (`DK_FOCUS_NONE`).
const NONE: i32 = dkrt_sdk::focus::FOCUS_NONE;
/// `own_page_key` of `dk_focus_add_cells`: the page handles no page key (`DK_FOCUS_NO_PAGE_KEY`, the count of the page keys).
const NO_PAGE_KEY: u32 = dkcontrols::PAGE_KEYS as u32;

/// `dk_focus_init_sized`: make `focus`, a struct of `room` bytes, an empty focus for `view`; refused (nothing written) when `room` is below what the state needs.
///
/// # Safety
/// `focus` is null (refused) or valid for writes of `room` bytes.
pub unsafe fn init<H: Host>(host: &H, focus: *mut FocusState, view: *mut u8, room: u32) {
    FocusState::init(host, focus, view, room);
}

/// `dk_focus_add_cells`: declare a parameter page of `cells`; the component's id, or `NONE` when the call is refused (the focus is then as it was).
///
/// # Safety
/// `focus` and `cells` are null (refused) or valid for the call; `cells` has working callbacks.
pub unsafe fn add_cells<H: Host>(
    host: &H,
    focus: *mut FocusState,
    own_page_key: u32,
    cells: *const CCells,
) -> i32 {
    let Some((focus, view)) = FocusState::open(host, focus) else {
        return NONE;
    };
    let Some(cells) = cells.as_ref() else {
        host.refused("dk_focus no cells", 0);
        return NONE;
    };
    let page = match own_page_key {
        NO_PAGE_KEY => Some(CellPage::new()),
        key if key < NO_PAGE_KEY => CellPage::with_page_keys(key as u8),
        _ => None,
    };
    let Some(page) = page else {
        host.refused("dk_focus page key", own_page_key);
        return NONE;
    };
    let cells = CCellsView::new(host, cells);
    if let Err(bad) = cells.check() {
        return refuse_cell(host, bad);
    }
    match focus.add_cells(page, &cells, &mut ChordPush::new(host, view)) {
        Ok(id) => id.index() as i32,
        Err(FocusError::BadCell(index)) => {
            host.refused("dk_cell range", index as u32);
            NONE
        }
        Err(_) => {
            host.refused("dk_focus full", 0);
            NONE
        }
    }
}

fn refuse_cell<H: Host>(host: &H, bad: BadCell) -> i32 {
    let (what, value) = bad.refusal();
    host.refused(what, value);
    NONE
}

/// `dk_focus_route`: offer `event` to the focused component. `out` is filled on every call; `handled` 0 when the module's own handler is next. `sources` is what the module's memory gives the
/// kind of component that has the focus (the cells of a cells component); a source the focused component needs and the bundle lacks is refused, as is a bundle that is null or smaller than the
/// first version.
///
/// # Safety
/// `focus`, `event`, `sources` and `out` are null (refused) or valid for the call.
pub unsafe fn route<H: Host>(
    host: &H,
    focus: *mut FocusState,
    event: *const CEvent,
    sources: *const CSources,
    out: *mut CRoute,
) {
    let Some(out) = out.as_mut() else {
        host.refused("dk_focus no out", 0);
        return;
    };
    *out = CRoute::unhandled();
    let (Some((focus, _)), Some(event)) = (FocusState::open(host, focus), event.as_ref()) else {
        return;
    };
    let Some(sources) = CSources::read(host, sources) else {
        return;
    };
    let Some(event) = event.control_event() else {
        return;
    };
    let kind = focus.focused().and_then(|id| focus.get(id));
    let on_cells = matches!(kind, Some(Component::Cells(_)));
    let on_list = matches!(kind, Some(Component::List(_)));
    // a source the module gave is read for every component that may take an event (a release goes to the component that took the press, even when the focus moved); one that is missing or
    // unreadable is refused when the focused component needs it
    let cells = match (on_cells, sources.cells().as_ref()) {
        (true, None) => {
            host.refused("dk_focus no cells", 1);
            return;
        }
        (_, cells) => cells.map(|c| CCellsView::new(host, c)),
    };
    if let Some(bad) = cells
        .as_ref()
        .filter(|_| on_cells)
        .and_then(|v| v.check().err())
    {
        refuse_cell(host, bad);
        return;
    }
    let rows = if sources.rows().is_null() && !on_list {
        None
    } else {
        match CRows::read(host, sources.rows()) {
            Some(rows) => Some(rows),
            None if on_list => return,
            None => None,
        }
    };
    let cells_src: &dyn Cells = match &cells {
        Some(view) => view,
        None => &NoCells,
    };
    let sources = Sources::none().with_cells(cells_src);
    let sources = match &rows {
        Some(rows) => sources.with_rows(rows as &dyn Rows),
        None => sources,
    };
    let RouteResult::HandledBy(id, action) = focus.route(host.now(), &event, 0, &sources) else {
        return;
    };
    if let ComponentAction::List(action) = action {
        if let Some(done) = CRoute::list(id.index(), action, event.first_press()) {
            *out = done;
        }
        return;
    }
    if let ComponentAction::Panel(action) = action {
        if let Some(done) = CRoute::panel(id.index(), action) {
            *out = done;
        }
        return;
    }
    if let ComponentAction::Scroll(action) = action {
        if let Some(done) = CRoute::scroll(id.index(), action) {
            *out = done;
        }
        return;
    }
    let ComponentAction::Cells(action) = action else {
        host.refused("dk_focus action", id.index() as u32);
        return;
    };
    if let CellAction::BadRange { cell } = action {
        host.refused("dk_cell range", cell as u32);
        return;
    }
    if let Some(done) = CRoute::cells(id.index(), action) {
        *out = done;
    }
}

/// The cells component `component` of `focus`, or the refusal logged.
unsafe fn cells_component<'a, H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
) -> Option<&'a CellPage> {
    let (focus, _) = FocusState::open(host, focus)?;
    let id = u8::try_from(component).ok().map(ComponentId::new);
    match id.and_then(|id| focus.get(id)) {
        Some(Component::Cells(page)) => Some(page),
        _ => {
            host.refused("dk_focus component", component as u32);
            None
        }
    }
}

/// `dk_focus_peeked_cell`: the cell whose value shows instead of its label for the `count` cells there are now, or `NONE`.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn peeked_cell<H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
    count: u32,
) -> i32 {
    cells_component(host, focus, component)
        .and_then(|page| page.peeked(host.now(), count as usize))
        .map_or(NONE, |cell| cell as i32)
}

/// `dk_focus_cells_page`: the page of cells the component shows for the `count` cells there are now (0 for the first).
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn cells_page<H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
    count: u32,
) -> u32 {
    cells_component(host, focus, component).map_or(0, |page| page.page(count as usize) as u32)
}

/// `dk_focus_cells_pages`: the pages `count` cells make (at least 1), the one rule of the page dots and the page.
pub fn cells_pages(count: u32) -> u32 {
    CellPage::pages(count as usize) as u32
}

#[cfg(test)]
mod tests;
