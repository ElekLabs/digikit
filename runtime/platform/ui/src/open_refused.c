/* Refusals that are told once (open_refused.h). */
#include <dk/shared/imports.h>
#include <dk/shared/log_kinds.h>
#include "open_refused.h"
#include "refusals.h"

static ui_refusals g_refusals;

int32_t ui_open_refused(uintptr_t owner, uint32_t what, int32_t reason)
{
    if (ui_refusals_first(&g_refusals, owner, what)) {
        uint32_t args[5] = {(uint32_t)owner, what, (uint32_t)reason, 0, 0};
        dk_log_event(DK_LOG_UI_OPEN_REFUSED, DK_LOG_F_KEEP, args);
    }
    return reason;
}

void ui_open_refused_drop_owner(uintptr_t owner)
{
    ui_refusals_drop_owner(&g_refusals, owner);
}
