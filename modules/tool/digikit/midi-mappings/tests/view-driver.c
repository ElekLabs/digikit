/* Host driver for the page as a view (mappings_view.c), the overlay of LEARN (learn_view.c) and the way out of the menus (dk/platform/menu_exit.h), over the fake service and
 * fakes of the views and of the keys that are pressed. A failed check aborts. */
#undef NDEBUG
#include <assert.h>

#include <dk/core/status.h>
#include <dk/input/gen/imports.h>
#include <dk/shared/imports.h>
#include <dk/shared/keys.h>

#include "../src/c/learn_screen.h"
#include "../src/c/learn_view.h"
#include "../src/c/mapping_fill.h"
#include "../src/c/mappings_view.h"
#include "fake.h"

#define SETTINGS_CODE 8

static struct view {
    dk_ui_view_desc desc;
    int open;
} views[2]; /* 0: the page, 1: the overlay of LEARN */

static int settings_presses, other_keys, no_overlay;
static int32_t track;

static struct view *view_of(const dk_ui_view_desc *desc)
{
    return &views[(desc->flags & DK_UI_VIEW_OVERLAY) != 0];
}

dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *desc)
{
    (void)ui;
    if (no_overlay && (desc->flags & DK_UI_VIEW_OVERLAY))
        return 0;
    struct view *v = view_of(desc);
    v->desc = *desc;
    v->open = 1;
    return (dk_ui_view *)v;
}

/* the view leaves the screen at the next sweep */
void dk_ui_view_close(dk_ui_view *view)
{
    ((struct view *)view)->open = 0;
}

static void sweep(struct view *v)
{
    v->desc.closed(v->desc.arg);
}

int32_t dk_input_key(dk_input *input, uint32_t code, uint32_t down)
{
    (void)input;
    if (code == SETTINGS_CODE)
        settings_presses += (int)down;
    else
        other_keys++;
    return 0;
}

int32_t dk_selected_track(void)
{
    return track;
}

uint32_t dk_time_blocks(void)
{
    return midi_fake.blocks;
}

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

/* the draws are the stories' */
void mapping_fill_draw(const dk_canvas *c, mapping_page *page, dk_scroll_text *scroll)
{
    (void)c;
    (void)page;
    (void)scroll;
}

void learn_screen_draw(const dk_canvas *c, const learn_screen *screen)
{
    (void)c;
    (void)screen;
}

static int32_t event(uint32_t key, uint32_t flags)
{
    const dk_input_event e = {DK_INPUT_KEY, key, flags, 0, 0};
    return views[0].desc.input(views[0].desc.arg, &e);
}

static void open_page(void)
{
    static char ui, input;
    midi_fake_sample();
    mappings_view_init((dk_ui *)&ui, (dk_input *)&input, 2);
    learn_view_init((dk_ui *)&ui, 2);
    settings_presses = 0;
    mappings_view_open(0);
    assert(views[0].open);
}

/* LEARN from the menu of the page */
static void learn_from_the_menu(uint32_t flags)
{
    event(DK_KEY_RIGHT, DK_INPUT_FLAG_DOWN | flags);
    event(DK_KEY_RIGHT, DK_INPUT_FLAG_TAP | flags);
    event(DK_KEY_YES, DK_INPUT_FLAG_DOWN | flags);
    event(DK_KEY_YES, DK_INPUT_FLAG_TAP | flags);
}

static void learn_leaves_the_page_and_the_menus(void)
{
    open_page();
    learn_from_the_menu(0);
    assert(!views[0].open && views[1].open && settings_presses == 1 && !other_keys);
    /* again before the sweep, from the Workbench: one tap only */
    assert(mappings_view_learn() == 0 && settings_presses == 1);
    sweep(&views[0]);
    /* with no page there is no menu that is ours to close */
    assert(mappings_view_learn() == 0 && settings_presses == 1);
}

static void the_workbench_takes_the_same_path(void)
{
    open_page();
    assert(mappings_view_learn() == 0);
    assert(!views[0].open && views[1].open && settings_presses == 1);
    sweep(&views[0]);
    /* a start that is refused leaves the page */
    open_page();
    midi_fake.refuse = DK_E_BUSY;
    assert(mappings_view_learn() == DK_E_BUSY && views[0].open && !settings_presses);
}

static void a_header_that_cannot_open_ends_learn(void)
{
    open_page();
    no_overlay = 1;
    assert(mappings_view_learn() == DK_E_BUSY && views[0].open && !settings_presses);
    assert(midi_fake.stops == 1 && midi_fake.learn.stage == DK_MIDI_LEARN_OFF);
    no_overlay = 0;
}

static void learn_again_changes_nothing(void)
{
    open_page();
    assert(mappings_view_learn() == 0);
    sweep(&views[0]);
    /* the user opens the page again while LEARN is on */
    mappings_view_open(0);
    assert(mappings_view_learn() == 0 && views[0].open && settings_presses == 1);
    assert(midi_fake.starts == 1);
    midi_fake.learn.stage = DK_MIDI_LEARN_OFF;
    views[1].desc.tick(views[1].desc.arg);
    sweep(&views[1]);
    sweep(&views[0]);
}

static void a_start_while_the_header_closes_is_refused(void)
{
    open_page();
    assert(mappings_view_learn() == 0);
    sweep(&views[0]);
    midi_fake.learn.stage = DK_MIDI_LEARN_OFF;
    views[1].desc.tick(views[1].desc.arg);
    /* closing, and the firmware has not removed it: nothing is started that its going would leave unseen */
    assert(mappings_view_learn() == DK_E_BUSY && midi_fake.starts == 1);
    sweep(&views[1]);
    assert(mappings_view_learn() == 0 && midi_fake.starts == 2 && views[1].open);
    midi_fake.learn.stage = DK_MIDI_LEARN_OFF;
    views[1].desc.tick(views[1].desc.arg);
    sweep(&views[1]);
}

static void func_keeps_the_menus(void)
{
    /* FUNC + SETTINGS saves the project: nothing is tapped. The view takes the press of FUNC to learn of its release */
    open_page();
    assert(event(DK_KEY_FUNC, DK_INPUT_FLAG_DOWN) == 1);
    assert(mappings_view_learn() == 0 && !views[0].open && !settings_presses);
    sweep(&views[0]);
    open_page();
    event(DK_KEY_FUNC, DK_INPUT_FLAG_DOWN);
    event(DK_KEY_FUNC, DK_INPUT_FLAG_TAP);
    assert(mappings_view_learn() == 0 && settings_presses == 1);
    sweep(&views[0]);
    open_page();
    learn_from_the_menu(DK_INPUT_FLAG_FUNC);
    assert(!settings_presses);
}

static void the_header_goes_when_learn_ends(void)
{
    open_page();
    assert(mappings_view_learn() == 0 && views[1].open);
    sweep(&views[0]);
    views[1].desc.tick(views[1].desc.arg);
    assert(views[1].open);
    /* the service ends LEARN, for example when the project goes */
    midi_fake.learn.stage = DK_MIDI_LEARN_OFF;
    views[1].desc.tick(views[1].desc.arg);
    assert(!views[1].open);
    sweep(&views[1]);
}

int main(void)
{
    learn_leaves_the_page_and_the_menus();
    the_workbench_takes_the_same_path();
    a_header_that_cannot_open_ends_learn();
    learn_again_changes_nothing();
    a_start_while_the_header_closes_is_refused();
    func_keeps_the_menus();
    the_header_goes_when_learn_ends();
    return 0;
}
