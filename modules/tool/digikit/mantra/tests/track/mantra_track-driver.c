/* Host test of mantra_track over a fake sequencer: claims, prepared passes and current steps. */
#undef NDEBUG
#include "fakes/fake-jobs.h"
#include "fakes/fake-sequencer.h"

#include "generator/script_store.h"
#include "track/mantra_track.h"

static dk_sequencer *const seq = (dk_sequencer *)1;
static mantra_track track;
static const uint8_t all[GENERATOR_MASK_BYTES] = {0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                                                  0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff};

static void begin(void)
{
    script_store_init();
    fake_sequencer_reset();
    mantra_track_init(&track, 0);
}

static void claim(void)
{
    begin();
    assert(mantra_track_claim(&track, seq) == DK_OK);
}

/* Inputs that differ by `n`. */
static pass_inputs inputs_of(int32_t n)
{
    pass_inputs in = {.generator = script_store_find_name("gravity")->content, .length = 16};
    in.values[0] = n;
    return in;
}

/* Sends steps that show their slot and `n`, and returns them. */
static void send(pass_slot slot, int32_t n, uint8_t steps[GENERATOR_MASK_BYTES])
{
    const pass_inputs in = inputs_of(n);
    memset(steps, 0, GENERATOR_MASK_BYTES);
    steps[0] = (uint8_t)n;
    steps[1] = (uint8_t)mantra_track_pass_number(&track, slot);
    mantra_track_send_steps(&track, seq, slot, &in, steps);
}

/* The outdated slots as bits: 1 the first pass, 2 the next one. */
static uint32_t outdated(int32_t n)
{
    const pass_inputs in = inputs_of(n);
    pass_slot slots[PASS_SLOTS];
    const uint32_t count = mantra_track_outdated_slots(&track, &in, slots);
    uint32_t bits = 0;
    for (uint32_t i = 0; i < count; ++i) {
        assert((i == 0 || slots[i] == NEXT_PASS) && "the first pass before the next");
        bits |= 1u << slots[i];
    }
    return bits;
}

static int plays(const uint8_t want[GENERATOR_MASK_BYTES], int stopped, uint32_t want_pass)
{
    uint32_t pass = 99;
    uint8_t mask[GENERATOR_MASK_BYTES];
    return mantra_track_current_steps(&track, stopped, &pass, mask) && pass == want_pass &&
           memcmp(mask, want, GENERATOR_MASK_BYTES) == 0;
}

static void a_claim_refused_for_another_reason_is_logged_once(void)
{
    begin();
    claim_result = DK_E_CONTRACT;
    for (uint32_t i = 0; i < 5; ++i)
        assert(mantra_track_claim(&track, seq) == DK_E_CONTRACT);
    assert(logs == 1 && !mantra_track_is_taken(&track) && !mantra_track_is_active(&track));
}

static void a_claim_refused_for_another_reason_is_logged_once_for_each_track(void)
{
    begin();
    claim_result = DK_E_CONTRACT;
    mantra_track other;
    mantra_track_init(&other, 1);
    for (uint32_t i = 0; i < 5; ++i) {
        mantra_track_claim(&track, seq);
        mantra_track_claim(&other, seq);
    }
    assert(logs == 2 && "one line for each track, not one for all");
    /* off and on again: a new refusal, so a new log line */
    mantra_track_stop(&track, seq);
    mantra_track_claim(&track, seq);
    mantra_track_claim(&track, seq);
    assert(logs == 3);
}

static void only_the_first_pass_is_outdated_until_a_pass_starts(void)
{
    begin();
    assert(outdated(1) == 0 && "not claimed");
    claim();
    uint8_t steps[GENERATOR_MASK_BYTES];
    assert(outdated(1) == 1);
    send(FIRST_PASS, 1, steps);
    assert(outdated(1) == 0 && outdated(2) == 1);
    mantra_track_start_pass(&track, 0);
    assert(outdated(1) == 2 && outdated(2) == 3 && "the first pass stays until the inputs change");
    send(NEXT_PASS, 1, steps);
    assert(outdated(1) == 0);
}

static void a_track_that_waits_for_steps_keeps_its_current_ones(void)
{
    claim();
    uint8_t first[GENERATOR_MASK_BYTES], next[GENERATOR_MASK_BYTES];
    send(FIRST_PASS, 1, first);
    mantra_track_start_pass(&track, 0);
    send(NEXT_PASS, 2, next);
    mantra_track_start_pass(&track, 1);
    mantra_track_start_pass(&track, 2); /* pass 2 started before its steps were made */
    assert(plays(next, 0, 2));
}

static void first_pass_steps_sent_during_pass_0_play_at_once(void)
{
    claim();
    uint8_t first[GENERATOR_MASK_BYTES];
    send(FIRST_PASS, 1, first);
    mantra_track_start_pass(&track, 0);
    send(FIRST_PASS, 2, first);
    assert(plays(first, 0, 0));
}

static void after_a_stop_and_start_pass_0_plays_the_first_pass_steps(void)
{
    claim();
    uint8_t first[GENERATOR_MASK_BYTES], next[GENERATOR_MASK_BYTES];
    send(FIRST_PASS, 1, first);
    mantra_track_start_pass(&track, 20);
    send(NEXT_PASS, 2, next);
    mantra_track_start_pass(&track, 21);
    assert(plays(next, 0, 21));
    mantra_track_start_pass(&track, 0); /* the transport starts again */
    assert(plays(first, 0, 0));
    assert(outdated(1) == 2 && first_calls == 1 &&
           "the sequencer keeps the pass 0 steps: not sent again at a start");
}

static void refused_steps_stay_outdated_and_do_not_play_in_their_pass(void)
{
    claim();
    uint8_t steps[GENERATOR_MASK_BYTES], next[GENERATOR_MASK_BYTES];
    mantra_track_start_pass(&track, 5);
    mask_result = DK_E_CONTEXT;
    send(NEXT_PASS, 1, steps);
    assert(outdated(1) & 2u);
    mask_result = 0;
    mantra_track_start_pass(&track, 6);
    assert(plays(all, 0, 6));
    send(NEXT_PASS, 1, next);
    uint8_t out[GENERATOR_MASK_BYTES];
    const pass_inputs in = inputs_of(1);
    assert(mantra_track_ready_steps(&track, &in, 0, 1, out) && memcmp(out, next, 16) == 0);
}

static void a_track_claimed_again_plays_all_steps_until_a_pass_starts(void)
{
    claim();
    uint8_t steps[GENERATOR_MASK_BYTES];
    mantra_track_start_pass(&track, 5);
    send(NEXT_PASS, 1, steps); /* publishes pass 6 */
    mantra_track_stop(&track, seq);
    assert(!mantra_track_is_active(&track) && releases == 1);
    assert(mantra_track_claim(&track, seq) == DK_OK);
    uint32_t pass;
    uint8_t now[GENERATOR_MASK_BYTES];
    assert(!mantra_track_current_steps(&track, 0, &pass, now) && memcmp(now, all, 16) == 0);
    mantra_track_start_pass(&track, 6); /* the steps sent before the release are dropped */
    assert(plays(all, 0, 6));
}

static void a_failed_script_keeps_the_current_steps_and_is_logged_once(void)
{
    claim();
    uint8_t first[GENERATOR_MASK_BYTES], next[GENERATOR_MASK_BYTES];
    send(FIRST_PASS, 1, first);
    mantra_track_start_pass(&track, 0);
    send(NEXT_PASS, 1, next);
    mantra_track_start_pass(&track, 1);
    const pass_inputs in = inputs_of(1);
    mantra_track_script_failed(&track, NEXT_PASS, &in, -3);
    assert(!(outdated(1) & 2u) && "not tried again until it is outdated");
    mantra_track_start_pass(&track, 2);
    mantra_track_script_failed(&track, NEXT_PASS, &in, -3);
    assert(plays(next, 0, 2) && logs == 1 && mask_calls == 1);
}

static void a_failed_first_pass_still_lets_the_next_pass_run(void)
{
    claim();
    mantra_track_start_pass(&track, 3);
    const pass_inputs in = inputs_of(1);
    mantra_track_script_failed(&track, FIRST_PASS, &in, -3);
    assert(outdated(1) == 2);
}

static void a_stopped_transport_shows_pass_0(void)
{
    claim();
    uint8_t first[GENERATOR_MASK_BYTES], next[GENERATOR_MASK_BYTES];
    send(FIRST_PASS, 1, first);
    mantra_track_start_pass(&track, 5);
    send(NEXT_PASS, 2, next);
    mantra_track_start_pass(&track, 6);
    assert(plays(next, 0, 6) && plays(first, 1, 0));
    assert(mantra_track_current_pass(&track, 0) == 6 && mantra_track_current_pass(&track, 1) == 0);
}

int main(void)
{
    a_claim_refused_for_another_reason_is_logged_once();
    a_claim_refused_for_another_reason_is_logged_once_for_each_track();
    only_the_first_pass_is_outdated_until_a_pass_starts();
    a_track_that_waits_for_steps_keeps_its_current_ones();
    first_pass_steps_sent_during_pass_0_play_at_once();
    after_a_stop_and_start_pass_0_plays_the_first_pass_steps();
    refused_steps_stay_outdated_and_do_not_play_in_their_pass();
    a_track_claimed_again_plays_all_steps_until_a_pass_starts();
    a_failed_script_keeps_the_current_steps_and_is_logged_once();
    a_failed_first_pass_still_lets_the_next_pass_run();
    a_stopped_transport_shows_pass_0();
    return 0;
}
