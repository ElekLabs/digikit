/* Host test of the refusals that core/ui tells (src/open_refused.h over src/refusals.h, the same sources core/ui links): the entry that logs, as a module's call meets it. */
#include <stdint.h>
#include "../../../src/open_refused.h"
#include "../../../src/refusals.h"

/* ui_open_refused of `owner` for call `what` with `reason`. */
int32_t refuse(uintptr_t owner, uint32_t what, int32_t reason)
{
    return ui_open_refused(owner, what, reason);
}

void refusal_unload(uintptr_t owner)
{
    ui_open_refused_drop_owner(owner);
}
