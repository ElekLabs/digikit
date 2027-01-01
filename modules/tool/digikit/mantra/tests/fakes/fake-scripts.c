/* The fake shipped scripts: the names and params of mantra's. */
#include "fake-scripts.h"

static const script_vm_description gravity = {
    .param_count = 2,
    .description = "Beat weight.",
    .params = {{"density", "", 0, 0, SCRIPT_VM_LENGTH_BOUND, 4},
               {"map", "Four on the floor\0Offbeat-led\0Broken", 3, 0, 2, 0}},
};
static const script_vm_description spiral = {
    .param_count = 2,
    .description = "Golden-ratio hits.",
    .params = {{"density", "", 0, 0, SCRIPT_VM_LENGTH_BOUND, 4}, {"offset", "", 0, 0, 127, 0}},
};
static const script_vm_description wander = {
    .param_count = 4,
    .reads_trigs = 1,
    .description = "Plays your trigs.",
    .params = {{"hits", "", 0, 0, SCRIPT_VM_LENGTH_BOUND, 8},
               {"change", "", 0, 0, 100, 25},
               {"loop", "", 0, 0, 16, 0},
               {"variation", "", 0, 0, 127, 0}},
};

const script_vm_description *const fake_declarations[] = {&gravity, &spiral, &wander};
const uint32_t fake_declaration_count = 3;

static const uint8_t files[3] = {0, 1, 2};
const shipped_script shipped_scripts[] = {
    {"gravity", &files[0], 1}, {"spiral", &files[1], 1}, {"wander", &files[2], 1}};
_Static_assert(SHIPPED_SCRIPTS_COUNT == 3u, "a fake for each shipped script");
