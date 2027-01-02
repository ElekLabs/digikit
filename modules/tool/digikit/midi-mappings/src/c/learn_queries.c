/* The handlers of the queries of LEARN in workbench/midi_mappings.proto: LearnStart, LearnStop and Learn. LEARN is the midi service's; its screen on the device is
 * started and stopped as the page there does it. All run in the UI task. */
#include <dk/core/module.h>
#include <dk/platform/midi.h>

#include "learn_view.h"
#include "mappings_view.h"
#include "mapping_info.h"
#include "mapping_refusal.h"
#include "query_names.h"
#include "workbench_queries.h"

_Static_assert(DK_MIDI_LEARN_OFF == MAPPINGS_Stage_STAGE_OFF &&
                   DK_MIDI_LEARN_KNOB == MAPPINGS_Stage_STAGE_KNOB &&
                   DK_MIDI_LEARN_CONTROL == MAPPINGS_Stage_STAGE_CONTROL,
               "the stages of LEARN follow the enum Stage");

int32_t mappings_learn_start(dk_module_ctx *ctx, const mappings_LearnStartRequest *request,
                             mappings_WriteReply *reply)
{
    (void)ctx;
    (void)request;
    reply->refusal = (int32_t)mapping_refusal_of(mappings_view_learn());
    return 0;
}

int32_t mappings_learn_stop(dk_module_ctx *ctx, const mappings_LearnStopRequest *request,
                            mappings_WriteReply *reply)
{
    (void)ctx;
    (void)request;
    reply->refusal = (int32_t)mapping_refusal_of(learn_view_stop());
    return 0;
}

int32_t mappings_learn(dk_module_ctx *ctx, const mappings_LearnRequest *request,
                       mappings_LearnReply *reply)
{
    (void)ctx;
    (void)request;
    dk_midi_learn state;
    const int32_t r = dk_midi_learn_state(&state);
    if (r != 0)
        return r;
    reply->stage = state.stage;
    reply->refusal = (int32_t)mapping_refusal_of(state.reason);
    reply->saved = state.slot != DK_MIDI_NO_SLOT;
    reply->number = state.mapping.number;
    reply->source = state.mapping.source;
    reply->track = dk_midi_track(&state.mapping);
    reply->target = state.mapping.target;
    reply->fx_track = dk_device_track_count();
    if (dk_midi_target_kind(&state.mapping) != 0) {
        mapping_info info;
        mapping_info_name(&state.mapping, query_actions(), &info);
        reply->name_len = query_text(reply->name, sizeof reply->name, info.name);
    }
    return 0;
}
