/* The words of the runtime's result codes, of a module's state at boot and of the safe mode reason (result_words.h). */
#include <stdint.h>
#include "dkrt.h"
#include "result_words.h"

/* A short text (upper case, at most 14 characters) for each runtime result code, one table per owner range: the loader's -1..-19,
   the registry's -20..-29, the DSP loader's -30..-39, boot-time loading's -40..-49. A code without text shows as ERROR n. */
static const char *const text_runtime[20] = {
    "OK",
    "NOT FOUND",
    "BAD STORE",
    "READ ERROR",
    "BAD SHA",
    "BAD FORMAT",
    "RUNTIME OLD",
    "NO IMPORT",
    "NO MEMORY",
    "INIT FAILED",
    "ALREADY LOADED",
    "SLOT TAKEN",
    "BUSY",
    "TOO BIG",
    "TABLE FULL",
    "",
    "",
    "",
    "",
    "",
};
static const char *const text_registry[10] = {
    "NO REGISTRY", "OTHER DEVICE", "BAD TYPE", "TYPE USED", "NO PARAM ROW",
    "NO PAGE ROW", "TYPE IN USE",  "BAD ID",   "OVER USES", "FX ID TWICE",
};
static const char *const text_dsp[10] = {
    "NO DSP LINK",
    "BAD DSP CODE",
    "DSP IMPORT",
    "NO DSP SPACE",
    "NO VOICE ROW",
    "DSP XFER",
    "OTHER DEVICE",
    "BAD VOICE TYPE",
    "",
    "",
};
static const char *const text_boot[10] = {
    "BAD PATH",        "TOO MANY",     "WRITE FAILED", "CARD BUSY",     "SAFE MODE",
    "RESTART TO LOAD", "OUT OF RANGE", "READ ONLY",    "OTHER RUNTIME", "TABLE BAD",
};
/* The boot plan and the declarations: -73..-79 (E_MISSING, E_DECL_FULL, E_PLAN_KIND, E_PLAN_OWNER, E_PLAN_KEY, E_PLAN_FIT, E_DECL_KIND). */
static const char *const text_plan[7] = {
    "NO SERVICE", "TOO MANY CALLS", "NO OWNER", "TWO OWNERS", "KEY TWICE", "NO FIT", "BAD KIND",
};

/* The live job's refusals, -83..-87 (E_RELOAD_PLAYING, E_RELOAD_MENUS, E_RELOAD_ROUTED, E_RELOAD_KEYS, E_RELOAD_RETAINED). */
static const char *const text_live[5] = {
    "STOP PLAYBACK", "HAS MENUS", "ON AN FX ROUTE", "KEYS CHANGED", "RESTART DEVICE",
};

void status_text(txt *t, int32_t code)
{
    uint32_t k = code < 0 ? (uint32_t)(-code) : (uint32_t)code;
    const char *known = "";
    if (code >= 0)
        known = "";
    else if (k < 20)
        known = text_runtime[k];
    else if (k < 30)
        known = text_registry[k - 20];
    else if (k < 40)
        known = text_dsp[k - 30];
    else if (k < 50)
        known = text_boot[k - 40];
    else if (k == 53) /* E_STATE of the protocol: an upload is open */
        known = "UPLOAD OPEN";
    else if (k >= 73 && k < 80)
        known = text_plan[k - 73];
    else if (k >= 83 && k < 88)
        known = text_live[k - 83];
    if (!known[0]) {
        t_s(t, "ERROR ");
        t_int(t, code);
    } else {
        t_s(t, known);
    }
}

/* The menu label of the pool (owner, name) as the runtime reports it, without the padding, or POOL for a pool with none: for "REFUSED FULL <name>". Walks the pages of dkrt_capacity. */
static void pool_name(txt *t, uint32_t owner, uint32_t name)
{
    DkrtPool pools[POOL_PAGE];
    uint32_t at = 0;
    for (;;) {
        uint32_t n = dkrt_capacity(pools, at, POOL_PAGE);
        if (n == 0)
            break;
        for (uint32_t k = 0; k < n; k++) {
            if (pools[k].owner != owner || pools[k].name != name || pools[k].label[0] == 0)
                continue;
            uint32_t len = 4;
            while (len > 0 && pools[k].label[len - 1] == ' ')
                len--;
            for (uint32_t i = 0; i < len; i++)
                t_c(t, (char)pools[k].label[i]);
            return;
        }
        at += n;
    }
    t_s(t, "POOL");
}

/* The text of a module's state and result at boot (the runtime's DkrtBootInfo.states, .results, .needs and .detail of that selection index):
   OK, LOADING (the DSP part is still going), UNLOADED (taken down at run time), REFUSED <reason> (the boot plan refused it; E_PLAN_FIT names the pool that is full by its label), NEEDS <module>
   when the load failed because a module it imports from is not in the image, or the code's text. A refusal has no "- " lead: the row is 23 characters. */
void result_text(txt *t, uint32_t state, int32_t code, const uint8_t *needs, const uint32_t *detail)
{
    if (state == DKRT_STATE_REFUSED) {
        t_s(t, "REFUSED ");
        if (code == DKRT_E_PLAN_FIT && detail[1] != 0) {
            t_s(t, "FULL ");
            pool_name(t, detail[0], detail[1]);
        } else {
            status_text(t, code);
        }
        return;
    }
    if (state == DKRT_STATE_UNLOADED) {
        t_s(t,
            "- UNLOADED"); /* taken down at run time: its result word is 0, which must not read OK */
        return;
    }
    t_s(t, "- ");
    if (code == 1)
        t_s(t, "LOADING");
    else if (code == 0)
        t_s(t, "OK");
    else if (code == DKRT_E_IMPORT && needs[0]) {
        t_s(t, "NEEDS ");
        t_needs(t, needs);
    } else
        status_text(t, code);
}

void safe_reason(txt *t, uint32_t reason)
{
    // a table, not an if chain: six dense values become a jump table, which is data in the code
    static const char *const why[7] = {"UNKNOWN",     "2 BAD BOOTS", "KEY HELD",   "REQUESTED",
                                       "DSP STOPPED", "CPU PANIC",   "READ FAILED"};
    _Static_assert(DKRT_SAFE_COUNTER == 1 && DKRT_SAFE_KEY == 2 && DKRT_SAFE_FLAG == 3 &&
                       DKRT_SAFE_DSP == 4 && DKRT_SAFE_PANIC == 5 && DKRT_SAFE_READ == 6,
                   "why[] follows the DKRT_SAFE_* values");
    t_s(t, reason < 7 ? why[reason] : why[0]);
}
