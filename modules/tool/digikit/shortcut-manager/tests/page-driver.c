/* Host driver for the page: the module's state (shortcut_page.c) and its lists (page_lists.c) over the fake service and list (fake.h), fed the events a view gets and ticked as the
 * view ticks. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/core/status.h>
#include <dk/shared/keys.h>

#include "../src/c/page_lists.h"
#include "fake.h"

static shortcut_page page;
static page_lists lists;

static void open_page(void)
{
    shortcut_page_open(&page, &fake_effects);
    page_lists_open(&lists, 0, &page);
}

static void sample(void)
{
    fake_sample();
    open_page();
}

static void tick(void)
{
    if (shortcut_page_poll(&page))
        page_lists_follow(&lists, &page);
}

static int event(uint32_t kind, uint32_t control, uint32_t flags)
{
    const dk_input_event e = {kind, control, flags, 0, 0};
    const int what = page_lists_key(&lists, &page, &e);
    tick();
    return what;
}

static int press(uint32_t key)
{
    return event(DK_INPUT_KEY, key, DK_INPUT_FLAG_DOWN);
}

static int release(uint32_t key)
{
    return event(DK_INPUT_KEY, key, DK_INPUT_FLAG_TAP);
}

/* A key pressed and released; the answer to the release. */
static int tap(uint32_t key)
{
    press(key);
    return release(key);
}

static int func_tap(uint32_t key)
{
    event(DK_INPUT_KEY, key, DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_FUNC);
    return event(DK_INPUT_KEY, key, DK_INPUT_FLAG_TAP | DK_INPUT_FLAG_FUNC);
}

static uint32_t count(void)
{
    return shortcut_page_count(&page, shortcut_page_view(&page));
}

static uint32_t cursor(void)
{
    return page_lists_row(&lists, &page);
}

static shortcuts_screen_row row(uint32_t n)
{
    shortcuts_screen_row r;
    shortcut_page_row(&page, n, &r);
    return r;
}

static int32_t row_named(const char *name)
{
    for (uint32_t i = 0; i < count(); i++)
        if (strcmp(row(i).name, name) == 0)
            return (int32_t)i;
    return -1;
}

static void title_is(const char *want)
{
    char line[SHORTCUT_LINE_BYTES];
    shortcut_page_title(&page, line);
    assert(strcmp(line, want) == 0);
}

static void note_is(const char *want)
{
    char line[SHORTCUT_LINE_BYTES];
    shortcut_page_note(&page, line);
    assert(strcmp(line, want) == 0);
}

static void keys_are(const char *name, const char *keys)
{
    const int32_t at = row_named(name);
    assert(at >= 0);
    assert(strcmp(row((uint32_t)at).keys, keys) == 0);
}

static void move_to(uint32_t at)
{
    while (cursor() < at)
        press(DK_KEY_DOWN);
    assert(cursor() == at);
}

/* The cursor on the module `name` of the first level, and that module open. */
static void open_module(const char *name)
{
    const int32_t at = row_named(name);
    assert(page.level == SHORTCUT_MODULES && at >= 0);
    move_to((uint32_t)at);
    tap(DK_KEY_YES);
    assert(page.level == SHORTCUT_ACTIONS);
}

/* The module of the action `name` open and the cursor on it. */
static void on(const char *name)
{
    if (page.level == SHORTCUT_MODULES)
        open_module(strstr(name, "TRACK") && !strstr(name, "LFO") && !strstr(name, "MUTE")
                        ? "TRACK MANAGER"
                    : strstr(name, "MANTRA") || strstr(name, "MUTE") ? "MANTRA"
                                                                     : "LFO");
    const int32_t at = row_named(name);
    assert(at >= 0);
    move_to((uint32_t)at);
}

static void module_is(uint32_t at, const char *name, const char *actions, char mark)
{
    const shortcuts_screen_row r = row(at);
    assert(strcmp(r.name, name) == 0);
    assert(strcmp(r.keys, actions) == 0);
    assert(r.mark == mark);
}

static void the_first_level_lists_the_modules(void)
{
    sample();
    assert(page.level == SHORTCUT_MODULES && count() == 3);
    assert(row(3).name[0] == 0);
    module_is(0, "TRACK MANAGER", "3", 0);
    module_is(1, "MANTRA", "4", '!');
    module_is(2, "LFO", "4", '!');
    title_is("SHORTCUTS");
    /* the cursor walks the three rows and stops at the ends */
    assert(cursor() == 0);
    press(DK_KEY_DOWN);
    press(DK_KEY_DOWN);
    press(DK_KEY_DOWN);
    assert(cursor() == 2);
    press(DK_KEY_UP);
    assert(cursor() == 1);
}

static void no_on_the_modules_closes_the_page(void)
{
    sample();
    assert(tap(DK_KEY_NO) == SHORTCUT_CLOSE);
}

static void yes_or_right_opens_the_module_on_its_first_action(void)
{
    sample();
    press(DK_KEY_DOWN);
    assert(tap(DK_KEY_YES) == SHORTCUT_TAKEN);
    assert(page.level == SHORTCUT_ACTIONS && count() == 4 && cursor() == 0);
    title_is("SHORTCUTS > MANTRA");
    assert(strcmp(row(0).name, "NEXT MANTRA") == 0);
    assert(row(4).name[0] == 0);
    sample();
    press(DK_KEY_RIGHT);
    title_is("SHORTCUTS > TRACK MANAGER");
    /* FUNC + RIGHT is the list's bigger step: it does not open */
    sample();
    func_tap(DK_KEY_RIGHT);
    assert(page.level == SHORTCUT_MODULES);
}

static void no_on_the_actions_goes_back_to_the_module_that_was_open(void)
{
    sample();
    open_module("LFO");
    press(DK_KEY_DOWN);
    assert(cursor() == 1);
    assert(tap(DK_KEY_NO) == SHORTCUT_TAKEN);
    assert(page.level == SHORTCUT_MODULES && cursor() == 2);
    title_is("SHORTCUTS");
    /* the module opens again on its first action */
    tap(DK_KEY_YES);
    assert(cursor() == 0);
}

static void the_actions_stop_at_the_ends(void)
{
    sample();
    open_module("TRACK MANAGER");
    for (int i = 0; i < 3; i++)
        press(DK_KEY_DOWN);
    assert(cursor() == 2);
}

static void rows_carry_keys_and_marks(void)
{
    sample();
    open_module("MANTRA");
    assert(row((uint32_t)row_named("PREVIOUS MANTRA")).mark == '!');
    assert(row((uint32_t)row_named("NEXT MANTRA")).mark == 'P');
    assert(row((uint32_t)row_named("RANDOM MANTRA")).mark == '*');
    sample();
    open_module("TRACK MANAGER");
    keys_are("SOLO TRACK", "TRK+TRIG1-16");
    assert(row((uint32_t)row_named("NEXT TRACK")).mark == 0);
}

static void yes_on_an_action_records(void)
{
    sample();
    on("NEXT TRACK");
    assert(tap(DK_KEY_YES) == SHORTCUT_TAKEN);
    assert(fake.armed);
    note_is("PRESS THE NEW KEYS  NO CANCELS");
    /* the page takes every key while the service records */
    assert(press(DK_KEY_DOWN) == SHORTCUT_TAKEN);
    assert(tap(DK_KEY_YES) == SHORTCUT_TAKEN);
    assert(fake.captures == 1 && fake.rebinds == 0 && cursor() == 0);
}

static void yes_changes_nothing_when_no_change_can_be_kept(void)
{
    fake_sample();
    fake.stores = 0;
    open_page();
    on("NEXT TRACK");
    assert(tap(DK_KEY_YES) == SHORTCUT_TAKEN);
    assert(!fake.armed && fake.captures == 0 && fake.rebinds == 0);
    note_is("");
    keys_are("NEXT TRACK", "FUNC+RIGHT");
}

static void no_cancels_the_recording_and_keeps_the_keys(void)
{
    sample();
    on("NEXT TRACK");
    tap(DK_KEY_YES);
    assert(tap(DK_KEY_NO) == SHORTCUT_TAKEN);
    assert(!fake.armed);
    note_is("");
    keys_are("NEXT TRACK", "FUNC+RIGHT");
    /* a chord completed after the cancel is nobody's */
    fake_chord(DK_KEY_FUNC, DK_KEY_UP);
    assert(!shortcut_page_poll(&page));
    tap(DK_KEY_NO);
    assert(tap(DK_KEY_NO) == SHORTCUT_CLOSE);
}

/* The page after FUNC + `press_key` was recorded on NEXT TRACK. */
static void captured(uint32_t press_key)
{
    on("NEXT TRACK");
    tap(DK_KEY_YES);
    fake_chord(DK_KEY_FUNC, press_key);
    tick();
}

static void the_recorded_keys_ask_where_to_save(void)
{
    sample();
    captured(DK_KEY_UP);
    assert(shortcut_page_view(&page) == SHORTCUT_SCOPES && count() == 2 && cursor() == 0);
    title_is("SAVE FUNC+UP FOR");
    assert(strcmp(row(0).name, "EVERY PROJECT") == 0);
    assert(strcmp(row(1).name, "THIS PROJECT") == 0);
    assert(fake.rebinds == 0);
    assert(!shortcut_page_poll(&page));
    assert(tap(DK_KEY_YES) == SHORTCUT_TAKEN);
    assert(fake.rebinds == 1 && fake.scope == DK_BINDINGS_DEVICE);
    assert(fake.source[1] == DK_KEY_FUNC && fake.source[3] == DK_KEY_UP);
    assert(shortcut_page_view(&page) == SHORTCUT_ACTIONS);
    keys_are("NEXT TRACK", "FUNC+UP");
    assert(cursor() == 0 && row(0).mark == '+');
}

static void the_second_row_saves_for_this_project_and_no_drops_the_keys(void)
{
    sample();
    captured(DK_KEY_UP);
    press(DK_KEY_DOWN);
    tap(DK_KEY_YES);
    assert(fake.rebinds == 1 && fake.scope == DK_BINDINGS_PROJECT);
    sample();
    captured(DK_KEY_UP);
    assert(tap(DK_KEY_NO) == SHORTCUT_TAKEN);
    assert(fake.rebinds == 0 && page.level == SHORTCUT_ACTIONS);
    keys_are("NEXT TRACK", "FUNC+RIGHT");
}

static void with_no_project_the_keys_are_saved_for_every_project_at_once(void)
{
    fake_sample();
    fake.stores = DK_BINDINGS_DEVICE;
    open_page();
    captured(DK_KEY_UP);
    assert(shortcut_page_view(&page) == SHORTCUT_ACTIONS);
    assert(fake.rebinds == 1 && fake.scope == DK_BINDINGS_DEVICE);
}

static void a_change_that_is_not_saved_says_why_until_the_next_key(void)
{
    static const struct {
        int32_t status;
        const char *text;
    } refusals[] = {
        {DK_E_SET_NO_PROJECT, "NOT SAVED: NO PROJECT"},
        {DK_E_SET_FULL, "NOT SAVED: NO ROOM"},
        {DK_E_NOT_FOUND, "NOT SAVED: MODULE GONE"},
        {DK_E_RUNTIME, "NOT SAVED: UPDATE DIGIKIT"},
        {DK_E_TABLE_FULL, "NOT SAVED: SHORTCUTS FULL"},
        {DK_E_SET_OFF, "NOT SAVED: CARD ERROR"},
        {DK_E_BUSY, "NOT SAVED: TRY AGAIN"},
        {DK_E_SET_PARTIAL, "SAVED, NOT IN THIS PROJECT"},
    };
    for (uint32_t i = 0; i < sizeof refusals / sizeof refusals[0]; i++) {
        fake_sample();
        fake.refuse_change = refusals[i].status;
        open_page();
        captured(DK_KEY_UP);
        tap(DK_KEY_YES);
        note_is(refusals[i].text);
        keys_are("NEXT TRACK", "FUNC+RIGHT");
        /* the release of a key still held does not clear it */
        release(DK_KEY_YES);
        note_is(refusals[i].text);
        press(DK_KEY_DOWN);
        note_is("");
    }
}

static void a_module_that_goes_while_the_page_asks_where_to_save_is_said(void)
{
    sample();
    captured(DK_KEY_UP);
    fake_remove("track manager");
    tick();
    note_is("NOT SAVED: MODULE GONE");
    assert(shortcut_page_view(&page) != SHORTCUT_SCOPES);
    assert(fake.rebinds == 0);
}

/* The page with a stock combination recorded on NEXT TRACK and the confirm pending. */
static void asked(void)
{
    sample();
    captured(DK_KEY_FLTR);
}

static void a_stock_combination_asks_once_through_the_confirm(void)
{
    asked();
    assert(fake.confirms == 1 && strcmp(fake.title, "USED BY FILTER MENU") == 0);
    /* the page shows the list as it was and takes the keys while the confirm is open */
    note_is("");
    keys_are("NEXT TRACK", "FUNC+RIGHT");
    assert(press(DK_KEY_UP) == SHORTCUT_TAKEN);
    assert(!shortcut_page_poll(&page));
    assert(fake.confirms == 1);
}

static void answer(int yes)
{
    if (shortcut_page_answer(&page, fake.opening, yes))
        page_lists_follow(&lists, &page);
}

static void yes_on_the_confirm_goes_on_to_the_question_where_to_save(void)
{
    asked();
    answer(1);
    assert(shortcut_page_view(&page) == SHORTCUT_SCOPES);
    /* a repeat of the answer changes nothing */
    assert(!shortcut_page_answer(&page, fake.opening, 1));
    tap(DK_KEY_YES);
    keys_are("NEXT TRACK", "FUNC+FLTR");
}

static void no_on_the_confirm_drops_the_keys(void)
{
    asked();
    answer(0);
    keys_are("NEXT TRACK", "FUNC+RIGHT");
    assert(fake.rebinds == 0);
    /* a late YES saves nothing */
    assert(!shortcut_page_answer(&page, fake.opening, 1));
    /* the page takes keys again */
    press(DK_KEY_DOWN);
    assert(cursor() == 1);
}

static void a_confirm_that_cannot_open_drops_the_keys_and_says_so(void)
{
    fake_sample();
    fake.refuse_confirm = 1;
    open_page();
    captured(DK_KEY_FLTR);
    assert(fake.confirms == 1);
    keys_are("NEXT TRACK", "FUNC+RIGHT");
    note_is("NOT SAVED: TRY AGAIN");
    assert(!shortcut_page_answer(&page, fake.opening, 1));
    press(DK_KEY_DOWN);
    assert(cursor() == 1);
}

static void keys_that_are_not_stock_ask_nothing(void)
{
    sample();
    captured(DK_KEY_UP);
    assert(fake.confirms == 0);
    assert(!shortcut_page_answer(&page, page.opening, 1));
}

static void a_late_answer_for_a_closed_page_does_nothing(void)
{
    asked();
    const uint32_t asked_in = fake.opening;
    shortcut_page_close(&page);
    assert(!shortcut_page_answer(&page, asked_in, 1));
    /* another opening, waiting for its own answer, is not the one that asked */
    open_page();
    captured(DK_KEY_FLTR);
    assert(!shortcut_page_answer(&page, asked_in, 1));
    assert(fake.rebinds == 0);
    assert(shortcut_page_answer(&page, fake.opening, 0));
}

static void func_no_resets_a_changed_action(void)
{
    sample();
    captured(DK_KEY_UP);
    tap(DK_KEY_YES);
    /* the press is taken, and does not close the list */
    assert(event(DK_INPUT_KEY, DK_KEY_NO, DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_FUNC) ==
           SHORTCUT_TAKEN);
    assert(page.level == SHORTCUT_ACTIONS);
    assert(event(DK_INPUT_KEY, DK_KEY_NO, DK_INPUT_FLAG_TAP | DK_INPUT_FLAG_FUNC) ==
           SHORTCUT_TAKEN);
    keys_are("NEXT TRACK", "FUNC+RIGHT");
    /* again: the keys are the default already, so nothing is asked */
    func_tap(DK_KEY_NO);
    assert(fake.resets == 1);
}

static void func_no_on_a_module_does_nothing(void)
{
    sample();
    assert(func_tap(DK_KEY_NO) == SHORTCUT_TAKEN);
    assert(page.level == SHORTCUT_MODULES && fake.resets == 0);
}

static void the_cursor_stays_on_its_action_when_a_module_goes(void)
{
    sample();
    on("RETRIGGER LFO");
    assert(cursor() == 0);
    press(DK_KEY_DOWN);
    fake_remove("mantra");
    tick();
    assert(page.level == SHORTCUT_ACTIONS && cursor() == 1);
    title_is("SHORTCUTS > LFO");
    assert(strcmp(row(cursor()).name, "FREEZE LFO") == 0);
    /* back on the list, LFO is the second of the two modules left */
    tap(DK_KEY_NO);
    assert(cursor() == 1 && count() == 2);
}

static void the_cursor_of_the_modules_keeps_its_module(void)
{
    sample();
    press(DK_KEY_DOWN);
    assert(strcmp(row(cursor()).name, "MANTRA") == 0);
    fake_remove("track manager");
    tick();
    assert(cursor() == 0 && strcmp(row(cursor()).name, "MANTRA") == 0);
}

static void the_cursor_of_the_modules_goes_to_the_nearest_row(void)
{
    sample();
    press(DK_KEY_DOWN);
    press(DK_KEY_DOWN);
    assert(strcmp(row(cursor()).name, "LFO") == 0);
    fake_remove("lfo");
    tick();
    assert(cursor() == 1 && strcmp(row(cursor()).name, "MANTRA") == 0);
}

static void the_page_goes_back_to_the_modules_when_the_open_action_is_gone(void)
{
    sample();
    on("NEXT MANTRA");
    fake_remove("mantra");
    tick();
    assert(page.level == SHORTCUT_MODULES && count() == 2 && cursor() < 2);
}

static void an_empty_list_has_no_rows_and_yes_does_nothing(void)
{
    fake_empty();
    open_page();
    assert(count() == 0);
    assert(tap(DK_KEY_YES) == SHORTCUT_PASS);
    assert(!fake.armed);
    assert(tap(DK_KEY_NO) == SHORTCUT_CLOSE);
}

static void a_refused_recording_says_so(void)
{
    fake_sample();
    fake.refuse_capture = 1;
    open_page();
    on("NEXT TRACK");
    assert(tap(DK_KEY_YES) == SHORTCUT_TAKEN);
    assert(!fake.armed);
    note_is("NOTHING CHANGED");
    keys_are("NEXT TRACK", "FUNC+RIGHT");
    /* the next key clears the line and acts as it always does */
    press(DK_KEY_DOWN);
    note_is("");
    assert(cursor() == 1);
}

/* The page after FUNC + UP was recorded on NEXT TRACK and saved on the row `down` rows under EVERY PROJECT. */
static void saved(uint32_t down)
{
    sample();
    captured(DK_KEY_UP);
    for (uint32_t i = 0; i < down; i++)
        press(DK_KEY_DOWN);
    tap(DK_KEY_YES);
}

static void a_change_of_the_project_asks_to_save_the_project(void)
{
    saved(1);
    note_is("SAVE THE PROJECT TO KEEP IT");
    release(DK_KEY_YES);
    note_is("SAVE THE PROJECT TO KEEP IT");
    press(DK_KEY_DOWN);
    note_is("");
    /* for every project drops the project's entry, which the project has to be saved for */
    saved(1);
    tap(DK_KEY_YES);
    fake_chord(DK_KEY_FUNC, DK_KEY_DOWN);
    tick();
    tap(DK_KEY_YES);
    note_is("SAVE THE PROJECT TO KEEP IT");
    saved(1);
    func_tap(DK_KEY_NO);
    note_is("SAVE THE PROJECT TO KEEP IT");
}

static void a_change_of_the_device_alone_shows_nothing(void)
{
    saved(0);
    note_is("");
}

static void a_list_that_cannot_be_read_stays_as_it_was(void)
{
    sample();
    fake.refuse_list = 1;
    fake_remove("mantra");
    tick();
    assert(count() == 3);
    fake.refuse_list = 0;
    tick();
    assert(count() == 2);
}

static void the_list_is_read_again_only_when_its_revision_moved(void)
{
    sample();
    const int lists_read = fake.lists;
    tick();
    tick();
    assert(fake.lists == lists_read);
    fake.revision++;
    tick();
    assert(fake.lists == lists_read + 1);
}

static void a_cancelled_or_lost_recording_ends_without_keys(void)
{
    sample();
    on("NEXT TRACK");
    tap(DK_KEY_YES);
    /* NO taken by the service */
    fake.cancel_key = 1;
    tick();
    note_is("");
    assert(!fake.armed && shortcut_page_view(&page) == SHORTCUT_ACTIONS);
    fake.cancel_key = 0;
    tap(DK_KEY_YES);
    /* the service has no recording any more */
    fake.armed = 0;
    tick();
    note_is("");
    assert(fake.rebinds == 0);
}

static void the_recording_names_the_action_and_closing_ends_it(void)
{
    sample();
    on("PREVIOUS TRACK");
    tap(DK_KEY_YES);
    assert(fake.saved_action == page.list.entry[1].action &&
           fake.saved_module == page.list.entry[1].module);
    assert(fake.armed);
    shortcut_page_close(&page);
    assert(!fake.armed);
}

int main(void)
{
    the_first_level_lists_the_modules();
    no_on_the_modules_closes_the_page();
    yes_or_right_opens_the_module_on_its_first_action();
    no_on_the_actions_goes_back_to_the_module_that_was_open();
    the_actions_stop_at_the_ends();
    rows_carry_keys_and_marks();
    yes_on_an_action_records();
    yes_changes_nothing_when_no_change_can_be_kept();
    no_cancels_the_recording_and_keeps_the_keys();
    the_recorded_keys_ask_where_to_save();
    the_second_row_saves_for_this_project_and_no_drops_the_keys();
    with_no_project_the_keys_are_saved_for_every_project_at_once();
    a_change_that_is_not_saved_says_why_until_the_next_key();
    a_module_that_goes_while_the_page_asks_where_to_save_is_said();
    a_stock_combination_asks_once_through_the_confirm();
    yes_on_the_confirm_goes_on_to_the_question_where_to_save();
    no_on_the_confirm_drops_the_keys();
    a_confirm_that_cannot_open_drops_the_keys_and_says_so();
    keys_that_are_not_stock_ask_nothing();
    a_late_answer_for_a_closed_page_does_nothing();
    func_no_resets_a_changed_action();
    func_no_on_a_module_does_nothing();
    the_cursor_stays_on_its_action_when_a_module_goes();
    the_cursor_of_the_modules_keeps_its_module();
    the_cursor_of_the_modules_goes_to_the_nearest_row();
    the_page_goes_back_to_the_modules_when_the_open_action_is_gone();
    an_empty_list_has_no_rows_and_yes_does_nothing();
    a_refused_recording_says_so();
    a_change_of_the_project_asks_to_save_the_project();
    a_change_of_the_device_alone_shows_nothing();
    a_list_that_cannot_be_read_stays_as_it_was();
    the_list_is_read_again_only_when_its_revision_moved();
    a_cancelled_or_lost_recording_ends_without_keys();
    the_recording_names_the_action_and_closing_ends_it();
    return 0;
}
