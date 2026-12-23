/* The refusals told already (refusals.h). Pure logic. */
#include "refusals.h"

int ui_refusals_first(ui_refusals *t, uintptr_t owner, uint32_t kind)
{
    uint32_t i;
    uint8_t bit;
    if (!owner || kind < UI_OPEN_VIEW || kind > UI_OPEN_TEXT_PAGE)
        return 0;
    bit = (uint8_t)(1u << kind);
    for (i = 0; i < UI_REFUSAL_OWNERS; i++) {
        if (t->owner[i] != owner)
            continue;
        if (t->kinds[i] & bit)
            return 0;
        t->kinds[i] |= bit;
        return 1;
    }
    for (i = 0; i < UI_REFUSAL_OWNERS; i++)
        if (!t->owner[i])
            break;
    if (i == UI_REFUSAL_OWNERS) {
        i = t->next;
        t->next = (uint8_t)((t->next + 1) % UI_REFUSAL_OWNERS);
    }
    t->owner[i] = owner;
    t->kinds[i] = bit;
    return 1;
}

void ui_refusals_drop_owner(ui_refusals *t, uintptr_t owner)
{
    for (uint32_t i = 0; i < UI_REFUSAL_OWNERS; i++)
        if (t->owner[i] == owner) {
            t->owner[i] = 0;
            t->kinds[i] = 0;
        }
}
