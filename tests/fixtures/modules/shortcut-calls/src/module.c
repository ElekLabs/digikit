/* test/shortcut-calls: the user of the shortcut calls (<dk/platform/shortcuts.h>, <dk/platform/bindings.h>). One global action `open` ([TRK]+[DOWN]) opens a page: [YES] takes new
   keys for the first listed action and saves them for all projects, [NO] ends the capture and gives the action its module's keys again. It logs the result of a save. */
#include <dk/core/module.h>
#include <dk/core/log.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>
#include <dk/platform/shortcuts.h>
#include <dk/platform/ui.h>

static dk_ui *ui;
static dk_shortcut_entry first;
static uint32_t listed;

static void read_first(void)
{
    listed = dk_shortcuts_revision();
    first.size = sizeof first;
    if (dk_shortcuts_list(0, &first, 1) != 1)
        first.module = 0;
}

static void page_draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    if (dk_shortcuts_revision() != listed)
        read_first();
    canvas->text(canvas, 4, 4, first.module ? first.label : "NO ACTIONS");
}

static int32_t page_input(void *arg, const dk_input_event *event)
{
    (void)arg;
    if (event->kind != DK_INPUT_KEY || !(event->flags & DK_INPUT_FLAG_DOWN) || !first.module)
        return 0;
    if (event->control == DK_KEY_YES) {
        if (dk_bindings_stores() & DK_BINDINGS_DEVICE)
            dk_shortcuts_capture(first.module, first.action);
        return 1;
    }
    if (event->control == DK_KEY_NO) {
        dk_shortcuts_capture_cancel();
        dk_bindings_reset(first.module, first.action);
        return 1;
    }
    return 0;
}

static void page_tick(void *arg)
{
    (void)arg;
    dk_shortcut_capture capture = {.size = sizeof capture};
    if (dk_shortcuts_capture_result(&capture) != 0 || capture.phase != DK_SHORTCUT_CAPTURE_DONE)
        return;
    dk_shortcuts_capture_cancel();
    dk_shortcut_check check = {.size = sizeof check};
    if (dk_shortcuts_check(first.module, first.action, capture.hold, capture.press, &check) != 0)
        return;
    dk_log(
        0, "saved",
        (uint32_t)dk_bindings_rebind(first.module, first.action, DK_BINDINGS_DEVICE, check.source));
}

static void open_page(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    const dk_ui_view_desc desc = {.size = sizeof desc,
                                  .id = "shortcut-calls",
                                  .draw = page_draw,
                                  .input = page_input,
                                  .tick = page_tick,
                                  .tick_ms = 50};
    if (ui)
        dk_ui_view_toggle(ui, &desc);
}

static int32_t init(dk_module_ctx *ctx)
{
    if (dk_ui_open(ctx, &ui) != DK_OK)
        ui = 0;
    return DK_OK;
}

const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def),
     .id = "open",
     .label = "Change shortcuts",
     .kind = DK_ACTION_TRIGGER,
     .on = open_page},
};
const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];

const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def),
     .target = "open",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_TRK, .press = DK_KEY_DOWN}},
};
const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];

const dk_module_def dk_module = {.init = init};
