/* Module code runs as its module (owner_call.h): the owner key of core/ui mapped to the runtime's record index. */
#include "dk_ui_core.h"
#include "dkrt.h"
#include "owner_call.h"

/* A token that no dkrt_owner_enter gives (it returns a source and phase in 16 bits): nothing was entered. */
#define UI_NO_OWNER 0xffffffffu

uint32_t ui_owner_enter(uintptr_t owner)
{
    if (!owner || owner == (uintptr_t)dk_ui_core_handle())
        return UI_NO_OWNER;
    return dkrt_owner_enter((uint32_t)owner - 1);
}

void ui_owner_leave(uint32_t token)
{
    if (token != UI_NO_OWNER)
        dkrt_owner_leave(token);
}
