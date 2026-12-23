use crate::chord_push::ChordPush;
use crate::state::FocusState;
use crate::Host;
use core::mem::size_of;
use dkcontrols::{Component, ComponentId, ListCursor, Rows};

/// `dk_browser_item` of <dk/ui/components/browser_list.h>, as far as the list reads it: the cursor rests on no row whose `header` is set.
#[repr(C)]
pub(crate) struct CBrowserItem {
    left: *const u8,
    name: *const u8,
    right: *const u8,
    mark: *const u8,
    tag: *const u8,
    header: i32,
}

/// The row function of a view: fills the item `out` (zeroed) with row `index`.
pub(crate) type ItemFn =
    Option<unsafe extern "C" fn(arg: *mut u8, index: u32, out: *mut CBrowserItem)>;

/// `dk_browser_view` of <dk/ui/components/browser_list.h>: what the module's list shows, read through `dk_focus_sources.rows` on every call. The rows are an array (`items`, `item_size` apart) or, when `item`
/// is set, the module's row function: the list asks it for a row only when the cursor needs to know whether it can rest there.
#[repr(C)]
pub struct CBrowserView {
    size: u32,
    item_size: u32,
    items: *const u8,
    count: u32,
    cursor: u32,
    empty: *const u8,
    scroll: *const u8,
    arg: *mut u8,
    item: ItemFn,
}

/// The rows of a list in one call: the module's view, after it was checked ([`CRows::read`]). Its count and its headers are what the cursor reads; nothing is copied.
pub(crate) struct CRows<'a> {
    view: &'a CBrowserView,
}

#[cfg(test)]
pub(crate) type CBrowserItemForTest = CBrowserItem;

#[cfg(test)]
impl CBrowserItem {
    pub(crate) fn set_header(&mut self, header: bool) {
        self.header = i32::from(header);
    }
}

#[cfg(test)]
impl CBrowserView {
    /// A view as `dk_browser_view_make` writes it, for a test.
    pub(crate) fn for_test(items: *const u8, count: u32) -> CBrowserView {
        CBrowserView {
            size: size_of::<CBrowserView>() as u32,
            item_size: size_of::<CBrowserItem>() as u32,
            items,
            count,
            cursor: 0,
            empty: core::ptr::null(),
            scroll: core::ptr::null(),
            arg: core::ptr::null_mut(),
            item: None,
        }
    }

    pub(crate) fn set_size_for_test(&mut self, size: u32) {
        self.size = size;
    }

    pub(crate) fn set_item_size_for_test(&mut self, size: u32) {
        self.item_size = size;
    }

    pub(crate) fn set_row_fn_for_test(&mut self, arg: *mut u8, item: ItemFn) {
        self.arg = arg;
        self.item = item;
    }

    pub(crate) fn set_items_for_test(&mut self, items: *const u8) {
        self.items = items;
    }
}

impl<'a> CRows<'a> {
    /// The view at `at`; the refusal is logged and the result is `None` for a null view, a `size` or an `item_size` below the first version of the struct (read before any other field), and
    /// items that are null with rows to read.
    ///
    /// # Safety
    /// `at` is null (refused) or valid for reads of `size_of::<u32>()` bytes, and of the struct when its `size` covers the first version.
    pub(crate) unsafe fn read<H: Host>(host: &H, at: *const CBrowserView) -> Option<CRows<'a>> {
        if at.is_null() {
            host.refused("dk_focus no rows", 0);
            return None;
        }
        // `size` is the first word of every version: it is read alone, so a smaller struct is not read past its end
        let size = at.cast::<u32>().read();
        if (size as usize) < size_of::<CBrowserView>() {
            host.refused("dk_focus rows size", size);
            return None;
        }
        let view = &*at;
        if view.item.is_some() {
            return Some(CRows { view });
        }
        if (view.item_size as usize) < size_of::<CBrowserItem>() {
            host.refused("dk_focus item size", view.item_size);
            return None;
        }
        if view.items.is_null() && view.count > 0 {
            host.refused("dk_focus no items", view.count);
            return None;
        }
        Some(CRows { view })
    }
}

impl Rows for CRows<'_> {
    fn count(&self) -> usize {
        self.view.count as usize
    }

    fn selectable(&self, row: usize) -> bool {
        if row >= self.count() {
            return false;
        }
        if let Some(item) = self.view.item {
            // the module builds the row; the cursor reads only whether it is a header, so one row is built for each row the cursor looks at
            let mut built = CBrowserItem {
                left: core::ptr::null(),
                name: core::ptr::null(),
                right: core::ptr::null(),
                mark: core::ptr::null(),
                tag: core::ptr::null(),
                header: 0,
            };
            // SAFETY: the module's row function, with the arg it gave and a zeroed item to fill
            unsafe { item(self.view.arg, row as u32, &mut built) };
            return built.header == 0;
        }
        // SAFETY: `read` checked that `items` holds `count` items of `item_size` bytes each, the first version of an item among them
        unsafe {
            let item = self
                .view
                .items
                .add(row * self.view.item_size as usize)
                .cast::<CBrowserItem>();
            (*item).header == 0
        }
    }
}

/// What `dk_focus_add_list` returns for a refused call.
const NONE: i32 = -1;

/// The list component `component` of `focus`, or the refusal logged.
unsafe fn list_component<'a, H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
) -> Option<&'a mut ListCursor> {
    let (focus, _) = FocusState::open(host, focus)?;
    let id = u8::try_from(component).ok().map(ComponentId::new);
    match id.and_then(|id| focus.get_mut(id)) {
        Some(Component::List(cursor)) => Some(cursor),
        _ => {
            host.refused("dk_focus component", component as u32);
            None
        }
    }
}

/// `dk_focus_add_list`: declare the list of the view; the component's id, or `NONE` when the call is refused (the focus is then as it was). A view has one list: a second is refused.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn add_list<H: Host>(host: &H, focus: *mut FocusState) -> i32 {
    let Some((focus, view)) = FocusState::open(host, focus) else {
        return NONE;
    };
    if (0..focus.len()).any(|i| {
        matches!(
            focus.get(ComponentId::new(i as u8)),
            Some(Component::List(_))
        )
    }) {
        host.refused("dk_focus 2nd list", focus.len() as u32);
        return NONE;
    }
    match focus.add(
        Component::List(ListCursor::stock()),
        &mut ChordPush::new(host, view),
    ) {
        Ok(id) => id.index() as i32,
        Err(_) => {
            host.refused("dk_focus full", 0);
            NONE
        }
    }
}

/// `dk_focus_list_selected`: the row the list's cursor is on, settled against `rows` as they are now (a row past the end goes to the last, a header to the nearest row that can be selected). 0 for
/// a refused call.
///
/// # Safety
/// `focus` and `rows` are null (refused) or valid for the call.
pub unsafe fn list_selected<H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
    rows: *const CBrowserView,
) -> u32 {
    let Some(cursor) = list_component(host, focus, component) else {
        return 0;
    };
    let Some(rows) = CRows::read(host, rows) else {
        return 0;
    };
    cursor.set_count(rows.count());
    cursor.select_over(cursor.selected(), |i| rows.selectable(i));
    cursor.selected() as u32
}

/// `dk_focus_list_select`: put the cursor on `row` of `rows` (the nearest row that can be selected when it cannot), and bring it into the window.
///
/// # Safety
/// `focus` and `rows` are null (refused) or valid for the call.
pub unsafe fn list_select<H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
    rows: *const CBrowserView,
    row: u32,
) {
    let Some(cursor) = list_component(host, focus, component) else {
        return;
    };
    let Some(rows) = CRows::read(host, rows) else {
        return;
    };
    cursor.set_count(rows.count());
    cursor.select_over(row as usize, |i| rows.selectable(i));
}

/// `dk_focus_list_shown`: the rows the draw's box holds, which the cursor's page (FUNC with UP or DOWN) follows. Called by the list's draw on every frame.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn list_shown<H: Host>(host: &H, focus: *mut FocusState, component: i32, rows: u32) {
    if let Some(cursor) = list_component(host, focus, component) {
        cursor.set_visible(rows as usize);
    }
}

/// `dk_focus_list_top`: the first row in the window of the list's cursor, as the last draw's `dk_focus_list_shown` left it. 0 for a refused call.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn list_top<H: Host>(host: &H, focus: *mut FocusState, component: i32) -> u32 {
    list_component(host, focus, component).map_or(0, |cursor| cursor.top() as u32)
}
