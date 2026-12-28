/* save_refusal: see save_refusal.h. */
#include "save_refusal.h"

#include <dk/core/status.h>

uint32_t save_refusal(int32_t status)
{
    static const struct {
        int32_t status;
        uint32_t refusal;
    } reasons[] = {{DK_E_SET_NO_PROJECT, SAVE_REFUSAL_NO_PROJECT},
                   {DK_E_SET_FULL, SAVE_REFUSAL_NO_ROOM},
                   {DK_E_NOT_FOUND, SAVE_REFUSAL_MODULE_GONE},
                   {DK_E_RUNTIME, SAVE_REFUSAL_UPDATE_DIGIKIT},
                   {DK_E_TABLE_FULL, SAVE_REFUSAL_SHORTCUTS_FULL},
                   {DK_E_SET_OFF, SAVE_REFUSAL_CARD_ERROR},
                   {DK_E_SET_PARTIAL, SAVE_REFUSAL_NOT_IN_THIS_PROJECT},
                   {DK_E_CONTRACT, SAVE_REFUSAL_WRONG_KEYS}};
    for (uint32_t i = 0; i < sizeof reasons / sizeof reasons[0]; i++)
        if (reasons[i].status == status)
            return reasons[i].refusal;
    return SAVE_REFUSAL_TRY_AGAIN;
}
