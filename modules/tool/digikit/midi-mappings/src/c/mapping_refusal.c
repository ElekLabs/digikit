/* mapping_refusal: see mapping_refusal.h. */
#include "mapping_refusal.h"

#include <dk/core/status.h>

mapping_refusal mapping_refusal_of(int32_t status)
{
    static const struct {
        int32_t status;
        mapping_refusal refusal;
    } reasons[] = {{DK_E_STATE, MAPPING_REFUSAL_NO_PAGE},
                   {DK_E_RANGE, MAPPING_REFUSAL_TRACK},
                   {DK_E_NOT_FOUND, MAPPING_REFUSAL_NO_PARAMETER},
                   {DK_E_UNMAPPABLE, MAPPING_REFUSAL_UNMAPPABLE},
                   {DK_E_TABLE_FULL, MAPPING_REFUSAL_LIST_FULL},
                   {DK_E_SET_NO_PROJECT, MAPPING_REFUSAL_NO_PROJECT},
                   {DK_E_BUSY, MAPPING_REFUSAL_BUSY},
                   {DK_E_RUNTIME, MAPPING_REFUSAL_UPDATE_DIGIKIT},
                   {DK_E_CHANGED, MAPPING_REFUSAL_CHANGED},
                   {DK_E_EXISTS, MAPPING_REFUSAL_EXISTS},
                   {DK_E_CONTRACT, MAPPING_REFUSAL_SOURCE}};
    if (status >= 0)
        return MAPPING_REFUSAL_NONE;
    for (uint32_t i = 0; i < sizeof reasons / sizeof reasons[0]; i++)
        if (reasons[i].status == status)
            return reasons[i].refusal;
    return MAPPING_REFUSAL_NOT_SAVED;
}

const char *mapping_refusal_text(mapping_refusal refusal)
{
    static const char *const words[] = {
        [MAPPING_REFUSAL_NONE] = "",
        [MAPPING_REFUSAL_NO_PAGE] = "NO PARAMETER PAGE",
        [MAPPING_REFUSAL_TRACK] = "CANNOT MAP TRACK",
        [MAPPING_REFUSAL_NO_PARAMETER] = "NO PARAMETER HERE",
        [MAPPING_REFUSAL_UNMAPPABLE] = "KNOB CANNOT BE MAPPED",
        [MAPPING_REFUSAL_LIST_FULL] = "LIST FULL",
        [MAPPING_REFUSAL_NO_PROJECT] = "NO PROJECT",
        [MAPPING_REFUSAL_BUSY] = "TRY AGAIN",
        [MAPPING_REFUSAL_UPDATE_DIGIKIT] = "UPDATE DIGIKIT",
        [MAPPING_REFUSAL_NOT_SAVED] = "NOT SAVED",
        [MAPPING_REFUSAL_CHANGED] = "MAPPING CHANGED",
        [MAPPING_REFUSAL_EXISTS] = "ALREADY MAPPED",
        [MAPPING_REFUSAL_SOURCE] = "CANNOT MAP CONTROL",
    };
    return words[refusal];
}
