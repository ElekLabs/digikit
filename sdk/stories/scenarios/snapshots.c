/* Scenario: digikit/snapshots (DIGIKIT > Snapshots): the module's own draw with made-up snapshots and EDIT. A frame is a pure function of the values of the screen;
   the words are the module's own. */
#include "../stories.h"
/* the sources name the pragmas of the compiler of the device, whose `optimize` must not reach the files compiled after this one */
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunknown-pragmas"
#pragma GCC push_options
#include "../../../modules/tool/digikit/snapshots/src/c/line/header_screen.c"
#include "../../../modules/tool/digikit/snapshots/src/c/line/snapshot_words.c"
#include "../../../modules/tool/digikit/snapshots/src/c/page/page_menu.c"
#include "../../../modules/tool/digikit/snapshots/src/c/page/page_screen.c"
#pragma GCC pop_options
#pragma GCC diagnostic pop

/* snapshots 1, 2, 3, 5, 9 and 12 hold knobs */
#define SN_SAVED (1u | 2u | 4u | 16u | 256u | 2048u)

#define SN_PAGE(fn, ...)                                                                           \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        static const page_screen screen = {__VA_ARGS__};                                           \
        page_screen_draw(c, &screen);                                                              \
    }
SN_PAGE(sn_on, 3, 3, SN_SAVED, "3: 6 KNOBS, ON", 0, 0, page_menu_labels, PAGE_MENU_ROWS)
SN_PAGE(sn_empty_slot, 4, 3, SN_SAVED, "4: EMPTY", 0, 0, page_menu_labels, PAGE_MENU_ROWS)
SN_PAGE(sn_none, 1, 0, 0, "NO SNAPSHOTS", 0, 0, page_menu_labels, PAGE_MENU_ROWS)
SN_PAGE(sn_menu, 3, 3, SN_SAVED, "3: 6 KNOBS, ON", 1, 0, page_menu_labels, PAGE_MENU_ROWS)
SN_PAGE(sn_project, 1, 0, 0, "SAVE PROJECT FIRST", 0, 0, page_menu_labels, PAGE_MENU_ROWS)
SN_PAGE(sn_broke, 3, 0, SN_SAVED, "YES: PUT BACK EDIT 3", 0, 0, page_menu_labels, PAGE_MENU_ROWS)
SN_PAGE(sn_unread, 3, 0, SN_SAVED, "CANNOT READ", 0, 0, page_menu_labels, PAGE_MENU_ROWS)

/* The header line of EDIT 3 with `knobs` knobs, over the firmware's page. */
static void sn_edit(const dk_canvas *c, uint8_t knobs, uint8_t quiet, uint8_t away,
                    uint8_t recording)
{
    const snapshot_words_edit_line edit = {3, 0, knobs, quiet, away, recording};
    header_line line;
    snapshot_words_edit(&edit, &line);
    header_screen_draw(c, &line);
}

#define SN_EDIT(fn, knobs, quiet, away, recording)                                                 \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        sn_edit(c, knobs, quiet, away, recording);                                                 \
    }
SN_EDIT(sn_edit_turn, 0, 0, 0, 0)
SN_EDIT(sn_edit_knobs, 3, 0, 0, 0)
SN_EDIT(sn_edit_quiet, 3, 1, 0, 0)
SN_EDIT(sn_edit_away, 3, 0, 1, 0)
SN_EDIT(sn_edit_recording, 3, 0, 0, 1)

static void sn_saved(const dk_canvas *c)
{
    header_line line;
    snapshot_words_saved(3, 0, &line);
    header_screen_draw(c, &line);
}

static void sn_max(const dk_canvas *c)
{
    header_line line;
    snapshot_words_max(3, &line);
    header_screen_draw(c, &line);
}

static void sn_note(const dk_canvas *c, uint8_t said, uint8_t missing, int32_t status)
{
    const snapshots_answer answer = {said, 3, missing, status};
    header_line line;
    snapshot_words_answer(&answer, &line);
    header_screen_draw(c, &line);
}

#define SN_NOTE(fn, said, missing, status)                                                         \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        sn_note(c, said, missing, status);                                                         \
    }
SN_NOTE(sn_note_on, SNAPSHOTS_ON, 0, 0)
SN_NOTE(sn_note_off, SNAPSHOTS_OFF, 0, 0)
SN_NOTE(sn_note_empty, SNAPSHOTS_EMPTY, 0, 0)
SN_NOTE(sn_note_missing, SNAPSHOTS_ON, 1, 0)
SN_NOTE(sn_note_full, SNAPSHOTS_REFUSED, 0, DK_E_SET_FULL)
SN_NOTE(sn_note_recording, SNAPSHOTS_REFUSED, 0, DK_E_STATE)

static const dk_story sn_stories[] = {
    {"snapshots-page", sn_on, 0, "3 is on in this pattern; a dotted place is empty",
     DK_STORY_SCREEN},
    {"snapshots-page-empty-slot", sn_empty_slot, 0, "the cursor on an empty one", DK_STORY_SCREEN},
    {"snapshots-page-none", sn_none, 0, "no snapshot yet", DK_STORY_SCREEN | DK_STORY_BOXES},
    {"snapshots-page-menu", sn_menu, 0, "RIGHT: the menu", DK_STORY_SCREEN},
    {"snapshots-page-broke", sn_broke, 0, "an EDIT broke off", DK_STORY_SCREEN},
    {"snapshots-refuse-project", sn_project, 0, "the project was never saved", DK_STORY_SCREEN},
    {"snapshots-edit-turn", sn_edit_turn, 0, "after EDIT of an empty one", DK_STORY_SCREEN},
    {"snapshots-edit-knobs", sn_edit_knobs, 0, "three knobs turned", DK_STORY_SCREEN},
    {"snapshots-edit-quiet", sn_edit_quiet, 0, "a moment without input", DK_STORY_SCREEN},
    {"snapshots-edit-away", sn_edit_away, 0, "another pattern during EDIT", DK_STORY_SCREEN},
    {"snapshots-edit-recording", sn_edit_recording, 0, "live recording during EDIT",
     DK_STORY_SCREEN},
    {"snapshots-page-unread", sn_unread, 0, "the way back cannot be read", DK_STORY_SCREEN},
    {"snapshots-edit-max", sn_max, 0, "the 49th knob", DK_STORY_SCREEN},
    {"snapshots-saved", sn_saved, 0, "YES: saved", DK_STORY_SCREEN},
    {"snapshots-note-on", sn_note_on, 0, "YES + TRIG 3", DK_STORY_SCREEN},
    {"snapshots-note-off", sn_note_off, 0, "the same again", DK_STORY_SCREEN},
    {"snapshots-note-empty", sn_note_empty, 0, "an empty one", DK_STORY_SCREEN},
    {"snapshots-note-missing", sn_note_missing, 0, "a knob whose module is not loaded",
     DK_STORY_SCREEN},
    {"snapshots-note-full", sn_note_full, 0, "no room in the project", DK_STORY_SCREEN},
    {"snapshots-refuse-recording", sn_note_recording, 0, "EDIT in live recording", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_snapshots(unsigned *count)
{
    *count = (unsigned)(sizeof sn_stories / sizeof sn_stories[0]);
    return sn_stories;
}
