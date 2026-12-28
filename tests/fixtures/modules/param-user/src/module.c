/* test/param-user: sets the knobs of other modules by name (<dk/platform/parameters.h>). One global action `open` ([TRK]+[DOWN]) opens a page. Each key of the page writes
   one value on track 1, closes the page and logs the result: [YES] sets the machine knob of test/sine, [UP] turns it, [DOWN] sets the effect knob of test/dyn-fx-gain,
   [LEFT] turns it. The page closes, so that the page below shows the value. */
#include <dk/core/module.h>
#include <dk/core/log.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>
#include <dk/platform/parameters.h>
#include <dk/platform/ui.h>

#define SET_VALUE (0x20 << 8)
#define TURN_VALUE (0x30 << 8)

static dk_ui *ui;

static void page_draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    canvas->text(canvas, 4, 4, "PARAM USER");
}

static void write(const char *module, const char *id, int32_t turn)
{
    dk_param_id p;
    int32_t rc = dk_param_find(module, id, &p);
    if (rc == DK_OK)
        rc = turn ? dk_param_turn(p, 0, TURN_VALUE) : dk_param_set(p, 0, SET_VALUE);
    dk_log(0, "param", (uint32_t)rc);
}

static void open_page(void *arg, uint32_t index);

static int32_t page_input(void *arg, const dk_input_event *event)
{
    if (event->kind != DK_INPUT_KEY || !(event->flags & DK_INPUT_FLAG_DOWN))
        return 0;
    switch (event->control) {
    case DK_KEY_YES:
        write("test/sine", "level", 0);
        break;
    case DK_KEY_UP:
        write("test/sine", "level", 1);
        break;
    case DK_KEY_DOWN:
        write("test/dyn-fx-gain", "gain", 0);
        break;
    case DK_KEY_LEFT:
        write("test/dyn-fx-gain", "gain", 1);
        break;
    default:
        return 0;
    }
    open_page(arg, 0);
    return 1;
}

static void open_page(void *arg, uint32_t index)
{
    (void)arg;
    (void)index;
    const dk_ui_view_desc desc = {
        .size = sizeof desc, .id = "param-user", .draw = page_draw, .input = page_input};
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
     .label = "Set parameters",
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
