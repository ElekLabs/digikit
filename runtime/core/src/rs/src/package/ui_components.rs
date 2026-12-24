//! The UI components and the generic helpers that modules call as imports (`dk_param_*`, the text and path helpers `dk_text_*` and `dk_path_*`, the PLAY mark `dk_sample_view_play_glyph`, the waveform with its parts `dk_waveform_*`, `dk_peaks_*`, `dk_range_markers_*` and `dk_playhead_*`, and `dk_frame_window_*`): the code is C, `runtime/apps/ui-components`, which `patchkit syspkg build --part` links into the package artifact next to
//! the DIGIKIT menu. The import table (`imports.rs`) lists these functions as its own; a module that names one carries the runtime version that serves it (`since` of
//! sdk/decl/imports/runtime.toml), so an older runtime refuses the module at load.
//!
//! Only the package artifact has the C (`package-image`). The host tests link no C: there each function is an empty stand-in, so the table has an address to hand out and the seam
//! (a module's import resolves to a package function, an older runtime refuses it) is tested over the real table. What the functions draw is tested where the C is compiled: the host stories
//! and `sdk/tests`.

macro_rules! components {
    ($($name:ident: fn($($a:ident: $t:ty),*) $(-> $r:ty = $zero:expr)?;)*) => {
        #[cfg(feature = "package-image")]
        extern "C" {
            $(pub fn $name($($a: $t),*) $(-> $r)?;)*
        }
        $(
            #[cfg(not(feature = "package-image"))]
            pub unsafe extern "C" fn $name($(_: $t),*) $(-> $r)? { $($zero)? }
        )*
    };
}

// The functions that write text: the stand-in of a build without the package writes an empty text (or an empty cell), never the caller's old bytes.
#[cfg(feature = "package-image")]
extern "C" {
    pub fn dk_sample_pool_err_tail(out: *mut u8, code: i32);
    pub fn dk_sample_pool_err_info(out: *mut u8, code: i32);
    pub fn dk_sample_pool_fail_text(out: *mut u8, code: i32, need_bytes: u32, free_frames: i32);
    pub fn dk_sample_pool_cell(out: *mut u8, index: i32, current: i32, state: *const u8);
    pub fn dk_sample_slot_info_line(info: *const u8, i: u32, out: *mut u8, cap: u32);
    pub fn dk_sample_file_info_line(
        entry: *const u8,
        dir: *const u8,
        i: u32,
        out: *mut u8,
        cap: u32,
    );
}
/// Size of a `dk_chooser_cell`: left 4, name 48, right 16. The layout is frozen (<dk/chooser/cell.h> asserts the same number).
#[cfg(not(feature = "package-image"))]
const CHOOSER_CELL_SIZE: usize = 68;
/// # Safety
/// `out` is null or valid for a write of a byte.
#[cfg(not(feature = "package-image"))]
unsafe fn write_empty_text(out: *mut u8) {
    if !out.is_null() {
        out.write(0);
    }
}
/// # Safety
/// `out` is null or valid for a write of a byte.
#[cfg(not(feature = "package-image"))]
pub unsafe extern "C" fn dk_sample_pool_err_tail(out: *mut u8, _code: i32) {
    write_empty_text(out);
}
/// # Safety
/// `out` is null or valid for a write of a byte.
#[cfg(not(feature = "package-image"))]
pub unsafe extern "C" fn dk_sample_pool_err_info(out: *mut u8, _code: i32) {
    write_empty_text(out);
}
/// # Safety
/// `out` is null or valid for a write of a byte.
#[cfg(not(feature = "package-image"))]
pub unsafe extern "C" fn dk_sample_pool_fail_text(
    out: *mut u8,
    _code: i32,
    _need_bytes: u32,
    _free_frames: i32,
) {
    write_empty_text(out);
}
/// # Safety
/// `out` is null or valid for a write of a `dk_chooser_cell`.
#[cfg(not(feature = "package-image"))]
pub unsafe extern "C" fn dk_sample_pool_cell(
    out: *mut u8,
    _index: i32,
    _current: i32,
    _state: *const u8,
) {
    if !out.is_null() {
        out.write_bytes(0, CHOOSER_CELL_SIZE);
    }
}
/// # Safety
/// `out` is null or valid for a write of a byte when `cap` is above 0.
#[cfg(not(feature = "package-image"))]
pub unsafe extern "C" fn dk_sample_slot_info_line(
    _info: *const u8,
    _i: u32,
    out: *mut u8,
    cap: u32,
) {
    if cap > 0 {
        write_empty_text(out);
    }
}
/// # Safety
/// `out` is null or valid for a write of a byte when `cap` is above 0.
#[cfg(not(feature = "package-image"))]
pub unsafe extern "C" fn dk_sample_file_info_line(
    _entry: *const u8,
    _dir: *const u8,
    _i: u32,
    out: *mut u8,
    cap: u32,
) {
    if cap > 0 {
        write_empty_text(out);
    }
}

components! {
    dk_param_text: fn(c: *const u8, y: i32, text: *const u8);
    dk_param_cell_draw_picture: fn(c: *const u8, cell: *const u8, picture: *const u8, picture_arg: *const u8, knob: *const u8, style: *const u8);
    dk_param_cell_draw: fn(c: *const u8, cell: *const u8, knob: *const u8, style: *const u8);
    dk_param_row_draw: fn(c: *const u8, cells: *const u8, n: u32, knob: *const u8, style: *const u8);
    dk_param_page_draw: fn(c: *const u8, cells: *const u8, n: u32, knob: *const u8, page: *const u8, style: *const u8);
    dk_browser_list_draw: fn(c: *const u8, view: *const u8, style: *const u8) -> u32 = 0;
    dk_browser_list_advance: fn(c: *const u8, view: *const u8, state: *mut u8, style: *const u8);
    dk_focus_list_draw: fn(c: *const u8, focus: *mut u8, component: i32, rows: *const u8, style: *const u8) -> u32 = 0;
    dk_scrollbar_draw: fn(c: *const u8, offset: u32, visible: u32, count: u32, style: *const u8);
    dk_title_bar_draw: fn(c: *const u8, text: *const u8, style: *const u8);
    dk_column_row_draw: fn(c: *const u8, view: *const u8, scroll: *const u8, selected: i32, style: *const u8);
    dk_column_row_advance: fn(c: *const u8, view: *const u8, scroll: *mut u8, style: *const u8);
    dk_side_panel_draw: fn(c: *const u8, view: *const u8, style: *const u8) -> u32 = 0;
    dk_search_bar_draw: fn(c: *const u8, value: *const u8, style: *const u8);
    dk_search_bar_draw_scrolling: fn(c: *const u8, value: *const u8, scroll: *const u8, style: *const u8);
    dk_search_bar_advance: fn(c: *const u8, value: *const u8, scroll: *mut u8, style: *const u8);
    dk_page_dots_draw: fn(c: *const u8, current: u32, count: u32, style: *const u8);
    dk_canvas_sub_into: fn(out: *mut u8, parent: *const u8, x: i32, y: i32, w: i32, h: i32);
    dk_canvas_sub_counted_into: fn(out: *mut u8, parent: *const u8, x: i32, y: i32, w: i32, h: i32, cut: *mut u8);
    dk_text_len: fn(s: *const u8) -> u32 = 0;
    dk_text_copy: fn(out: *mut u8, cap: u32, s: *const u8);
    dk_text_equal: fn(a: *const u8, b: *const u8) -> i32 = 0;
    dk_text_append: fn(out: *mut u8, cap: u32, n: u32, s: *const u8) -> u32 = 0;
    dk_text_cat: fn(out: *mut u8, cap: u32, a: *const u8, b: *const u8);
    dk_text_utoa: fn(out: *mut u8, v: u32) -> u32 = 0;
    dk_text_itoa: fn(out: *mut u8, v: i32) -> u32 = 0;
    dk_text_trunc: fn(out: *mut u8, name: *const u8, max: u32);
    dk_text_size: fn(out: *mut u8, bytes: u32);
    dk_text_secs: fn(out: *mut u8, frames: u32, rate: u32);
    dk_path_join: fn(out: *mut u8, cap: u32, dir: *const u8, leaf: *const u8) -> u32 = 0;
    dk_path_parent: fn(dir: *mut u8) -> i32 = 0;
    dk_path_leaf: fn(path: *const u8) -> *const u8 = core::ptr::null();
    dk_sample_view_play_glyph: fn(c: *const u8, x: i32, y: i32, mode: u32);
    dk_frame_window_column: fn(w: *const u8, frame: u32) -> i32 = 0;
    dk_frame_window_frame: fn(w: *const u8, column: u32) -> u32 = 0;
    dk_playhead_draw: fn(c: *const u8, window: *const u8, frame: u32, style: *const u8);
    dk_range_markers_draw: fn(c: *const u8, view: *const u8, style: *const u8);
    dk_peaks_draw: fn(c: *const u8, view: *const u8, style: *const u8);
    dk_waveform_draw: fn(c: *const u8, view: *const u8, style: *const u8);
    dk_chooser_view_attach_sized: fn(v: *mut u8, view: *mut u8, title: *const u8, size: u32) -> i32 = 0;
    dk_chooser_view_set_level: fn(v: *mut u8, level: i32, rows: *const u8, events: *const u8);
    dk_chooser_view_show: fn(v: *mut u8, level: i32);
    dk_chooser_view_set_folder: fn(v: *mut u8, text: *const u8);
    dk_chooser_view_select: fn(v: *mut u8, level: i32, row: u32);
    dk_chooser_view_selected: fn(v: *mut u8, level: i32) -> u32 = 0;
    dk_chooser_view_set_panel: fn(v: *mut u8, texts: *const u8, n: u32);
    dk_chooser_view_set_info: fn(v: *mut u8, lines: *const u8);
    dk_chooser_view_draw: fn(v: *mut u8, canvas: *const u8);
    dk_chooser_view_input: fn(v: *mut u8, event: *const u8) -> i32 = 0;
    dk_chooser_row_before: fn(a: *const u8, b: *const u8) -> i32 = 0;
    dk_chooser_row_insert: fn(rows: *mut u8, idx: *mut u8, n: *mut u8, cap: i32, r: *const u8) -> i32 = 0;
    dk_chooser_split: fn(path: *const u8, dir: *mut u8, dir_cap: u32, leaf: *mut u8, leaf_cap: u32) -> i32 = 0;
    dk_chooser_row_find: fn(rows: *const u8, idx: *const u8, n: i32, name: *const u8) -> i32 = -1;
    dk_chooser_dir_gone: fn(code: i32) -> i32 = 0;
    dk_sample_pool_selectable: fn(status: i32) -> i32 = 0;
    dk_sample_pool_replaceable: fn(status: i32) -> i32 = 0;
    dk_sample_slot_info_count: fn(info: *const u8) -> u32 = 0;
    dk_sample_file_info_count: fn(entry: *const u8) -> u32 = 0;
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
