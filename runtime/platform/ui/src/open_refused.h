/* A call that opens something refused: say so once (open_refused.c). */
#ifndef DK_UI_OPEN_REFUSED_H
#define DK_UI_OPEN_REFUSED_H
#include <stdint.h>

/* The owner key of a refusal that names no owner (a view handle that no view has): told once for all of them. */
#define UI_REFUSED_UNKNOWN_OWNER ((uintptr_t)-1)

/* The call of kind `what` (UI_OPEN_* of refusals.h) from `owner` (its handle, `owner_of(ui)`) was refused with `reason` (the negative DK_E_* code it returned; 0 when a call that returns no code was
   refused for a reason it does not tell). The first refusal of each (owner, what) is logged as `UI_OPEN_REFUSED`; the next ones are not. Returns `reason`, so a caller can `return ui_open_refused(...)`. */
int32_t ui_open_refused(uintptr_t owner, uint32_t what, int32_t reason);

/* `owner` unloads: its refusals are forgotten. */
void ui_open_refused_drop_owner(uintptr_t owner);

#endif
