/* shortcut_page: see shortcut_page.h. */
#include "shortcut_page.h"

#include <dk/core/status.h>
#include <dk/platform/bindings.h>
#include <dk/shared/keys.h>

#include "key_text.h"
#include "save_refusal.h"

/* a chain of compares on the mode would become a PC-relative jump table, which is not ColdFire code the packer accepts */
#pragma GCC optimize("no-jump-tables")

/* The rows of the question where to save, in their order. */
static const struct {
    uint32_t scope;
    const char *name;
} scopes[] = {{DK_BINDINGS_DEVICE, "EVERY PROJECT"}, {DK_BINDINGS_PROJECT, "THIS PROJECT"}};

#define SCOPES (sizeof scopes / sizeof scopes[0])

static int can_change(const shortcut_page *p)
{
    return (p->fx->stores() & DK_BINDINGS_DEVICE) != 0;
}

/* The first action of the open module, and how many it has. */
static uint32_t open_span(const shortcut_page *p, uint32_t *first)
{
    const int32_t k = shortcut_list_module(&p->list, p->module);
    return k < 0 ? 0 : shortcut_list_span(&p->list, (uint32_t)k, first);
}

/* The action on `row` of the open module, or NULL. */
static const dk_shortcut_entry *action_at(const shortcut_page *p, uint32_t row)
{
    uint32_t first = 0;
    return p->level == SHORTCUT_ACTIONS && row < open_span(p, &first) ? &p->list.entry[first + row]
                                                                      : 0;
}

uint32_t shortcut_page_view(const shortcut_page *p)
{
    return p->mode == SHORTCUT_CHOOSING ? SHORTCUT_SCOPES : p->level;
}

uint32_t shortcut_page_count(const shortcut_page *p, uint32_t view)
{
    uint32_t first = 0;
    if (view == SHORTCUT_SCOPES)
        return SCOPES;
    if (view == SHORTCUT_ACTIONS)
        return open_span(p, &first);
    return shortcut_list_modules(&p->list);
}

int32_t shortcut_page_row_of_cursor(const shortcut_page *p, uint32_t view)
{
    uint32_t first = 0;
    if (view == SHORTCUT_MODULES)
        return shortcut_list_module(&p->list, p->module);
    if (view == SHORTCUT_ACTIONS) {
        const int32_t index = shortcut_list_find(&p->list, p->module, p->action);
        return index < 0 || !open_span(p, &first) ? -1 : index - (int32_t)first;
    }
    return -1;
}

void shortcut_page_moved(shortcut_page *p, uint32_t view, uint32_t row)
{
    uint32_t first = 0;
    if (view == SHORTCUT_MODULES) {
        if (shortcut_list_span(&p->list, row, &first))
            p->module = p->list.entry[first].module;
    } else if (view == SHORTCUT_ACTIONS) {
        if (row < open_span(p, &first))
            p->action = p->list.entry[first + row].action;
    }
}

/* What the bottom line says of a change, saved or reset: a refusal says why; a change that wrote the project lasts only with the project saved; one of the device says nothing. */
static void after_change(shortcut_page *p, int32_t written)
{
    if (written < 0) {
        p->why = written;
        p->mode = SHORTCUT_NOT_SAVED;
    } else {
        p->mode =
            (uint32_t)written & DK_BINDINGS_PROJECT ? SHORTCUT_SAVE_PROJECT : SHORTCUT_BROWSING;
    }
}

static void save(shortcut_page *p, uint32_t scope)
{
    after_change(p, p->fx->rebind(p->record_module, p->record_action, scope, p->chord.source));
}

/* Asks where to save the keys; with no project there is one place, and no question. */
static void choose_scope(shortcut_page *p)
{
    if (p->fx->stores() & DK_BINDINGS_PROJECT)
        p->mode = SHORTCUT_CHOOSING;
    else
        save(p, DK_BINDINGS_DEVICE);
}

/* The list again when it changed: the cursor stays on its action; when that action is gone the page goes back to the modules. A failed read leaves the list as it was. */
static int read_list(shortcut_page *p)
{
    const uint32_t revision = p->fx->revision();
    if (!p->unread && revision == p->revision)
        return 0;
    const int32_t n = p->fx->list(p->list.entry, DK_MAX_SHORTCUT_ACTIONS);
    if (n < 0)
        return 0;
    p->list.count = (uint32_t)n;
    p->revision = revision;
    p->unread = 0;
    if (p->level == SHORTCUT_ACTIONS && shortcut_list_find(&p->list, p->module, p->action) < 0)
        p->level = SHORTCUT_MODULES;
    /* the question is about an action that is gone: nothing is saved, and the page says so */
    if (p->mode == SHORTCUT_CHOOSING &&
        shortcut_list_find(&p->list, p->record_module, p->record_action) < 0) {
        p->why = DK_E_NOT_FOUND;
        p->mode = SHORTCUT_NOT_SAVED;
    }
    return 1;
}

/* The page's confirm of a stock combination: the question names what the device does with the keys. */
static void confirm_stock(shortcut_page *p)
{
    char title[32];
    dk_line_text t = dk_line_text_make(title, sizeof title);
    dk_line_text_add(&t, "USED BY ");
    dk_line_text_add(&t, p->chord.stock_name);
    p->mode = SHORTCUT_CONFIRMING;
    if (p->fx->confirm(title, "USE ANYWAY?", p->opening) != 0) {
        /* another dialog is open: no answer comes, the keys are dropped */
        p->why = DK_E_BUSY;
        p->mode = SHORTCUT_NOT_SAVED;
    }
}

/* The recorded keys, when the service has them. */
static int take_keys(shortcut_page *p)
{
    if (p->mode != SHORTCUT_CAPTURING)
        return 0;
    const int32_t status = p->fx->capture_result(&p->chord);
    if (status == 0 && p->chord.phase == DK_SHORTCUT_CAPTURE_WAITING)
        return 0;
    p->fx->capture_cancel();
    if (status != 0 || p->chord.phase != DK_SHORTCUT_CAPTURE_DONE)
        p->mode = SHORTCUT_BROWSING;
    else if (p->chord.flags & DK_SHORTCUT_CAPTURE_STOCK)
        confirm_stock(p);
    else
        choose_scope(p);
    return 1;
}

void shortcut_page_open(shortcut_page *p, const shortcut_effects *fx, uint32_t device)
{
    p->fx = fx;
    p->list.device = device;
    p->opening++;
    p->unread = 1;
    p->level = SHORTCUT_MODULES;
    p->mode = SHORTCUT_BROWSING;
    p->list.count = 0;
    p->module = 0;
    p->action = 0;
    read_list(p);
    shortcut_page_moved(p, SHORTCUT_MODULES, 0);
}

void shortcut_page_close(shortcut_page *p)
{
    p->fx->capture_cancel();
    p->mode = SHORTCUT_BROWSING;
}

int shortcut_page_poll(shortcut_page *p)
{
    const int moved = read_list(p);
    return take_keys(p) || moved;
}

int shortcut_page_answer(shortcut_page *p, uint32_t opening, int yes)
{
    if (opening != p->opening || p->mode != SHORTCUT_CONFIRMING)
        return 0;
    if (yes)
        choose_scope(p);
    else
        p->mode = SHORTCUT_BROWSING;
    return 1;
}

/* FUNC + NO on an action with keys of the user's: the module's default again. A row with its default keys, and a module, are left alone. */
static void reset_row(shortcut_page *p, uint32_t row)
{
    const dk_shortcut_entry *e = action_at(p, row);
    if (e && (e->marks & DK_SHORTCUT_CHANGED))
        after_change(p, p->fx->reset(e->module, e->action));
}

int shortcut_page_key(shortcut_page *p, const dk_input_event *e, uint32_t row)
{
    if (e->kind != DK_INPUT_KEY && e->kind != DK_INPUT_ENCODER)
        return SHORTCUT_PASS;
    const int key = e->kind == DK_INPUT_KEY;
    const int down = key && (e->flags & DK_INPUT_FLAG_DOWN);
    const int tap = key && !down && (e->flags & DK_INPUT_FLAG_TAP);
    /* the line about what was not done stays until the next key or turn, not until the release of the key that asked for it */
    if ((p->mode == SHORTCUT_REFUSED || p->mode == SHORTCUT_NOT_SAVED ||
         p->mode == SHORTCUT_SAVE_PROJECT) &&
        (down || !tap))
        p->mode = SHORTCUT_BROWSING;
    if (p->mode == SHORTCUT_CAPTURING) {
        /* the service takes the keys it records; of the rest, NO cancels and the page takes every key */
        if (e->control == DK_KEY_NO && tap) {
            p->fx->capture_cancel();
            p->mode = SHORTCUT_BROWSING;
        }
        return SHORTCUT_TAKEN;
    }
    /* the stock confirm is open and takes the keys; the answer comes through shortcut_page_answer */
    if (p->mode == SHORTCUT_CONFIRMING)
        return SHORTCUT_TAKEN;
    /* FUNC + NO resets the row; the list would take it as NO. It acts on the release and takes the press with it */
    if (p->mode != SHORTCUT_CHOOSING && key && e->control == DK_KEY_NO &&
        (e->flags & DK_INPUT_FLAG_FUNC) && (down || tap) && can_change(p)) {
        if (tap)
            reset_row(p, row);
        return SHORTCUT_TAKEN;
    }
    return SHORTCUT_ROUTE;
}

/* YES on a module: its actions, from the first. */
static void open_module(shortcut_page *p, uint32_t row)
{
    uint32_t first = 0;
    if (!shortcut_list_span(&p->list, row, &first))
        return;
    p->module = p->list.entry[first].module;
    p->action = p->list.entry[first].action;
    p->level = SHORTCUT_ACTIONS;
}

/* YES on an action: the service takes the next keys. Nothing when no change can be kept, or the device cannot have keys for the action. */
static void record(shortcut_page *p, uint32_t row)
{
    const dk_shortcut_entry *e = action_at(p, row);
    if (!e || !can_change(p) || (e->marks & DK_SHORTCUT_NO_GROUP))
        return;
    p->record_module = e->module;
    p->record_action = e->action;
    p->mode = p->fx->capture(e->module, e->action) == 0 ? SHORTCUT_CAPTURING : SHORTCUT_REFUSED;
}

void shortcut_page_picked(shortcut_page *p, uint32_t row)
{
    if (p->mode == SHORTCUT_CHOOSING) {
        if (row < SCOPES)
            save(p, scopes[row].scope);
    } else if (p->level == SHORTCUT_MODULES) {
        open_module(p, row);
    } else {
        record(p, row);
    }
}

int shortcut_page_back(shortcut_page *p)
{
    if (p->mode == SHORTCUT_CHOOSING)
        p->mode = SHORTCUT_BROWSING;
    else if (p->level == SHORTCUT_ACTIONS)
        p->level = SHORTCUT_MODULES;
    else
        return SHORTCUT_CLOSE;
    return SHORTCUT_TAKEN;
}

void shortcut_page_adjusted(shortcut_page *p, uint32_t row, int32_t by, int func)
{
    /* RIGHT opens the module as YES does; FUNC + RIGHT is the list's bigger step, not ours */
    if (p->mode != SHORTCUT_CHOOSING && p->level == SHORTCUT_MODULES && by > 0 && !func)
        open_module(p, row);
}

void shortcut_page_row(const shortcut_page *p, uint32_t row, shortcuts_screen_row *out)
{
    uint32_t first = 0;
    if (p->mode == SHORTCUT_CHOOSING) {
        dk_line_text name = dk_line_text_make(out->name, sizeof out->name);
        dk_line_text_make(out->keys, sizeof out->keys);
        out->mark = 0;
        if (row < SCOPES)
            dk_line_text_add(&name, scopes[row].name);
    } else if (p->level == SHORTCUT_MODULES) {
        shortcut_list_module_row(&p->list, row, out);
    } else {
        const uint32_t actions = open_span(p, &first);
        shortcut_list_action_row(&p->list, row < actions ? first + row : p->list.count, out);
    }
}

void shortcut_page_title(const shortcut_page *p, char *out)
{
    dk_line_text t = dk_line_text_make(out, SHORTCUT_LINE_BYTES);
    uint32_t first = 0;
    if (p->mode == SHORTCUT_CHOOSING) {
        dk_line_text_add(&t, "SAVE ");
        key_text_add(&t, p->list.device, p->chord.hold, p->chord.press, p->chord.press_count);
        dk_line_text_add(&t, " FOR");
        return;
    }
    dk_line_text_add(&t, "SHORTCUTS");
    if (p->level == SHORTCUT_ACTIONS && open_span(p, &first)) {
        dk_line_text_add(&t, " > ");
        dk_line_text_add(&t, p->list.entry[first].module_name);
    }
}

/* The words for why a change was not saved. */
static const char *reason(uint32_t refusal)
{
    static const char *const words[] = {
        [SAVE_REFUSAL_NO_PROJECT] = "NO PROJECT",
        [SAVE_REFUSAL_NO_ROOM] = "NO ROOM",
        [SAVE_REFUSAL_MODULE_GONE] = "MODULE GONE",
        [SAVE_REFUSAL_UPDATE_DIGIKIT] = "UPDATE DIGIKIT",
        [SAVE_REFUSAL_SHORTCUTS_FULL] = "SHORTCUTS FULL",
        [SAVE_REFUSAL_CARD_ERROR] = "CARD ERROR",
        [SAVE_REFUSAL_TRY_AGAIN] = "TRY AGAIN",
        [SAVE_REFUSAL_WRONG_KEYS] = "WRONG KEYS",
    };
    return words[refusal];
}

void shortcut_page_note(const shortcut_page *p, char *out)
{
    dk_line_text t = dk_line_text_make(out, SHORTCUT_LINE_BYTES);
    if (p->mode == SHORTCUT_CAPTURING) {
        dk_line_text_add(&t, "PRESS THE NEW KEYS  NO CANCELS");
    } else if (p->mode == SHORTCUT_REFUSED) {
        dk_line_text_add(&t, "NOTHING CHANGED");
    } else if (p->mode == SHORTCUT_SAVE_PROJECT) {
        dk_line_text_add(&t, "SAVE THE PROJECT TO KEEP IT");
    } else if (p->mode == SHORTCUT_NOT_SAVED) {
        /* the one change that is half made: every project has the new keys, and this one keeps its own */
        const uint32_t refusal = save_refusal(p->why);
        if (refusal == SAVE_REFUSAL_NOT_IN_THIS_PROJECT) {
            dk_line_text_add(&t, "SAVED, NOT IN THIS PROJECT");
        } else {
            dk_line_text_add(&t, "NOT SAVED: ");
            dk_line_text_add(&t, reason(refusal));
        }
    }
}
