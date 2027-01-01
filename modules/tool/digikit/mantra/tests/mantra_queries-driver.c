/* Host test of the query handlers (mantra_queries.c), with the module's C and the fakes. */
#include "fakes/fake-module.h"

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
int32_t mantra_get_script(dk_module_ctx *ctx, const mantra_GetScriptRequest *request,
                          mantra_GetScriptReply *reply);
int32_t mantra_get_trigs(dk_module_ctx *ctx, const mantra_GetTrigsRequest *request,
                         mantra_GetTrigsReply *reply);
int32_t mantra_load_scripts(dk_module_ctx *ctx, const mantra_LoadScriptsRequest *request,
                            mantra_LoadScriptsReply *reply);

static dk_module_ctx *const ctx = (dk_module_ctx *)1;

static void begin(void)
{
    reset();
    load();
}

static void set_name(char *out, uint32_t *len, const char *name)
{
    *len = (uint32_t)strlen(name);
    strcpy(out, name);
}

/* SetTrack as the page sends it: `values` has the first `count` params of `generator`, by name.
 * `generator` is "" for none. */
static int32_t set(uint32_t track, uint32_t on, const char *generator, const int32_t *values,
                   uint32_t count, uint32_t revision, mantra_SetTrackReply *reply)
{
    mantra_SetTrackRequest request;
    memset(&request, 0, sizeof request);
    memset(reply, 0, sizeof *reply);
    request.track = track;
    request.on = (uint8_t)on;
    set_name(request.generator, &request.generator_len, generator);
    const mantra_script *g = script_store_find_name(generator);
    for (uint32_t i = 0; i < count; ++i) {
        set_name(request.values[i].name, &request.values[i].name_len,
                 g && i < g->declared.param_count ? g->declared.params[i].name : "none");
        request.values[i].value = (uint32_t)values[i];
    }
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
    const mantra_script *first = script_store_at(0);
    assert(strcmp(reply.tracks[0].generator, first->name) == 0);
    assert(reply.tracks[0].values_count == first->declared.param_count);
    assert(reply.tracks[0].values[0] == first->declared.params[0].default_value);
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
    for (uint32_t i = 0; i < script_store_count(); ++i) {
        const mantra_script *g = script_store_at(i);
        mantra_GetGeneratorRequest request = {.index = i};
        mantra_GetGeneratorReply reply;
        memset(&reply, 0, sizeof reply);
        assert(mantra_get_generator(ctx, &request, &reply) == DK_OK);
        assert(reply.found && reply.total == script_store_count() && reply.has_generator);
        assert(strcmp(reply.generator.name, g->name) == 0 &&
               reply.generator.name_len == strlen(g->name));
        char label[SCRIPT_TEXT_MAX + 1u];
        mantra_script_label(g->name, label, sizeof label);
        assert(strcmp(reply.generator.label, label) == 0);
        assert(strcmp(reply.generator.description, g->declared.description) == 0 &&
               "the description is whole");
        assert(reply.generator.param_count == g->declared.param_count);
        for (uint32_t p = 0; p < g->declared.param_count; ++p) {
            const script_vm_param *want = &g->declared.params[p];
            mantra_GetParamRequest ask = {.generator = i, .param = p};
            mantra_GetParamReply answer;
            memset(&answer, 0, sizeof answer);
            assert(mantra_get_param(ctx, &ask, &answer) == DK_OK);
            assert(answer.found && answer.has_param);
            mantra_script_label(want->name, label, sizeof label);
            assert(strcmp(answer.param.name, want->name) == 0 &&
                   strcmp(answer.param.label, label) == 0);
            assert(answer.param.min == want->min &&
                   answer.param.max == mantra_script_param_max(want) &&
                   answer.param.default_value == want->default_value);
            /* 1: a choice; 2: a number that ends at the track's length; 0: another number */
            assert(answer.param.kind == (want->choice_count                    ? 1u
                                         : want->max == SCRIPT_VM_LENGTH_BOUND ? 2u
                                                                               : 0u));
            assert(answer.param.choices_count == want->choice_count);
            for (uint32_t c = 0; c < want->choice_count; ++c)
                assert(strcmp(answer.param.choices[c], mantra_script_param_choice(want, c)) == 0 &&
                       "every choice is there");
        }
        /* the density follows the track's length: kind 2 and the longest track as its declared maximum */
        mantra_GetParamRequest first = {.generator = i, .param = 0};
        mantra_GetParamReply density;
        memset(&density, 0, sizeof density);
        assert(mantra_get_param(ctx, &first, &density) == DK_OK);
        assert(density.param.kind == 2u && density.param.max == 128);
        mantra_GetParamRequest past_params = {.generator = i, .param = g->declared.param_count};
        memset(&density, 0, sizeof density);
        assert(mantra_get_param(ctx, &past_params, &density) == DK_OK && !density.found &&
               !density.has_param);
    }
    mantra_GetGeneratorRequest past = {.index = script_store_count()};
    mantra_GetGeneratorReply reply;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_generator(ctx, &past, &reply) == DK_OK);
    assert(!reply.found && reply.total == script_store_count() && !reply.has_generator);
    mantra_GetParamRequest past_generator = {.generator = script_store_count(), .param = 0};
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
    /* track 3 still has the revision the page saw; only track 5 changed */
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
    /* no values: gravity gets its defaults, spiral keeps its stored ones */
    assert(set(0, 1, "gravity", 0, 0, reply.track.revision, &reply) == DK_OK);
    assert(strcmp(reply.track.generator, "gravity") == 0 &&
           reply.track.values[0] ==
               script_store_find_name("gravity")->declared.params[0].default_value);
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

static void get_state_lists_the_active_tracks_and_the_script_of_their_steps(void)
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
    assert(state.driven_count == 1 && state.driven[0].track == 1 && !state.driven[0].steps_known);
    assert(state.driven[0].mask_len == GENERATOR_MASK_BYTES && state.driven[0].mask[0] == 0xff);
    assert(state.revision == revision_now() && state.taken == 0);
    send_pass_event(7u, 1u);
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK);
    assert(state.driven[0].steps_known && state.driven[0].pass == 7);
    assert(state.driven[0].script_hash == 0 && "no script made the steps yet");
    run_scripts();
    send_pass_event(8u, 1u);
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK);
    assert(state.driven[0].script_hash == script_store_find_name("gravity")->script_hash);
    /* track 2 is on, but another module has it */
    owner_other = 1;
    assert(set(2, 1, "gravity", values, 1, track_revision(2), &set_reply) == DK_OK);
    memset(&state, 0, sizeof state);
    assert(mantra_get_state(ctx, &state_request, &state) == DK_OK);
    assert(state.taken == 1u << 2);
}

static void set_track_writes_the_params_that_the_script_has_by_name(void)
{
    begin();
    mantra_SetTrackRequest request = {
        .track = 1, .on = 1, .values = {{.value = 9}, {.value = 5}}, .values_count = 2};
    set_name(request.generator, &request.generator_len, "spiral");
    set_name(request.values[0].name, &request.values[0].name_len, "offset");
    set_name(request.values[1].name, &request.values[1].name_len, "swing");
    request.revision = track_revision(1);
    mantra_SetTrackReply reply;
    memset(&reply, 0, sizeof reply);
    assert(mantra_set_track(ctx, &request, &reply) == DK_OK && !reply.changed);
    assert(reply.track.values[0] == 4 && reply.track.values[1] == 9 &&
           "offset by its name; no swing in spiral");
}

static void get_script_gives_the_bytes_of_a_generator_in_pieces(void)
{
    begin();
    const mantra_script *g = script_store_at(0);
    mantra_GetScriptRequest request = {.index = 0, .offset = 1};
    mantra_GetScriptReply reply;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_script(ctx, &request, &reply) == DK_OK && reply.found);
    assert(reply.script_hash == g->script_hash && reply.size == g->len);
    assert(reply.data_len == g->len - 1u && memcmp(reply.data, g->bytes + 1, reply.data_len) == 0);
    request.index = script_store_count();
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_script(ctx, &request, &reply) == DK_OK && !reply.found);
}

static void get_trigs_gives_the_trigs_that_are_not_muted_of_every_track(void)
{
    begin();
    trigs_state.trig[0] = 0x0f;
    trigs_state.trig[15] = 0x80;
    trigs_state.muted[0] = 0x02;
    mantra_GetTrigsRequest request;
    memset(&request, 0, sizeof request);
    mantra_GetTrigsReply reply;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_trigs(ctx, &request, &reply) == DK_OK && reply.tracks_count == TRACKS);
    for (uint32_t t = 0; t < TRACKS; ++t)
        assert(reply.tracks[t].length == track_steps && reply.tracks[t].steps_len == 16 &&
               reply.tracks[t].steps[0] == 0x0d && reply.tracks[t].steps[15] == 0x80 &&
               "also for a track that is off");
    /* unknown now: no steps, not an empty pattern */
    trigs_result = DK_E_BUSY;
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_trigs(ctx, &request, &reply) == DK_OK && reply.tracks_count == TRACKS);
    for (uint32_t t = 0; t < TRACKS; ++t)
        assert(reply.tracks[t].steps_len == 0);
}

static uint32_t scripts_reading(void)
{
    mantra_GetStateRequest request;
    mantra_GetStateReply reply;
    memset(&request, 0, sizeof request);
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_state(ctx, &request, &reply) == DK_OK);
    return reply.scripts_reading;
}

static uint32_t scripts_revision(void)
{
    mantra_GetStateRequest request;
    mantra_GetStateReply reply;
    memset(&request, 0, sizeof request);
    memset(&reply, 0, sizeof reply);
    assert(mantra_get_state(ctx, &request, &reply) == DK_OK);
    return reply.scripts_revision;
}

static void load_scripts_reads_again_and_the_state_says_when(void)
{
    begin();
    assert(scripts_revision() == 0 && scripts_reading() == 1);
    ui_ticks(2); /* the reading of the start */
    assert(scripts_revision() == script_store_hash());
    mantra_LoadScriptsRequest request;
    mantra_LoadScriptsReply reply;
    memset(&request, 0, sizeof request);
    memset(&reply, 0, sizeof reply);
    assert(mantra_load_scripts(ctx, &request, &reply) == DK_OK);
    assert(scripts_reading() == 1 && "it runs from the reply on");
    ui_ticks(2);
    assert(scripts_reading() == 2 && "complete");
}

int main(void)
{
    load_scripts_reads_again_and_the_state_says_when();
    get_tracks_pages_by_eight_with_the_revision_and_the_first_track_of_the_next_page();
    get_generator_and_get_param_give_the_whole_declaration_and_say_not_found_past_the_end();
    a_change_of_another_track_does_not_turn_an_edit_away();
    set_track_writes_and_answers_the_track_and_the_new_revision();
    the_same_request_again_answers_the_same_and_writes_nothing();
    a_stale_revision_with_other_values_answers_changed_with_the_current_track_and_writes_nothing();
    a_track_the_device_lacks_is_refused_and_nothing_is_written();
    a_short_value_list_keeps_the_values_the_track_stored_for_that_generator();
    a_request_with_no_generator_only_turns_the_track_on_or_off();
    get_state_lists_the_active_tracks_and_the_script_of_their_steps();
    set_track_writes_the_params_that_the_script_has_by_name();
    get_script_gives_the_bytes_of_a_generator_in_pieces();
    get_trigs_gives_the_trigs_that_are_not_muted_of_every_track();
    return 0;
}
