/* Host driver for the handlers of the Workbench queries (shortcut_queries.c) over the fake service of the page (fake_service.c) and a made-up dk_shortcuts_check: the paging of
 * List and Keys, the marks, the reasons of a refusal, the source bytes a save passes on, and what the module registers at init. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/platform/ui.h>
#include <dk/shared/keys.h>

#include "../src/c/save_refusal.h"
#include "fake.h"
#include "workbench_queries.h"

#define ENTRIES (DK_KEYGROUP_ENCODER_PUSH - DK_KEYGROUP_BASE)

/* ---- the calls of the handlers, over the fake ---- */

int32_t dk_shortcuts_list(uint32_t first, void *out, uint32_t max)
{
    static dk_shortcut_entry all[DK_MAX_SHORTCUT_ACTIONS];
    const int32_t n = fake_effects.list(all, DK_MAX_SHORTCUT_ACTIONS);
    uint32_t i = 0;
    for (; n > 0 && first + i < (uint32_t)n && i < max; i++)
        ((dk_shortcut_entry *)out)[i] = all[first + i];
    return n < 0 ? n : (int32_t)i;
}

/* The device that the handlers run on, as the runtime numbers it: 1 until a test sets it. */
static uint32_t device = 1;

uint32_t dk_module_ctx_device(dk_module_ctx *ctx)
{
    (void)ctx;
    return device;
}

uint32_t dk_shortcuts_revision(void)
{
    return fake.revision;
}

/* The made-up device: every logical key, and one key group, the 16 trig keys. An action is found by the numbers that the list gave. */
int32_t dk_shortcuts_check(uint32_t module, uint32_t action, uint32_t hold, uint32_t press,
                           void *out)
{
    static dk_shortcut_entry all[DK_MAX_SHORTCUT_ACTIONS];
    dk_shortcut_check *c = out;
    const int group = press > DK_KEYGROUP_BASE;
    const int32_t n = fake_effects.list(all, DK_MAX_SHORTCUT_ACTIONS);
    const dk_shortcut_entry *own = 0;
    for (int32_t i = 0; i < n; i++)
        if (all[i].module == module && all[i].action == action)
            own = &all[i];
    if (action && !own)
        return DK_E_NOT_FOUND;
    if (!hold || hold > DK_KEY_COUNT ||
        !((press && press <= DK_KEY_COUNT) || (group && press <= DK_KEYGROUP_BASE + ENTRIES)) ||
        (own && group != !!(own->marks & DK_SHORTCUT_GROUP)))
        return DK_E_CONTRACT;
    memset(c, 0, sizeof *c);
    c->size = sizeof *c;
    c->press = (uint16_t)press;
    c->press_count = 1;
    if (press == DK_KEYGROUP_TRIG) {
        c->press = DK_KEY_TRIG1;
        c->press_count = 16;
    } else if (group) {
        c->flags |= DK_SHORTCUT_CAPTURE_INACTIVE;
    }
    if (hold >= c->press && hold < (uint32_t)c->press + c->press_count)
        c->flags |= DK_SHORTCUT_CHECK_SAME_KEY;
    for (int32_t i = 0; i < n; i++)
        if (&all[i] != own && all[i].hold == hold && all[i].press < c->press + c->press_count &&
            c->press < all[i].press + all[i].press_count) {
            c->flags |= DK_SHORTCUT_CAPTURE_CLASH;
            c->clash_module = all[i].module;
            c->clash_action = all[i].action;
            break;
        }
    if (hold == DK_KEY_FUNC && press == DK_KEY_SRC) {
        c->flags |= DK_SHORTCUT_CAPTURE_STOCK;
        strcpy(c->stock_name, "SOURCE MENU");
    }
    c->source[1] = (uint8_t)hold;
    c->source[2] = (uint8_t)(press >> 8);
    c->source[3] = (uint8_t)press;
    return 0;
}

uint32_t dk_bindings_stores(void)
{
    return fake_effects.stores();
}

int32_t dk_bindings_rebind(uint32_t module, uint32_t action, uint32_t scope, const uint8_t *source)
{
    return fake_effects.rebind(module, action, scope, source);
}

int32_t dk_bindings_reset(uint32_t module, uint32_t action)
{
    return fake_effects.reset(module, action);
}

/* ---- the lists ---- */

static shortcuts_ListReply list_from(uint32_t first)
{
    const shortcuts_ListRequest request = {first};
    shortcuts_ListReply reply;
    memset(&reply, 0, sizeof reply);
    assert(shortcuts_list(0, &request, &reply) == 0);
    return reply;
}

static void the_list_in_pages_with_its_marks(void)
{
    fake_sample();
    const shortcuts_ListReply one = list_from(0);
    assert(one.actions_count == 7 && one.next == 7 && one.revision == fake.revision);
    const shortcuts_ListReply two = list_from(one.next);
    assert(two.actions_count == 4 && two.next == 0);
    const shortcuts_Action *next = &one.actions[0];
    assert(!strcmp(next->label, "Next track") && next->label_len == 10);
    assert(!strcmp(next->module_name, "track manager") && !next->group && !next->changed);
    assert(next->hold == DK_KEY_FUNC && next->press == DK_KEY_RIGHT && next->press_count == 1);
    assert(one.actions[2].group && !one.actions[2].no_group && one.actions[2].press_count == 16);
    assert(one.actions[3].page_only);
    assert(one.actions[4].clash);
    assert(!strcmp(one.actions[5].stock_name, "SOURCE MENU") &&
           one.actions[5].stock_name_len == 11);
    /* a group action on a device without its group */
    fake.action[2].press_count = 1;
    assert(list_from(0).actions[2].no_group);
}

static void the_keys_in_pages(void)
{
    uint32_t first = 0, all = 0;
    shortcuts_KeysReply reply;
    do {
        const shortcuts_KeysRequest request = {first};
        memset(&reply, 0, sizeof reply);
        assert(shortcuts_keys(0, &request, &reply) == 0);
        assert(!reply.next || (reply.keys_count == 16 && reply.next == first + 16));
        all += reply.keys_count;
        first = reply.next;
    } while (first);
    assert(all == DK_KEY_COUNT + 1);
    const shortcuts_Key *group = &reply.keys[reply.keys_count - 1];
    assert(group->code == DK_KEYGROUP_TRIG && group->count == 16 && !group->hold && group->press);
    assert(!strcmp(group->name, "TRIG 1-16") && group->name_len == 9);
}

/* The Workbench page takes a key's name from the device that answers: the panel of the Digitone II prints SYN on SRC. */
static void the_keys_as_the_panel_prints_them(void)
{
    static const char *const printed[] = {"SRC", "SYN", "SYN"};
    const shortcuts_KeysRequest request = {0};
    for (device = 1; device <= 3; device++) {
        shortcuts_KeysReply reply;
        memset(&reply, 0, sizeof reply);
        assert(shortcuts_keys(0, &request, &reply) == 0);
        assert(reply.keys[DK_KEY_SRC - 1].code == DK_KEY_SRC);
        assert(!strcmp(reply.keys[DK_KEY_SRC - 1].name, printed[device - 1]));
    }
    device = 1;
}

/* ---- check and save ---- */

typedef struct target {
    uint32_t module, action;
} target;

static target action_of(uint32_t index)
{
    const shortcuts_ListReply reply = list_from(0);
    const target t = {reply.actions[index].module, reply.actions[index].action};
    return t;
}

static shortcuts_CheckReply check(target t, uint32_t hold, uint32_t press)
{
    const shortcuts_CheckRequest request = {t.module, t.action, hold, press};
    shortcuts_CheckReply reply;
    memset(&reply, 0, sizeof reply);
    assert(shortcuts_check(0, &request, &reply) == 0);
    return reply;
}

static shortcuts_WriteReply save(target t, uint32_t hold, uint32_t press, int32_t scope)
{
    const shortcuts_SaveRequest request = {t.module, t.action, hold, press, scope};
    shortcuts_WriteReply reply;
    memset(&reply, 0, sizeof reply);
    assert(shortcuts_save(0, &request, &reply) == 0);
    return reply;
}

static void a_check_names_the_clash_and_each_refusal_has_its_reason(void)
{
    fake_sample();
    const target next = action_of(0), solo = action_of(2);
    const shortcuts_CheckReply clash = check(next, DK_KEY_FUNC, DK_KEY_LEFT);
    assert(clash.clash && clash.project && clash.refusal == SAVE_REFUSAL_NONE);
    assert(!strcmp(clash.clash_label, "Previous track"));
    assert(!strcmp(clash.clash_module_name, "track manager"));
    /* a group for one key, one key for a group, no key and a number that is no key */
    assert(check(next, DK_KEY_TRK, DK_KEYGROUP_TRIG).refusal == SAVE_REFUSAL_WRONG_KEYS);
    assert(check(solo, DK_KEY_TRK, DK_KEY_YES).refusal == SAVE_REFUSAL_WRONG_KEYS);
    assert(check(next, 0, DK_KEY_YES).refusal == SAVE_REFUSAL_WRONG_KEYS);
    assert(check(next, DK_KEY_TRK, 999).refusal == SAVE_REFUSAL_WRONG_KEYS);
    assert(check(next, DK_KEY_TRK, DK_KEY_TRK).refusal == SAVE_REFUSAL_SAME_KEY);
    assert(save(next, DK_KEY_TRK, DK_KEY_TRK, SHORTCUTS_Scope_SCOPE_EVERY_PROJECT).refusal ==
           SAVE_REFUSAL_SAME_KEY);
    assert(save(next, DK_KEY_TRK, 999, SHORTCUTS_Scope_SCOPE_EVERY_PROJECT).refusal ==
           SAVE_REFUSAL_WRONG_KEYS);
    assert(fake.rebinds == 0);
    const target gone = {1, 2};
    assert(check(gone, DK_KEY_TRK, DK_KEY_YES).refusal == SAVE_REFUSAL_MODULE_GONE);
    fake.stores = 0;
    assert(check(next, DK_KEY_TRK, DK_KEY_YES).refusal == SAVE_REFUSAL_CARD_ERROR);
}

static void a_save_passes_the_checked_source_and_a_reset_the_action(void)
{
    fake_sample();
    const target solo = action_of(2), next = action_of(0);
    const shortcuts_WriteReply here =
        save(solo, DK_KEY_FUNC, DK_KEYGROUP_TRIG, SHORTCUTS_Scope_SCOPE_THIS_PROJECT);
    const uint8_t source[4] = {0, DK_KEY_FUNC, DK_KEYGROUP_TRIG >> 8, DK_KEYGROUP_TRIG & 0xff};
    assert(here.refusal == SAVE_REFUSAL_NONE && here.save_project);
    assert(fake.scope == DK_BINDINGS_PROJECT && !memcmp(fake.source, source, 4));
    fake.refuse_change = DK_E_TABLE_FULL;
    assert(save(next, DK_KEY_TRK, DK_KEY_YES, SHORTCUTS_Scope_SCOPE_EVERY_PROJECT).refusal ==
           SAVE_REFUSAL_SHORTCUTS_FULL);
    assert(fake.scope == DK_BINDINGS_DEVICE);
    fake.refuse_change = 0;
    const shortcuts_SaveRequest unset = {next.module, next.action, DK_KEY_TRK, DK_KEY_YES, 0};
    shortcuts_WriteReply reply;
    memset(&reply, 0, sizeof reply);
    assert(shortcuts_save(0, &unset, &reply) == DK_E_RANGE);
    const shortcuts_ResetRequest request = {solo.module, solo.action};
    assert(shortcuts_reset(0, &request, &reply) == 0);
    assert(fake.resets == 1 && reply.refusal == SAVE_REFUSAL_NONE && reply.save_project);
}

int main(void)
{
    the_list_in_pages_with_its_marks();
    the_keys_in_pages();
    the_keys_as_the_panel_prints_them();
    a_check_names_the_clash_and_each_refusal_has_its_reason();
    a_save_passes_the_checked_source_and_a_reset_the_action();
    return 0;
}
