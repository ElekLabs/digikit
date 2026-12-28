/* Host driver for the page: recording new keys, the stock confirm, where to save, the refusals and the reset. */
#include "page-harness.h"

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

/* The action takes a key group that the device does not have: no keys would fit it. */
static void yes_records_nothing_for_an_action_whose_key_group_is_missing(void)
{
    fake_sample();
    fake.action[2].press_count = 1; /* "Solo track" */
    open_page();
    on("SOLO TRACK");
    assert(tap(DK_KEY_YES) == SHORTCUT_TAKEN);
    assert(!fake.armed && fake.captures == 0);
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
    yes_on_an_action_records();
    yes_changes_nothing_when_no_change_can_be_kept();
    yes_records_nothing_for_an_action_whose_key_group_is_missing();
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
    a_refused_recording_says_so();
    a_change_of_the_project_asks_to_save_the_project();
    a_change_of_the_device_alone_shows_nothing();
    a_cancelled_or_lost_recording_ends_without_keys();
    the_recording_names_the_action_and_closing_ends_it();
    return 0;
}
