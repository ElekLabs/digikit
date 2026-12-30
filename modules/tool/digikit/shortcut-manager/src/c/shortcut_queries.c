/* The handlers of the queries in workbench/shortcuts.proto. They hold no state and no rule: the list, the check and the changes are those of the page on the device
 * (dk_shortcuts_*, dk_bindings_*), with its key names (key_text) and its reasons (save_refusal). All run in the UI task. They start and end no recording. */
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/platform/bindings.h>
#include <dk/platform/shortcuts.h>

#include "key_text.h"
#include "save_refusal.h"
#include "shortcut_query.h"
#include "workbench_queries.h"

/* a page is what the reply's array holds */
#define PAGE (sizeof((shortcuts_ListReply *)0)->actions / sizeof(shortcuts_Action))
#define KEYS_PAGE (sizeof((shortcuts_KeysReply *)0)->keys / sizeof(shortcuts_Key))

_Static_assert(SAVE_REFUSAL_NONE == SHORTCUTS_Refusal_REFUSAL_NONE &&
                   SAVE_REFUSAL_NO_PROJECT == SHORTCUTS_Refusal_REFUSAL_NO_PROJECT &&
                   SAVE_REFUSAL_NO_ROOM == SHORTCUTS_Refusal_REFUSAL_NO_ROOM &&
                   SAVE_REFUSAL_MODULE_GONE == SHORTCUTS_Refusal_REFUSAL_MODULE_GONE &&
                   SAVE_REFUSAL_UPDATE_DIGIKIT == SHORTCUTS_Refusal_REFUSAL_UPDATE_DIGIKIT &&
                   SAVE_REFUSAL_SHORTCUTS_FULL == SHORTCUTS_Refusal_REFUSAL_SHORTCUTS_FULL &&
                   SAVE_REFUSAL_CARD_ERROR == SHORTCUTS_Refusal_REFUSAL_CARD_ERROR &&
                   SAVE_REFUSAL_TRY_AGAIN == SHORTCUTS_Refusal_REFUSAL_TRY_AGAIN &&
                   SAVE_REFUSAL_NOT_IN_THIS_PROJECT ==
                       SHORTCUTS_Refusal_REFUSAL_NOT_IN_THIS_PROJECT &&
                   SAVE_REFUSAL_WRONG_KEYS == SHORTCUTS_Refusal_REFUSAL_WRONG_KEYS &&
                   SAVE_REFUSAL_SAME_KEY == SHORTCUTS_Refusal_REFUSAL_SAME_KEY,
               "save_refusal follows the enum Refusal");

static int32_t check(uint32_t module, uint32_t action, uint32_t hold, uint32_t press,
                     dk_shortcut_check *out)
{
    out->size = sizeof *out;
    return dk_shortcuts_check(module, action, hold, press, out);
}

static int32_t probe(uint32_t hold, uint32_t press, dk_shortcut_check *out)
{
    return check(0, 0, hold, press, out);
}

/* What the device does with the keys of a listed action; nothing when it does nothing or cannot be asked. */
static uint32_t stock_name(const dk_shortcut_entry *e, char *out, uint32_t capacity)
{
    dk_shortcut_check c;
    if (!(e->marks & DK_SHORTCUT_STOCK) ||
        check(e->module, e->action, e->hold, shortcut_query_code(probe, e->press, e->press_count),
              &c) != 0)
        return 0;
    return shortcut_query_text(out, capacity, c.stock_name, sizeof c.stock_name);
}

int32_t shortcuts_list(dk_module_ctx *ctx, const shortcuts_ListRequest *request,
                       shortcuts_ListReply *reply)
{
    (void)ctx;
    dk_shortcut_entry entries[PAGE + 1]; /* one more says whether there is a next page */
    entries[0].size = sizeof entries[0];
    const int32_t n = dk_shortcuts_list(request->first, entries, PAGE + 1);
    if (n < 0)
        return n;
    const uint32_t count = n > (int32_t)PAGE ? PAGE : (uint32_t)n;
    for (uint32_t i = 0; i < count; i++) {
        const dk_shortcut_entry *e = &entries[i];
        shortcuts_Action *a = &reply->actions[i];
        a->module = e->module;
        a->action = e->action;
        a->hold = e->hold;
        a->press = e->press;
        a->press_count = e->press_count;
        a->label_len = shortcut_query_text(a->label, sizeof a->label, e->label, sizeof e->label);
        a->module_name_len = shortcut_query_text(a->module_name, sizeof a->module_name,
                                                 e->module_name, sizeof e->module_name);
        a->stock_name_len = stock_name(e, a->stock_name, sizeof a->stock_name);
        a->clash = (e->marks & DK_SHORTCUT_CLASH) != 0;
        a->inactive = (e->marks & DK_SHORTCUT_INACTIVE) != 0;
        a->no_room = (e->marks & DK_SHORTCUT_NO_ROOM) != 0;
        a->page_only = (e->marks & DK_SHORTCUT_PAGE_ONLY) != 0;
        a->changed = (e->marks & DK_SHORTCUT_CHANGED) != 0;
        a->group = (e->marks & DK_SHORTCUT_GROUP) != 0;
        a->no_group = (e->marks & DK_SHORTCUT_NO_GROUP) != 0;
    }
    reply->actions_count = count;
    reply->next = n > (int32_t)PAGE ? request->first + PAGE : 0;
    reply->revision = dk_shortcuts_revision();
    return 0;
}

int32_t shortcuts_keys(dk_module_ctx *ctx, const shortcuts_KeysRequest *request,
                       shortcuts_KeysReply *reply)
{
    const uint32_t device = dk_module_ctx_device(ctx);
    shortcut_key keys[KEYS_PAGE];
    const uint32_t count =
        shortcut_query_keys(probe, request->first, keys, KEYS_PAGE, &reply->next);
    for (uint32_t i = 0; i < count; i++) {
        shortcuts_Key *k = &reply->keys[i];
        k->code = keys[i].code;
        k->first = keys[i].first;
        k->count = keys[i].count;
        k->hold = keys[i].hold;
        k->press = keys[i].press;
        dk_line_text name = dk_line_text_make(k->name, sizeof k->name);
        key_text_add(&name, device, 0, keys[i].first, keys[i].count);
        k->name_len = name.len;
    }
    reply->keys_count = count;
    return 0;
}

/* The action of another module or label that has the keys, from the list. */
static void name_holder(uint32_t module, uint32_t action, shortcuts_CheckReply *reply)
{
    dk_shortcut_entry entries[PAGE + 1];
    int32_t n;
    for (uint32_t first = 0;
         (entries[0].size = sizeof entries[0], n = dk_shortcuts_list(first, entries, PAGE + 1)) > 0;
         first += (uint32_t)n)
        for (int32_t i = 0; i < n; i++) {
            const dk_shortcut_entry *e = &entries[i];
            if (e->module != module || e->action != action)
                continue;
            reply->clash_label_len = shortcut_query_text(
                reply->clash_label, sizeof reply->clash_label, e->label, sizeof e->label);
            reply->clash_module_name_len =
                shortcut_query_text(reply->clash_module_name, sizeof reply->clash_module_name,
                                    e->module_name, sizeof e->module_name);
            return;
        }
}

/* Keys that the service does not know as an action's: gone, or no pair. 1 and the reason; 0 for a status that the request fails with. */
static int refused(int32_t status, int32_t *refusal)
{
    if (status != DK_E_NOT_FOUND && status != DK_E_CONTRACT)
        return 0;
    *refusal = (int32_t)save_refusal(status);
    return 1;
}

int32_t shortcuts_check(dk_module_ctx *ctx, const shortcuts_CheckRequest *request,
                        shortcuts_CheckReply *reply)
{
    (void)ctx;
    dk_shortcut_check c;
    const int32_t r = check(request->module, request->action, request->hold, request->press, &c);
    if (r != 0)
        return refused(r, &reply->refusal) ? 0 : r;
    const uint32_t stores = dk_bindings_stores();
    reply->clash = (c.flags & DK_SHORTCUT_CAPTURE_CLASH) != 0;
    reply->inactive = (c.flags & DK_SHORTCUT_CAPTURE_INACTIVE) != 0;
    reply->stock_name_len = shortcut_query_text(reply->stock_name, sizeof reply->stock_name,
                                                c.stock_name, sizeof c.stock_name);
    if (reply->clash)
        name_holder(c.clash_module, c.clash_action, reply);
    reply->project = (stores & DK_BINDINGS_PROJECT) != 0;
    /* no store on the device: the settings are off, and nothing can be kept */
    reply->refusal = c.flags & DK_SHORTCUT_CHECK_SAME_KEY ? SAVE_REFUSAL_SAME_KEY
                     : stores & DK_BINDINGS_DEVICE        ? SAVE_REFUSAL_NONE
                                                          : SAVE_REFUSAL_CARD_ERROR;
    return 0;
}

/* The reply for what dk_bindings_rebind and dk_bindings_reset give: a refusal, or the stores that were written. */
static void written(int32_t result, shortcuts_WriteReply *reply)
{
    if (result < 0)
        reply->refusal = (int32_t)save_refusal(result);
    else
        reply->save_project = ((uint32_t)result & DK_BINDINGS_PROJECT) != 0;
}

int32_t shortcuts_save(dk_module_ctx *ctx, const shortcuts_SaveRequest *request,
                       shortcuts_WriteReply *reply)
{
    (void)ctx;
    uint32_t scope;
    if (request->scope == SHORTCUTS_Scope_SCOPE_EVERY_PROJECT)
        scope = DK_BINDINGS_DEVICE;
    else if (request->scope == SHORTCUTS_Scope_SCOPE_THIS_PROJECT)
        scope = DK_BINDINGS_PROJECT;
    else
        return DK_E_RANGE;
    dk_shortcut_check c;
    const int32_t r = check(request->module, request->action, request->hold, request->press, &c);
    if (r != 0)
        return refused(r, &reply->refusal) ? 0 : r;
    if (c.flags & DK_SHORTCUT_CHECK_SAME_KEY) {
        reply->refusal = SAVE_REFUSAL_SAME_KEY;
        return 0;
    }
    written(dk_bindings_rebind(request->module, request->action, scope, c.source), reply);
    return 0;
}

int32_t shortcuts_reset(dk_module_ctx *ctx, const shortcuts_ResetRequest *request,
                        shortcuts_WriteReply *reply)
{
    (void)ctx;
    written(dk_bindings_reset(request->module, request->action), reply);
    return 0;
}
