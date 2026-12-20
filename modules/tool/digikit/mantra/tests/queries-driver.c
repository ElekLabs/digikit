/* Host driver for the handlers of the Workbench queries of digikit/mantra (mantra_queries.c): they map the generators table, the track settings and the state of mantra.c to the generated structs and back. It runs them over the fake
 * byte store (fake-settings.h) and the fake sequencer (fake-sequencer.h) with the module's own C: paging of GetTracks and its `next`, GetGenerator past the end, SetTrack written, the same again, changed against a stale revision,
 * an index out of range, a short value list, a request that names no generator, GetState and Preview. Aborts on the first failed check. */
#include "fake-settings.h"

#include "../src/c/generators.h"
#include "../src/c/mantra.h"
#include "../src/c/track_settings.h"

#define TRACKS 16u

#include "fake-sequencer.h"

#include "workbench_queries.h"

int32_t mantra_get_generator(dk_module_ctx *ctx, const mantra_GetGeneratorRequest *request,
                             mantra_GetGeneratorReply *reply);
int32_t mantra_get_param(dk_module_ctx *ctx, const mantra_GetParamRequest *request,
                         mantra_GetParamReply *reply);
int32_t mantra_get_tracks(dk_module_ctx *ctx, const mantra_GetTracksRequest *request,
                          mantra_GetTracksReply *reply);
int32_t mantra_set_track(dk_module_ctx *ctx, const mantra_SetTrackRequest *request,
                         mantra_SetTrackReply *reply);
int32_t mantra_get_state(dk_module_ctx *ctx, const mantra_GetStateRequest *request,
                         mantra_GetStateReply *reply);
int32_t mantra_preview(dk_module_ctx *ctx, const mantra_PreviewRequest *request,
                       mantra_PreviewReply *reply);

static dk_module_ctx *const ctx = (dk_module_ctx *)1;

static void begin(void)
{
    fake_settings_reset();
    track_settings_init(&fake_settings, TRACKS);
    track_result = 0;
    track_steps = 16;
    owned = claims = releases = mask_calls = 0;
    owner_other = 0;
    claim_result = 0;
    logs = 0;
    position_result = 0;
    position_step = 0;
    page_result = 0;
    assert(mantra_start(ctx) == DK_OK);
}

static void set_name(char *out, uint32_t *len, const char *name)
{
    *len = (uint32_t)strlen(name);
    strcpy(out, name);
}

/* SetTrack as the page sends it. `values` has `count` entries; `generator` is "" for none. */
static int32_t set(uint32_t track, uint32_t on, const char *generator, const int32_t *values,
                   uint32_t count, uint32_t revision, mantra_SetTrackReply *reply)
{
    mantra_SetTrackRequest request;
    memset(&request, 0, sizeof request);
    memset(reply, 0, sizeof *reply);
    request.track = track;
    request.on = (uint8_t)on;
    set_name(request.generator, &request.generator_len, generator);
    for (uint32_t i = 0; i < count; ++i)
        request.values[i] = values[i];
    request.values_count = count;
    request.revision = revision;
    return mantra_set_track(ctx, &request, reply);
}

/* The revision of one track, as GetTracks gives it. */
static uint32_t track_revision(uint32_t track)
{
    mantra_GetTracksRequest request = {.first_track = track};
    mantra_GetTracksReply reply;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_tracks(ctx, &request, &reply) == DK_OK && reply.tracks[0].track == track);
    return reply.tracks[0].revision;
}

static uint32_t revision_now(void)
{
    mantra_GetTracksRequest request = {0};
    mantra_GetTracksReply reply;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_tracks(ctx, &request, &reply) == DK_OK);
    return reply.revision;
}

static void get_tracks_pages_by_eight_with_the_revision_and_the_first_track_of_the_next_page(void)
{
    begin();
    mantra_GetTracksReply reply;
    mantra_GetTracksRequest request = {0};
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_tracks(ctx, &request, &reply) == DK_OK);
    assert(reply.total == TRACKS && reply.tracks_count == 8 && reply.next == 8);
    assert(reply.revision == track_settings_revision());
    for (uint32_t i = 0; i < 8; ++i)
        assert(reply.tracks[i].track == i && !reply.tracks[i].on && !reply.tracks[i].gone);
    /* nothing is stored: the first generator with its defaults */
    assert(strcmp(reply.tracks[0].generator, dk_generators[0].name) == 0);
    assert(reply.tracks[0].values_count == dk_generators[0].param_count);
    assert(reply.tracks[0].values[0] == dk_generators[0].params[0].default_value);
    request.first_track = 8;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_tracks(ctx, &request, &reply) == DK_OK);
    assert(reply.tracks_count == 8 && reply.tracks[0].track == 8 && reply.next == 0 &&
           "the last page has no next");
    request.first_track = 12;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_tracks(ctx, &request, &reply) == DK_OK);
    assert(reply.tracks_count == 4 && reply.tracks[3].track == 15 && reply.next == 0);
    request.first_track = TRACKS;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_tracks(ctx, &request, &reply) == DK_OK);
    assert(reply.tracks_count == 0 && reply.next == 0 && reply.total == TRACKS &&
           "a start past the end is an empty page");
}

static void
get_generator_and_get_param_give_the_whole_declaration_and_say_not_found_past_the_end(void)
{
    begin();
    for (uint32_t i = 0; i < dk_generators_count; ++i) {
        const dk_generator_info *g = &dk_generators[i];
        mantra_GetGeneratorRequest request = {.index = i};
        mantra_GetGeneratorReply reply;
        memset(&reply, 0, sizeof reply);
        assert(mantra_get_generator(ctx, &request, &reply) == DK_OK);
        assert(reply.found && reply.total == dk_generators_count && reply.has_generator);
        assert(strcmp(reply.generator.name, g->name) == 0 &&
               reply.generator.name_len == strlen(g->name));
        assert(strcmp(reply.generator.label, g->label) == 0);
        assert(strcmp(reply.generator.description, g->description) == 0 &&
               "the description is whole");
        assert(reply.generator.param_count == g->param_count);
        for (uint32_t p = 0; p < g->param_count; ++p) {
            const dk_generator_param *want = &g->params[p];
            mantra_GetParamRequest ask = {.generator = i, .param = p};
            mantra_GetParamReply answer;
            memset(&answer, 0, sizeof answer);
            assert(mantra_get_param(ctx, &ask, &answer) == DK_OK);
            assert(answer.found && answer.has_param);
            assert(strcmp(answer.param.name, want->name) == 0 &&
                   strcmp(answer.param.label, want->label) == 0);
            assert(answer.param.kind == want->kind && answer.param.min == want->min &&
                   answer.param.max == want->max &&
                   answer.param.default_value == want->default_value);
            assert(answer.param.choices_count == want->choice_count);
            for (uint32_t c = 0; c < want->choice_count; ++c)
                assert(strcmp(answer.param.choices[c], want->choices[c]) == 0 &&
                       "every choice is there");
        }
        /* the density follows the track's length: kind 2 and the longest track as its declared maximum */
        mantra_GetParamRequest first = {.generator = i, .param = 0};
        mantra_GetParamReply density;
        memset(&density, 0, sizeof density);
        assert(mantra_get_param(ctx, &first, &density) == DK_OK);
        assert(density.param.kind == 2u && density.param.max == 128);
        mantra_GetParamRequest past_params = {.generator = i, .param = g->param_count};
        memset(&density, 0, sizeof density);
        assert(mantra_get_param(ctx, &past_params, &density) == DK_OK && !density.found &&
               !density.has_param);
    }
    mantra_GetGeneratorRequest past = {.index = dk_generators_count};
    mantra_GetGeneratorReply reply;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_generator(ctx, &past, &reply) == DK_OK);
    assert(!reply.found && reply.total == dk_generators_count && !reply.has_generator);
    mantra_GetParamRequest past_generator = {.generator = dk_generators_count, .param = 0};
    mantra_GetParamReply none;
    memset(&none, 0, sizeof none);
    assert(mantra_get_param(ctx, &past_generator, &none) == DK_OK && !none.found);
}

static void set_track_writes_and_answers_the_track_and_the_new_revision(void)
{
    begin();
    const uint32_t before = track_revision(3);
    const uint32_t all_before = revision_now();
    const int32_t values[2] = {9, 5};
    mantra_SetTrackReply reply;
    assert(set(3, 1, "spiral", values, 2, before, &reply) == DK_OK);
    assert(!reply.changed && reply.has_track && reply.track.revision != before);
    assert(reply.revision != all_before && reply.revision == revision_now());
    assert(reply.track.revision == track_revision(3));
    assert(reply.track.track == 3 && reply.track.on && !reply.track.gone);
    assert(strcmp(reply.track.generator, "spiral") == 0 && reply.track.values_count == 2);
    assert(reply.track.values[0] == 9 && reply.track.values[1] == 5);
    assert(fake_settings.puts == 1);
    assert(owned == 1u << 3 &&
           "the track is claimed at once: the edit is not left to the next tick");
}

static void the_same_request_again_answers_the_same_and_writes_nothing(void)
{
    begin();
    const uint32_t before = track_revision(3);
    const int32_t values[2] = {9, 5};
    mantra_SetTrackReply first, again;
    assert(set(3, 1, "spiral", values, 2, before, &first) == DK_OK);
    const uint32_t puts = fake_settings.puts;
    /* the reply was lost: the page asks again, with the revision it still has */
    assert(set(3, 1, "spiral", values, 2, before, &again) == DK_OK);
    assert(!again.changed && again.revision == first.revision && fake_settings.puts == puts);
    assert(again.track.values[0] == 9 && again.track.values[1] == 5);
}

static void
a_stale_revision_with_other_values_answers_changed_with_the_current_track_and_writes_nothing(void)
{
    begin();
    const uint32_t before = track_revision(3);
    const int32_t first[2] = {9, 5};
    const int32_t other[2] = {10, 6};
    mantra_SetTrackReply reply;
    assert(set(3, 1, "spiral", first, 2, before, &reply) == DK_OK);
    const uint32_t puts = fake_settings.puts;
    assert(set(3, 1, "spiral", other, 2, before, &reply) == DK_OK);
    assert(reply.changed && reply.has_track && fake_settings.puts == puts);
    assert(reply.track.values[0] == 9 && reply.track.values[1] == 5 && "the track as it is now");
    assert(reply.revision == revision_now());
    /* with the revision it names now, the write goes through */
    assert(set(3, 1, "spiral", other, 2, reply.track.revision, &reply) == DK_OK);
    assert(!reply.changed && reply.track.values[0] == 10 && fake_settings.puts == puts + 1);
}

static void a_change_of_another_track_does_not_turn_an_edit_away(void)
{
    begin();
    const uint32_t seen3 = track_revision(3);
    const int32_t values[2] = {9, 5};
    mantra_SetTrackReply reply;
    assert(set(5, 1, "spiral", values, 2, track_revision(5), &reply) == DK_OK && !reply.changed);
    /* the page has not read track 3 again: its revision is the one it saw, and track 5 is not track 3 */
    assert(set(3, 1, "gravity", values, 1, seen3, &reply) == DK_OK);
    assert(!reply.changed && reply.track.on && strcmp(reply.track.generator, "gravity") == 0);
}

static void a_track_the_device_lacks_is_refused_and_nothing_is_written(void)
{
    begin();
    const int32_t values[2] = {9, 5};
    mantra_SetTrackReply reply;
    assert(set(TRACKS, 1, "spiral", values, 2, 0, &reply) == DK_E_RANGE);
    assert(set(200, 1, "", 0, 0, 0, &reply) == DK_E_RANGE);
    assert(set(3, 1, "zebra", values, 2, track_revision(3), &reply) == DK_E_NOT_FOUND);
    const int32_t three[3] = {1, 2, 3};
    assert(set(3, 1, "spiral", three, 3, track_revision(3), &reply) == DK_E_RANGE &&
           "more values than the generator declares");
    assert(fake_settings.puts == 0 && owned == 0);
}

static void a_short_value_list_keeps_the_values_the_track_stored_for_that_generator(void)
{
    begin();
    const int32_t both[2] = {9, 5};
    mantra_SetTrackReply reply;
    assert(set(0, 1, "spiral", both, 2, track_revision(0), &reply) == DK_OK);
    const int32_t first[1] = {12};
    assert(set(0, 1, "spiral", first, 1, reply.track.revision, &reply) == DK_OK);
    assert(!reply.changed && reply.track.values[0] == 12 && reply.track.values[1] == 5);
    /* none at all only chooses the generator: gravity has nothing stored, so its defaults; spiral keeps its values when it comes back */
    assert(set(0, 1, "gravity", 0, 0, reply.track.revision, &reply) == DK_OK);
    assert(strcmp(reply.track.generator, "gravity") == 0 &&
           reply.track.values[0] == generators_find_name("gravity")->params[0].default_value);
    assert(set(0, 1, "spiral", 0, 0, reply.track.revision, &reply) == DK_OK);
    assert(reply.track.values[0] == 12 && reply.track.values[1] == 5);
}

static void a_request_with_no_generator_only_turns_the_track_on_or_off(void)
{
    begin();
    /* a stored generator this build lacks, kept as it is */
    const uint8_t v[6] = {1, 1, 0xde, 0xad, 0xbe, 0xef};
    fake_settings_plant("t2", v, 6);
    mantra_SetTrackReply reply;
    assert(set(2, 0, "", 0, 0, track_revision(2), &reply) == DK_OK);
    assert(!reply.changed && !reply.track.on && reply.track.gone && reply.track.generator_len == 0);
    uint8_t after[1024];
    assert(fake_settings_bytes("t2", after) == 6 && after[1] == 0 &&
           memcmp(after + 2, v + 2, 4) == 0);
    assert(set(2, 1, "", 0, 0, reply.track.revision, &reply) == DK_OK && reply.track.on);
    /* a track with nothing stored has nothing to switch */
    assert(set(5, 1, "", 0, 0, track_revision(5), &reply) == DK_E_NOT_FOUND);
}

static void
get_state_lists_the_driven_tracks_and_preview_gives_the_length_also_for_an_off_track(void)
{
    begin();
    const int32_t values[1] = {4};
    mantra_SetTrackReply set_reply;
    assert(set(1, 1, "gravity", values, 1, track_revision(1), &set_reply) == DK_OK);
    mantra_GetStateRequest state_request;
    memset(&state_request, 0, sizeof state_request);
    mantra_GetStateReply state;
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK);
    assert(state.driven_count == 1 && state.driven[0].track == 1 && !state.driven[0].heard);
    assert(state.driven[0].length == track_steps &&
           "the length the sequencer gives, also before a pass is heard");
    assert(state.driven[0].mask_len == GENERATOR_MASK_BYTES && state.driven[0].mask[0] == 0xff);
    assert(state.revision == revision_now() && state.blocked == 0);
    pass_fn(0, 7u << 4 | 1u);
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK);
    assert(state.driven[0].heard && state.driven[0].pass == 7);
    /* owner_other: track 2 is on but another module owns it */
    owner_other = 1;
    assert(set(2, 1, "gravity", values, 1, track_revision(2), &set_reply) == DK_OK);
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK);
    assert(state.blocked == 1u << 2);
    /* no length now (the transport is stopped, say): 0, which the page asks about again when it changes */
    track_result = DK_E_BUSY;
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK && state.driven[0].length == 0);
    track_result = 0;
    track_steps = 24;
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK && state.driven[0].length == 24);
    /* preview: an off track is not available, with its length; a driven one holds as many masks as asked */
    mantra_PreviewRequest request = {.track = 0, .passes = 8};
    mantra_PreviewReply preview;
    memset(&preview, 0, sizeof preview);
    assert(mantra_preview(ctx, &request, &preview) == DK_OK);
    assert(!preview.available && preview.length == 24 && preview.masks_count == 0);
    request.track = 1;
    memset(&preview, 0, sizeof preview);
    assert(mantra_preview(ctx, &request, &preview) == DK_OK);
    assert(preview.available && preview.length == 24 && preview.first_pass == 7 &&
           preview.masks_count == 8 && preview.masks[7].steps_len == 16 &&
           "only the passes asked for");
    request.passes = MANTRA_PREVIEW_MAX;
    memset(&preview, 0, sizeof preview);
    assert(mantra_preview(ctx, &request, &preview) == DK_OK &&
           preview.masks_count == MANTRA_PREVIEW_MAX);
    request.passes = 0;
    assert(mantra_preview(ctx, &request, &preview) == DK_E_RANGE && "no passes is no request");
    request.passes = MANTRA_PREVIEW_MAX + 1u;
    assert(mantra_preview(ctx, &request, &preview) == DK_E_RANGE);
    request.passes = 8;
    request.track = TRACKS;
    assert(mantra_preview(ctx, &request, &preview) == DK_E_RANGE);
}

/* While the transport is stopped the Workbench's "Now" and previews start at the first pass, as the device page and the trig keys do. */
static void while_stopped_now_and_the_preview_start_at_the_first_pass(void)
{
    begin();
    const int32_t values[1] = {4};
    mantra_SetTrackReply set_reply;
    assert(set(1, 1, "gravity", values, 1, track_revision(1), &set_reply) == DK_OK);
    pass_fn(0, 7u << 4 | 1u);
    pass_fn(0, 8u << 4 | 1u);
    mantra_GetStateRequest state_request;
    memset(&state_request, 0, sizeof state_request);
    mantra_GetStateReply state;
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK);
    assert(state.driven[0].heard && state.driven[0].pass == 8 && "playing: the pass heard");
    position_result = DK_E_STATE;
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK);
    assert(state.driven[0].heard && state.driven[0].pass == 0 && "stopped: the first pass");
    mantra_PreviewRequest request = {.track = 1, .passes = 4};
    mantra_PreviewReply preview;
    memset(&preview, 0, sizeof preview);
    assert(mantra_preview(ctx, &request, &preview) == DK_OK && preview.available);
    assert(preview.first_pass == 0 && "the preview starts at pass 0");
    assert(memcmp(preview.masks[0].steps, state.driven[0].mask, GENERATOR_MASK_BYTES) == 0 &&
           "mask 0 is the one \"Now\" shows: the first pass's");
}

int main(void)
{
    get_tracks_pages_by_eight_with_the_revision_and_the_first_track_of_the_next_page();
    get_generator_and_get_param_give_the_whole_declaration_and_say_not_found_past_the_end();
    a_change_of_another_track_does_not_turn_an_edit_away();
    set_track_writes_and_answers_the_track_and_the_new_revision();
    the_same_request_again_answers_the_same_and_writes_nothing();
    a_stale_revision_with_other_values_answers_changed_with_the_current_track_and_writes_nothing();
    a_track_the_device_lacks_is_refused_and_nothing_is_written();
    a_short_value_list_keeps_the_values_the_track_stored_for_that_generator();
    a_request_with_no_generator_only_turns_the_track_on_or_off();
    get_state_lists_the_driven_tracks_and_preview_gives_the_length_also_for_an_off_track();
    while_stopped_now_and_the_preview_start_at_the_first_pass();
    return 0;
}
