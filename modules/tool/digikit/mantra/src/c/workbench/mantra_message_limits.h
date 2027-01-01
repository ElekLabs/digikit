/* mantra_message_limits: stops the build when a message field cannot hold a declaration. */
#ifndef MANTRA_MESSAGE_LIMITS_H
#define MANTRA_MESSAGE_LIMITS_H
#include <stdint.h>

#include "../generator/script_name.h"
#include "../generator/script_vm.h"
#include "workbench_queries.h"

/* A text size includes the final zero. */
static const mantra_Generator generator_message;
static const mantra_Param param_message;
static const mantra_Track track_message;
static const mantra_SetTrackRequest set_track_message;

_Static_assert(sizeof generator_message.name > SCRIPT_TEXT_MAX, "Generator.name is too small");
_Static_assert(sizeof generator_message.label > SCRIPT_TEXT_MAX, "Generator.label is too small");
_Static_assert(sizeof generator_message.description > SCRIPT_DESCRIPTION_MAX,
               "Generator.description is too small");
_Static_assert(sizeof param_message.name > SCRIPT_TEXT_MAX, "Param.name is too small");
_Static_assert(sizeof param_message.label > SCRIPT_TEXT_MAX, "Param.label is too small");
_Static_assert(sizeof param_message.choices[0] > SCRIPT_TEXT_MAX, "a choice is too small");
_Static_assert(sizeof track_message.generator > SCRIPT_TEXT_MAX, "Track.generator is too small");
_Static_assert(sizeof set_track_message.generator > SCRIPT_NAME_MAX,
               "SetTrackRequest.generator is too small");
_Static_assert(sizeof set_track_message.values[0].name > SCRIPT_PARAM_NAME_MAX,
               "ParamValue.name is too small");

_Static_assert(sizeof param_message.choices / sizeof param_message.choices[0] >= SCRIPT_CHOICES_MAX,
               "Param.choices holds too few");
_Static_assert(sizeof track_message.values / sizeof(int32_t) >= SCRIPT_PARAMS_MAX,
               "Track.values holds too few");
_Static_assert(sizeof set_track_message.values / sizeof set_track_message.values[0] >=
                   SCRIPT_PARAMS_MAX,
               "SetTrackRequest.values holds too few");

#endif
