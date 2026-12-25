/// Define the `dk_focus_*` functions of focus.h over `$host`, a value that implements [`Host`](crate::Host) (a `static` or a `const`). `$attr` lists the attributes of every function: the package
/// passes none (its import table holds the address), a host test passes `no_mangle` so the C test links them by name.
#[macro_export]
macro_rules! c_api {
    ($host:expr $(, $attr:meta)* $(,)?) => {
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_init_sized(
            focus: *mut $crate::FocusState,
            view: *mut u8,
            size: u32,
        ) {
            $crate::init(&$host, focus, view, size)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_add_cells(
            focus: *mut $crate::FocusState,
            own_page_key: u32,
            cells: *const $crate::CCells,
        ) -> i32 {
            $crate::add_cells(&$host, focus, own_page_key, cells)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_route(
            focus: *mut $crate::FocusState,
            event: *const $crate::CEvent,
            sources: *const $crate::CSources,
            out: *mut $crate::CRoute,
        ) {
            $crate::route(&$host, focus, event, sources, out)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_add_list(focus: *mut $crate::FocusState) -> i32 {
            $crate::add_list(&$host, focus)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_list_selected(
            focus: *mut $crate::FocusState,
            component: i32,
            rows: *const $crate::CBrowserView,
        ) -> u32 {
            $crate::list_selected(&$host, focus, component, rows)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_list_select(
            focus: *mut $crate::FocusState,
            component: i32,
            rows: *const $crate::CBrowserView,
            row: u32,
        ) {
            $crate::list_select(&$host, focus, component, rows, row)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_list_shown(
            focus: *mut $crate::FocusState,
            component: i32,
            rows: u32,
        ) {
            $crate::list_shown(&$host, focus, component, rows)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_peeked_cell(
            focus: *mut $crate::FocusState,
            component: i32,
            count: u32,
        ) -> i32 {
            $crate::peeked_cell(&$host, focus, component, count)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_cells_page(
            focus: *mut $crate::FocusState,
            component: i32,
            count: u32,
        ) -> u32 {
            $crate::cells_page(&$host, focus, component, count)
        }
        $(#[$attr])*
        pub extern "C" fn dk_focus_cells_pages(count: u32) -> u32 {
            $crate::cells_pages(count)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_list_top(
            focus: *mut $crate::FocusState,
            component: i32,
        ) -> u32 {
            $crate::list_top(&$host, focus, component)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_add_panel(
            focus: *mut $crate::FocusState,
            side: u32,
        ) -> i32 {
            $crate::add_panel(&$host, focus, side)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_panel_show(
            focus: *mut $crate::FocusState,
            component: i32,
            count: u32,
            row: u32,
        ) {
            $crate::panel_show(&$host, focus, component, count, row)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_panel_shown(
            focus: *mut $crate::FocusState,
            component: i32,
            rows: u32,
        ) {
            $crate::panel_shown(&$host, focus, component, rows)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_panel_selected(
            focus: *mut $crate::FocusState,
            component: i32,
        ) -> u32 {
            $crate::panel_selected(&$host, focus, component)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_panel_top(
            focus: *mut $crate::FocusState,
            component: i32,
        ) -> u32 {
            $crate::panel_top(&$host, focus, component)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_add_scroll(
            focus: *mut $crate::FocusState,
        ) -> i32 {
            $crate::add_scroll(&$host, focus)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_scroll_top(
            focus: *mut $crate::FocusState,
            component: i32,
        ) -> u32 {
            $crate::scroll_top(&$host, focus, component)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_set(
            focus: *mut $crate::FocusState,
            component: i32,
        ) {
            $crate::set_focus(&$host, focus, component)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_focused(
            focus: *mut $crate::FocusState,
        ) -> i32 {
            $crate::focused(&$host, focus)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_scroll_set(
            focus: *mut $crate::FocusState,
            component: i32,
            count: u32,
            fit: u32,
        ) {
            $crate::scroll_set(&$host, focus, component, count, fit)
        }
        $(#[$attr])*
        pub unsafe extern "C" fn dk_focus_scroll_to_top(
            focus: *mut $crate::FocusState,
            component: i32,
        ) {
            $crate::scroll_to_top(&$host, focus, component)
        }
    };
}
