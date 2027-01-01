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
#include "../../../modules/tool/digikit/snapshots/src/c/menu/panel_menu.c"
#include "../../../modules/tool/digikit/snapshots/src/c/knob/knob_list.c"
#include "../../../modules/tool/digikit/snapshots/src/c/knob/knob_code.c"
#include "../../../modules/tool/digikit/snapshots/src/c/way_back/way_back.c"
#include "../../../modules/tool/digikit/snapshots/src/c/way_back/way_back_code.c"
#include "../../../modules/tool/digikit/snapshots/src/c/store/snapshot_store.c"
#include "../../../modules/tool/digikit/snapshots/src/c/way_back/recall.c"
#include "../../../modules/tool/digikit/snapshots/src/c/snapshot/work.c"
#include "../../../modules/tool/digikit/snapshots/src/c/snapshot/snapshots.c"
#include "../../../modules/tool/digikit/snapshots/src/c/snapshot/saved_place.c"
#include "../../../modules/tool/digikit/snapshots/src/c/opened/knob_rows.c"
#include "../../../modules/tool/digikit/snapshots/src/c/opened/knob_text.c"
#include "../../../modules/tool/digikit/snapshots/src/c/opened/opened_snapshot.c"
#include "../../../modules/tool/digikit/snapshots/src/c/opened/opened_screen.c"
#include "../../../modules/tool/digikit/snapshots/src/c/opened/opened_fill.c"
#include "../../../modules/tool/digikit/snapshots/src/c/morph/morph_blend.c"
#include "../../../modules/tool/digikit/snapshots/src/c/morph/morph_choice.c"
#include "../../../modules/tool/digikit/snapshots/src/c/morph/morph_plan.c"
#include "../../../modules/tool/digikit/snapshots/src/c/morph/morph.c"
#include "../../../modules/tool/digikit/snapshots/src/c/morph/morph_page.c"
#include "../../../modules/tool/digikit/snapshots/src/c/morph/morph_screen.c"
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
SN_PAGE(sn_on, 3, 3, 1, 2, SN_SAVED, "3: 6 KNOBS, ON", 0, 0, page_menu_labels, PAGE_MENU_ROWS)
SN_PAGE(sn_empty_slot, 4, 3, 1, 2, SN_SAVED, "4: EMPTY", 0, 0, page_menu_labels, PAGE_MENU_ROWS)
SN_PAGE(sn_none, 1, 0, 0, 0, 0, "NO SNAPSHOTS", 0, 0, page_menu_labels, PAGE_MENU_ROWS)
/* the rows of the menu of a saved place and of an empty one, after COPY */
static const char *const sn_saved_rows[] = {"EDIT", "SET A", "SET B", "MORPH", "COPY", "CLEAR"};
static const char *const sn_empty_rows[] = {"EDIT", "PASTE", "MORPH"};
SN_PAGE(sn_menu, 3, 3, 1, 2, SN_SAVED, "3: 6 KNOBS, ON", 1, 0, sn_saved_rows, 6)
SN_PAGE(sn_menu_empty, 4, 3, 1, 2, SN_SAVED, "4: EMPTY", 1, 0, sn_empty_rows, 3)
SN_PAGE(sn_copied, 3, 3, 1, 2, SN_SAVED, "COPY SNAPSHOT 3", 0, 0, sn_saved_rows, 6)
SN_PAGE(sn_pasted, 4, 3, 1, 2, SN_SAVED | 8u, "PASTE SNAPSHOT 4", 0, 0, sn_saved_rows, 6)
SN_PAGE(sn_cleared, 3, 0, 1, 2, SN_SAVED & ~4u, "CLEAR SNAPSHOT 3", 0, 0, sn_saved_rows, 6)
SN_PAGE(sn_project, 1, 0, 0, 0, 0, "SAVE PROJECT FIRST", 0, 0, page_menu_labels, PAGE_MENU_ROWS)
SN_PAGE(sn_broke, 3, 0, 1, 2, SN_SAVED, "YES: PUT BACK EDIT 3", 0, 0, page_menu_labels,
        PAGE_MENU_ROWS)
SN_PAGE(sn_unread, 3, 0, 1, 2, SN_SAVED, "CANNOT READ", 0, 0, page_menu_labels, PAGE_MENU_ROWS)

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

/* ---- an opened snapshot: the module's own state and draw, over a runtime of a few made-up knobs ---- */

/* item 1 to 3 are the device's knobs, 4 a knob of a module, 5 an LFO's, 6 one of another machine, 7 one of a module that is not loaded */
static const char *const sn_labels[] = {
    "",           "Filter Frequency", "Filter Resonance", "Delay Send", "Spray Amount",
    "LFO1 Depth", "Sample Start"};
static uint8_t sn_bytes[512];
static uint32_t sn_len;

static int32_t sn_get(dk_param_id id, uint32_t track, int32_t *value)
{
    (void)track;
    *value = 0;
    return id.item >= 6 ? DK_E_NOT_FOUND : 0;
}

static int32_t sn_info(dk_param_id id, dk_param_info_t *out)
{
    if (id.item >= 7)
        return DK_E_NOT_FOUND;
    *out = (dk_param_info_t){0};
    dk_text_copy(out->label, sizeof out->label, sn_labels[id.item]);
    return 0;
}

static int32_t sn_load(const char *key, void *out, uint32_t cap)
{
    (void)key;
    if (!sn_len || sn_len > cap)
        return DK_E_SET_NOKEY;
    for (uint32_t i = 0; i < sn_len; i++)
        ((uint8_t *)out)[i] = sn_bytes[i];
    return (int32_t)sn_len;
}

static int32_t sn_save(const char *key, const void *value, uint32_t len)
{
    (void)key;
    for (uint32_t i = 0; i < len && i < sizeof sn_bytes; i++)
        sn_bytes[i] = ((const uint8_t *)value)[i];
    sn_len = len;
    return 0;
}

static uint32_t sn_project_number(void)
{
    return 1;
}

static const snapshots_calls sn_calls = {
    .project = sn_project_number, .get = sn_get, .info = sn_info, .load = sn_load, .save = sn_save};

typedef struct sn_knob {
    uint8_t item, track;
    int16_t steps;
} sn_knob;

/* Opens snapshot 3 with `knobs`, plays `keys` and draws it; `said`: words that a key press left in the heading. */
static void sn_opened(const dk_canvas *c, const sn_knob *knobs, uint32_t count,
                      const uint32_t *keys, uint32_t pressed, const char *said)
{
    static knob_list list;
    static opened_snapshot opened;
    knob_list_clear(&list);
    for (uint32_t i = 0; i < count; i++) {
        const knob k = {{1, knobs[i].item}, knobs[i].track, (int16_t)(knobs[i].steps * 256), 0, 0};
        knob_list_put(&list, &k, KNOB_LIST_MAX);
    }
    snapshot_store_keep(&sn_calls, 3, &list);
    opened_snapshot_open(&opened, &sn_calls, 0, 3);
    for (uint32_t i = 0; i < pressed; i++) {
        const dk_input_event e = {DK_INPUT_KEY, keys[i], DK_INPUT_FLAG_DOWN, 0, 0};
        opened_snapshot_key(&opened, &e);
    }
    opened_snapshot_say(&opened, said);
    dk_scroll_text scroll = dk_scroll_text_make();
    opened_fill_draw(c, &opened, &sn_calls, &scroll);
}

static const sn_knob sn_some[] = {{1, 0, 36},  {2, 0, 90}, {3, 0, 110},
                                  {1, 1, 127}, {4, 4, 64}, {5, 4, -24}};
static const sn_knob sn_gone[] = {{7, 4, 64}, {6, 4, 12}, {5, 4, -24}};
static const uint32_t sn_to_module[] = {DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN};
static const uint32_t sn_to_filter[] = {DK_KEY_LEFT, DK_KEY_DOWN};
static const uint32_t sn_to_menu[] = {DK_KEY_RIGHT};
static const uint32_t sn_to_other[] = {DK_KEY_DOWN};

#define SN_OPENED(fn, knobs, count, keys, pressed, said)                                           \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        sn_opened(c, knobs, count, keys, pressed, said);                                           \
    }
SN_OPENED(sn_open, sn_some, 6, 0, 0, 0)
SN_OPENED(sn_open_module, sn_some, 6, sn_to_module, 4, 0)
SN_OPENED(sn_open_filter, sn_some, 6, sn_to_filter, 2, 0)
SN_OPENED(sn_open_menu, sn_some, 6, sn_to_menu, 1, 0)
SN_OPENED(sn_open_gone, sn_gone, 3, 0, 0, 0)
SN_OPENED(sn_open_machine, sn_gone, 3, sn_to_other, 1, 0)
SN_OPENED(sn_open_said, sn_some, 6, 0, 0, "SNAPSHOT 3 ON")
SN_OPENED(sn_open_empty, sn_some, 0, 0, 0, 0)

/* ---- MORPH: the page's own words for a made-up state ---- */

/* `value`: the parameter; `on`: MORPH is on in this pattern; `ends`: A and B are set */
static void sn_morph(const dk_canvas *c, int32_t value, uint8_t on, uint8_t ends)
{
    morph knob = {value, value, 0};
    const morph_page page = {.open = 1,
                             .a = ends,
                             .b = (uint8_t)(ends ? 2 : 0),
                             .knobs_a = (uint8_t)(ends ? 5 : 0),
                             .knobs_b = (uint8_t)(ends ? 4 : 0),
                             .on = on,
                             .knob = &knob};
    morph_page_words words;
    morph_page_say(&page, &words);
    const morph_screen screen = {page.a,         page.b,      page.knobs_a, page.knobs_b,
                                 words.position, words.value, words.hint};
    morph_screen_draw(c, &screen);
}

#define SN_MORPH(fn, value, on, ends)                                                              \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        sn_morph(c, value, on, ends);                                                              \
    }
SN_MORPH(sn_morph_off, 0, 0, 1)
SN_MORPH(sn_morph_a, 0, 1, 1)
SN_MORPH(sn_morph_mid, 64 * MORPH_STEP, 1, 1)
SN_MORPH(sn_morph_b, MORPH_END, 1, 1)
SN_MORPH(sn_morph_unset, 0, 0, 0)

static const dk_story sn_stories[] = {
    {"snapshots-morph-off", sn_morph_off, 0, "MORPH before the first turn", DK_STORY_SCREEN},
    {"snapshots-morph-a", sn_morph_a, 0, "at 0: all of A", DK_STORY_SCREEN},
    {"snapshots-morph-mid", sn_morph_mid, 0, "in the middle", DK_STORY_SCREEN},
    {"snapshots-morph-b", sn_morph_b, 0, "at 127: all of B", DK_STORY_SCREEN},
    {"snapshots-morph-unset", sn_morph_unset, 0, "MORPH without A and B", DK_STORY_SCREEN},
    {"snapshots-open", sn_open, 0, "YES on a saved place: its knobs by track", DK_STORY_SCREEN},
    {"snapshots-open-module", sn_open_module, 0, "a knob of a module on track 5", DK_STORY_SCREEN},
    {"snapshots-open-filter", sn_open_filter, 0, "LEFT: one track", DK_STORY_SCREEN},
    {"snapshots-open-menu", sn_open_menu, 0, "RIGHT: REMOVE", DK_STORY_SCREEN},
    {"snapshots-open-gone", sn_open_gone, 0, "a knob of a module that is not loaded",
     DK_STORY_SCREEN},
    {"snapshots-open-machine", sn_open_machine, 0, "a knob of another machine", DK_STORY_SCREEN},
    {"snapshots-open-said", sn_open_said, 0, "after YES + TRIG 3", DK_STORY_SCREEN},
    {"snapshots-open-empty", sn_open_empty, 0, "after REMOVE of the last knob", DK_STORY_SCREEN},
    {"snapshots-page-menu-empty", sn_menu_empty, 0, "RIGHT on an empty one, after COPY",
     DK_STORY_SCREEN},
    {"snapshots-page-copy", sn_copied, 0, "after COPY", DK_STORY_SCREEN},
    {"snapshots-page-paste", sn_pasted, 0, "after PASTE on the empty 4", DK_STORY_SCREEN},
    {"snapshots-page-clear", sn_cleared, 0, "after CLEAR of 3", DK_STORY_SCREEN},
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
