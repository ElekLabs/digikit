/* The fake service (fake.h): the facts the real one gives for a list, a recording and a change. */
#include <string.h>

#include <dk/core/status.h>
#include <dk/shared/keys.h>

#include "fake.h"

fake_service fake;

static uint32_t id_of(const char *text)
{
    uint32_t h = 2166136261u;
    for (; *text; text++)
        h = (h ^ (uint8_t)*text) * 16777619u;
    return h;
}

/* What the device does with keys, or NULL: `fake.stock`'s answer, or the made-up device's. */
static const char *stock_of(uint32_t hold, uint32_t press, uint32_t count)
{
    if (fake.stock)
        return fake.stock(hold, press, count, fake.stock_name, sizeof fake.stock_name)
                   ? fake.stock_name
                   : 0;
    if (hold == DK_KEY_FUNC && press == DK_KEY_SRC)
        return "SOURCE MENU";
    if (hold == DK_KEY_FUNC && press == DK_KEY_FLTR)
        return "FILTER MENU";
    return 0;
}

static int clashes(const fake_action *a, const fake_action *b)
{
    return a->hold == b->hold && a->press < b->press + b->press_count &&
           b->press < a->press + a->press_count;
}

static uint32_t marks_of(uint32_t index)
{
    const fake_action *a = &fake.action[index];
    uint32_t marks = 0;
    for (uint32_t i = 0; i < index; i++)
        if (!fake.action[i].gone && clashes(&fake.action[i], a))
            marks |= DK_SHORTCUT_CLASH;
    if (a->dropped)
        marks |= DK_SHORTCUT_NO_ROOM;
    if (a->page_only)
        marks |= DK_SHORTCUT_PAGE_ONLY;
    if (a->default_count > 1)
        marks |= a->press_count > 1 ? DK_SHORTCUT_GROUP : DK_SHORTCUT_GROUP | DK_SHORTCUT_NO_GROUP;
    if (a->hold != a->default_hold || a->press != a->default_press)
        marks |= DK_SHORTCUT_CHANGED;
    if (stock_of(a->hold, a->press, a->press_count))
        marks |= DK_SHORTCUT_STOCK;
    return marks;
}

static uint32_t revision(void)
{
    return fake.revision;
}

static int32_t list(dk_shortcut_entry *out, uint32_t max)
{
    if (fake.refuse_list)
        return DK_E_BUSY;
    fake.lists++;
    uint32_t n = 0;
    for (uint32_t i = 0; i < fake.count && n < max; i++) {
        const fake_action *a = &fake.action[i];
        if (a->gone)
            continue;
        dk_shortcut_entry *e = &out[n++];
        memset(e, 0, sizeof *e);
        e->size = sizeof *e;
        e->module = id_of(a->module);
        e->action = id_of(a->label);
        e->hold = a->hold;
        e->press = a->press;
        e->press_count = a->press_count;
        e->marks = (uint8_t)marks_of(i);
        strncpy(e->label, a->label, sizeof e->label - 1);
        strncpy(e->module_name, a->module, sizeof e->module_name - 1);
    }
    return (int32_t)n;
}

static uint32_t stores(void)
{
    return fake.stores;
}

static int32_t capture(uint32_t module, uint32_t action)
{
    fake.captures++;
    fake.saved_module = module;
    fake.saved_action = action;
    if (fake.refuse_capture)
        return DK_E_NOT_FOUND;
    fake.armed = 1;
    fake.captured = 0;
    return 0;
}

static int32_t capture_result(dk_shortcut_capture *out)
{
    memset(out, 0, sizeof *out);
    out->size = sizeof *out;
    if (fake.cancel_key) {
        out->phase = DK_SHORTCUT_CAPTURE_CANCELLED;
        return 0;
    }
    if (!fake.captured) {
        out->phase = fake.armed ? DK_SHORTCUT_CAPTURE_WAITING : DK_SHORTCUT_CAPTURE_IDLE;
        return 0;
    }
    out->phase = DK_SHORTCUT_CAPTURE_DONE;
    out->hold = fake.captured_hold;
    out->press = fake.captured_press;
    out->press_count = 1;
    out->source[1] = (uint8_t)fake.captured_hold;
    out->source[3] = (uint8_t)fake.captured_press;
    const char *stock = stock_of(out->hold, out->press, out->press_count);
    if (stock) {
        out->flags |= DK_SHORTCUT_CAPTURE_STOCK;
        strncpy(out->stock_name, stock, sizeof out->stock_name - 1);
    }
    return 0;
}

static void capture_cancel(void)
{
    fake.cancels++;
    fake.armed = 0;
    fake.captured = 0;
}

static fake_action *find(uint32_t module, uint32_t action)
{
    for (uint32_t i = 0; i < fake.count; i++)
        if (!fake.action[i].gone && id_of(fake.action[i].module) == module &&
            id_of(fake.action[i].label) == action)
            return &fake.action[i];
    return 0;
}

static int32_t rebind(uint32_t module, uint32_t action, uint32_t scope, const uint8_t *source)
{
    fake.rebinds++;
    fake.scope = scope;
    memcpy(fake.source, source, 4);
    if (fake.refuse_change)
        return fake.refuse_change;
    fake_action *a = find(module, action);
    if (!a)
        return DK_E_NOT_FOUND;
    a->hold = source[1];
    a->press = source[3];
    a->press_count = 1;
    uint32_t written = scope;
    /* for every project, the project's own entry goes */
    if (a->in_project && scope == DK_BINDINGS_DEVICE)
        written |= DK_BINDINGS_PROJECT;
    a->in_project = scope == DK_BINDINGS_PROJECT;
    fake.revision++;
    return (int32_t)written;
}

static int32_t reset(uint32_t module, uint32_t action)
{
    fake.resets++;
    if (fake.refuse_change)
        return fake.refuse_change;
    fake_action *a = find(module, action);
    if (!a)
        return DK_E_NOT_FOUND;
    a->hold = a->default_hold;
    a->press = a->default_press;
    a->press_count = a->default_count;
    const uint32_t written = a->in_project ? DK_BINDINGS_PROJECT : DK_BINDINGS_DEVICE;
    a->in_project = 0;
    fake.revision++;
    return (int32_t)written;
}

static int32_t confirm(const char *title, const char *text, uint32_t opening)
{
    fake.confirms++;
    fake.opening = opening;
    memset(fake.title, 0, sizeof fake.title);
    strncpy(fake.title, title, sizeof fake.title - 1);
    if (strcmp(text, "USE ANYWAY?") != 0)
        fake.title[0] = 0;
    return fake.refuse_confirm ? DK_E_BUSY : 0;
}

const shortcut_effects fake_effects = {
    .revision = revision,
    .list = list,
    .stores = stores,
    .capture = capture,
    .capture_result = capture_result,
    .capture_cancel = capture_cancel,
    .rebind = rebind,
    .reset = reset,
    .confirm = confirm,
};

void fake_empty(void)
{
    memset(&fake, 0, sizeof fake);
    fake.stores = DK_BINDINGS_DEVICE | DK_BINDINGS_PROJECT;
    fake.revision = 1;
}

void fake_add(const char *module, const char *label, uint32_t hold, uint32_t press, uint32_t count,
              int page_only)
{
    fake_action *a = &fake.action[fake.count++];
    a->module = module;
    a->label = label;
    a->hold = a->default_hold = (uint16_t)hold;
    a->press = a->default_press = (uint16_t)press;
    a->press_count = a->default_count = (uint8_t)count;
    a->page_only = (uint8_t)page_only;
    fake.revision++;
}

void fake_sample(void)
{
    fake_empty();
    fake_add("track manager", "Next track", DK_KEY_FUNC, DK_KEY_RIGHT, 1, 0);
    fake_add("track manager", "Previous track", DK_KEY_FUNC, DK_KEY_LEFT, 1, 0);
    fake_add("track manager", "Solo track", DK_KEY_TRK, DK_KEY_TRIG1, 16, 0);
    fake_add("mantra", "Next mantra", DK_KEY_FUNC, DK_KEY_DOWN, 1, 1);
    fake_add("mantra", "Previous mantra", DK_KEY_FUNC, DK_KEY_LEFT, 1, 1);
    fake_add("mantra", "Random mantra", DK_KEY_FUNC, DK_KEY_SRC, 1, 0);
    fake_add("mantra", "Mute tracks", DK_KEY_TRK, DK_KEY_TRIG1, 8, 0);
    fake_add("lfo", "Retrigger lfo", DK_KEY_FUNC, DK_KEY_PLAY, 1, 0);
    fake_add("lfo", "Freeze lfo", DK_KEY_FUNC, DK_KEY_STOP, 1, 0);
    fake_add("lfo", "Swap shape", DK_KEY_PAGE_TRIG, DK_KEY_NO, 1, 0);
    fake_add("lfo", "Track lfo", DK_KEY_TRK, DK_KEY_TRIG1, 16, 0);
}

void fake_fixture(int (*stock)(uint32_t, uint32_t, uint32_t, char *, uint32_t))
{
    fake_empty();
    fake.stock = stock;
    fake_add("Shortcut demo", "TRACK NAME HINT", DK_KEY_TRK, DK_KEY_YES, 1, 0);
    fake_add("Shortcut demo", "Show the page", DK_KEY_TRK, DK_KEY_UP, 1, 0);
    fake_add("Shortcut demo", "Page hint", DK_KEY_FUNC, DK_KEY_DOWN, 1, 1);
}

void fake_chord(uint32_t hold, uint32_t press)
{
    if (!fake.armed)
        return;
    fake.armed = 0;
    fake.captured = 1;
    fake.captured_hold = (uint16_t)hold;
    fake.captured_press = (uint16_t)press;
}

void fake_remove(const char *module)
{
    for (uint32_t i = 0; i < fake.count; i++)
        if (strcmp(fake.action[i].module, module) == 0)
            fake.action[i].gone = 1;
    fake.revision++;
}
