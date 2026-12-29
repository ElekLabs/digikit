/* Scenario: digikit/shortcut-manager (DIGIKIT > Shortcut Manager) under a key script: the module's own page, lists and draw (the sources below), over the fake service of its host
   tests (tests/fake.h) with made-up modules, keys and stock combinations. A frame plays the first steps of a script and draws the page, so it is a pure function of the script.
   Scripts: browse the list of modules and open one, then its actions and their marks; in a module record new keys, cancel, record, save, reset, go back; record a stock combination and
   answer the stock confirm; the question where to save; the line that asks to save the project after a change it holds; each reason a change is not saved. The stock confirm is the
   device's own dialog and is not drawn. */
#include <dk/core/status.h>
#include <dk/ui/ui.h>
#include "../stories.h"
/* the sources name the pragmas of the compiler of the device, whose `optimize` must not reach the files compiled after this one */
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunknown-pragmas"
#pragma GCC push_options
#include "../../../modules/tool/digikit/shortcut-manager/tests/fake_service.c"
#include "../../../modules/tool/digikit/shortcut-manager/src/c/key_text.c"
#include "../../../modules/tool/digikit/shortcut-manager/src/c/shortcut_list.c"
#include "../../../modules/tool/digikit/shortcut-manager/src/c/save_refusal.c"
#include "../../../modules/tool/digikit/shortcut-manager/src/c/shortcut_page.c"
#include "../../../modules/tool/digikit/shortcut-manager/src/c/page_lists.c"
#include "../../../modules/tool/digikit/shortcut-manager/src/c/shortcuts_fill.c"
#include "../../../modules/tool/digikit/shortcut-manager/src/c/shortcuts_screen.c"
#pragma GCC pop_options
#pragma GCC diagnostic pop

/* A step: a key event, a chord the user completes while the service records (FUNC and `value`), the answer of the confirm (`value` 1: YES), a confirm that cannot open, or a
   status that each change gets from then on. */
enum { STEP_KEY = 1, STEP_CHORD, STEP_ANSWER, STEP_NO_DIALOG, STEP_REFUSE };
typedef struct step {
    uint8_t kind;
    uint16_t key;
    uint8_t flags;
    int32_t value;
} step;

#define KEY_PRESS(k, flags) {STEP_KEY, (k), DK_INPUT_FLAG_DOWN | (flags), 0}
#define KEY_TAP(k, flags) {STEP_KEY, (k), DK_INPUT_FLAG_TAP | (flags), 0}
#define CHORD(k) {STEP_CHORD, (k), 0, 0}
#define ANSWER(yes) {STEP_ANSWER, 0, 0, (yes)}
#define REFUSE(why) {STEP_REFUSE, 0, 0, (why)}
/* a key tapped: its press and its release */
#define TAP2(k, flags) KEY_PRESS((k), (flags)), KEY_TAP((k), (flags))

/* the source can keep a change */
#define KEEPS (DK_BINDINGS_DEVICE | DK_BINDINGS_PROJECT)

static shortcut_page story_page;
static page_lists story_lists;

/* The first `n` steps of a script from the start, over a service that keeps changes in `stores`, and the page drawn. */
static void play_over(void (*sample)(void), const dk_canvas *c, uint32_t stores_of,
                      const step *steps, uint32_t step_count, uint32_t n)
{
    sample();
    fake.stores = stores_of;
    shortcut_page_open(&story_page, &fake_effects, dk_story_device());
    page_lists_open(&story_lists, 0, &story_page);
    for (uint32_t i = 0; i < n && i < step_count; i++) {
        const step *s = &steps[i];
        int changed = 0;
        if (s->kind == STEP_KEY) {
            const dk_input_event e = {DK_INPUT_KEY, s->key, s->flags, 0, 0};
            page_lists_key(&story_lists, &story_page, &e);
        } else if (s->kind == STEP_CHORD) {
            fake_chord(DK_KEY_FUNC, s->key);
        } else if (s->kind == STEP_ANSWER) {
            changed = shortcut_page_answer(&story_page, fake.opening, s->value);
        } else if (s->kind == STEP_NO_DIALOG) {
            fake.refuse_confirm = 1;
        } else {
            fake.refuse_change = s->value;
        }
        /* the view's tick */
        if (shortcut_page_poll(&story_page) || changed)
            page_lists_follow(&story_lists, &story_page);
    }
    dk_scroll_text scroll = dk_scroll_text_make();
    shortcuts_shown shown;
    shortcuts_fill(&shown, &story_page, &story_lists, &scroll);
    shortcuts_screen_draw(c, &shown.screen);
}

static void play(const dk_canvas *c, uint32_t stores_of, const step *steps, uint32_t step_count,
                 uint32_t n)
{
    play_over(fake_sample, c, stores_of, steps, step_count, n);
}

/* ---- browse: the modules, into one with a clash, over its actions ---- */

enum { BROWSE_STEPS = 8 };
static const step browse_steps[BROWSE_STEPS] = {
    TAP2(DK_KEY_DOWN, 0), /* on MANTRA: a clash inside */
    TAP2(DK_KEY_YES, 0),  /* opens it on NEXT MANTRA: one page only */
    TAP2(DK_KEY_DOWN, 0), /* PREVIOUS MANTRA: another module holds its keys */
    TAP2(DK_KEY_DOWN, 0)  /* RANDOM MANTRA: a stock combination */
};

/* ---- record: open a module, new keys, cancel, new keys, save, reset, back ---- */

enum { RECORD_STEPS = 15 };
static const step record_steps[RECORD_STEPS] = {
    TAP2(DK_KEY_YES, 0), /* opens TRACK MANAGER on NEXT TRACK */
    TAP2(DK_KEY_YES, 0), /* record: the page waits for the keys */
    TAP2(DK_KEY_NO, 0),  /* cancel */
    TAP2(DK_KEY_YES, 0),
    CHORD(DK_KEY_UP),    /* the question where to save */
    TAP2(DK_KEY_YES, 0), /* EVERY PROJECT */
    KEY_PRESS(DK_KEY_NO, DK_INPUT_FLAG_FUNC),
    KEY_TAP(DK_KEY_NO, DK_INPUT_FLAG_FUNC), /* reset */
    TAP2(DK_KEY_NO, 0)                      /* back to the modules */
};

/* ---- stock: a stock combination asks through the stock confirm ---- */

enum { STOCK_STEPS = 12 };
static const step
    stock_steps[STOCK_STEPS] =
        {
            TAP2(DK_KEY_YES, 0), /* opens TRACK MANAGER on NEXT TRACK */
            TAP2(DK_KEY_YES, 0),
            CHORD(DK_KEY_FLTR), /* a stock combination: the firmware's confirm is open, the list stays */
            ANSWER(0),          /* NO: dropped */
            TAP2(DK_KEY_YES, 0),
            CHORD(DK_KEY_FLTR),
            ANSWER(1),          /* YES: the question where to save */
            TAP2(DK_KEY_YES, 0) /* kept */
};

/* ---- unasked: the stock confirm cannot open, as another dialog is open ---- */

enum { UNASKED_STEPS = 6 };
static const step unasked_steps[UNASKED_STEPS] = {
    TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0), {STEP_NO_DIALOG, 0, 0, 0}, CHORD(DK_KEY_FLTR)};

/* ---- where: the second choice of the question where to save ---- */

enum { WHERE_STEPS = 7 };
static const step where_steps[WHERE_STEPS] = {
    TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0), CHORD(DK_KEY_UP),
    TAP2(DK_KEY_DOWN, 0) /* THIS PROJECT */
};

/* ---- refused: each reason a change is not saved ---- */

enum { REFUSED_STEPS = 8 };
#define REFUSED(name, why)                                                                         \
    static const step name[REFUSED_STEPS] = {TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0),             \
                                             REFUSE(why), CHORD(DK_KEY_UP), TAP2(DK_KEY_YES, 0)}

REFUSED(no_project_steps, DK_E_SET_NO_PROJECT);
REFUSED(no_room_steps, DK_E_SET_FULL);
REFUSED(gone_steps, DK_E_NOT_FOUND);
REFUSED(newer_steps, DK_E_RUNTIME);
REFUSED(full_steps, DK_E_TABLE_FULL);
REFUSED(store_steps, DK_E_SET_OFF);
REFUSED(not_here_steps, DK_E_SET_PARTIAL);
REFUSED(wrong_keys_steps, DK_E_CONTRACT);

/* ---- project: a change the project holds asks to save it: for this project, then for every project, which drops the project's entry ---- */

#define SAVE_FOR_THIS_PROJECT                                                                      \
    TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0), CHORD(DK_KEY_UP), TAP2(DK_KEY_DOWN, 0),              \
        TAP2(DK_KEY_YES, 0)

enum { PROJECT_SAVED_STEPS = 9, PROJECT_STEPS = 14, PROJECT_RESET_STEPS = 11 };
static const step project_steps[PROJECT_STEPS] = {
    SAVE_FOR_THIS_PROJECT, TAP2(DK_KEY_YES, 0), CHORD(DK_KEY_UP),
    TAP2(DK_KEY_YES, 0) /* EVERY PROJECT */
};

/* ---- project reset: FUNC+NO on keys the project holds ---- */

static const step project_reset_steps[PROJECT_RESET_STEPS] = {
    SAVE_FOR_THIS_PROJECT, KEY_PRESS(DK_KEY_NO, DK_INPUT_FLAG_FUNC),
    KEY_TAP(DK_KEY_NO, DK_INPUT_FLAG_FUNC)};

/* ---- read only: a source that cannot keep a change shows the actions and offers no recording ---- */

enum { READ_ONLY_STEPS = 4 };
static const step read_only_steps[READ_ONLY_STEPS] = {
    TAP2(DK_KEY_YES, 0), /* opens TRACK MANAGER on NEXT TRACK */
    TAP2(DK_KEY_YES, 0)  /* YES records nothing: the list and the bottom line stay as they were */
};

static void browse_1(const dk_canvas *c)
{
    play(c, KEEPS, browse_steps, BROWSE_STEPS, 0);
}
static void browse_2(const dk_canvas *c)
{
    play(c, KEEPS, browse_steps, BROWSE_STEPS, 2);
}
static void browse_3(const dk_canvas *c)
{
    play(c, KEEPS, browse_steps, BROWSE_STEPS, 4);
}
static void browse_4(const dk_canvas *c)
{
    play(c, KEEPS, browse_steps, BROWSE_STEPS, 6);
}
static void browse_5(const dk_canvas *c)
{
    play(c, KEEPS, browse_steps, BROWSE_STEPS, 8);
}
static void record_1(const dk_canvas *c)
{
    play(c, KEEPS, record_steps, RECORD_STEPS, 4);
}
static void record_2(const dk_canvas *c)
{
    play(c, KEEPS, record_steps, RECORD_STEPS, 6);
}
static void record_where(const dk_canvas *c)
{
    play(c, KEEPS, record_steps, RECORD_STEPS, 9);
}
static void record_3(const dk_canvas *c)
{
    play(c, KEEPS, record_steps, RECORD_STEPS, 11);
}
static void record_4(const dk_canvas *c)
{
    play(c, KEEPS, record_steps, RECORD_STEPS, 13);
}
static void record_5(const dk_canvas *c)
{
    play(c, KEEPS, record_steps, RECORD_STEPS, 15);
}
static void stock_1(const dk_canvas *c)
{
    play(c, KEEPS, stock_steps, STOCK_STEPS, 5);
}
static void stock_2(const dk_canvas *c)
{
    play(c, KEEPS, stock_steps, STOCK_STEPS, 6);
}
static void stock_3(const dk_canvas *c)
{
    play(c, KEEPS, stock_steps, STOCK_STEPS, 12);
}
static void unasked_1(const dk_canvas *c)
{
    play(c, KEEPS, unasked_steps, UNASKED_STEPS, UNASKED_STEPS);
}
static void where_2(const dk_canvas *c)
{
    play(c, KEEPS, where_steps, WHERE_STEPS, 7);
}
static void refused_no_project(const dk_canvas *c)
{
    play(c, KEEPS, no_project_steps, REFUSED_STEPS, 8);
}
static void refused_no_room(const dk_canvas *c)
{
    play(c, KEEPS, no_room_steps, REFUSED_STEPS, 8);
}
static void refused_gone(const dk_canvas *c)
{
    play(c, KEEPS, gone_steps, REFUSED_STEPS, 8);
}
static void refused_newer(const dk_canvas *c)
{
    play(c, KEEPS, newer_steps, REFUSED_STEPS, 8);
}
static void refused_full(const dk_canvas *c)
{
    play(c, KEEPS, full_steps, REFUSED_STEPS, 8);
}
static void refused_store(const dk_canvas *c)
{
    play(c, KEEPS, store_steps, REFUSED_STEPS, 8);
}

static void refused_not_here(const dk_canvas *c)
{
    play(c, KEEPS, not_here_steps, REFUSED_STEPS, 8);
}
static void refused_wrong_keys(const dk_canvas *c)
{
    play(c, KEEPS, wrong_keys_steps, REFUSED_STEPS, 8);
}
static void saved_this_project(const dk_canvas *c)
{
    play(c, KEEPS, project_steps, PROJECT_STEPS, PROJECT_SAVED_STEPS);
}
static void saved_every_project(const dk_canvas *c)
{
    play(c, KEEPS, project_steps, PROJECT_STEPS, PROJECT_STEPS);
}
static void saved_reset(const dk_canvas *c)
{
    play(c, KEEPS, project_reset_steps, PROJECT_RESET_STEPS, PROJECT_RESET_STEPS);
}

static void read_only_1(const dk_canvas *c)
{
    play(c, 0, read_only_steps, READ_ONLY_STEPS, 4);
}

/* ---- device: the states that modules/tool/digikit/shortcut-manager/tests/shortcut-manager.device.test.ts waits for, over what its card shows (the fixture test/shortcut-demo).
   The boxes of their texts are written beside the goldens (DK_STORY_BOXES), for the test to compare the screen with. ---- */

/* open the fixture, record FUNC + `key`, answer the confirm with YES: the question where to save; DOWN; YES */
#define RECORD_STEPS_OF(name, key)                                                                 \
    static const step name[] = {TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0),  CHORD(key),             \
                                ANSWER(1),           TAP2(DK_KEY_DOWN, 0), TAP2(DK_KEY_YES, 0)}
RECORD_STEPS_OF(device_play_steps, DK_KEY_PLAY);
RECORD_STEPS_OF(device_tempo_steps, DK_KEY_TEMPO);
/* the same, kept at once: the row EVERY PROJECT */
static const step device_every_steps[] = {TAP2(DK_KEY_YES, 0), TAP2(DK_KEY_YES, 0),
                                          CHORD(DK_KEY_PLAY), ANSWER(1), TAP2(DK_KEY_YES, 0)};

/* the fixture on the device the story is drawn for: its stock combinations */
static void device_fixture(void)
{
    fake_fixture(dk_story_stock_action);
}

#define DEVICE_STORY(name, steps, n)                                                               \
    static void name(const dk_canvas *c)                                                           \
    {                                                                                              \
        play_over(device_fixture, c, KEEPS, steps, sizeof steps / sizeof steps[0], n);             \
    }
DEVICE_STORY(device_modules, device_play_steps, 0)
DEVICE_STORY(device_actions, device_play_steps, 2)
DEVICE_STORY(device_recording, device_play_steps, 4)
DEVICE_STORY(device_where_play, device_play_steps, 6)
DEVICE_STORY(device_kept_play, device_every_steps, 8)
DEVICE_STORY(device_where_tempo, device_tempo_steps, 6)
DEVICE_STORY(device_where_this, device_tempo_steps, 8)
DEVICE_STORY(device_saved_this, device_tempo_steps, 10)

#define DEVICE (DK_STORY_SCREEN | DK_STORY_BOXES)

static const dk_story shortcut_manager_stories[] = {
    {"shortcut-manager-scenario-1-modules", browse_1, 0,
     "scenario, browse, step 1: the page as it opens: one row for each module, its number of actions at the right, the cursor on the first",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-2-module-clash", browse_2, 0,
     "scenario, browse, step 2, key DOWN: MANTRA is marked ! because some of its keys clash with another module",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-3-actions", browse_3, 0,
     "scenario, browse, step 3, key YES: the actions of MANTRA under the title SHORTCUTS > MANTRA, label at the left, mark and keys at the right; the cursor on an action of one page only (mark P)",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-4-clash", browse_4, 0,
     "scenario, browse, step 4, key DOWN: an action whose keys another module holds (mark !), another module wins them",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-5-stock", browse_5, 0,
     "scenario, browse, step 5, key DOWN: an action whose keys are a stock combination (mark *)",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-6-record", record_1, 0,
     "scenario, record, step 1, key YES on an action of TRACK MANAGER: the page waits for the new keys, the bottom line says so",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-7-cancel", record_2, 0,
     "scenario, record, step 2, key NO: the capture ends and the keys stay as they were",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-15-where", record_where, 0,
     "scenario, record, step 3, YES then the chord FUNC+UP: the page asks where to save, EVERY PROJECT first",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-16-this-project", where_2, 0,
     "scenario, where, key DOWN on the question: THIS PROJECT", DK_STORY_SCREEN},
    {"shortcut-manager-scenario-17-no-project", refused_no_project, 0,
     "scenario, refused: there is no project to save to", DK_STORY_SCREEN},
    {"shortcut-manager-scenario-18-no-room", refused_no_room, 0,
     "scenario, refused: the settings have no room", DK_STORY_SCREEN},
    {"shortcut-manager-scenario-19-module-gone", refused_gone, 0,
     "scenario, refused: the module is gone", DK_STORY_SCREEN},
    {"shortcut-manager-scenario-20-newer", refused_newer, 0,
     "scenario, refused: the saved changes are of a newer version", DK_STORY_SCREEN},
    {"shortcut-manager-scenario-21-full", refused_full, 0,
     "scenario, refused: the modules would have more key bindings than the shortcuts hold",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-22-card-error", refused_store, 0,
     "scenario, refused: the settings store did not take it", DK_STORY_SCREEN},
    {"shortcut-manager-scenario-23-dialog-open", unasked_1, 0,
     "scenario, stock, the confirm cannot open as another dialog is open: the keys are dropped and the bottom line says so",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-8-recorded", record_3, 0,
     "scenario, record, step 4, YES on EVERY PROJECT: the new keys are saved and the row is marked as the user's (+)",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-9-reset", record_4, 0,
     "scenario, record, step 5, FUNC+NO: the module's default keys again, no mark",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-10-back", record_5, 0,
     "scenario, record, step 6, key NO: back to the list of modules, the cursor on the module that was open",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-11-confirm", stock_1, 0,
     "scenario, stock, step 1, YES then a stock combination: the stock confirm is open, the page shows its list unchanged",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-12-dropped", stock_2, 0,
     "scenario, stock, step 2, NO on the confirm: the combination is dropped and the keys stay",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-13-kept", stock_3, 0,
     "scenario, stock, step 3, the same combination again, YES on the confirm and on EVERY PROJECT: the stock combination is the action's keys, marked * (stock before changed)",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-14-read-only", read_only_1, 0,
     "scenario, read only, step 1, YES on an action when no change can be kept: the actions of a module with no recording, no prompt on the bottom line",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-24-saved-this-project", saved_this_project, 0,
     "scenario, project, step 1, YES on THIS PROJECT: the keys are saved and the bottom line asks to save the project",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-25-saved-every-project", saved_every_project, 0,
     "scenario, project, step 2, the keys again, YES on EVERY PROJECT: the project's own entry is dropped, which the project has to be saved for",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-26-reset-project", saved_reset, 0,
     "scenario, project reset, FUNC+NO on keys of this project: the default keys again, and the project has to be saved",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-27-not-here", refused_not_here, 0,
     "scenario, refused: every project has the new keys and this one keeps its own",
     DK_STORY_SCREEN},
    {"shortcut-manager-scenario-28-wrong-keys", refused_wrong_keys, 0,
     "scenario, refused: the keys are not keys of the action", DK_STORY_SCREEN},
    {"shortcut-manager-device-modules", device_modules, 0,
     "device test: the page as it opens with the fixture", DEVICE},
    {"shortcut-manager-device-actions", device_actions, 0,
     "device test: the fixture's actions with their default keys", DEVICE},
    {"shortcut-manager-device-recording", device_recording, 0,
     "device test: the page waits for the new keys", DEVICE},
    {"shortcut-manager-device-where-play", device_where_play, 0,
     "device test: where to save FUNC+PLAY, EVERY PROJECT", DEVICE},
    {"shortcut-manager-device-kept-play", device_kept_play, 0,
     "device test: FUNC+PLAY kept for every project, marked as a stock combination", DEVICE},
    {"shortcut-manager-device-where-tempo", device_where_tempo, 0,
     "device test: where to save FUNC+TEMPO, EVERY PROJECT", DEVICE},
    {"shortcut-manager-device-where-this", device_where_this, 0,
     "device test: where to save FUNC+TEMPO, THIS PROJECT", DEVICE},
    {"shortcut-manager-device-saved-this", device_saved_this, 0,
     "device test: FUNC+TEMPO kept for this project, which has to be saved", DEVICE},
};

const dk_story *dk_stories_scenarios_shortcut_manager(unsigned *count)
{
    *count = (unsigned)(sizeof shortcut_manager_stories / sizeof shortcut_manager_stories[0]);
    return shortcut_manager_stories;
}
