/* mantra_track: see mantra_track.h. */
#include "mantra_track.h"

#include <dk/core/log.h>

#include "../generator/generators.h"

static void clear_prepared(prepared_pass *p)
{
    p->is_current = 0;
    p->is_sent = 0;
}

void mantra_track_init(mantra_track *t, uint32_t track)
{
    t->track = track;
    t->state = TRACK_OFF;
    t->pass = 0;
    generators_all_steps(t->playing_steps);
    clear_prepared(&t->next);
    clear_prepared(&t->first);
    t->has_failed = 0;
}

int mantra_track_is_active(const mantra_track *t)
{
    return t->state == TRACK_READY || t->state == TRACK_PLAYING;
}

int mantra_track_is_taken(const mantra_track *t)
{
    return t->state == TRACK_TAKEN;
}

/* The sequencer drops the steps of a released track, so a new claim must send them again. */
static void reset_to(mantra_track *t, track_state state)
{
    mantra_track_init(t, t->track);
    t->state = state;
}

int32_t mantra_track_claim(mantra_track *t, dk_sequencer *seq)
{
    const int32_t r = dk_sequencer_shape_claim(seq, 1u << t->track);
    if (r == DK_OK) {
        reset_to(t, TRACK_READY);
        return r;
    }
    if (r == DK_E_CLAIMED) {
        t->state = TRACK_TAKEN;
        return r;
    }
    if (t->state != TRACK_REFUSED)
        dk_log(DK_LOG_WARN, "mantra claim refused", (uint32_t)r);
    t->state = TRACK_REFUSED;
    return r;
}

void mantra_track_stop(mantra_track *t, dk_sequencer *seq)
{
    if (mantra_track_is_active(t))
        (void)dk_sequencer_shape_release(seq, t->track);
    reset_to(t, TRACK_OFF);
}

void mantra_track_start_pass(mantra_track *t, uint32_t pass)
{
    if (pass == 0 && t->first.is_sent)
        generators_copy_mask(t->playing_steps, t->first.steps);
    else if (t->next.is_sent && t->next.pass == pass)
        generators_copy_mask(t->playing_steps, t->next.steps);
    t->pass = pass;
    t->state = TRACK_PLAYING;
    t->next.is_current = 0;
}

static int is_stale(const prepared_pass *p, const pass_inputs *inputs)
{
    return !p->is_current || !pass_inputs_equal(&p->inputs, inputs);
}

static prepared_pass *prepared_for(mantra_track *t, pass_slot slot)
{
    return slot == FIRST_PASS ? &t->first : &t->next;
}

static int is_outdated(const mantra_track *t, pass_slot slot, const pass_inputs *inputs)
{
    if (slot == FIRST_PASS)
        return mantra_track_is_active(t) && is_stale(&t->first, inputs);
    return t->state == TRACK_PLAYING && is_stale(&t->next, inputs);
}

uint32_t mantra_track_outdated_slots(const mantra_track *t, const pass_inputs *inputs,
                                     pass_slot out[PASS_SLOTS])
{
    uint32_t n = 0;
    if (is_outdated(t, FIRST_PASS, inputs))
        out[n++] = FIRST_PASS;
    if (is_outdated(t, NEXT_PASS, inputs))
        out[n++] = NEXT_PASS;
    return n;
}

uint32_t mantra_track_pass_number(const mantra_track *t, pass_slot slot)
{
    return slot == FIRST_PASS ? 0 : t->pass + 1u;
}

static void mark_current(prepared_pass *p, const pass_inputs *inputs)
{
    p->inputs = *inputs;
    p->is_current = 1;
}

static int is_in_first_pass(const mantra_track *t)
{
    return t->state == TRACK_PLAYING && t->pass == 0;
}

void mantra_track_send_steps(mantra_track *t, dk_sequencer *seq, pass_slot slot,
                             const pass_inputs *inputs, const uint8_t steps[GENERATOR_MASK_BYTES])
{
    prepared_pass *p = prepared_for(t, slot);
    const uint32_t pass = mantra_track_pass_number(t, slot);
    mark_current(p, inputs);
    t->has_failed = 0;
    if (dk_sequencer_shape_mask(seq, t->track, pass, steps) != DK_OK) {
        p->is_current = 0;
        return;
    }
    generators_copy_mask(p->steps, steps);
    p->pass = pass;
    p->is_sent = 1;
    /* The sequencer applies these to the rest of the running pass. */
    if (slot == FIRST_PASS && is_in_first_pass(t))
        generators_copy_mask(t->playing_steps, p->steps);
}

void mantra_track_script_failed(mantra_track *t, pass_slot slot, const pass_inputs *inputs,
                                int32_t status)
{
    mark_current(prepared_for(t, slot), inputs);
    if (!t->has_failed)
        dk_log(DK_LOG_WARN, "mantra script failed", (uint32_t)status);
    t->has_failed = 1;
}

int mantra_track_current_steps(const mantra_track *t, int stopped, uint32_t *pass,
                               uint8_t mask[GENERATOR_MASK_BYTES])
{
    if (stopped && t->first.is_sent) {
        *pass = 0;
        generators_copy_mask(mask, t->first.steps);
        return 1;
    }
    if (stopped || t->state != TRACK_PLAYING) {
        generators_all_steps(mask);
        return 0;
    }
    *pass = t->pass;
    generators_copy_mask(mask, t->playing_steps);
    return 1;
}

uint32_t mantra_track_current_pass(const mantra_track *t, int stopped)
{
    return !stopped && t->state == TRACK_PLAYING ? t->pass : 0;
}

int mantra_track_ready_steps(const mantra_track *t, const pass_inputs *inputs, int stopped,
                             uint32_t i, uint8_t out[GENERATOR_MASK_BYTES])
{
    if (i == 0) {
        uint32_t pass;
        (void)mantra_track_current_steps(t, stopped, &pass, out);
        return 1;
    }
    if (i == 1 && t->next.is_sent && !is_stale(&t->next, inputs) &&
        t->next.pass == mantra_track_current_pass(t, stopped) + 1u) {
        generators_copy_mask(out, t->next.steps);
        return 1;
    }
    return 0;
}
