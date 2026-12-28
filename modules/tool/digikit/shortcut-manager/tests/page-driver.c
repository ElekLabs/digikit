/* Host driver for the page: browsing the modules and their actions, the rows, and the cursor when the list changes. */
#include "page-harness.h"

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
    keys_are("SOLO TRACK", "TRK+TRIG 1-16");
    assert(row((uint32_t)row_named("NEXT TRACK")).mark == 0);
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

int main(void)
{
    the_first_level_lists_the_modules();
    no_on_the_modules_closes_the_page();
    yes_or_right_opens_the_module_on_its_first_action();
    no_on_the_actions_goes_back_to_the_module_that_was_open();
    the_actions_stop_at_the_ends();
    rows_carry_keys_and_marks();
    the_cursor_stays_on_its_action_when_a_module_goes();
    the_cursor_of_the_modules_keeps_its_module();
    the_cursor_of_the_modules_goes_to_the_nearest_row();
    the_page_goes_back_to_the_modules_when_the_open_action_is_gone();
    an_empty_list_has_no_rows_and_yes_does_nothing();
    a_list_that_cannot_be_read_stays_as_it_was();
    the_list_is_read_again_only_when_its_revision_moved();
    return 0;
}
