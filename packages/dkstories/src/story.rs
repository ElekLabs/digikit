//! The stories of sdk/stories (C): the table, and the glyph lookup the stories call back into.
use crate::c_canvas::CCanvas;
use crate::c_glyph::{CGlyph, CGlyphs};
use std::ffi::{c_char, CStr};
use std::sync::OnceLock;

/// `dk_story` of sdk/stories/story.h.
#[repr(C)]
pub struct CStory {
    name: *const c_char,
    draw: extern "C" fn(*const CCanvas),
    contract: *const c_char,
    desc: *const c_char,
}

extern "C" {
    fn dk_story_list(count: *mut u32) -> *const CStory;
}

pub struct Story {
    pub name: String,
    pub draw: extern "C" fn(*const CCanvas),
    /// The public component this is the contract story of.
    pub contract: Option<String>,
    /// The one-line caption of the preview.
    pub desc: String,
}

impl Story {
    /// The one clean story of a component (`<component>-showcase`, sdk/stories/story.h): it must not clip.
    pub fn is_showcase(&self) -> bool {
        self.name.ends_with("-showcase")
    }
}

pub fn stories() -> Vec<Story> {
    let mut count = 0u32;
    // SAFETY: the table of sdk/stories/index.c: `count` entries, static
    let list = unsafe { std::slice::from_raw_parts(dk_story_list(&mut count), count as usize) };
    list.iter()
        .map(|s| Story {
            // SAFETY: a string literal of the story table
            name: unsafe { CStr::from_ptr(s.name) }
                .to_string_lossy()
                .into_owned(),
            draw: s.draw,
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
        })
        .collect()
}

static GLYPHS: OnceLock<CGlyphs> = OnceLock::new();

pub fn set_glyphs(glyphs: CGlyphs) {
    let _ = GLYPHS.set(glyphs);
}

/// `dk_story_glyph` of story.h: the glyph of the default set with this id, or NULL.
#[no_mangle]
pub extern "C" fn dk_story_glyph(id: *const c_char) -> *const CGlyph {
    // SAFETY: a NUL-terminated string
    let id = unsafe { CStr::from_ptr(id) }.to_string_lossy();
    GLYPHS.get().map_or(std::ptr::null(), |g| g.get(&id))
}
