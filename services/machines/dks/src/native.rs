//! The native pages of the machine page, served by the file (RC4-3, D8): the hooks of the machine page call the entries `dks_native_*` below, which look the page up in the owner's
//! `PageTable` and run the logic of `native_page/` over the firmware. This file is the firmware's side only: the view's fields and vtable, the stock draw routines on the bitmaps,
//! the content's callbacks. The page table is the owner's; a page is cloned out of it before its callbacks run, because a callback may call back into the file.
//!
//! One UI task draws and turns, so the clipped bitmap, its header and the canvas the content draws on are statics (as in the image's adapter: the planes are 6.8 KiB, too big
//! for a UI stack). A host build has no firmware: the firmware calls are no-ops.
use crate::fw::DkFw;
use core::ffi::c_void;
use core::mem::transmute;
use core::ptr::{addr_of, addr_of_mut, null_mut, read_volatile};
use dkrt_abi::fw::Fw;
use dkrt_svc_bitmap::glyph::{BitmapStock, Blit, BlitFn, Shape, Stock as GlyphStock};
use dkrt_svc_machines::info::{w, DKRT_MF_TAB};
use dkrt_svc_machines::native_page::{
    canvas_bytes, draw_page, overlay_page, target, turn_page, Bitmap, Canvas, Clipped, Content,
    Draw, Event, NativePage, PageEvent, State, Stock, Surface, View, CANVAS_BYTES, FONT_LARGE,
    STATE_BYTES,
};
use dkrt_svc_rt::Outside;

/// Offsets in the machine page's view (the same on both devices): the selected page, the browser's sounds, the track reference and the sounds of the kit.
pub(crate) const VIEW_PAGE: usize = 0x90;
pub(crate) const VIEW_PAGES_BEGIN: usize = 0x7c;
pub(crate) const VIEW_PAGES_END: usize = 0x80;
const VIEW_LIBRARY: usize = 0x68;
const VIEW_TRACK_REF: usize = 0x74;
pub(crate) const VIEW_SOUNDS: usize = 0x78;
/// Offsets in the encoder event: the 1-based encoder, the detents and the coarse byte.
const EV_CONTROL: usize = 0xc;
const EV_DELTA: usize = 0x10;
const EV_COARSE: usize = 0x14;

pub(crate) unsafe fn word(base: *const u8, off: usize) -> u32 {
    read_volatile(base.add(off) as *const u32)
}

/// The firmware calls the native pages make. Each is a no-op with the neutral answer where the firmware has no such function (address 0, `guard.rs`) and on the host.
#[cfg(target_arch = "m68k")]
mod fwcall {
    use crate::guard::call_if_bound;

    pub unsafe fn machine_type_slotmap(view: *const u8) -> i32 {
        call_if_bound(dkfw::machine::current_track_type as usize, -1, || {
            dkfw::machine::current_track_type(view as *mut u8)
        })
    }
    pub unsafe fn sound_index(view: *const u8) -> u32 {
        call_if_bound(dkfw::page::native_sound_index as usize, 0, || {
            dkfw::page::native_sound_index(view as *mut u8)
        })
    }
    pub unsafe fn library_sound(sounds: *const u8, index: u32) -> *const u8 {
        call_if_bound(
            dkfw::page::native_library_sound as usize,
            core::ptr::null(),
            || dkfw::page::native_library_sound(sounds as *mut u8, index) as *const u8,
        )
    }
    pub unsafe fn track_sound(sounds: *const u8, track: u32) -> *const u8 {
        call_if_bound(
            dkfw::page::native_track_sound as usize,
            core::ptr::null(),
            || dkfw::page::native_track_sound(sounds as *mut u8, track) as *const u8,
        )
    }
    /// The address of the SRC page's key handler (`cf.page.fn.source_key`), 0 where the firmware has none.
    pub fn source_key() -> usize {
        dkfw::page::source_key as usize
    }
    pub unsafe fn invalidate(view: *const u8) {
        call_if_bound(dkfw::view::invalidate as usize, (), || {
            dkfw::view::invalidate(view as *mut u8)
        })
    }
    pub unsafe fn fill_rect(bitmap: *mut u8, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        call_if_bound(dkfw::draw::fill_rect as usize, (), || {
            dkfw::draw::fill_rect(bitmap, x0, y0, x1, y1, color)
        })
    }
    pub unsafe fn blit(dst: *mut u8, src: *mut u8, x: i32) {
        call_if_bound(dkfw::draw::blit as usize, (), || {
            dkfw::draw::blit(dst, src, x, 0, 0)
        })
    }
    pub const BLIT: super::BlitFn = dkfw::draw::blit;
    pub unsafe fn invert_rect(bitmap: *mut u8, x0: i32, y0: i32, x1: i32, y1: i32) {
        call_if_bound(dkfw::draw::invert_rect as usize, (), || {
            dkfw::draw::invert_rect(bitmap, x0, y0, x1, y1, -1)
        })
    }
    /// The large ROM font's data, or null where the firmware has none (the anchor links 0).
    unsafe fn large_font() -> *mut u8 {
        core::hint::black_box(core::ptr::addr_of!(dkfw::text::FONT_LARGE) as *mut u8)
    }
    /// The glyph box height of a font (`FontData.height`).
    unsafe fn font_height(font: *const u8) -> i32 {
        core::ptr::read_volatile(font.add(6) as *const u16) as i32
    }
    /// The glyph box height of the native font: the font object is a wrapper with the FontData at +4 (the firmware's own height routine reads it so).
    pub unsafe fn native_font_height() -> i32 {
        let wrapper = core::ptr::read_volatile(
            core::ptr::addr_of!(dkfw::page::NATIVE_FONT_OPERAND) as *const u32
        ) as *const u8;
        if wrapper.is_null() {
            return 0;
        }
        font_height(core::ptr::read_volatile(wrapper.add(4) as *const u32) as *const u8)
    }
    /// The glyph box height of the large ROM font; that of the native font where the firmware has none (`text_large` draws the native one then).
    pub unsafe fn large_font_height() -> i32 {
        let font = large_font();
        if font.is_null() {
            native_font_height()
        } else {
            font_height(font)
        }
    }
    /// `text` in the large ROM font with the bottom row of its box at `y` (bottom-up rows, as `text` takes it); the native font where there is none.
    pub unsafe fn text_large(bitmap: *mut u8, x: i32, y: i32, text: *const u8) {
        let font = large_font();
        if font.is_null() {
            return self::text(bitmap, x, y, text);
        }
        call_if_bound(dkfw::text::draw as usize, (), || {
            dkfw::text::draw(bitmap, font, x, y, -1, text);
        })
    }
    /// The width of `text` (NUL-terminated) in the native or the large font: the width routine reads a COW `std::string`.
    pub unsafe fn text_width(large: bool, text: *const u8) -> i32 {
        let font = if large && !large_font().is_null() {
            large_font()
        } else {
            core::ptr::read_volatile(
                core::ptr::addr_of!(dkfw::page::NATIVE_FONT_OPERAND) as *const u32
            ) as *mut u8
        };
        call_if_bound(dkfw::string::std_string_ctor as usize, 0, || {
            call_if_bound(dkfw::string::std_string_dtor as usize, 0, || {
                call_if_bound(dkfw::text::width as usize, 0, || {
                    let (mut s, alloc) = (0u32, 0u8);
                    dkfw::string::std_string_ctor(&mut s, text, &alloc);
                    let w = dkfw::text::width(font, -1, &s);
                    dkfw::string::std_string_dtor(&mut s);
                    w
                })
            })
        })
    }
    /// `%s` of `text` (NUL-terminated) in the native font at (x, y).
    pub unsafe fn text(bitmap: *mut u8, x: i32, y: i32, text: *const u8) {
        let font = core::ptr::read_volatile(
            core::ptr::addr_of!(dkfw::page::NATIVE_FONT_OPERAND) as *const u32
        ) as *mut u8;
        call_if_bound(dkfw::text::draw_fmt as usize, (), || {
            dkfw::text::draw_fmt(bitmap, font, x, y, 0, b"%s\0".as_ptr(), text);
        })
    }
}
#[cfg(not(target_arch = "m68k"))]
mod fwcall {
    pub unsafe fn machine_type_slotmap(_: *const u8) -> i32 {
        -1
    }
    pub unsafe fn sound_index(_: *const u8) -> u32 {
        0
    }
    pub unsafe fn library_sound(_: *const u8, _: u32) -> *const u8 {
        core::ptr::null()
    }
    pub unsafe fn track_sound(_: *const u8, _: u32) -> *const u8 {
        core::ptr::null()
    }
    pub fn source_key() -> usize {
        0
    }
    pub unsafe fn invalidate(_: *const u8) {}
    pub unsafe fn fill_rect(_: *mut u8, _: i32, _: i32, _: i32, _: i32, _: i32) {}
    pub unsafe fn blit(_: *mut u8, _: *mut u8, _: i32) {}
    unsafe extern "C" fn host_blit(_: *mut u8, _: *mut u8, _: i32, _: i32, _: u8) {}
    pub const BLIT: super::BlitFn = host_blit;
    pub unsafe fn invert_rect(_: *mut u8, _: i32, _: i32, _: i32, _: i32) {}
    pub unsafe fn text_large(_: *mut u8, _: i32, _: i32, _: *const u8) {}
    pub unsafe fn text_width(_: bool, _: *const u8) -> i32 {
        0
    }
    pub unsafe fn text(_: *mut u8, _: i32, _: i32, _: *const u8) {}
    pub unsafe fn native_font_height() -> i32 {
        0
    }
    pub unsafe fn large_font_height() -> i32 {
        0
    }
}

/// Is `view` the machine's SRC page? The draw and turn routines are shared with other pages where the firmware has one routine for them (the AMP and MIDI pages of one device inherit
/// them), so a hook there sees every such view; the SRC page's is the one whose vtable holds the SRC key handler in slot 2 (`cf.page.fn.source_key`). Where that handler is not
/// bound, every view is taken for it, as before.
pub(crate) unsafe fn is_source_page(view: *const u8) -> bool {
    const VT_KEY: usize = 4 * 2;
    let key = fwcall::source_key();
    key == 0 || word(word(view, 0) as *const u8, VT_KEY) as usize == key
}

/// The machine type of the selected sound of the view, as the image's `mf_native_type` gave it. A device whose type reader is hooked (the image gives the copy of the stock
/// reader, `READER_REAL`) takes the sound of the browser or the track and reads its type with that copy; the other asks the firmware's track type function.
pub(crate) unsafe fn machine_type(view: *const u8) -> i32 {
    let reader = read_volatile((addr_of!(DKRT_MF_TAB) as *const u32).add(w::READER_REAL));
    if reader == 0 {
        return fwcall::machine_type_slotmap(view);
    }
    let index = fwcall::sound_index(view);
    let sound = if index < 0x80 {
        fwcall::library_sound(word(view, VIEW_LIBRARY) as *const u8, index)
    } else {
        let track = crate::fw::view_track(word(view, VIEW_TRACK_REF) as usize);
        fwcall::track_sound(word(view, VIEW_SOUNDS) as *const u8, track)
    };
    let read: unsafe extern "C" fn(*const u8) -> u32 = transmute(reader as usize);
    read(sound) as i32
}

/// The firmware view of the machine page, with the page's firmware handle: made only from the [`Outside`] token (`with_page`), so its reads never run inside the owner.
struct FwView(*const u8, DkFw);
impl View for FwView {
    fn page_index(&self) -> u32 {
        unsafe { word(self.0, VIEW_PAGE) }
    }
    fn page_count(&self) -> u32 {
        unsafe { (word(self.0, VIEW_PAGES_END).wrapping_sub(word(self.0, VIEW_PAGES_BEGIN))) / 4 }
    }
    fn native_type(&self) -> i32 {
        unsafe { machine_type(self.0) }
    }
    fn track(&self) -> u32 {
        unsafe { self.1.view_track(word(self.0, VIEW_TRACK_REF) as usize) }
    }
    fn value(&self, code: u32) -> i32 {
        self.1.page_value(self.0 as usize, code)
    }
    fn invalidate(&self) {
        unsafe { fwcall::invalidate(self.0) }
    }
}

/// The maker of the [`FwView`] of `view` for [`with_page`].
fn fw_view(view: *const u8) -> impl FnOnce(&Outside) -> FwView {
    move |out| FwView(view, DkFw::new(out))
}

// The clipped bitmap the content draws on and the header the stock draw routines read it by (statics: see the module doc).
static mut CLIPPED: Clipped = Clipped::empty();
static mut BITMAP: Bitmap = Bitmap::empty();
/// The canvas the content's canvas calls reach (they take no context): set for the length of one draw callback.
static mut CURRENT: *mut c_void = null_mut();

/// The header of the clipped bitmap, current for the page's width (`reset` sets it after the header was made, so every call makes it again).
unsafe fn bitmap(vptr: u32) -> *mut u8 {
    *addr_of_mut!(BITMAP) = Bitmap::over(&mut *addr_of_mut!(CLIPPED), vptr);
    addr_of_mut!(BITMAP) as *mut u8
}

/// What the content draws on: the stock text and rectangle routines over the clipped bitmap.
struct FwSurface {
    vptr: u32,
}
/// The canvas's text bounded to 32 bytes as the stock routines want it: a C string.
fn c_string(text: &[u8]) -> [u8; 33] {
    let mut c = [0u8; 33];
    c[..text.len().min(32)].copy_from_slice(&text[..text.len().min(32)]);
    c
}
impl GlyphStock for FwSurface {
    fn blit(&mut self, b: &Blit<'_>) {
        // the glyph blit of the bitmap crate, onto the clipped bitmap: the one blit of a glyph (the knob cells use it too)
        BitmapStock::new(unsafe { bitmap(self.vptr) }, fwcall::BLIT).blit(b)
    }
}
impl Surface for FwSurface {
    fn text(&mut self, x: i32, y: i32, text: &[u8]) {
        unsafe { fwcall::text(bitmap(self.vptr), x, y, c_string(text).as_ptr()) }
    }
    fn text_large(&mut self, x: i32, y: i32, text: &[u8]) {
        unsafe { fwcall::text_large(bitmap(self.vptr), x, y, c_string(text).as_ptr()) }
    }
    fn box_height(&mut self, font: u32) -> i32 {
        unsafe {
            if font == FONT_LARGE {
                fwcall::large_font_height()
            } else {
                fwcall::native_font_height()
            }
        }
    }
    fn text_width(&mut self, font: u32, text: &[u8]) -> i32 {
        unsafe { fwcall::text_width(font == FONT_LARGE, c_string(text).as_ptr()) }
    }
    fn invert_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        unsafe { fwcall::invert_rect(bitmap(self.vptr), x0, y0, x1, y1) }
    }
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        unsafe { fwcall::fill_rect(bitmap(self.vptr), x0, y0, x1, y1, color) }
    }
}

/// The firmware canvas the clipped bitmap is composited onto.
struct FwStock {
    canvas: *mut u8,
    vptr: u32,
}
impl Stock for FwStock {
    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        unsafe { fwcall::fill_rect(self.canvas, x0, y0, x1, y1, color) }
    }
    fn blit(&mut self, clipped: &Clipped, origin_x: u32) {
        // the planes are the static `CLIPPED`, which `clipped` is
        debug_assert!(core::ptr::eq(clipped, addr_of!(CLIPPED)));
        unsafe { fwcall::blit(self.canvas, bitmap(self.vptr), origin_x as i32) }
    }
}

/// The state the content's draw callback reads and the canvas it draws on, on word boundaries.
#[repr(C, align(4))]
struct StateBytes([u8; STATE_BYTES]);
#[repr(C, align(4))]
struct CanvasBytes([u8; CANVAS_BYTES]);

type Current = Canvas<'static, FwSurface>;

/// The canvas the current draw callback draws on: its calls take no context.
unsafe fn current() -> Option<&'static mut Current> {
    (CURRENT as *mut Current).as_mut()
}

/// The text of a call: up to 32 bytes before the NUL (the canvas bounds it again).
unsafe fn c_text<'a>(text: *const u8) -> Option<&'a [u8]> {
    if text.is_null() {
        return None;
    }
    let mut n = 0;
    while n < 32 && *text.add(n) != 0 {
        n += 1;
    }
    Some(core::slice::from_raw_parts(text, n))
}

unsafe extern "C" fn canvas_text(x: i32, y: i32, text: *const u8) {
    if let (Some(canvas), Some(text)) = (current(), c_text(text)) {
        canvas.text(x, y, text);
    }
}
unsafe extern "C" fn canvas_fill(x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
    if let Some(canvas) = current() {
        canvas.fill_rect(x0, y0, x1, y1, color);
    }
}
unsafe extern "C" fn canvas_invert(x0: i32, y0: i32, x1: i32, y1: i32) {
    if let Some(canvas) = current() {
        canvas.invert_rect(x0, y0, x1, y1);
    }
}
unsafe extern "C" fn canvas_frame(x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
    if let Some(canvas) = current() {
        canvas.frame_rect(x0, y0, x1, y1, color);
    }
}
unsafe extern "C" fn canvas_text_width(text: *const u8) -> i32 {
    match (current(), c_text(text)) {
        (Some(canvas), Some(text)) => canvas.text_width_in(0, text),
        _ => 0,
    }
}
unsafe extern "C" fn canvas_text_in(x: i32, y: i32, font: u32, text: *const u8) {
    if let (Some(canvas), Some(text)) = (current(), c_text(text)) {
        canvas.text_in(x, y, font, text);
    }
}
unsafe extern "C" fn canvas_text_width_in(font: u32, text: *const u8) -> i32 {
    match (current(), c_text(text)) {
        (Some(canvas), Some(text)) => canvas.text_width_in(font, text),
        _ => 0,
    }
}
unsafe extern "C" fn canvas_blit(columns: *const u32, w: u32, h: u32, x: i32, y: i32) {
    if let (Some(canvas), false) = (current(), columns.is_null()) {
        canvas.blit(core::slice::from_raw_parts(columns, w as usize), h, x, y);
    }
}
unsafe extern "C" fn canvas_glyph(glyph: *const u8, frame: u32, x: i32, y: i32) {
    if let Some(canvas) = current() {
        if let Some(shape) = Shape::read(glyph as usize as u32) {
            canvas.glyph(&shape, frame as usize, x, y);
        }
    }
}

/// The addresses of the nine calls of `dk_canvas`, in the order of the header.
fn canvas_calls() -> [u32; dkrt_svc_machines::native_page::CANVAS_CALLS] {
    [
        canvas_text as *const () as usize as u32,
        canvas_fill as *const () as usize as u32,
        canvas_invert as *const () as usize as u32,
        canvas_frame as *const () as usize as u32,
        canvas_text_width as *const () as usize as u32,
        canvas_text_in as *const () as usize as u32,
        canvas_text_width_in as *const () as usize as u32,
        canvas_blit as *const () as usize as u32,
        canvas_glyph as *const () as usize as u32,
    ]
}

/// The callbacks of a module's page: `draw(arg, canvas, state)` and `event(arg, event)`, or without `arg` for a page that has none.
struct FwContent;
impl Content<FwSurface> for FwContent {
    fn draw(&mut self, page: &NativePage, state: &State, canvas: &mut Canvas<'_, FwSurface>) {
        let state = StateBytes(state.to_bytes());
        let c = CanvasBytes(canvas_bytes(
            canvas.width(),
            canvas.height(),
            canvas_calls(),
        ));
        unsafe {
            CURRENT = canvas as *mut Canvas<'_, FwSurface> as *mut c_void;
            match page.arg() {
                Some(arg) => {
                    let f: unsafe extern "C" fn(u32, *const u8, *const u8) =
                        transmute(page.draw() as usize);
                    f(arg, c.0.as_ptr(), state.0.as_ptr());
                }
                None => {
                    let f: unsafe extern "C" fn(*const u8, *const u8) =
                        transmute(page.draw() as usize);
                    f(c.0.as_ptr(), state.0.as_ptr());
                }
            }
            CURRENT = null_mut();
        }
    }
    fn event(&mut self, page: &NativePage, track: u32, control: u32, delta: i32, coarse: bool) {
        let ev = PageEvent::new(track, control, delta, coarse);
        let at = &ev as *const PageEvent as *const u8;
        unsafe {
            match page.arg() {
                Some(arg) => {
                    let f: unsafe extern "C" fn(u32, *const u8) = transmute(page.event() as usize);
                    f(arg, at);
                }
                None => {
                    let f: unsafe extern "C" fn(*const u8) = transmute(page.event() as usize);
                    f(at);
                }
            }
        }
    }
}

/// The page and type the machine page `view` shows, read from the firmware: a plain read, made before the owner is entered (a stock getter may enter the owner again through a
/// hook).
#[inline(never)]
unsafe fn target_of(view: *const u8) -> Option<(u32, i32)> {
    if !is_source_page(view) {
        return None;
    }
    target(|| word(view, VIEW_PAGE), || machine_type(view))
}

/// One owner entry for a hook (`Owner::step`) over the `target` read before it: `decide` looks that one page up in the table and takes a copy of it, and `act`, with the owner
/// idle, makes the view from the [`Outside`] token and runs `f` on it and the page. `None` without a target or an owner, as every hook of the file; `f` gets `None` when the
/// target has no native page.
pub fn with_page<V, R>(
    target: Option<(u32, i32)>,
    make: impl FnOnce(&Outside) -> V,
    f: impl FnOnce(V, Option<NativePage>) -> R,
) -> Option<R> {
    crate::DK_SVC_OWNER.step(
        target?,
        |m, (index, ty)| m.pages().lookup(index, ty).cloned(),
        |page, out| f(make(out), page),
    )
}

/// The firmware view of `view` and the native page it shows: the one owner entry of the hooks (`with_page` over the view read first), a single copy of the code.
#[inline(never)]
fn fw_page(view: *const u8) -> Option<(FwView, Option<NativePage>)> {
    // SAFETY: `view` is the machine page's view the firmware passed to the hook
    let t = unsafe { target_of(view) };
    with_page(t, fw_view(view), |v, page| (v, page))
}

/// The page the view shows, if it is a native one, cloned out of the owner's table. The view is read first, outside the owner, then the table is entered once. `None` also
/// without an owner.
pub fn selected(view: &impl View) -> Option<NativePage> {
    let t = target(|| view.page_index(), || view.native_type());
    with_page(t, |_| view, |_, page| page).flatten()
}

/// The draw hook (`mf_draw_hook`): 0 resumes the stock draw, 1 the page is drawn, 2 asks for the stock draw first and `dks_native_overlay` after it.
#[no_mangle]
pub unsafe extern "C" fn dks_native_draw(view: *const u8, canvas: *mut u8) -> u32 {
    crate::source_pages::sync(view);
    let Some((v, Some(page))) = fw_page(view) else {
        crate::spike::on_draw(view, false);
        return Draw::Stock as u32;
    };
    let vptr = word(canvas, 0);
    let r = draw_page(
        &page,
        &v,
        &mut FwSurface { vptr },
        &mut FwStock { canvas, vptr },
        &mut *addr_of_mut!(CLIPPED),
        &mut FwContent,
    ) as u32;
    crate::spike::on_draw(view, r == 1);
    r
}

pub unsafe fn spike_invalidate(view: *const u8) {
    fwcall::invalidate(view)
}

/// The second half of an overlay page, after the stock draw.
#[no_mangle]
pub unsafe extern "C" fn dks_native_overlay(view: *const u8, canvas: *mut u8) {
    let Some((v, Some(page))) = fw_page(view) else {
        return;
    };
    let vptr = word(canvas, 0);
    overlay_page(
        &page,
        &v,
        &mut FwSurface { vptr },
        &mut FwStock { canvas, vptr },
        &mut *addr_of_mut!(CLIPPED),
        &mut FwContent,
    );
}

/// The parameter code of an encoder on the page the view shows: -1 resumes the stock mapper.
pub fn code(view: &impl View, encoder: u32) -> i32 {
    let t = target(|| view.page_index(), || view.native_type());
    with_page(
        t,
        |_| view,
        |_, page| page.map_or(-1, |p| p.encoder_code(encoder)),
    )
    .unwrap_or(-1)
}

/// The parameter code of an encoder (`mf_code_hook`): -1 resumes the stock mapper.
#[no_mangle]
pub unsafe extern "C" fn dks_native_code(view: *const u8, encoder: u32) -> i32 {
    // a view whose page count is set live (`source_pages.rs`) answers for the pages after its first
    if crate::source_pages::live() {
        return crate::source_pages::code(view, encoder);
    }
    match fw_page(view) {
        Some((_, Some(page))) => page.encoder_code(encoder),
        _ => -1,
    }
}
/// The number of pages of machine type `ty`, given `ordinary` pages of its own.
#[no_mangle]
pub unsafe extern "C" fn dks_native_page_count(ty: u32, ordinary: u32) -> u32 {
    crate::DK_SVC_OWNER
        .with(|m| m.pages().page_count(ty, ordinary))
        .unwrap_or(ordinary)
}

/// The page descriptor the firmware reads for page `page` of machine type `ty`, or 0.
#[no_mangle]
pub unsafe extern "C" fn dks_native_descriptor(ty: u32, page: u32) -> u32 {
    crate::DK_SVC_OWNER
        .with(|m| {
            m.pages()
                .page(ty, page)
                .map_or(0, |p| p.descriptor_ptr() as usize as u32)
        })
        .unwrap_or(0)
}

/// The turn of an encoder on a native page: nonzero when the page consumed it. Runs outside the owner.
pub unsafe fn turn(view: *const u8, ev: *const u8) -> u32 {
    let Some((v, Some(page))) = fw_page(view) else {
        return 0;
    };
    let event = Event {
        control: word(ev, EV_CONTROL),
        delta: word(ev, EV_DELTA) as i32,
        coarse: *ev.add(EV_COARSE) != 0,
    };
    turn_page(&page, &v, &event, &mut FwContent)
}
