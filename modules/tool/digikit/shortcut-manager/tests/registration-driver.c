/* Host driver for the module's init (shortcut_manager.c): the Workbench registration comes first, then the queries, all of them; a refusal of either is the init's and the page on the
 * device is not set up. Then the page as the init set it up, through the real view (shortcuts_view.c) over the fake service: its keys read as the panel of the device that the module
 * context names prints them. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/platform/shortcuts.h>
#include <dk/shared/keys.h>
#include <dk/ui/controls/focus.h>

#include "../src/c/shortcuts_screen.h"
#include "fake.h"

#include "../src/c/shortcut_manager.c"

const dk_workbench_query dk_workbench_queries[DK_WORKBENCH_QUERY_COUNT];

static int32_t registered, queries, refuse_descriptor, refuse_queries;
static dk_ui_view_desc view;
static uint32_t views;
/* what the draw of the view showed last */
static char shown[64];

int32_t dk_ui_open(dk_module_ctx *ctx, dk_ui **ui)
{
    (void)ctx;
    static char handle;
    *ui = (dk_ui *)&handle;
    return DK_OK;
}

int32_t dk_workbench_register(dk_module_ctx *ctx, const uint8_t *descriptor, uint32_t size)
{
    (void)ctx;
    (void)descriptor;
    (void)size;
    registered++;
    return refuse_descriptor;
}

int32_t dk_workbench_register_queries(dk_module_ctx *ctx, const dk_workbench_query *table,
                                      uint32_t count)
{
    (void)ctx;
    assert(registered == 1 && table == dk_workbench_queries && count == 5);
    queries++;
    return refuse_queries;
}

uint32_t dk_module_ctx_device(dk_module_ctx *ctx)
{
    (void)ctx;
    return 2; /* the Digitone II, whose panel prints SYN on SRC */
}

dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *desc)
{
    static char handle;
    (void)ui;
    view = *desc;
    views++;
    return (dk_ui_view *)&handle;
}

void dk_ui_view_close(dk_ui_view *open)
{
    (void)open;
}

int32_t dk_ui_confirm(dk_ui *ui, const char *title, const char *text, dk_ui_confirm_fn *answered,
                      void *arg)
{
    (void)ui, (void)title, (void)text, (void)answered, (void)arg;
    return DK_OK;
}

int32_t dk_shortcuts_list(uint32_t first, void *out, uint32_t max)
{
    (void)first;
    return fake_effects.list(out, max);
}

uint32_t dk_shortcuts_revision(void)
{
    return fake.revision;
}

int32_t dk_shortcuts_capture(uint32_t module, uint32_t action)
{
    return fake_effects.capture(module, action);
}

int32_t dk_shortcuts_capture_result(void *out)
{
    return fake_effects.capture_result(out);
}

void dk_shortcuts_capture_cancel(void)
{
    fake_effects.capture_cancel();
}

uint32_t dk_bindings_stores(void)
{
    return fake.stores;
}

int32_t dk_bindings_rebind(uint32_t module, uint32_t action, uint32_t scope, const uint8_t *source)
{
    return fake_effects.rebind(module, action, scope, source);
}

int32_t dk_bindings_reset(uint32_t module, uint32_t action)
{
    return fake_effects.reset(module, action);
}

void dk_focus_list_shown(dk_focus *focus, dk_component list, uint32_t rows)
{
    (void)focus, (void)list, (void)rows;
}

uint32_t dk_focus_list_top(dk_focus *focus, dk_component list)
{
    (void)focus, (void)list;
    return 0;
}

/* In the place of the draw: the keys of the row named "RANDOM MANTRA", which are FUNC and SRC. */
void shortcuts_screen_draw(const dk_canvas *canvas, const shortcuts_screen *s)
{
    (void)canvas;
    shown[0] = 0;
    for (uint32_t i = 0; i < s->count; i++) {
        shortcuts_screen_row row;
        s->row(s->arg, i, &row);
        if (!strcmp(row.name, "RANDOM MANTRA"))
            strcpy(shown, row.keys);
    }
}

static void tap(uint32_t key)
{
    const dk_input_event down = {DK_INPUT_KEY, key, DK_INPUT_FLAG_DOWN, 0, 0};
    const dk_input_event up = {DK_INPUT_KEY, key, DK_INPUT_FLAG_TAP, 0, 0};
    view.input(view.arg, &down);
    view.input(view.arg, &up);
}

static void the_page_names_the_keys_of_its_device(void)
{
    fake_sample();
    shortcuts_view_open(0);
    assert(views == 1);
    tap(DK_KEY_DOWN); /* MANTRA, the second module */
    tap(DK_KEY_YES);
    view.draw(view.arg, 0);
    assert(!strcmp(shown, "FUNC+SYN"));
}

static int32_t start(int32_t descriptor, int32_t table)
{
    registered = queries = 0;
    views = 0;
    refuse_descriptor = descriptor;
    refuse_queries = table;
    const int32_t result = dk_module.init(0);
    /* a page that the init did not set up does not open */
    if (result != DK_OK) {
        shortcuts_view_open(0);
        assert(!views);
    }
    return result;
}

int main(void)
{
    assert(start(DK_E_CONTRACT, 0) == DK_E_CONTRACT && !queries);
    assert(start(0, DK_E_TABLE_FULL) == DK_E_TABLE_FULL);
    assert(start(0, 0) == DK_OK && queries == 1);
    the_page_names_the_keys_of_its_device();
    return 0;
}
