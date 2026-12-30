//! The stories of sdk/stories (C): the table, and the glyph lookup the stories call back into.
use crate::c_glyph::{CGlyph, CGlyphs};
use crate::canvas_c::{CCanvas, CClipCount};
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;

/// `dk_story` of sdk/stories/story.h.
#[repr(C)]
pub struct CStory {
    name: *const c_char,
    draw: extern "C" fn(*const CCanvas),
    contract: *const c_char,
    desc: *const c_char,
    canvas: i32,
}

/// `dk_gallery_story` of sdk/stories/host/contexts.h.
#[repr(C)]
pub struct CGallery {
    name: *const c_char,
    desc: *const c_char,
    context: u32,
    page: u32,
}

extern "C" {
    fn dk_story_list(count: *mut u32) -> *const CStory;
    fn dk_story_undrawn(n: u32) -> *const std::ffi::c_char;
    fn dk_story_run(draw: extern "C" fn(*const CCanvas), page: *const c_void, cut: *mut CClipCount);
    fn dk_story_run_recorded(
        draw: extern "C" fn(*const CCanvas),
        page: *const c_void,
        cut: *mut CClipCount,
    );
    fn dk_gallery_list(width: u32, height: u32, count: *mut u32) -> *const CGallery;
    fn dk_gallery_run(story: *const CGallery, page: *const c_void, cut: *mut CClipCount);
}

/// How a story is drawn: a story of the tables (the index that build.rs writes), or a page of the Contexts gallery (host/contexts.c).
#[derive(Clone, Copy)]
pub enum Draw {
    Table(extern "C" fn(*const CCanvas)),
    /// A story of the tables whose text boxes are kept (`take_boxes`).
    Recorded(extern "C" fn(*const CCanvas)),
    Gallery(*const CGallery),
}

impl Draw {
    /// Draws the story on the page `page` in a counted box; `cut` counts what the boxes cut off.
    pub fn run(self, page: *const c_void, cut: *mut CClipCount) {
        crate::story_clock::reset();
        // SAFETY: `page` is the C table of the canvas and `cut` a record, both alive for the call; a gallery record is static
        unsafe {
            match self {
                Draw::Table(draw) => dk_story_run(draw, page, cut),
                Draw::Recorded(draw) => dk_story_run_recorded(draw, page, cut),
                Draw::Gallery(story) => dk_gallery_run(story, page, cut),
            }
        }
    }
}

pub struct Story {
    pub name: String,
    pub draw: Draw,
    /// The public component this is the contract story of.
    pub contract: Option<String>,
    /// The one-line caption of the preview.
    pub desc: String,
    /// Drawn on the whole screen (the device's `[screen]` size) and not on the machine page canvas (`dk_story.screen`).
    pub screen: bool,
    /// Declares that it cuts a text on purpose (`DK_STORY_CUTS_TEXT`).
    pub cuts_text: bool,
    /// Its text boxes are written beside the golden (`DK_STORY_BOXES`): a screen story that a device test compares with its screen.
    pub boxes: bool,
}

impl Story {
    /// A clean story: the one of a component (`<component>-showcase`, sdk/stories/story.h) and each page of the Contexts gallery (`contexts-<context>-<n>`): it must not clip.
    pub fn is_showcase(&self) -> bool {
        self.name.ends_with("-showcase") || self.name.starts_with("contexts-")
    }
}

/// The screen files whose draw has not run since the start (build.rs `drawn_screens`). Read it after every story is rendered.
pub fn undrawn_screens() -> Vec<String> {
    (0..)
        .map(|n| unsafe { dk_story_undrawn(n) })
        .take_while(|p| !p.is_null())
        .map(|p| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
        .collect()
}

/// The stories of the tables and the pages of the Contexts gallery for a `width` x `height` screen.
pub fn stories(width: u32, height: u32) -> Vec<Story> {
    let mut count = 0u32;
    // SAFETY: the table of the generated index: `count` entries, static
    let list = unsafe { std::slice::from_raw_parts(dk_story_list(&mut count), count as usize) };
    list.iter()
        .map(|s| Story {
            // SAFETY: a string literal of the story table
            name: unsafe { CStr::from_ptr(s.name) }
                .to_string_lossy()
                .into_owned(),
            draw: if s.canvas & 4 != 0 {
                Draw::Recorded(s.draw)
            } else {
                Draw::Table(s.draw)
            },
            // SAFETY: NULL or a string literal of the story table
            contract: (!s.contract.is_null()).then(|| {
                unsafe { CStr::from_ptr(s.contract) }
                    .to_string_lossy()
                    .into_owned()
            }),
            // SAFETY: a string literal of the story table
            desc: unsafe { CStr::from_ptr(s.desc) }
                .to_string_lossy()
                .into_owned(),
            screen: s.canvas & 1 != 0,
            cuts_text: s.canvas & 2 != 0,
            boxes: s.canvas & 4 != 0,
        })
        .chain(gallery(width, height))
        .collect()
}

fn gallery(width: u32, height: u32) -> Vec<Story> {
    let mut count = 0u32;
    // SAFETY: the list of sdk/stories/host/contexts.c: `count` records, valid until the next call
    let list = unsafe {
        std::slice::from_raw_parts(dk_gallery_list(width, height, &mut count), count as usize)
    };
    list.iter()
        .map(|s| Story {
            // SAFETY: strings of the gallery's static buffers
            name: unsafe { CStr::from_ptr(s.name) }
                .to_string_lossy()
                .into_owned(),
            draw: Draw::Gallery(s),
            contract: None,
            // SAFETY: as above
            desc: unsafe { CStr::from_ptr(s.desc) }
                .to_string_lossy()
                .into_owned(),
            screen: false,
            cuts_text: false,
            boxes: false,
        })
        .collect()
}

thread_local! {
    /// The text boxes of the recorded story that drew last: x, y, width, height.
    static BOXES: std::cell::RefCell<Vec<[i32; 4]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The boxes of the recorded stories drawn since the last call.
pub fn take_boxes() -> Vec<[i32; 4]> {
    BOXES.take()
}

/// `dk_story_text_box` of sdk/stories/host/boxes.c.
#[no_mangle]
pub extern "C" fn dk_story_text_box(x: i32, y: i32, w: i32, h: i32) {
    BOXES.with_borrow_mut(|boxes| boxes.push([x, y, w, h]));
}

static GLYPHS: OnceLock<CGlyphs> = OnceLock::new();

pub fn set_glyphs(glyphs: CGlyphs) {
    let _ = GLYPHS.set(glyphs);
}

/// `dk_story_glyph_entry` of story.h.
#[repr(C)]
pub struct CGlyphEntry {
    id: *const c_char,
    glyph: *const CGlyph,
}
// written once, only read afterwards
unsafe impl Sync for CGlyphEntry {}
unsafe impl Send for CGlyphEntry {}

static GLYPH_LIST: OnceLock<(Vec<CString>, Vec<CGlyphEntry>)> = OnceLock::new();

/// `dk_story_glyph_list` of story.h: every glyph of the default set with its id, sorted by id.
#[no_mangle]
pub extern "C" fn dk_story_glyph_list(count: *mut u32) -> *const CGlyphEntry {
    let (_, entries) = GLYPH_LIST.get_or_init(|| {
        let all = GLYPHS.get().map(CGlyphs::sorted).unwrap_or_default();
        let ids: Vec<CString> = all
            .iter()
            .map(|(id, _)| CString::new(id.as_str()).unwrap_or_default())
            .collect();
        let entries = all
            .iter()
            .zip(&ids)
            .map(|((_, g), id)| CGlyphEntry {
                id: id.as_ptr(),
                glyph: *g as *const CGlyph,
            })
            .collect();
        (ids, entries)
    });
    // SAFETY: `count` is a valid pointer of the caller
    unsafe { *count = entries.len() as u32 };
    entries.as_ptr()
}

/// `dk_story_glyph` of story.h: the glyph of the default set with this id, or NULL.
#[no_mangle]
pub extern "C" fn dk_story_glyph(id: *const c_char) -> *const CGlyph {
    // SAFETY: a NUL-terminated string
    let id = unsafe { CStr::from_ptr(id) }.to_string_lossy();
    GLYPHS.get().map_or(std::ptr::null(), |g| g.get(&id))
}
