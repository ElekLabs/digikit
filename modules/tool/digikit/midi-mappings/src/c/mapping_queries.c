/* The handlers of the queries in workbench/midi_mappings.proto. They hold no state and no rule: the mappings and LEARN are the midi service's, the names and the state of
 * a mapping are those of the page on the device (mapping_info), and so are the reasons of a refusal (mapping_refusal). All run in the UI task. */
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/core/text.h>
#include <dk/platform/midi.h>

#include "learn_view.h"
#include "mapping_info.h"
#include "mapping_list.h"
#include "mapping_refusal.h"
#include "workbench_queries.h"

/* a page is what the reply's array holds */
#define PAGE (sizeof((mappings_ListReply *)0)->mappings / sizeof(mappings_Mapping))

_Static_assert((int)MAPPING_WORKS == MAPPINGS_State_STATE_WORKS &&
                   (int)MAPPING_NOT_LOADED == MAPPINGS_State_STATE_MODULE_NOT_LOADED &&
                   (int)MAPPING_OTHER_MACHINE == MAPPINGS_State_STATE_OTHER_MACHINE &&
                   (int)MAPPING_UNUSABLE == MAPPINGS_State_STATE_UNUSABLE,
               "mapping_state follows the enum State");
_Static_assert((int)MAPPING_REFUSAL_NONE == MAPPINGS_Refusal_REFUSAL_NONE &&
                   (int)MAPPING_REFUSAL_NO_PAGE == MAPPINGS_Refusal_REFUSAL_NO_PAGE &&
                   (int)MAPPING_REFUSAL_TRACK == MAPPINGS_Refusal_REFUSAL_TRACK &&
                   (int)MAPPING_REFUSAL_NO_PARAMETER == MAPPINGS_Refusal_REFUSAL_NO_PARAMETER &&
                   (int)MAPPING_REFUSAL_UNMAPPABLE == MAPPINGS_Refusal_REFUSAL_UNMAPPABLE &&
                   (int)MAPPING_REFUSAL_LIST_FULL == MAPPINGS_Refusal_REFUSAL_LIST_FULL &&
                   (int)MAPPING_REFUSAL_NO_PROJECT == MAPPINGS_Refusal_REFUSAL_NO_PROJECT &&
                   (int)MAPPING_REFUSAL_BUSY == MAPPINGS_Refusal_REFUSAL_BUSY &&
                   (int)MAPPING_REFUSAL_UPDATE_DIGIKIT == MAPPINGS_Refusal_REFUSAL_UPDATE_DIGIKIT &&
                   (int)MAPPING_REFUSAL_NOT_SAVED == MAPPINGS_Refusal_REFUSAL_NOT_SAVED &&
                   (int)MAPPING_REFUSAL_CHANGED == MAPPINGS_Refusal_REFUSAL_CHANGED,
               "mapping_refusal follows the enum Refusal");
_Static_assert(DK_MIDI_LEARN_OFF == MAPPINGS_Stage_STAGE_OFF &&
                   DK_MIDI_LEARN_KNOB == MAPPINGS_Stage_STAGE_KNOB &&
                   DK_MIDI_LEARN_CONTROL == MAPPINGS_Stage_STAGE_CONTROL,
               "the stages of LEARN follow the enum Stage");

/* A name into a text field of a reply; returns its length. */
static uint32_t text(char *out, uint32_t capacity, const char *name)
{
    dk_text_copy(out, capacity, name);
    return dk_text_len(out);
}

int32_t mappings_list(dk_module_ctx *ctx, const mappings_ListRequest *request,
                      mappings_ListReply *reply)
{
    (void)ctx;
    dk_midi_row rows[PAGE + 1]; /* one more says whether there is a next page */
    const int32_t n =
        request->first < MAPPING_SLOTS ? dk_midi_list(request->first, rows, PAGE + 1) : 0;
    if (n < 0)
        return n;
    const uint32_t count = n > (int32_t)PAGE ? PAGE : (uint32_t)n;
    for (uint32_t i = 0; i < count; i++) {
        const dk_midi_mapping *m = &rows[i].mapping;
        mappings_Mapping *out = &reply->mappings[i];
        mapping_info info;
        mapping_info_read(&rows[i], &info);
        out->slot = rows[i].slot;
        out->has_knob = 1;
        out->knob.target = m->target;
        out->knob.code = m->code;
        out->knob.module = m->param.module;
        out->knob.item = m->param.item;
        out->track = dk_midi_track(m);
        out->name_len = text(out->name, sizeof out->name, info.name);
        out->owner_len = text(out->owner, sizeof out->owner, info.owner);
        out->state = (int32_t)info.state;
        out->number = m->number;
        out->channel = dk_midi_channel(m);
        out->from = m->from;
        out->to = m->to;
    }
    reply->mappings_count = count;
    reply->next = n > (int32_t)PAGE ? rows[PAGE].slot : 0;
    reply->revision = dk_midi_revision();
    return 0;
}

/* The mapping in `slot`: 1 and `*out`, 0 for an empty slot, or a negative status. */
static int32_t in_slot(uint32_t slot, dk_midi_row *out)
{
    if (slot >= MAPPING_SLOTS)
        return DK_E_RANGE;
    const int32_t n = dk_midi_list(slot, out, 1);
    return n <= 0 ? n : out->slot == slot;
}

static int is_knob(const dk_midi_mapping *m, const mappings_Knob *knob)
{
    return m->target == knob->target && m->code == knob->code && m->param.module == knob->module &&
           m->param.item == knob->item;
}

int32_t mappings_change(dk_module_ctx *ctx, const mappings_ChangeRequest *request,
                        mappings_WriteReply *reply)
{
    (void)ctx;
    if (request->number > 127 || request->channel > 15 || request->from > 255 || request->to > 255)
        return DK_E_RANGE;
    dk_midi_row row;
    const int32_t found = in_slot(request->slot, &row);
    if (found < 0)
        reply->refusal = (int32_t)mapping_refusal_of(found);
    else if (!found || !is_knob(&row.mapping, &request->knob))
        reply->refusal = MAPPINGS_Refusal_REFUSAL_CHANGED;
    else {
        dk_midi_mapping m = row.mapping;
        m.number = (uint16_t)request->number;
        m.source = dk_midi_source(DK_MIDI_CC, request->channel);
        m.from = (uint8_t)request->from;
        m.to = (uint8_t)request->to;
        reply->refusal = (int32_t)mapping_refusal_of(dk_midi_save(&m, request->slot));
    }
    return 0;
}

int32_t mappings_delete(dk_module_ctx *ctx, const mappings_DeleteRequest *request,
                        mappings_WriteReply *reply)
{
    (void)ctx;
    dk_midi_row row;
    const int32_t found = in_slot(request->slot, &row);
    if (found < 0)
        reply->refusal = (int32_t)mapping_refusal_of(found);
    else if (found && !is_knob(&row.mapping, &request->knob))
        reply->refusal = MAPPINGS_Refusal_REFUSAL_CHANGED;
    else if (found)
        reply->refusal = (int32_t)mapping_refusal_of(dk_midi_delete(request->slot));
    return 0;
}

int32_t mappings_learn_start(dk_module_ctx *ctx, const mappings_LearnStartRequest *request,
                             mappings_WriteReply *reply)
{
    (void)ctx;
    (void)request;
    reply->refusal = (int32_t)mapping_refusal_of(learn_view_start());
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
    reply->track = dk_midi_track(&state.mapping);
    if (dk_midi_target_kind(&state.mapping) != 0) {
        mapping_info info;
        mapping_info_name(&state.mapping, &info);
        reply->name_len = text(reply->name, sizeof reply->name, info.name);
        reply->owner_len = text(reply->owner, sizeof reply->owner, info.owner);
    }
    return 0;
}
