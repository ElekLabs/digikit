/* Scenario: digikit/midi-mappings (DIGIKIT > MIDI Mappings): the module's own page, rows and draw (the sources below), over the fake service of its host tests
   (tests/fake.h) with made-up mappings. A frame makes the page, plays the first steps of a script and draws it, so it is a pure function of the two. The header of LEARN
   is drawn over a picture of a stock page. */
#include <dk/core/status.h>
#include <dk/ui/ui.h>
#include "../stories.h"
#include "stock_page.h"
/* the sources name the pragmas of the compiler of the device, whose `optimize` must not reach the files compiled after this one */
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunknown-pragmas"
#pragma GCC push_options
#include "../../../modules/tool/digikit/midi-mappings/tests/fake_service.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/mapping_text.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/mapping_refusal.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/action_list.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/grouped_rows.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/mapping_info.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/mapping_list.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/mapping_rows.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/panel_cursor.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/mapping_menu.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/group_filter.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/action_picker.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/mapping_page.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/mapping_screen.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/mapping_fill.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/learn_steps.c"
#include "../../../modules/tool/digikit/midi-mappings/src/c/learn_screen.c"
#pragma GCC pop_options
#pragma GCC diagnostic pop

static mapping_page mm_page;

/* The keys that a script taps. */
static void mm_tap(uint32_t key, uint32_t flags)
{
    const dk_input_event down = {DK_INPUT_KEY, key, DK_INPUT_FLAG_DOWN | flags, 0, 0};
    const dk_input_event up = {DK_INPUT_KEY, key, DK_INPUT_FLAG_TAP | flags, 0, 0};
    mapping_page_key(&mm_page, &down);
    mapping_page_key(&mm_page, &up);
    mapping_page_poll(&mm_page);
}

/* The page over the service as `sample` makes it, after the first `n` keys of `keys`; `idle`: a moment without a key passed. */
static void mm_show(const dk_canvas *c, void (*sample)(void), const uint16_t *keys, uint32_t n,
                    int idle)
{
    sample();
    mapping_page_open(&mm_page, &midi_fake_effects, 0);
    for (uint32_t i = 0; i < n; i++)
        mm_tap(keys[i] & 0xff, keys[i] & 0x100 ? DK_INPUT_FLAG_FUNC : 0);
    if (idle) {
        midi_fake.blocks = 3 * 1500;
        mapping_page_poll(&mm_page);
    }
    dk_scroll_text scroll = dk_scroll_text_make();
    mapping_fill_draw(c, &mm_page, &scroll);
}

/* a module knob whose module is gone */
static void gone_sample(void)
{
    midi_fake_empty();
    midi_fake.loaded = 0;
    midi_fake_module_knob(0, 21, 1);
    midi_fake_stock(1, FAKE_PAN, 10, 0, 1);
    midi_fake_stock(2, FAKE_ENV, 11, 0, 1);
}

static void unknown_sample(void)
{
    midi_fake_sample();
    midi_fake_unusable(8);
}

static const uint16_t to_long[] = {DK_KEY_DOWN, DK_KEY_DOWN};
static const uint16_t to_missing[] = {DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN};
static const uint16_t to_filter[] = {DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_LEFT, DK_KEY_DOWN};
static const uint16_t to_only[] = {DK_KEY_LEFT, DK_KEY_DOWN, DK_KEY_YES};
static const uint16_t to_menu[] = {DK_KEY_RIGHT};
static const uint16_t to_unknown[] = {DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN,
                                      DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN};

#define MM_STORY(fn, sample, keys, idle)                                                           \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        mm_show(c, sample, keys, (uint32_t)(sizeof keys / sizeof keys[0]), idle);                  \
    }
static const uint16_t mm_none[1];

static void mm_list(const dk_canvas *c)
{
    mm_show(c, midi_fake_sample, mm_none, 0, 0);
}
MM_STORY(mm_long, midi_fake_sample, to_long, 0)
static void mm_missing(const dk_canvas *c)
{
    mm_show(c, gone_sample, mm_none, 0, 0);
}
static void mm_idle(const dk_canvas *c)
{
    mm_show(c, midi_fake_sample, mm_none, 0, 1);
}
MM_STORY(mm_filter, midi_fake_sample, to_filter, 0)
MM_STORY(mm_only, midi_fake_sample, to_only, 0)
MM_STORY(mm_menu, midi_fake_sample, to_menu, 0)
MM_STORY(mm_unknown, unknown_sample, to_unknown, 0)
static void mm_empty(const dk_canvas *c)
{
    mm_show(c, midi_fake_empty, mm_none, 0, 0);
}
static void mm_empty_menu(const dk_canvas *c)
{
    mm_show(c, midi_fake_empty, to_menu, 1, 0);
}

/* ---- one walk: move over a heading, filter a track, the menu, DELETE, FUNC + NO ---- */
static const uint16_t keys_walk[] = {
    DK_KEY_DOWN,
    DK_KEY_DOWN,
    DK_KEY_DOWN,
    DK_KEY_DOWN, /* over TRACK 2 */
    DK_KEY_LEFT,
    DK_KEY_DOWN,
    DK_KEY_DOWN,
    DK_KEY_YES, /* only TRACK 2 */
    DK_KEY_RIGHT,
    DK_KEY_DOWN,
    DK_KEY_DOWN,
    DK_KEY_YES,                   /* DELETE */
    (uint16_t)(DK_KEY_NO | 0x100) /* FUNC + NO */
};
#define MM_WALK(fn, n)                                                                             \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        mm_show(c, midi_fake_sample, keys_walk, n, 0);                                             \
    }
MM_WALK(mm_keys_moved, 4)
MM_WALK(mm_keys_filter, 7)
MM_WALK(mm_keys_only, 8)
MM_WALK(mm_keys_menu, 11)
MM_WALK(mm_keys_deleted, 12)
MM_WALK(mm_keys_func_no, 13)

/* ---- actions: the list of LEARN ACTION and their mappings ---- */
/* the sample's knobs with a mapping of each kind of source, and two modules with actions */
static void sources_sample(void)
{
    midi_fake_sample();
    midi_fake_sample_actions();
    midi_fake_action_mapping(9, DK_MIDI_NRPN, 127u << 7 | 126u, 200, 1);
}
static void no_actions_sample(void)
{
    midi_fake_empty();
}
static const uint16_t to_actions[] = {DK_KEY_RIGHT, DK_KEY_DOWN, DK_KEY_YES};
static const uint16_t to_next_action[] = {DK_KEY_RIGHT, DK_KEY_DOWN, DK_KEY_YES, DK_KEY_DOWN};
static const uint16_t to_no_actions[] = {DK_KEY_RIGHT, DK_KEY_DOWN, DK_KEY_YES};
static const uint16_t to_source[] = {DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN,
                                     DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN,
                                     DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN, DK_KEY_DOWN};
MM_STORY(mm_sources, sources_sample, to_source, 0)
MM_STORY(mm_actions, midi_fake_sample_actions, to_actions, 0)
MM_STORY(mm_actions_next, midi_fake_sample_actions, to_next_action, 0)
MM_STORY(mm_actions_empty, no_actions_sample, to_no_actions, 0)

/* ---- the header of LEARN over a stock page ---- */

/* The header for a state of the service `age` blocks old, over the FILTER page with `touched` marked. */
static void mm_learn(const dk_canvas *c, int32_t touched, uint8_t stage, int32_t reason,
                     uint8_t slot, uint32_t age, int lights)
{
    const dk_midi_learn state = {
        .stage = stage,
        .slot = slot,
        .serial = 1,
        .reason = reason,
        .mapping = {.number = 74, .source = dk_midi_source(DK_MIDI_CC, 0)}};
    learn_steps steps;
    learn_screen header;
    learn_steps_reset(&steps);
    learn_steps_show(&steps, &state, 0, 0, lights, "", &header);
    learn_steps_show(&steps, &state, age, 0, lights, "", &header);
    stock_page_draw(c, &stock_filter_page, touched);
    learn_screen_draw(c, &header);
}
/* LEARN for the action `RANDOM MANTRA`, `age` blocks after YES. */
static void mm_learn_action(const dk_canvas *c, uint8_t stage, uint8_t slot, uint32_t age)
{
    const dk_midi_learn state = {.stage = stage,
                                 .slot = slot,
                                 .serial = 1,
                                 .mapping = {.number = 60,
                                             .source = dk_midi_source(DK_MIDI_NOTE, 0),
                                             .target = dk_midi_target(DK_MIDI_ACTION, 0)}};
    learn_steps steps;
    learn_screen header;
    learn_steps_reset(&steps);
    learn_steps_show(&steps, &state, 0, 0, 1, "RANDOM MANTRA", &header);
    learn_steps_show(&steps, &state, age, 0, 1, "RANDOM MANTRA", &header);
    stock_page_draw(c, &stock_filter_page, -1);
    learn_screen_draw(c, &header);
}
static void mm_learn_action_name(const dk_canvas *c)
{
    mm_learn_action(c, DK_MIDI_LEARN_CONTROL, DK_MIDI_NO_SLOT, 0);
}
static void mm_learn_action_control(const dk_canvas *c)
{
    mm_learn_action(c, DK_MIDI_LEARN_CONTROL, DK_MIDI_NO_SLOT, 1500);
}
static void mm_learn_action_saved(const dk_canvas *c)
{
    mm_learn_action(c, DK_MIDI_LEARN_KNOB, 0, 0);
}
static void mm_learn_knob(const dk_canvas *c)
{
    mm_learn(c, -1, DK_MIDI_LEARN_KNOB, 0, DK_MIDI_NO_SLOT, 0, 1);
}
static void mm_learn_control(const dk_canvas *c)
{
    mm_learn(c, 4, DK_MIDI_LEARN_CONTROL, 0, DK_MIDI_NO_SLOT, 0, 1);
}
static void mm_learn_saved(const dk_canvas *c)
{
    mm_learn(c, 4, DK_MIDI_LEARN_KNOB, 0, 0, 0, 1);
}
static void mm_learn_refused(const dk_canvas *c)
{
    mm_learn(c, -1, DK_MIDI_LEARN_KNOB, DK_E_UNMAPPABLE, DK_MIDI_NO_SLOT, 0, 1);
}
static void mm_learn_full(const dk_canvas *c)
{
    mm_learn(c, -1, DK_MIDI_LEARN_KNOB, DK_E_TABLE_FULL, DK_MIDI_NO_SLOT, 0, 1);
}
static void mm_learn_refused_source(const dk_canvas *c)
{
    mm_learn(c, -1, DK_MIDI_LEARN_KNOB, DK_E_CONTRACT, DK_MIDI_NO_SLOT, 0, 1);
}
static void mm_learn_end(const dk_canvas *c)
{
    mm_learn(c, -1, DK_MIDI_LEARN_KNOB, 0, DK_MIDI_NO_SLOT, 3 * 1500, 0);
}

static const dk_story mm_stories[] = {
    {"mappings-list", mm_list, 0, "the list: the group, the first mapping opened, what comes next",
     DK_STORY_SCREEN},
    {"mappings-list-long", mm_long, 0, "a name of 15 letters on channel 16", DK_STORY_SCREEN},
    {"mappings-list-missing", mm_missing, 0, "the module of the knob is not loaded",
     DK_STORY_SCREEN},
    {"mappings-list-unknown", mm_unknown, 0, "a record that cannot be used", DK_STORY_SCREEN},
    {"mappings-list-idle", mm_idle, 0, "after a moment without input", DK_STORY_SCREEN},
    {"mappings-list-filter", mm_filter, 0, "LEFT: the filter, with the names of a track",
     DK_STORY_SCREEN},
    {"mappings-list-only", mm_only, 0, "narrowed to one group", DK_STORY_SCREEN},
    {"mappings-menu", mm_menu, 0, "RIGHT: the menu", DK_STORY_SCREEN},
    {"mappings-list-empty", mm_empty, 0, "no mappings", DK_STORY_SCREEN | DK_STORY_BOXES},
    {"mappings-list-empty-menu", mm_empty_menu, 0, "RIGHT with no mappings", DK_STORY_SCREEN},
    {"mappings-keys-1-moved", mm_keys_moved, 0, "four times DOWN, over a heading", DK_STORY_SCREEN},
    {"mappings-keys-2-filter", mm_keys_filter, 0, "LEFT, DOWN twice", DK_STORY_SCREEN},
    {"mappings-keys-3-only", mm_keys_only, 0, "YES: the track only", DK_STORY_SCREEN},
    {"mappings-keys-4-menu", mm_keys_menu, 0, "RIGHT, DOWN: DELETE", DK_STORY_SCREEN},
    {"mappings-keys-5-deleted", mm_keys_deleted, 0, "YES: deleted", DK_STORY_SCREEN},
    {"mappings-keys-6-func-no", mm_keys_func_no, 0, "FUNC + NO: deleted", DK_STORY_SCREEN},
    {"mappings-module-list-sources", mm_sources, 0, "actions under their module: NRPN and note",
     DK_STORY_SCREEN},
    {"mappings-module-learn-actions", mm_actions, 0, "LEARN ACTION: the actions by module",
     DK_STORY_SCREEN},
    {"mappings-module-learn-actions-next", mm_actions_next, 0, "an action with a source",
     DK_STORY_SCREEN},
    {"mappings-module-learn-actions-empty", mm_actions_empty, 0, "no loaded module has an action",
     DK_STORY_SCREEN},
    {"mappings-module-learn-action-1", mm_learn_action_name, 0, "the name of the picked action",
     DK_STORY_SCREEN},
    {"mappings-module-learn-action-2", mm_learn_action_control, 0, "then the control",
     DK_STORY_SCREEN},
    {"mappings-module-learn-action-3", mm_learn_action_saved, 0, "saved", DK_STORY_SCREEN},
    {"mappings-learn-1", mm_learn_knob, 0, "LEARN waits for a knob", DK_STORY_SCREEN},
    {"mappings-learn-3", mm_learn_control, 0, "LEARN waits for a control", DK_STORY_SCREEN},
    {"mappings-learn-4-saved", mm_learn_saved, 0, "saved", DK_STORY_SCREEN},
    {"mappings-learn-refused", mm_learn_refused, 0, "a knob that cannot be mapped",
     DK_STORY_SCREEN},
    {"mappings-learn-refused-source", mm_learn_refused_source, 0, "a control that cannot be mapped",
     DK_STORY_SCREEN},
    {"mappings-learn-full", mm_learn_full, 0, "no room for another mapping", DK_STORY_SCREEN},
    {"mappings-learn-end-hint", mm_learn_end, 0, "where NO cannot blink: how to end LEARN",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_midi_mappings(unsigned *count)
{
    *count = (unsigned)(sizeof mm_stories / sizeof mm_stories[0]);
    return mm_stories;
}
