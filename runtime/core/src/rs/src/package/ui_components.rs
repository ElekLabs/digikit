//! The UI components that modules call as imports (`dk_param_*`): the drawing is C, `runtime/apps/ui-components`, which `patchkit syspkg build --part` links into the package artifact next to
//! the DIGIKIT menu. The import table (`imports.rs`) lists these functions as its own; a module that names one carries the runtime version that serves it (`since` of
//! sdk/decl/imports/runtime.toml), so an older runtime refuses the module at load.
//!
//! Only the package artifact has the C (`package-image`). The host tests link no C: there each function is an empty stand-in, so the table has an address to hand out and the seam
//! (a module's import resolves to a package function, an older runtime refuses it) is tested over the real table. What the functions draw is tested where the C is compiled: the host stories
//! and `sdk/tests`.

macro_rules! components {
    ($($name:ident: fn($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => {
        #[cfg(feature = "package-image")]
        extern "C" {
            $(pub fn $name($($a: $t),*) $(-> $r)?;)*
        }
        $(
            #[cfg(not(feature = "package-image"))]
            pub unsafe extern "C" fn $name($(_: $t),*) $(-> $r)? {
                $(<$r>::default())?
            }
        )*
    };
}

components! {
    dk_param_text: fn(c: *const u8, y: i32, text: *const u8);
    dk_param_cell_draw_picture: fn(c: *const u8, cell: *const u8, picture: *const u8, picture_arg: *const u8, knob: *const u8, style: *const u8);
    dk_param_cell_draw: fn(c: *const u8, cell: *const u8, knob: *const u8, style: *const u8);
    dk_param_row_draw: fn(c: *const u8, cells: *const u8, n: u32, knob: *const u8, style: *const u8);
    dk_param_page_draw: fn(c: *const u8, cells: *const u8, n: u32, knob: *const u8, page: *const u8, style: *const u8);
    dk_browser_list_draw: fn(c: *const u8, view: *const u8, style: *const u8) -> u32;
    dk_browser_list_advance: fn(c: *const u8, view: *const u8, state: *mut u8, style: *const u8);
    dk_focus_list_draw: fn(c: *const u8, focus: *mut u8, component: i32, rows: *const u8, style: *const u8) -> u32;
    dk_focus_list_draw_plain: fn(c: *const u8, focus: *mut u8, component: i32, rows: *const u8, style: *const u8) -> u32;
    dk_focus_panel_draw: fn(c: *const u8, focus: *mut u8, component: i32, side: u32, items: *const u8, count: u32, style: *const u8) -> u32;
    dk_focus_scroll_page_draw: fn(c: *const u8, focus: *mut u8, component: i32, text: *const u8) -> u32;
    dk_scroll_page_draw: fn(c: *const u8, text: *const u8, first: u32) -> u32;
    dk_chooser_view_attach: fn(v: *mut u8, view: *mut u8, title: *const u8) -> i32;
    dk_chooser_view_set_level: fn(v: *mut u8, level: i32, rows: *const u8, events: *const u8);
    dk_chooser_view_show: fn(v: *mut u8, level: i32);
    dk_chooser_view_set_folder: fn(v: *mut u8, text: *const u8);
    dk_chooser_view_select: fn(v: *mut u8, level: i32, row: u32);
    dk_chooser_view_selected: fn(v: *mut u8, level: i32) -> u32;
    dk_chooser_view_set_panel: fn(v: *mut u8, texts: *const u8, n: u32);
    dk_chooser_view_set_info: fn(v: *mut u8, lines: *const u8, n: u32);
    dk_chooser_view_draw: fn(v: *mut u8, canvas: *const u8);
    dk_chooser_view_input: fn(v: *mut u8, event: *const u8) -> i32;
    dk_scrollbar_draw: fn(c: *const u8, offset: u32, visible: u32, count: u32, style: *const u8);
    dk_title_bar_draw: fn(c: *const u8, text: *const u8, style: *const u8);
    dk_column_row_draw: fn(c: *const u8, view: *const u8, scroll: *const u8, selected: i32, style: *const u8);
    dk_column_row_advance: fn(c: *const u8, view: *const u8, scroll: *mut u8, style: *const u8);
    dk_side_panel_draw: fn(c: *const u8, view: *const u8, style: *const u8) -> u32;
    dk_search_bar_draw: fn(c: *const u8, value: *const u8, style: *const u8);
    dk_search_bar_draw_scrolling: fn(c: *const u8, value: *const u8, scroll: *const u8, style: *const u8);
    dk_search_bar_advance: fn(c: *const u8, value: *const u8, scroll: *mut u8, style: *const u8);
    dk_canvas_sub_into: fn(out: *mut u8, parent: *const u8, x: i32, y: i32, w: i32, h: i32);
    dk_canvas_sub_counted_into: fn(out: *mut u8, parent: *const u8, x: i32, y: i32, w: i32, h: i32, cut: *mut u8);
}

/// The one symbol the C of the components needs from the package: a style struct that is smaller than the first version of its struct is logged (a warning event, `what` cut to 16 bytes) and the call draws
/// nothing.
#[cfg(feature = "package-image")]
#[no_mangle]
pub unsafe extern "C" fn dk_ui_style_refused(what: *const u8, value: u32) {
    let mut name = [0u8; 16];
    let mut i = 0;
    while i < name.len() && *what.add(i) != 0 {
        name[i] = *what.add(i);
        i += 1;
    }
    crate::package::resident::dlog::warn(&name, value);
}
