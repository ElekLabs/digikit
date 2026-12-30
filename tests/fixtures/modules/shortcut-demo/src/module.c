/* test/shortcut-demo: one action `hint`, hold [TRK] and press [YES] (const tables below; the `shortcuts` service binds them when the module loads). `on` and `off` log one error-level event each
   (an error is kept even when debug is off): "on" with the selected track (dk_selected_track, 0 to 15) as the value, "off" with 0, so a device test observes the calls and
   the track that was selected when the combination completed.

   A page: the global action `show` ([TRK]+[UP]) opens and closes a page (a full-screen view with the id `page_id`), and the action `page-hint` ([FUNC]+[DOWN]) is for that page alone (`.scope`): its `on` logs "pg"
   while the page is on top and never otherwise. [YES] on the page opens a stock message window over it, which covers the page until NO dismisses it (the page is not on top then). */
#include <dk/core/module.h>
#include <dk/core/log.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>
#include <dk/platform/ui.h>

/* the id of the page, declared once: the view desc and the scope of the action use this constant, so they cannot differ */
static const char page_id[] = "shortcut-page";

static dk_ui *ui;

static void on(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    dk_log(0, "on", (uint32_t)dk_selected_track());
}

static void off(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    dk_log(0, "off", 0);
}

static void page_hint(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    dk_log(0, "pg", 0);
}

static void page_draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    canvas->text(canvas, 4, 4, "SHORTCUT PAGE");
}

static int32_t page_input(void *arg, const dk_input_event *event)
{
    (void)arg;
    if (event->kind != DK_INPUT_KEY || !(event->flags & DK_INPUT_FLAG_DOWN) ||
        event->control != DK_KEY_YES)
        return 0;
    dk_ui_message(ui, "SHORTCUT", "COVERS THE PAGE");
    return 1;
}

/* [TRK]+[UP]: the page opens, or closes when it is open. */
static void show(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    const dk_ui_view_desc desc = {
        .size = sizeof desc, .id = page_id, .draw = page_draw, .input = page_input};
    if (ui)
        dk_ui_view_toggle(ui, &desc);
}

static int32_t init(dk_module_ctx *ctx)
{
    /* without core/ui there is no page: the module loads all the same */
    if (dk_ui_open(ctx, &ui) != DK_OK)
        ui = 0;
    return DK_OK;
}

const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def),
     .id = "hint",
     .label = "TRACK NAME HINT",
     .kind = DK_ACTION_TRIGGER,
     .on = on,
     .off = off},
    {.size = sizeof(dk_action_def),
     .id = "show",
     .label = "Show the page",
     .kind = DK_ACTION_TRIGGER,
     .on = show},
    {.size = sizeof(dk_action_def),
     .id = "page-hint",
     .label = "Page hint",
     .kind = DK_ACTION_TRIGGER,
     .on = page_hint,
     .scope = page_id},
};
const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];

const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def),
     .target = "hint",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_TRK, .press = DK_KEY_YES}},
    {.size = sizeof(dk_binding_def),
     .target = "show",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_TRK, .press = DK_KEY_UP}},
    {.size = sizeof(dk_binding_def),
     .target = "page-hint",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_FUNC, .press = DK_KEY_DOWN}},
};
const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];

const dk_module_def dk_module = {.init = init};
