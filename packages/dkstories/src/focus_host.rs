//! The `dk_focus_*` functions of the stories: the same glue the system package serves (`dkrt-focus`), over a host with the story's block clock. The components of the stories that call a focus (the browser
//! list drawn from a focus, `dk_focus_list_draw`) link them by name, as a module links the package's imports.
use crate::story_clock;
use dkrt_focus::Host;

/// A story has no view pool and no firmware log: its chords go nowhere, and a refusal stops the run (a story that is refused has no frame).
struct StoryFocusHost;

impl Host for StoryFocusHost {
    fn now(&self) -> u32 {
        story_clock::dk_time_blocks()
    }

    fn device(&self) -> u32 {
        // the feel table of the stock roles: a story of a list needs none
        2
    }

    fn refused(&self, what: &'static str, value: u32) {
        panic!("a story's dk_focus call was refused: {what} {value}");
    }

    fn set_view_chords(
        &self,
        _view: *mut u8,
        _chords: *const u8,
        _count: u32,
        _modal: bool,
    ) -> i32 {
        0
    }
}

dkrt_focus::c_api!(StoryFocusHost, no_mangle);
