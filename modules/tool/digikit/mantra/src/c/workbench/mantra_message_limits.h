/* mantra_message_limits: stops the build when a message field cannot hold a declaration. */
#ifndef MANTRA_MESSAGE_LIMITS_H
#define MANTRA_MESSAGE_LIMITS_H
#include <stdint.h>

#include "generator_limits.h"
#include "workbench_queries.h"

/* A text size includes the final zero. */
static const mantra_Generator generator_message;
static const mantra_Param param_message;
static const mantra_Track track_message;
static const mantra_SetTrackRequest set_track_message;

_Static_assert(sizeof generator_message.name > GENERATOR_MAX_NAME, "Generator.name is too small");
_Static_assert(sizeof generator_message.label > GENERATOR_MAX_LABEL,
               "Generator.label is too small");
_Static_assert(sizeof generator_message.description > GENERATOR_MAX_DESCRIPTION,
               "Generator.description is too small");
_Static_assert(sizeof param_message.name > GENERATOR_MAX_NAME, "Param.name is too small");
_Static_assert(sizeof param_message.label > GENERATOR_MAX_LABEL, "Param.label is too small");
_Static_assert(sizeof param_message.choices[0] > GENERATOR_MAX_LABEL, "a choice is too small");
_Static_assert(sizeof track_message.generator > GENERATOR_MAX_NAME, "Track.generator is too small");
_Static_assert(sizeof set_track_message.generator > GENERATOR_MAX_NAME,
               "SetTrackRequest.generator is too small");

_Static_assert(sizeof param_message.choices / sizeof param_message.choices[0] >=
                   GENERATOR_MAX_CHOICES,
               "Param.choices holds too few");
_Static_assert(sizeof track_message.values / sizeof(int32_t) >= GENERATOR_MAX_PARAMS,
               "Track.values holds too few");
_Static_assert(sizeof set_track_message.values / sizeof(int32_t) >= GENERATOR_MAX_PARAMS,
               "SetTrackRequest.values holds too few");

#endif
