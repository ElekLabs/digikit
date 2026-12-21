/* Scenario: the SHORTCUTS page (DIGIKIT > SHORTCUTS) under key script (script.h). The behaviour is the device's own page model (dkrt-menu-list's `ShortcutsPage`) over a sample source with made-up modules,
   keys and stock combinations; the frames are the page's own draw (runtime/apps/digikit-menu/src/shortcuts_draw.c, included here), the same C the device runs, so a frame is a pure function of the script.
   Scripts: scroll over the modules and their marks; record new keys, cancel, record, reset; record a stock combination and confirm or drop it. */
#include <dk/ui/ui.h>
#include "../script.h"
#include "../stories.h"
#include "../../../runtime/apps/digikit-menu/src/shortcuts_draw.c"

#define KEY_PRESS(k, flags)                                                                        \
    {DK_STEP_EVENT, {DK_INPUT_KEY, (k), DK_INPUT_FLAG_DOWN | (flags), 0, 0}, 0}
#define KEY_TAP(k, flags) {DK_STEP_EVENT, {DK_INPUT_KEY, (k), DK_INPUT_FLAG_TAP | (flags), 0, 0}, 0}
#define CAPTURE(chord) {DK_STEP_CAPTURE, {0, 0, 0, 0, 0}, (chord)}

/* the chords the scripts complete */
enum { CHORD_FUNC_UP, CHORD_FUNC_FLTR };
static const dk_story_chord shortcuts_chords[] = {{DK_KEY_FUNC, DK_KEY_UP, 1},
                                                  {DK_KEY_FUNC, DK_KEY_FLTR, 1}};

/* ---- scroll: the list from its top over three modules to its end ---- */

enum { SCROLL_STEPS = 22 };
static const dk_story_step scroll_steps[SCROLL_STEPS] = {
    KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0), /* on NEXT TRACK */
    KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0),   KEY_PRESS(DK_KEY_DOWN, 0),
    KEY_TAP(DK_KEY_DOWN, 0),   KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0),
    KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0), /* on NEXT MANTRA */
    KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0), /* on PREVIOUS MANTRA: a clash */
    KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0), /* on RANDOM MANTRA: a stock combination */
    KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0),   KEY_PRESS(DK_KEY_DOWN, 0),
    KEY_TAP(DK_KEY_DOWN, 0),   KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0),
    KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0)};

/* ---- record: new keys, cancel, new keys, reset ---- */

enum { RECORD_STEPS = 11 };
static const dk_story_step record_steps[RECORD_STEPS] = {
    KEY_PRESS(DK_KEY_DOWN, 0),
    KEY_TAP(DK_KEY_DOWN, 0), /* on NEXT TRACK */
    KEY_PRESS(DK_KEY_YES, 0),
    KEY_TAP(DK_KEY_YES, 0), /* record: the page waits for the keys */
    KEY_PRESS(DK_KEY_NO, 0),
    KEY_TAP(DK_KEY_NO, 0), /* cancel */
    KEY_PRESS(DK_KEY_YES, 0),
    KEY_TAP(DK_KEY_YES, 0),
    CAPTURE(CHORD_FUNC_UP),
    KEY_PRESS(DK_KEY_NO, DK_INPUT_FLAG_FUNC),
    KEY_TAP(DK_KEY_NO, DK_INPUT_FLAG_FUNC)}; /* reset */

/* ---- stock: a stock combination asks first ---- */

enum { STOCK_STEPS = 12 };
static const dk_story_step stock_steps[STOCK_STEPS] = {
    KEY_PRESS(DK_KEY_DOWN, 0), KEY_TAP(DK_KEY_DOWN, 0), /* on NEXT TRACK */
    KEY_PRESS(DK_KEY_YES, 0),  KEY_TAP(DK_KEY_YES, 0),
    CAPTURE(CHORD_FUNC_FLTR),                         /* a stock combination: the page asks */
    KEY_PRESS(DK_KEY_NO, 0),   KEY_TAP(DK_KEY_NO, 0), /* drop it */
    KEY_PRESS(DK_KEY_YES, 0),  KEY_TAP(DK_KEY_YES, 0),
    CAPTURE(CHORD_FUNC_FLTR),  KEY_PRESS(DK_KEY_YES, 0),
    KEY_TAP(DK_KEY_YES, 0)}; /* keep it */

static void shortcuts_frame(const dk_canvas *c, const dk_story_step *steps, uint32_t step_count,
                            uint32_t n)
{
    dk_story_script script = {0};
    dk_story_state state;
    shortcuts_screen screen;
    script.component = DK_SCRIPT_SHORTCUTS;
    script.chords = shortcuts_chords;
    script.chord_count = sizeof shortcuts_chords / sizeof shortcuts_chords[0];
    script.steps = steps;
    script.step_count = step_count;
    dk_story_script_play(&script, n, 0, 0, &state);
    shortcuts_screen_init(&screen);
    shortcuts_draw(c, &screen, (const dksp_page *)dk_story_shortcuts_page());
}

static void scroll_1(const dk_canvas *c)
{
    shortcuts_frame(c, scroll_steps, SCROLL_STEPS, 0);
}
static void scroll_2(const dk_canvas *c)
{
    shortcuts_frame(c, scroll_steps, SCROLL_STEPS, 2);
}
static void scroll_3(const dk_canvas *c)
{
    shortcuts_frame(c, scroll_steps, SCROLL_STEPS, 10);
}
static void scroll_4(const dk_canvas *c)
{
    shortcuts_frame(c, scroll_steps, SCROLL_STEPS, 12);
}
static void scroll_5(const dk_canvas *c)
{
    shortcuts_frame(c, scroll_steps, SCROLL_STEPS, 14);
}
static void scroll_6(const dk_canvas *c)
{
    shortcuts_frame(c, scroll_steps, SCROLL_STEPS, 22);
}
static void record_1(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 4);
}
static void record_2(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 6);
}
static void record_3(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 9);
}
static void record_4(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 11);
}
static void stock_1(const dk_canvas *c)
{
    shortcuts_frame(c, stock_steps, STOCK_STEPS, 5);
}
static void stock_2(const dk_canvas *c)
{
    shortcuts_frame(c, stock_steps, STOCK_STEPS, 7);
}
static void stock_3(const dk_canvas *c)
{
    shortcuts_frame(c, stock_steps, STOCK_STEPS, 10);
}
static void stock_4(const dk_canvas *c)
{
    shortcuts_frame(c, stock_steps, STOCK_STEPS, 12);
}

static const dk_story shortcuts_stories[] = {
    {"shortcuts-scenario-1-start", scroll_1, 0,
     "scenario, scroll, step 1: the page as it opens: the cursor on the header of the first module",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-2-down", scroll_2, 0,
     "scenario, scroll, step 2, key DOWN: the first action of the first module", DK_STORY_SCREEN},
    {"shortcuts-scenario-3-page-only", scroll_3, 0,
     "scenario, scroll, step 3, DOWN x4 more: the first action of MANTRA, an action of one page only",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-4-clash", scroll_4, 0,
     "scenario, scroll, step 4, DOWN x2 more: an action whose keys another module holds, with the module that wins",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-5-stock", scroll_5, 0,
     "scenario, scroll, step 5, DOWN: an action whose keys are a stock combination",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-6-end", scroll_6, 0,
     "scenario, scroll, step 6, DOWN x4 more: the last action; DOWN again stays", DK_STORY_SCREEN},
    {"shortcuts-scenario-7-record", record_1, 0,
     "scenario, record, step 1, key YES on an action: the page waits for the new keys",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-8-cancel", record_2, 0,
     "scenario, record, step 2, key NO: the capture ends and the keys stay as they were",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-9-recorded", record_3, 0,
     "scenario, record, step 3, YES then the chord FUNC+UP: the new keys, marked as the user's",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-10-reset", record_4, 0,
     "scenario, record, step 4, FUNC+NO: the module's default keys again", DK_STORY_SCREEN},
    {"shortcuts-scenario-11-confirm", stock_1, 0,
     "scenario, stock, step 1, YES then a stock combination: the page asks before it saves",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-12-dropped", stock_2, 0,
     "scenario, stock, step 2, NO: the combination is dropped and the keys stay", DK_STORY_SCREEN},
    {"shortcuts-scenario-13-confirmed", stock_3, 0,
     "scenario, stock, step 3, YES and the same combination again: the page asks again",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-14-kept", stock_4, 0,
     "scenario, stock, step 4, YES: the stock combination is the action's keys, marked as stock and the user's",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_shortcuts(unsigned *count)
{
    *count = (unsigned)(sizeof shortcuts_stories / sizeof shortcuts_stories[0]);
    return shortcuts_stories;
}
