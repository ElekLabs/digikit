//! The SHORTCUTS page behind a SHORTCUTS script: `dkrt-menu-list`'s `ShortcutsPage` over its fake source with the sample data, fed through the same C entry points the page's view calls (`capi::input`),
//! so its rows, its stock list feel and its decisions are the device's, not a copy. The script plays the other side of the source: the chord the user completes while the page waits for one.
use super::c_types::{CChord, CEvent};
use dkrt_menu_list::shortcuts::capi::{self, input_result};
use dkrt_menu_list::shortcuts::fake::FakeSource;
use dkrt_menu_list::shortcuts::{SaveRefusal, ShortcutsPage};
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;

pub type StoryPage = ShortcutsPage<FakeSource>;

pub struct StoryShortcuts {
    page: Box<StoryPage>,
}

impl StoryShortcuts {
    pub fn new() -> StoryShortcuts {
        StoryShortcuts {
            page: Box::new(ShortcutsPage::new(FakeSource::sample())),
        }
    }

    /// The page over a source that cannot keep a change: it offers no recording.
    pub fn read_only() -> StoryShortcuts {
        StoryShortcuts {
            page: Box::new(ShortcutsPage::new(FakeSource::sample().unable_to_change())),
        }
    }

    /// One event of the script at the block clock reading `now`; whether the page took it. The page then reads the source, as the view does at each redraw.
    pub fn input(&mut self, now: u32, e: &CEvent) -> bool {
        let answer = capi::input(
            &mut self.page,
            now,
            e.kind,
            e.control,
            e.flags,
            e.delta,
            e.coarse,
        );
        self.page.poll();
        answer != input_result::UNHANDLED
    }

    /// The user completes `chord`: the source reports it when it waits for one.
    pub fn complete(&mut self, chord: &CChord) {
        let press = KeyRange::new(chord.press as u8, chord.count.max(1) as u8);
        self.page
            .source_mut()
            .complete_chord(KeyPair::new(chord.hold as u8, press));
        self.page.poll();
    }

    /// The answer `how` (`capi::answer_result`) of the stock confirm the source was asked for.
    pub fn answer(&mut self, how: u32) {
        capi::answer(&mut self.page, how);
    }

    /// The source saves no change from here on, for reason `why` (`dk_story_refusal`).
    pub fn refuse(&mut self, why: u32) {
        let reasons = [
            SaveRefusal::NoProject,
            SaveRefusal::NoRoom,
            SaveRefusal::ModuleGone,
            SaveRefusal::Newer,
            SaveRefusal::ShortcutsFull,
            SaveRefusal::Store,
            SaveRefusal::NotHere,
        ];
        self.page.source_mut().refuse_changes(reasons[why as usize]);
    }

    /// The block clock moved on: the view redraws, and reads the source.
    pub fn tick(&mut self) {
        self.page.poll();
    }

    pub fn cursor(&self) -> u32 {
        self.page.cursor() as u32
    }

    /// The page, to stay alive for the draw that follows the script.
    pub fn into_page(self) -> Box<StoryPage> {
        self.page
    }
}
