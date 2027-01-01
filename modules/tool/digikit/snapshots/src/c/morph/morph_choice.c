/* morph_choice: see morph_choice.h. */
#include "morph_choice.h"

int morph_is_choice(const snapshots_calls *calls, dk_param_id id)
{
    dk_param_info_t info;
    return calls->info(id, &info) == 0 && (info.flags & DK_PARAM_INFO_CHOICE) != 0;
}
