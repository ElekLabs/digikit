/* The handlers of the queries in workbench/mantra.proto: they map the generators table, the track settings and
 * the state of mantra.c to the generated messages and back, cutting nothing. The decisions are in
 * track_settings.c and mantra.c. All run in the UI task, where a settings write is allowed. */
#include <dk/core/module.h>

#include "generators.h"
#include "mantra.h"
#include "mantra_message_limits.h"
#include "track_settings.h"
#include "workbench_queries.h"

#define TRACKS_PER_PAGE 8u /* the max_count of GetTracksReply.tracks */

/* Copies `text` into the string field `out` of `size` bytes (the zero included) and its length to `*len`.
 * 0 when it does not fit; nothing is cut. A declaration patchkit accepted always fits. */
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

int32_t mantra_get_generator(dk_module_ctx *ctx, const mantra_GetGeneratorRequest *request,
                             mantra_GetGeneratorReply *reply)
{
    (void)ctx;
    reply->total = dk_generators_count;
    if (request->index >= dk_generators_count)
        return 0;
    const dk_generator_info *g = &dk_generators[request->index];
    mantra_Generator *out = &reply->generator;
    if (!put_text(out->name, sizeof out->name, &out->name_len, g->name) ||
        !put_text(out->label, sizeof out->label, &out->label_len, g->label) ||
        !put_text(out->description, sizeof out->description, &out->description_len, g->description))
        return DK_E_RANGE;
    out->param_count = g->param_count;
    reply->has_generator = 1;
    reply->found = 1;
    return 0;
}

int32_t mantra_get_param(dk_module_ctx *ctx, const mantra_GetParamRequest *request,
                         mantra_GetParamReply *reply)
{
    (void)ctx;
    if (request->generator >= dk_generators_count ||
        request->param >= dk_generators[request->generator].param_count)
        return 0;
    const dk_generator_param *p = &dk_generators[request->generator].params[request->param];
    mantra_Param *out = &reply->param;
    if (p->choice_count > GENERATOR_MAX_CHOICES ||
        !put_text(out->name, sizeof out->name, &out->name_len, p->name) ||
        !put_text(out->label, sizeof out->label, &out->label_len, p->label))
        return DK_E_RANGE;
    out->kind = p->kind;
    out->min = p->min;
    out->max = p->max;
    out->default_value = p->default_value;
    for (uint32_t i = 0; i < p->choice_count; ++i) {
        if (!put_text(out->choices[i], sizeof out->choices[i], &out->choices_len[i], p->choices[i]))
            return DK_E_RANGE;
    }
    out->choices_count = p->choice_count;
    reply->has_param = 1;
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
        for (uint32_t i = 0; i < s.generator->param_count; ++i)
            out->values[i] = s.values[i];
        out->values_count = s.generator->param_count;
    }
    return DK_OK;
}

int32_t mantra_get_tracks(dk_module_ctx *ctx, const mantra_GetTracksRequest *request,
                          mantra_GetTracksReply *reply)
{
    (void)ctx;
    const uint32_t total = mantra_track_count();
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

/* A request that names no generator only turns the track on or off: the way for a track whose generator is
 * gone. */
static int32_t apply_set(const mantra_SetTrackRequest *request, track_set_result *result)
{
    if (request->generator_len == 0)
        return track_settings_set_on(request->track, request->on, request->revision, result);
    return track_settings_set(request->track, request->on, generators_find_name(request->generator),
                              request->values, request->values_count, request->revision, result);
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
    /* The mask of the next pass is made from the settings: publish it again now. */
    mantra_sync();
    return 0;
}

int32_t mantra_get_state(dk_module_ctx *ctx, const mantra_GetStateRequest *request,
                         mantra_GetStateReply *reply)
{
    (void)ctx;
    (void)request;
    reply->revision = track_settings_revision();
    reply->blocked = mantra_blocked();
    uint32_t n = 0;
    for (uint32_t t = 0; t < mantra_track_count(); ++t) {
        if (!(mantra_driven() >> t & 1u))
            continue;
        mantra_Driven *out = &reply->driven[n++];
        out->track = t;
        out->heard = (uint8_t)mantra_now(t, &out->pass, out->mask);
        out->mask_len = GENERATOR_MASK_BYTES;
        out->length = mantra_length(t);
    }
    reply->driven_count = n;
    return 0;
}

int32_t mantra_preview(dk_module_ctx *ctx, const mantra_PreviewRequest *request,
                       mantra_PreviewReply *reply)
{
    (void)ctx;
    const uint32_t passes = request->passes;
    int32_t r = mantra_preview_masks(request->track, passes, &reply->first_pass, &reply->length,
                                     reply->masks[0].steps, sizeof reply->masks[0]);
    if (r == DK_E_NOT_FOUND || r == DK_E_BUSY)
        return 0; /* nothing to show: `available` stays false; the length is there if the sequencer gave one */
    if (r != DK_OK)
        return r;
    for (uint32_t i = 0; i < passes; ++i)
        reply->masks[i].steps_len = GENERATOR_MASK_BYTES;
    reply->masks_count = passes;
    reply->available = 1;
    return 0;
}
