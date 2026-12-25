/* Scenario: the SHORTCUTS page (DIGIKIT > SHORTCUTS) under key script (script.h). The behaviour is the device's own page model (dkrt-menu-list's `ShortcutsPage`) over a sample source with made-up modules,
   keys and stock combinations; the frames are the page's own draw (runtime/apps/digikit-menu/src/shortcuts_draw.c, included here), the same C the device runs, so a frame is a pure function of the script.
   Scripts: browse the list of modules and open one, then its actions and their marks; in a module record new keys, cancel, record, save, reset, go back; record a stock combination and answer the stock confirm;
   the question where to save; the line that asks to save the project after a change it holds; each reason a change is not saved. The stock confirm is the firmware's own dialog and is not drawn. */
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

/* a key tapped: its press and its release */
#define TAP2(k, flags) KEY_PRESS((k), (flags)), KEY_TAP((k), (flags))

/* ---- browse: the modules, into one with a clash, over its actions ---- */

enum { BROWSE_STEPS = 8 };
static const dk_story_step browse_steps[BROWSE_STEPS] = {
    TAP2(DK_KEY_DOWN, 0), /* on MANTRA: a clash inside */
    TAP2(DK_KEY_YES, 0),  /* opens it on NEXT MANTRA: one page only */
    TAP2(DK_KEY_DOWN, 0), /* PREVIOUS MANTRA: another module holds its keys */
    TAP2(DK_KEY_DOWN, 0)  /* RANDOM MANTRA: a stock combination */
};

/* ---- record: open a module, new keys, cancel, new keys, save, reset, back ---- */

enum { RECORD_STEPS = 15 };
static const dk_story_step record_steps[RECORD_STEPS] = {
    TAP2(DK_KEY_YES, 0), /* opens TRACK MANAGER on NEXT TRACK */
    TAP2(DK_KEY_YES, 0), /* record: the page waits for the keys */
    TAP2(DK_KEY_NO, 0),  /* cancel */
    TAP2(DK_KEY_YES, 0),
    CAPTURE(CHORD_FUNC_UP), /* the question where to save */
    TAP2(DK_KEY_YES, 0),    /* EVERY PROJECT */
    KEY_PRESS(DK_KEY_NO, DK_INPUT_FLAG_FUNC),
    KEY_TAP(DK_KEY_NO, DK_INPUT_FLAG_FUNC), /* reset */
    TAP2(DK_KEY_NO, 0)                      /* back to the modules */
};

/* ---- stock: a stock combination asks through the stock confirm ---- */

#define ANSWER(yes) {DK_STEP_ANSWER, {0, 0, 0, 0, 0}, (yes)}

enum { STOCK_STEPS = 12 };
static const dk_story_step stock_steps[STOCK_STEPS] =
    {
        TAP2(DK_KEY_YES, 0), /* opens TRACK MANAGER on NEXT TRACK */
        TAP2(DK_KEY_YES, 0),
        CAPTURE(CHORD_FUNC_FLTR), /* a stock combination: the firmware's confirm is open, the list stays */
        ANSWER(0),                /* NO: dropped */
        TAP2(DK_KEY_YES, 0),
        CAPTURE(CHORD_FUNC_FLTR),
        ANSWER(1),          /* YES: the question where to save */
        TAP2(DK_KEY_YES, 0) /* kept */
};

/* ---- unasked: the stock confirm cannot open, as another dialog is open ---- */

enum { UNASKED_STEPS = 6 };
static const dk_story_step unasked_steps[UNASKED_STEPS] = {TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0),
                                                           CAPTURE(CHORD_FUNC_FLTR), ANSWER(2)};

/* ---- where: the second choice of the question where to save ---- */

enum { WHERE_STEPS = 7 };
static const dk_story_step where_steps[WHERE_STEPS] = {
    TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0), CAPTURE(CHORD_FUNC_UP),
    TAP2(DK_KEY_DOWN, 0) /* THIS PROJECT */
};

/* ---- refused: each reason a change is not saved ---- */

#define REFUSE(why) {DK_STEP_REFUSE, {0, 0, 0, 0, 0}, (why)}

enum { REFUSED_STEPS = 8 };
#define REFUSED(name, why)                                                                         \
    static const dk_story_step name[REFUSED_STEPS] = {TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0),    \
                                                      REFUSE(why), CAPTURE(CHORD_FUNC_UP),         \
                                                      TAP2(DK_KEY_YES, 0)}

REFUSED(no_project_steps, DK_REFUSE_NO_PROJECT);
REFUSED(no_room_steps, DK_REFUSE_NO_ROOM);
REFUSED(gone_steps, DK_REFUSE_MODULE_GONE);
REFUSED(newer_steps, DK_REFUSE_NEWER);
REFUSED(full_steps, DK_REFUSE_SHORTCUTS_FULL);
REFUSED(store_steps, DK_REFUSE_STORE);
REFUSED(not_here_steps, DK_REFUSE_NOT_HERE);

/* ---- project: a change the project holds asks to save it: for this project, then for every project, which drops the project's entry ---- */

#define SAVE_FOR_THIS_PROJECT                                                                      \
    TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0), CAPTURE(CHORD_FUNC_UP), TAP2(DK_KEY_DOWN, 0),        \
        TAP2(DK_KEY_YES, 0)

enum { PROJECT_SAVED_STEPS = 9, PROJECT_STEPS = 14, PROJECT_RESET_STEPS = 11 };
static const dk_story_step project_steps[PROJECT_STEPS] = {
    SAVE_FOR_THIS_PROJECT, TAP2(DK_KEY_YES, 0), CAPTURE(CHORD_FUNC_UP),
    TAP2(DK_KEY_YES, 0) /* EVERY PROJECT */
};

/* ---- project reset: FUNC+NO on keys the project holds ---- */

static const dk_story_step project_reset_steps[PROJECT_RESET_STEPS] = {
    SAVE_FOR_THIS_PROJECT, KEY_PRESS(DK_KEY_NO, DK_INPUT_FLAG_FUNC),
    KEY_TAP(DK_KEY_NO, DK_INPUT_FLAG_FUNC)};

/* ---- read only: a source that cannot keep a change shows the actions and offers no recording ---- */

enum { READ_ONLY_STEPS = 4 };
static const dk_story_step read_only_steps[READ_ONLY_STEPS] = {
    TAP2(DK_KEY_YES, 0), /* opens TRACK MANAGER on NEXT TRACK */
    TAP2(DK_KEY_YES, 0)  /* YES records nothing: the list and the bottom line stay as they were */
};

static void shortcuts_frame_in(const dk_canvas *c, uint32_t component, const dk_story_step *steps,
                               uint32_t step_count, uint32_t n)
{
    dk_story_script script = {0};
    dk_story_state state;
    shortcuts_screen screen;
    script.component = component;
    script.chords = shortcuts_chords;
    script.chord_count = sizeof shortcuts_chords / sizeof shortcuts_chords[0];
    script.steps = steps;
    script.step_count = step_count;
    dk_story_script_play(&script, n, 0, 0, &state);
    shortcuts_screen_init(&screen);
    shortcuts_draw(c, &screen, (dksp_page *)dk_story_shortcuts_page());
}

static void shortcuts_frame(const dk_canvas *c, const dk_story_step *steps, uint32_t step_count,
                            uint32_t n)
{
    shortcuts_frame_in(c, DK_SCRIPT_SHORTCUTS, steps, step_count, n);
}

static void browse_1(const dk_canvas *c)
{
    shortcuts_frame(c, browse_steps, BROWSE_STEPS, 0);
}
static void browse_2(const dk_canvas *c)
{
    shortcuts_frame(c, browse_steps, BROWSE_STEPS, 2);
}
static void browse_3(const dk_canvas *c)
{
    shortcuts_frame(c, browse_steps, BROWSE_STEPS, 4);
}
static void browse_4(const dk_canvas *c)
{
    shortcuts_frame(c, browse_steps, BROWSE_STEPS, 6);
}
static void browse_5(const dk_canvas *c)
{
    shortcuts_frame(c, browse_steps, BROWSE_STEPS, 8);
}
static void record_1(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 4);
}
static void record_2(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 6);
}
static void record_where(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 9);
}
static void record_3(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 11);
}
static void record_4(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 13);
}
static void record_5(const dk_canvas *c)
{
    shortcuts_frame(c, record_steps, RECORD_STEPS, 15);
}
static void stock_1(const dk_canvas *c)
{
    shortcuts_frame(c, stock_steps, STOCK_STEPS, 5);
}
static void stock_2(const dk_canvas *c)
{
    shortcuts_frame(c, stock_steps, STOCK_STEPS, 6);
}
static void stock_3(const dk_canvas *c)
{
    shortcuts_frame(c, stock_steps, STOCK_STEPS, 12);
}
static void unasked_1(const dk_canvas *c)
{
    shortcuts_frame(c, unasked_steps, UNASKED_STEPS, UNASKED_STEPS);
}
static void where_2(const dk_canvas *c)
{
    shortcuts_frame(c, where_steps, WHERE_STEPS, 7);
}
static void refused_no_project(const dk_canvas *c)
{
    shortcuts_frame(c, no_project_steps, REFUSED_STEPS, 8);
}
static void refused_no_room(const dk_canvas *c)
{
    shortcuts_frame(c, no_room_steps, REFUSED_STEPS, 8);
}
static void refused_gone(const dk_canvas *c)
{
    shortcuts_frame(c, gone_steps, REFUSED_STEPS, 8);
}
static void refused_newer(const dk_canvas *c)
{
    shortcuts_frame(c, newer_steps, REFUSED_STEPS, 8);
}
static void refused_full(const dk_canvas *c)
{
    shortcuts_frame(c, full_steps, REFUSED_STEPS, 8);
}
static void refused_store(const dk_canvas *c)
{
    shortcuts_frame(c, store_steps, REFUSED_STEPS, 8);
}

static void refused_not_here(const dk_canvas *c)
{
    shortcuts_frame(c, not_here_steps, REFUSED_STEPS, 8);
}
static void saved_this_project(const dk_canvas *c)
{
    shortcuts_frame(c, project_steps, PROJECT_STEPS, PROJECT_SAVED_STEPS);
}
static void saved_every_project(const dk_canvas *c)
{
    shortcuts_frame(c, project_steps, PROJECT_STEPS, PROJECT_STEPS);
}
static void saved_reset(const dk_canvas *c)
{
    shortcuts_frame(c, project_reset_steps, PROJECT_RESET_STEPS, PROJECT_RESET_STEPS);
}

static void read_only_1(const dk_canvas *c)
{
    shortcuts_frame_in(c, DK_SCRIPT_SHORTCUTS_READ_ONLY, read_only_steps, READ_ONLY_STEPS, 4);
}

static const dk_story shortcuts_stories[] = {
    {"shortcuts-scenario-1-modules", browse_1, 0,
     "scenario, browse, step 1: the page as it opens: one row for each module, its number of actions at the right, the cursor on the first",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-2-module-clash", browse_2, 0,
     "scenario, browse, step 2, key DOWN: MANTRA is marked ! because some of its keys clash with another module",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-3-actions", browse_3, 0,
     "scenario, browse, step 3, key YES: the actions of MANTRA under the title SHORTCUTS > MANTRA, label at the left, mark and keys at the right; the cursor on an action of one page only (mark P)",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-4-clash", browse_4, 0,
     "scenario, browse, step 4, key DOWN: an action whose keys another module holds (mark !), another module wins them",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-5-stock", browse_5, 0,
     "scenario, browse, step 5, key DOWN: an action whose keys are a stock combination (mark *)",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-6-record", record_1, 0,
     "scenario, record, step 1, key YES on an action of TRACK MANAGER: the page waits for the new keys, the bottom line says so",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-7-cancel", record_2, 0,
     "scenario, record, step 2, key NO: the capture ends and the keys stay as they were",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-15-where", record_where, 0,
     "scenario, record, step 3, YES then the chord FUNC+UP: the page asks where to save, EVERY PROJECT first",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-16-this-project", where_2, 0,
     "scenario, where, key DOWN on the question: THIS PROJECT", DK_STORY_SCREEN},
    {"shortcuts-scenario-17-no-project", refused_no_project, 0,
     "scenario, refused: there is no project to save to", DK_STORY_SCREEN},
    {"shortcuts-scenario-18-no-room", refused_no_room, 0,
     "scenario, refused: the settings have no room", DK_STORY_SCREEN},
    {"shortcuts-scenario-19-module-gone", refused_gone, 0, "scenario, refused: the module is gone",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-20-newer", refused_newer, 0,
     "scenario, refused: the saved changes are of a newer version", DK_STORY_SCREEN},
    {"shortcuts-scenario-21-full", refused_full, 0,
     "scenario, refused: the modules would have more key bindings than the shortcuts hold",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-22-card-error", refused_store, 0,
     "scenario, refused: the settings store did not take it", DK_STORY_SCREEN},
    {"shortcuts-scenario-23-dialog-open", unasked_1, 0,
     "scenario, stock, the confirm cannot open as another dialog is open: the keys are dropped and the bottom line says so",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-8-recorded", record_3, 0,
     "scenario, record, step 4, YES on EVERY PROJECT: the new keys are saved and the row is marked as the user's (+)",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-9-reset", record_4, 0,
     "scenario, record, step 5, FUNC+NO: the module's default keys again, no mark",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-10-back", record_5, 0,
     "scenario, record, step 6, key NO: back to the list of modules, the cursor on the module that was open",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-11-confirm", stock_1, 0,
     "scenario, stock, step 1, YES then a stock combination: the stock confirm is open, the page shows its list unchanged",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-12-dropped", stock_2, 0,
     "scenario, stock, step 2, NO on the confirm: the combination is dropped and the keys stay",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-13-kept", stock_3, 0,
     "scenario, stock, step 3, the same combination again, YES on the confirm and on EVERY PROJECT: the stock combination is the action's keys, marked * (stock before changed)",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-14-read-only", read_only_1, 0,
     "scenario, read only, step 1, YES on an action when no change can be kept: the actions of a module with no recording, no prompt on the bottom line",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-24-saved-this-project", saved_this_project, 0,
     "scenario, project, step 1, YES on THIS PROJECT: the keys are saved and the bottom line asks to save the project",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-25-saved-every-project", saved_every_project, 0,
     "scenario, project, step 2, the keys again, YES on EVERY PROJECT: the project's own entry is dropped, which the project has to be saved for",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-26-reset-project", saved_reset, 0,
     "scenario, project reset, FUNC+NO on keys of this project: the default keys again, and the project has to be saved",
     DK_STORY_SCREEN},
    {"shortcuts-scenario-27-not-here", refused_not_here, 0,
     "scenario, refused: every project has the new keys and this one keeps its own",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_shortcuts(unsigned *count)
{
    *count = (unsigned)(sizeof shortcuts_stories / sizeof shortcuts_stories[0]);
    return shortcuts_stories;
}
