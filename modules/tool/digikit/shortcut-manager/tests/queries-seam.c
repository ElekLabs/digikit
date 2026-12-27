/* The handlers of the Workbench queries against the real shortcuts service and binding list: one walk over the five methods for the module test/shortcut-calls, which the
 * assembly test of the runtime loads (package/loader/tests/assembly_tests/bindings.rs). Built for the host by dkrt-test-support. Returns 0, or the line of the first check
 * that failed. */
#include <string.h>

#include <dk/core/status.h>
#include <dk/shared/keys.h>

#include "workbench_queries.h"

/* The UI pass of the device: the service reads the binding list again. The test gives it. */
void seam_tick(void);

uint32_t shortcut_queries_seam(void);

#define CHECK(x)                                                                                   \
    do {                                                                                           \
        if (!(x))                                                                                  \
            return __LINE__;                                                                       \
    } while (0)

/* The first listed action, read again. */
static uint32_t first_action(shortcuts_Action *out, uint32_t *revision)
{
    const shortcuts_ListRequest request = {0};
    shortcuts_ListReply reply;
    memset(&reply, 0, sizeof reply);
    CHECK(shortcuts_list(0, &request, &reply) == 0);
    CHECK(reply.actions_count == 1 && reply.next == 0);
    *out = reply.actions[0];
    *revision = reply.revision;
    return 0;
}

static uint32_t keys_of_the_device(void)
{
    shortcuts_KeysRequest request = {0};
    uint32_t func = 0, trigs = 0, pages = 0;
    do {
        shortcuts_KeysReply reply;
        memset(&reply, 0, sizeof reply);
        CHECK(shortcuts_keys(0, &request, &reply) == 0);
        for (uint32_t i = 0; i < reply.keys_count; i++) {
            const shortcuts_Key *k = &reply.keys[i];
            func += k->code == DK_KEY_FUNC && k->hold && strcmp(k->name, "FUNC") == 0;
            trigs += k->count == 16 && !k->hold && strcmp(k->name, "TRIG1-16") == 0;
        }
        CHECK(++pages < 8);
        request.first = reply.next;
    } while (request.first);
    CHECK(func == 1 && trigs == 1);
    return 0;
}

static uint32_t checked(uint32_t module, uint32_t action, uint32_t hold, uint32_t press,
                        shortcuts_CheckReply *reply)
{
    const shortcuts_CheckRequest request = {module, action, hold, press};
    memset(reply, 0, sizeof *reply);
    CHECK(shortcuts_check(0, &request, reply) == 0);
    return 0;
}

static uint32_t saved(uint32_t module, uint32_t action, int32_t scope, shortcuts_WriteReply *reply)
{
    const shortcuts_SaveRequest request = {module, action, DK_KEY_TRK, DK_KEY_LEFT, scope};
    memset(reply, 0, sizeof *reply);
    CHECK(shortcuts_save(0, &request, reply) == 0);
    return 0;
}

#define STEP(x)                                                                                    \
    do {                                                                                           \
        const uint32_t failed = (x);                                                               \
        if (failed)                                                                                \
            return failed;                                                                         \
    } while (0)

uint32_t shortcut_queries_seam(void)
{
    shortcuts_Action a;
    uint32_t before, after;
    STEP(first_action(&a, &before));
    CHECK(strcmp(a.module_id, "test/shortcut-calls") == 0 && a.label_len);
    CHECK(a.hold == DK_KEY_TRK && a.press == DK_KEY_DOWN && a.press_count == 1 && !a.changed);
    STEP(keys_of_the_device());

    shortcuts_CheckReply c;
    STEP(checked(a.module, a.action, DK_KEY_TRK, DK_KEY_LEFT, &c));
    CHECK(c.refusal == SHORTCUTS_Refusal_REFUSAL_NONE && !c.clash && c.project);
    STEP(checked(0, 0, DK_KEY_TRK, DK_KEY_DOWN, &c));
    CHECK(c.clash && strcmp(c.clash_label, a.label) == 0 &&
          strcmp(c.clash_module_id, a.module_id) == 0);
    STEP(checked(a.module, a.action, DK_KEY_FUNC, DK_KEY_PLAY, &c));
    CHECK(c.stock_name_len);
    STEP(checked(a.module, a.action + 1, DK_KEY_TRK, DK_KEY_LEFT, &c));
    CHECK(c.refusal == SHORTCUTS_Refusal_REFUSAL_MODULE_GONE);
    STEP(checked(a.module, a.action, DK_KEY_TRK, DK_KEY_TRK, &c));
    CHECK(c.refusal == SHORTCUTS_Refusal_REFUSAL_TRY_AGAIN);

    /* a change shows at the next read, and doing it again is safe */
    shortcuts_WriteReply w;
    for (int again = 0; again < 2; again++) {
        STEP(saved(a.module, a.action, SHORTCUTS_Scope_SCOPE_EVERY_PROJECT, &w));
        CHECK(w.refusal == SHORTCUTS_Refusal_REFUSAL_NONE && !w.save_project);
    }
    seam_tick();
    STEP(first_action(&a, &after));
    CHECK(a.press == DK_KEY_LEFT && a.changed && after != before);
    STEP(saved(a.module, a.action, SHORTCUTS_Scope_SCOPE_THIS_PROJECT, &w));
    CHECK(w.refusal == SHORTCUTS_Refusal_REFUSAL_NONE && w.save_project);

    /* the module's keys again, also over keys of every project; doing it again changes nothing */
    const shortcuts_ResetRequest reset = {a.module, a.action};
    for (int again = 0; again < 2; again++) {
        memset(&w, 0, sizeof w);
        CHECK(shortcuts_reset(0, &reset, &w) == 0 && w.refusal == SHORTCUTS_Refusal_REFUSAL_NONE);
        seam_tick();
        STEP(first_action(&a, &after));
        CHECK(a.press == DK_KEY_DOWN);
    }
    return 0;
}
