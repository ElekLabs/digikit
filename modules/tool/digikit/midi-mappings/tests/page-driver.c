/* Host driver for the page (mapping_page.c, its menu and filter) over the fake service and the fake list of a focus, fed the events a view gets. A failed check
 * aborts. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/core/status.h>
#include <dk/shared/keys.h>

#include "fake.h"

static mapping_page page;

/* the window of a list is the device's: the page's draw alone reads it */
void dk_focus_list_shown(dk_focus *focus, dk_component list, uint32_t rows)
{
    (void)focus;
    (void)list;
    (void)rows;
}

uint32_t dk_focus_list_top(dk_focus *focus, dk_component list)
{
    (void)focus;
    (void)list;
    return 0;
}

static mapping_page_answer event(uint32_t key, uint32_t flags)
{
    const dk_input_event e = {DK_INPUT_KEY, key, flags, 0, 0};
    const mapping_page_answer answer = mapping_page_key(&page, &e);
    mapping_page_poll(&page);
    return answer;
}

/* A key pressed and released; the answer to the press, or to the release when the press gave only TAKEN. */
static mapping_page_answer tap_with(uint32_t key, uint32_t more)
{
    const mapping_page_answer down = event(key, DK_INPUT_FLAG_DOWN | more);
    const mapping_page_answer up = event(key, DK_INPUT_FLAG_TAP | more);
    return down == MAPPING_PAGE_TAKEN || down == MAPPING_PAGE_PASS ? up : down;
}

static mapping_page_answer tap(uint32_t key)
{
    return tap_with(key, 0);
}

static void open_page(void)
{
    mapping_page_open(&page, &midi_fake_effects, 0);
}

static void sample(void)
{
    midi_fake_sample();
    open_page();
}

static void menu_is(uint32_t count, const char *first)
{
    assert(page.menu.open && page.menu.count == count && !strcmp(page.menu.item[0], first));
}

static void the_cursor_stays_on_its_mapping(void)
{
    sample();
    assert(page.slot == 0);
    tap(DK_KEY_DOWN);
    tap(DK_KEY_DOWN);
    assert(page.slot == 2);
    /* a mapping before it goes: the cursor stays on its own */
    midi_fake_remove(0);
    mapping_page_poll(&page);
    assert(page.slot == 2 && mapping_page_cursor(&page) == 1);
    /* its own goes: the row takes the next */
    midi_fake_remove(2);
    mapping_page_poll(&page);
    assert(page.slot == 3);
    /* over a heading */
    tap(DK_KEY_DOWN);
    assert(page.slot == 4);
    tap(DK_KEY_UP);
    assert(page.slot == 3);
    /* YES does nothing yet, NO closes the page */
    assert(tap(DK_KEY_YES) == MAPPING_PAGE_TAKEN && !page.menu.open);
    assert(tap(DK_KEY_NO) == MAPPING_PAGE_CLOSE);
}

static void the_menu_and_delete(void)
{
    sample();
    tap(DK_KEY_RIGHT);
    menu_is(3, "LEARN KNOB");
    assert(tap(DK_KEY_NO) == MAPPING_PAGE_TAKEN && !page.menu.open);
    tap(DK_KEY_RIGHT);
    tap(DK_KEY_LEFT);
    assert(!page.menu.open && !page.filter.open);
    /* DELETE deletes the mapping under the cursor */
    tap(DK_KEY_RIGHT);
    tap(DK_KEY_DOWN);
    tap(DK_KEY_DOWN);
    tap(DK_KEY_YES);
    assert(!page.menu.open && midi_fake.deletes == 1 && !midi_fake.used[0] && page.slot == 1);
    /* FUNC + NO does too, on the release */
    event(DK_KEY_NO, DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_FUNC);
    assert(midi_fake.deletes == 1);
    assert(event(DK_KEY_NO, DK_INPUT_FLAG_TAP | DK_INPUT_FLAG_FUNC) == MAPPING_PAGE_TAKEN);
    assert(midi_fake.deletes == 2 && !midi_fake.used[1] && page.slot == 2);
    /* a refusal is said until the next key */
    midi_fake.refuse = DK_E_BUSY;
    tap_with(DK_KEY_NO, DK_INPUT_FLAG_FUNC);
    assert(page.note == MAPPING_REFUSAL_BUSY);
    midi_fake.refuse = 0;
    event(DK_KEY_DOWN, DK_INPUT_FLAG_DOWN);
    assert(page.note == MAPPING_REFUSAL_NONE);
}

static void learn_leaves_the_page(void)
{
    sample();
    tap(DK_KEY_RIGHT);
    assert(tap(DK_KEY_YES) == MAPPING_PAGE_LEARN && midi_fake.starts == 1);
    /* a start that the service refuses keeps the page and says why */
    sample();
    midi_fake.refuse = DK_E_RUNTIME;
    tap(DK_KEY_RIGHT);
    assert(tap(DK_KEY_YES) == MAPPING_PAGE_TAKEN && page.note == MAPPING_REFUSAL_UPDATE_DIGIKIT);
}

static void an_empty_list(void)
{
    midi_fake_empty();
    open_page();
    assert(mapping_page_is_empty(&page) && page.slot == MAPPING_SLOTS);
    tap(DK_KEY_LEFT);
    assert(!page.filter.open);
    tap(DK_KEY_DOWN);
    tap_with(DK_KEY_NO, DK_INPUT_FLAG_FUNC);
    assert(!midi_fake.deletes);
    tap(DK_KEY_RIGHT);
    menu_is(2, "LEARN KNOB");
    tap(DK_KEY_NO);
    assert(tap(DK_KEY_NO) == MAPPING_PAGE_CLOSE);
}

static void the_filter(void)
{
    sample();
    tap(DK_KEY_DOWN);
    tap(DK_KEY_LEFT);
    /* ALL, TRACK 1, TRACK 2, FX; the cursor on ALL, the group that shows */
    assert(page.filter.open && page.filter.count == 4);
    char first[MAPPING_TEXT_BYTES], last[MAPPING_TEXT_BYTES];
    group_filter_text(&page.filter, 0, &page.actions, first);
    group_filter_text(&page.filter, 3, &page.actions, last);
    assert(!strcmp(first, "ALL") && !strcmp(last, "FX"));
    tap(DK_KEY_DOWN);
    tap(DK_KEY_DOWN);
    assert(group_filter_group(&page.filter) == 1);
    /* NO keeps the choice from before */
    tap(DK_KEY_NO);
    assert(!page.filter.open && page.rows.only == MAPPING_ALL_GROUPS && page.slot == 1);
    tap(DK_KEY_LEFT);
    tap(DK_KEY_DOWN);
    tap(DK_KEY_DOWN);
    tap(DK_KEY_YES);
    assert(page.rows.only == 1 && page.slot == 4);
    /* the panel opens on the kept group, RIGHT goes to the list */
    tap(DK_KEY_LEFT);
    assert(group_filter_group(&page.filter) == 1);
    tap(DK_KEY_RIGHT);
    assert(!page.filter.open && !page.menu.open && page.rows.only == 1);
    /* the kept group goes: all again */
    midi_fake_remove(4);
    midi_fake_remove(5);
    midi_fake_remove(6);
    mapping_page_poll(&page);
    assert(page.rows.only == MAPPING_ALL_GROUPS);
    /* one group has nothing to narrow */
    midi_fake_empty();
    midi_fake_stock(0, FAKE_CUTOFF, 74, 0, 0);
    open_page();
    tap(DK_KEY_LEFT);
    assert(!page.filter.open);
}

static void delete_names_the_row_that_the_user_chose(void)
{
    /* the menu is open on a mapping that goes: it closes at once */
    sample();
    tap(DK_KEY_RIGHT);
    tap(DK_KEY_DOWN);
    tap(DK_KEY_DOWN);
    midi_fake_remove(0);
    mapping_page_poll(&page);
    assert(!page.menu.open);
    tap(DK_KEY_YES);
    assert(!midi_fake.deletes);
    /* a change that no tick saw closes it before the key reaches it */
    sample();
    tap(DK_KEY_RIGHT);
    tap(DK_KEY_DOWN);
    tap(DK_KEY_DOWN);
    midi_fake_stock(0, FAKE_PAN, 74, 0, 0);
    tap(DK_KEY_YES);
    assert(!page.menu.open && !midi_fake.deletes);
    /* FUNC + NO: the row of the press, not of the release or of a repeat; the service's refusal is shown */
    sample();
    event(DK_KEY_NO, DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_FUNC);
    midi_fake_stock(0, FAKE_PAN, 74, 0, 0);
    mapping_page_poll(&page);
    event(DK_KEY_NO, DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_REPEAT | DK_INPUT_FLAG_FUNC);
    midi_fake.refuse = DK_E_CHANGED;
    event(DK_KEY_NO, DK_INPUT_FLAG_TAP | DK_INPUT_FLAG_FUNC);
    assert(midi_fake.deletes == 1 && midi_fake.seen.slot == 0 &&
           midi_fake.seen.mapping.code == FAKE_CUTOFF && page.note == MAPPING_REFUSAL_CHANGED);
}

static void the_filter_follows_the_list(void)
{
    char text[MAPPING_TEXT_BYTES];
    sample();
    tap(DK_KEY_LEFT);
    tap(DK_KEY_DOWN);
    tap(DK_KEY_DOWN);
    assert(group_filter_group(&page.filter) == 1);
    /* track 1 goes: the cursor stays on track 2 */
    for (uint32_t slot = 0; slot < 4; slot++)
        midi_fake_remove(slot);
    mapping_page_poll(&page);
    assert(page.filter.open && page.filter.count == 3 && group_filter_group(&page.filter) == 1);
    /* a new track comes, then the one under the cursor goes: ALL */
    midi_fake_stock(20, FAKE_CUTOFF, 74, 0, 5);
    mapping_page_poll(&page);
    assert(page.filter.count == 4);
    for (uint32_t slot = 4; slot < 7; slot++)
        midi_fake_remove(slot);
    mapping_page_poll(&page);
    assert(page.filter.open && group_filter_group(&page.filter) == MAPPING_ALL_GROUPS);
    group_filter_text(&page.filter, 1, &page.actions, text);
    assert(!strcmp(text, "TRACK 6"));
    /* one group left: nothing to narrow */
    midi_fake_remove(7);
    mapping_page_poll(&page);
    assert(!page.filter.open && page.rows.only == MAPPING_ALL_GROUPS);
}

static void a_list_that_cannot_be_read_says_why(void)
{
    midi_fake_sample();
    midi_fake.refuse = DK_E_SET_NO_PROJECT;
    open_page();
    assert(mapping_page_is_empty(&page) &&
           mapping_page_refusal(&page) == MAPPING_REFUSAL_NO_PROJECT);
    /* a key does not clear it */
    tap(DK_KEY_DOWN);
    assert(mapping_page_refusal(&page) == MAPPING_REFUSAL_NO_PROJECT);
    midi_fake.refuse = 0;
    midi_fake.revision++;
    assert(mapping_page_poll(&page) && !mapping_page_refusal(&page) &&
           !mapping_page_is_empty(&page));
}

static void the_hint_shows_after_a_moment(void)
{
    sample();
    midi_fake.blocks = 3 * 1500;
    assert(mapping_page_poll(&page) && mapping_page_hints(&page));
    assert(!mapping_page_poll(&page));
    event(DK_KEY_DOWN, DK_INPUT_FLAG_DOWN);
    assert(!mapping_page_hints(&page));
}

/* LEARN ACTION: the list of actions; YES starts LEARN for the action under the cursor, NO leaves it */
static void learn_of_an_action(void)
{
    midi_fake_empty();
    midi_fake_sample_actions();
    open_page();
    tap(DK_KEY_RIGHT);
    tap(DK_KEY_DOWN);
    assert(tap(DK_KEY_YES) == MAPPING_PAGE_TAKEN && page.picker.open && !midi_fake.starts);
    assert(tap(DK_KEY_NO) == MAPPING_PAGE_TAKEN && !page.picker.open);
    tap(DK_KEY_RIGHT);
    tap(DK_KEY_DOWN);
    tap(DK_KEY_YES);
    /* past the heading of the next module */
    tap(DK_KEY_DOWN);
    tap(DK_KEY_DOWN);
    dk_detail_list_view view = action_picker_view(&page.picker);
    assert(!strcmp(view.group, "TRACK MANAGER") && view.item_count == 3 && view.item_position == 2);
    midi_fake.refuse = DK_E_BUSY;
    assert(tap(DK_KEY_YES) == MAPPING_PAGE_TAKEN && page.picker.open &&
           page.note == MAPPING_REFUSAL_BUSY);
    midi_fake.refuse = 0;
    assert(tap(DK_KEY_YES) == MAPPING_PAGE_LEARN && !page.picker.open);
    assert(midi_fake.learned.module == 200 && midi_fake.learned.item == 1);
}

int main(void)
{
    learn_of_an_action();
    the_cursor_stays_on_its_mapping();
    the_menu_and_delete();
    learn_leaves_the_page();
    an_empty_list();
    the_filter();
    delete_names_the_row_that_the_user_chose();
    the_filter_follows_the_list();
    a_list_that_cannot_be_read_says_why();
    the_hint_shows_after_a_moment();
    return 0;
}
