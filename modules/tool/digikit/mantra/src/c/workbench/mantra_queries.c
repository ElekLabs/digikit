/* mantra_queries: answers the queries of workbench/mantra.proto, in the UI task. */
#include <dk/core/module.h>

#include "../generator/script_reader.h"
#include "../generator/script_store.h"
#include "../mantra.h"
#include "../settings/track_settings.h"
#include "mantra_message_limits.h"
#include "workbench_queries.h"

#define TRACKS_PER_PAGE 8u /* the max_count of GetTracksReply.tracks */
/* The max_len of GetScriptReply.data */
#define SCRIPT_PIECE sizeof((mantra_GetScriptReply *)0)->data

/* Returns 0 when `text` does not fit. */
static int put_text(char *out, uint32_t size, uint32_t *len, const char *text)
{
    uint32_t n = 0;
    for (; text[n]; ++n) {
        if (n + 1u >= size)
            return 0;
        out[n] = text[n];
    }
    out[n] = 0;
    *len = n;
    return 1;
}

static int put_label(char *out, uint32_t size, uint32_t *len, const char *name)
{
    if (!put_text(out, size, len, name))
        return 0;
    mantra_script_label(name, out, size);
    return 1;
}

int32_t mantra_get_generator(dk_module_ctx *ctx, const mantra_GetGeneratorRequest *request,
                             mantra_GetGeneratorReply *reply)
{
    (void)ctx;
    reply->total = script_store_count();
    const mantra_script *g = script_store_at(request->index);
    if (!g)
        return 0;
    mantra_Generator *out = &reply->generator;
    if (!put_text(out->name, sizeof out->name, &out->name_len, g->name) ||
        !put_label(out->label, sizeof out->label, &out->label_len, g->name) ||
        !put_text(out->description, sizeof out->description, &out->description_len,
                  g->declared.description))
        return DK_E_RANGE;
    out->param_count = g->declared.param_count;
    out->script_hash = g->script_hash;
    reply->has_generator = 1;
    reply->found = 1;
    return 0;
}

/* The kinds of mantra.proto. */
static uint32_t kind_of(const script_vm_param *p)
{
    if (p->choice_count)
        return 1;
    return p->max == SCRIPT_VM_LENGTH_BOUND ? 2 : 0;
}

int32_t mantra_get_param(dk_module_ctx *ctx, const mantra_GetParamRequest *request,
                         mantra_GetParamReply *reply)
{
    (void)ctx;
    const mantra_script *g = script_store_at(request->generator);
    if (!g || request->param >= g->declared.param_count)
        return 0;
    const script_vm_param *p = &g->declared.params[request->param];
    mantra_Param *out = &reply->param;
    if (!put_text(out->name, sizeof out->name, &out->name_len, p->name) ||
        !put_label(out->label, sizeof out->label, &out->label_len, p->name))
        return DK_E_RANGE;
    out->kind = kind_of(p);
    out->min = p->min;
    out->max = mantra_script_param_max(p);
    out->default_value = p->default_value;
    for (uint32_t i = 0; i < p->choice_count; ++i) {
        if (!put_text(out->choices[i], sizeof out->choices[i], &out->choices_len[i],
                      mantra_script_param_choice(p, i)))
            return DK_E_RANGE;
    }
    out->choices_count = p->choice_count;
    reply->has_param = 1;
    reply->found = 1;
    return 0;
}

int32_t mantra_get_script(dk_module_ctx *ctx, const mantra_GetScriptRequest *request,
                          mantra_GetScriptReply *reply)
{
    (void)ctx;
    const mantra_script *g = script_store_at(request->index);
    if (!g || request->offset > g->len)
        return 0;
    uint32_t n = 0;
    for (; n < SCRIPT_PIECE && request->offset + n < g->len; ++n)
        reply->data[n] = g->bytes[request->offset + n];
    reply->data_len = n;
    reply->script_hash = g->script_hash;
    reply->size = g->len;
    reply->found = 1;
    return 0;
}

static int32_t put_track(mantra_Track *out, uint32_t track)
{
    track_setting s;
    track_settings_read(track, &s);
    out->track = track;
    out->on = (uint8_t)s.on;
    out->gone = (uint8_t)s.gone;
    out->revision = track_settings_track_revision(track);
    if (s.generator) {
        if (!put_text(out->generator, sizeof out->generator, &out->generator_len,
                      s.generator->name))
            return DK_E_RANGE;
        for (uint32_t i = 0; i < s.generator->declared.param_count; ++i)
            out->values[i] = s.values[i];
        out->values_count = s.generator->declared.param_count;
    }
    return DK_OK;
}

int32_t mantra_get_tracks(dk_module_ctx *ctx, const mantra_GetTracksRequest *request,
                          mantra_GetTracksReply *reply)
{
    (void)ctx;
    const uint32_t total = mantra_voice_track_count();
    reply->revision = track_settings_revision();
    reply->total = total;
    uint32_t n = 0;
    for (uint32_t t = request->first_track; t < total && n < TRACKS_PER_PAGE; ++t) {
        const int32_t r = put_track(&reply->tracks[n++], t);
        if (r != DK_OK)
            return r;
    }
    reply->tracks_count = n;
    reply->next = request->first_track + n < total ? request->first_track + n : 0;
    return 0;
}

/* A request with no generator only switches the track, as a missing generator needs.
 * A value for a param that the script lacks is ignored. */
static int32_t apply_set(const mantra_SetTrackRequest *request, track_set_result *result)
{
    if (request->generator_len == 0)
        return track_settings_set_on(request->track, request->on, request->revision, result);
    const mantra_script *g = script_store_find_name(request->generator);
    int32_t values[SCRIPT_PARAMS_MAX] = {0};
    uint32_t given = 0;
    for (uint32_t i = 0; g && i < request->values_count; ++i) {
        const uint32_t p = mantra_script_param_index(g, request->values[i].name);
        if (p < SCRIPT_PARAMS_MAX) {
            values[p] = (int32_t)request->values[i].value;
            given |= 1u << p;
        }
    }
    return track_settings_set(request->track, request->on, g, values, given, request->revision,
                              result);
}

int32_t mantra_set_track(dk_module_ctx *ctx, const mantra_SetTrackRequest *request,
                         mantra_SetTrackReply *reply)
{
    (void)ctx;
    track_set_result result;
    int32_t r = apply_set(request, &result);
    if (r != DK_OK)
        return r;
    reply->changed = result == TRACK_SET_STALE;
    reply->revision = track_settings_revision();
    r = put_track(&reply->track, request->track);
    if (r != DK_OK)
        return r;
    reply->has_track = 1;
    mantra_sync();
    return 0;
}

int32_t mantra_get_state(dk_module_ctx *ctx, const mantra_GetStateRequest *request,
                         mantra_GetStateReply *reply)
{
    (void)ctx;
    (void)request;
    reply->revision = track_settings_revision();
    reply->scripts_revision = script_reader_revision();
    reply->scripts_reading = script_reader_state();
    reply->taken = mantra_taken_tracks();
    uint32_t n = 0;
    for (uint32_t t = 0; t < mantra_voice_track_count(); ++t) {
        if (!(mantra_active_tracks() >> t & 1u))
            continue;
        mantra_Driven *out = &reply->driven[n++];
        out->track = t;
        out->steps_known = (uint8_t)mantra_current_steps(t, &out->pass, out->mask);
        out->mask_len = GENERATOR_MASK_BYTES;
        out->script_hash = mantra_current_script(t);
    }
    reply->driven_count = n;
    return 0;
}

int32_t mantra_load_scripts(dk_module_ctx *ctx, const mantra_LoadScriptsRequest *request,
                            mantra_LoadScriptsReply *reply)
{
    (void)ctx;
    (void)request;
    (void)reply;
    script_reader_request();
    return 0;
}

int32_t mantra_get_trigs(dk_module_ctx *ctx, const mantra_GetTrigsRequest *request,
                         mantra_GetTrigsReply *reply)
{
    (void)ctx;
    (void)request;
    const uint32_t total = mantra_voice_track_count();
    for (uint32_t t = 0; t < total; ++t) {
        mantra_TrackTrigs *out = &reply->tracks[t];
        out->steps_len = mantra_voice_track_trigs(t, out->steps) ? GENERATOR_MASK_BYTES : 0;
        out->length = mantra_voice_track_length(t);
    }
    reply->tracks_count = total;
    return 0;
}

/* Not used (mantra.proto). */
int32_t mantra_preview(dk_module_ctx *ctx, const mantra_PreviewRequest *request,
                       mantra_PreviewReply *reply)
{
    (void)ctx;
    (void)request;
    (void)reply;
    return 0;
}
