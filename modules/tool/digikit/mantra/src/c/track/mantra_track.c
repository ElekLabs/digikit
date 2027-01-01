/* mantra_track: see mantra_track.h. */
#include "mantra_track.h"

#include <dk/core/log.h>

#include "../generator/step_mask.h"

static void clear_prepared(prepared_pass *p)
{
    p->is_current = 0;
    p->is_unsent = 0;
    p->is_sent = 0;
}

void mantra_track_init(mantra_track *t, uint32_t track)
{
    t->track = track;
    t->state = TRACK_OFF;
    t->pass = 0;
    step_mask_all(t->playing.mask);
    t->playing.script_hash = 0;
    t->playing.length = 0;
    clear_prepared(&t->next);
    clear_prepared(&t->first);
    t->last_run = NEXT_PASS;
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
        t->playing = t->first.sent;
    else if (t->next.is_sent && t->next.sent_pass == pass)
        t->playing = t->next.sent;
    t->pass = pass;
    t->state = TRACK_PLAYING;
    /* the pass of the unsent steps is over */
    t->next.is_current = 0;
    t->next.is_unsent = 0;
}

static int is_stale(const prepared_pass *p, const pass_inputs *inputs)
{
    return !p->is_current || !pass_inputs_equal(&p->inputs, inputs);
}

static prepared_pass *prepared_for(mantra_track *t, pass_slot slot)
{
    return slot == FIRST_PASS ? &t->first : &t->next;
}

int mantra_track_is_outdated(const mantra_track *t, pass_slot slot, const pass_inputs *inputs)
{
    if (slot == FIRST_PASS)
        return mantra_track_is_active(t) && is_stale(&t->first, inputs);
    return t->state == TRACK_PLAYING && is_stale(&t->next, inputs);
}

pass_slot mantra_track_slot_in_turn(const mantra_track *t, uint32_t place)
{
    return (pass_slot)((t->last_run + 1u + place) % PASS_SLOTS);
}

void mantra_track_start_run(mantra_track *t, pass_slot slot)
{
    t->last_run = slot;
}

void mantra_track_previous(const mantra_track *t, pass_slot slot, uint32_t script_hash,
                           uint8_t out[GENERATOR_MASK_BYTES])
{
    const int has = slot == NEXT_PASS && t->playing.script_hash == script_hash;
    for (uint32_t i = 0; i < GENERATOR_MASK_BYTES; ++i)
        out[i] = 0;
    for (uint32_t s = 0; has && s < t->playing.length; ++s)
        out[s / 8u] |= (uint8_t)(t->playing.mask[s / 8u] & (1u << (s % 8u)));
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

static void send_unsent(mantra_track *t, dk_sequencer *seq, pass_slot slot)
{
    prepared_pass *p = prepared_for(t, slot);
    if (!p->is_unsent)
        return;
    const uint32_t pass = mantra_track_pass_number(t, slot);
    const int32_t r = dk_sequencer_shape_mask(seq, t->track, pass, p->made.mask);
    /* A busy service, and a call while another module runs, pass. */
    if (r == DK_E_BUSY || r == DK_E_CONTEXT)
        return;
    p->is_unsent = 0;
    if (r != DK_OK) {
        dk_log(DK_LOG_WARN, "mantra steps refused", (uint32_t)r);
        return;
    }
    p->sent = p->made;
    p->sent_pass = pass;
    p->is_sent = 1;
    /* The sequencer applies these to the rest of the running pass. */
    if (slot == FIRST_PASS && is_in_first_pass(t))
        t->playing = p->sent;
}

void mantra_track_send_steps(mantra_track *t, dk_sequencer *seq, pass_slot slot,
                             const pass_inputs *inputs, const uint8_t steps[GENERATOR_MASK_BYTES])
{
    prepared_pass *p = prepared_for(t, slot);
    mark_current(p, inputs);
    t->has_failed = 0;
    step_mask_copy(p->made.mask, steps);
    p->made.script_hash = inputs->script_hash;
    p->made.length = inputs->length;
    p->is_unsent = 1;
    send_unsent(t, seq, slot);
}

void mantra_track_send_unsent(mantra_track *t, dk_sequencer *seq)
{
    send_unsent(t, seq, FIRST_PASS);
    send_unsent(t, seq, NEXT_PASS);
}

void mantra_track_script_failed(mantra_track *t, pass_slot slot, const pass_inputs *inputs,
                                int32_t status)
{
    prepared_pass *p = prepared_for(t, slot);
    mark_current(p, inputs);
    p->is_unsent = 0;
    if (!t->has_failed)
        dk_log(DK_LOG_WARN, "mantra script failed", (uint32_t)status);
    t->has_failed = 1;
}

/* The steps that play now, or 0 when none are known. */
static const pass_steps *current_of(const mantra_track *t, int stopped)
{
    if (stopped)
        return t->first.is_sent ? &t->first.sent : 0;
    return t->state == TRACK_PLAYING ? &t->playing : 0;
}

int mantra_track_current_steps(const mantra_track *t, int stopped, uint32_t *pass,
                               uint8_t mask[GENERATOR_MASK_BYTES])
{
    const pass_steps *current = current_of(t, stopped);
    if (!current) {
        step_mask_all(mask);
        return 0;
    }
    *pass = stopped ? 0 : t->pass;
    step_mask_copy(mask, current->mask);
    return 1;
}

uint32_t mantra_track_current_script(const mantra_track *t, int stopped)
{
    const pass_steps *current = current_of(t, stopped);
    return current ? current->script_hash : 0;
}
