/* morph_knob: see morph_knob.h. */
#include "morph_knob.h"

#include <dk/platform/declaration.h>

#include "morph_blend.h"

morph morph_knob;

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "morph",
     .label = "MORPH",
     .short_label = "MORPH",
     .max = MORPH_END,
     .scope = DK_SCOPE_KIT,
     .arg = &morph_knob.value},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
