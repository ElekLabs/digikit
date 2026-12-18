/* driven_track: see driven_track.h. */
#include "driven_track.h"

#include <dk/core/log.h>

#include "generators.h"

void driven_track_init(driven_track *t, uint32_t track)
{
    t->track = track;
    t->state = DRIVEN_OFF;
    t->pass = 0;
    generators_all_steps(t->in_force);
    t->next.waiting = 0;
    t->first.generator = 0;
    t->first.waiting = 0;
}

int driven_track_is_driven(const driven_track *t)
{
    return t->state == DRIVEN_CLAIMED || t->state == DRIVEN_HEARD;
}

int driven_track_is_blocked(const driven_track *t)
{
    return t->state == DRIVEN_BLOCKED;
}

/* A claim or a release starts over: nothing heard, nothing published (the service forgets the masks of a
 * released track, and a new claim publishes them again). */
static void start_over(driven_track *t, driven_state state)
{
    t->state = state;
    t->pass = 0;
    generators_all_steps(t->in_force);
    t->next.waiting = 0;
    t->first.generator = 0;
    t->first.waiting = 0;
}

int32_t driven_track_claim(driven_track *t, dk_sequencer *seq)
{
    const int32_t r = dk_sequencer_shape_claim(seq, 1u << t->track);
    if (r == DK_OK) {
        start_over(t, DRIVEN_CLAIMED);
        return r;
    }
    if (r == DK_E_CLAIMED) {
        t->state = DRIVEN_BLOCKED;
        return r;
    }
    if (t->state != DRIVEN_REFUSED)
        dk_log(DK_LOG_WARN, "mantra claim refused", (uint32_t)r);
    t->state = DRIVEN_REFUSED;
    return r;
}

void driven_track_stop(driven_track *t, dk_sequencer *seq)
{
    if (driven_track_is_driven(t))
        (void)dk_sequencer_shape_release(seq, t->track);
    start_over(t, DRIVEN_OFF);
}

void driven_track_hear(driven_track *t, uint32_t pass)
{
    if (pass == 0 && t->first.waiting)
        generators_copy_mask(t->in_force, t->first.steps);
    else if (t->next.waiting && t->next.pass == pass)
        generators_copy_mask(t->in_force, t->next.steps);
    t->pass = pass;
    t->state = DRIVEN_HEARD;
}

/* The one way a mask is made and handed to the service: `p` records what it was made from. */
static void publish(driven_track *t, published_mask *p, dk_sequencer *seq, uint32_t pass,
                    const track_setting *s, uint32_t length)
{
    p->pass = pass;
    p->length = length;
    p->generator = s->generator;
    for (uint32_t i = 0; i < GENERATOR_MAX_PARAMS; ++i)
        p->values[i] = s->values[i];
    generators_mask(s->generator, s->values, pass, length, t->track, p->steps);
    p->waiting = dk_sequencer_shape_mask(seq, t->track, pass, p->steps) == DK_OK;
    if (!p->waiting)
        p->generator = 0;
}

void driven_track_publish_next(driven_track *t, dk_sequencer *seq, const track_setting *s,
                               uint32_t length)
{
    publish(t, &t->next, seq, t->pass + 1u, s, length);
}

void driven_track_publish_first(driven_track *t, dk_sequencer *seq, const track_setting *s,
                                uint32_t length)
{
    publish(t, &t->first, seq, 0, s, length);
}

static int made_from_other_settings(const published_mask *p, const track_setting *s)
{
    if (p->generator != s->generator)
        return 1;
    for (uint32_t i = 0; i < GENERATOR_MAX_PARAMS; ++i) {
        if (p->values[i] != s->values[i])
            return 1;
    }
    return 0;
}

int driven_track_needs_first(const driven_track *t, const track_setting *s, uint32_t length)
{
    return driven_track_is_driven(t) &&
           (made_from_other_settings(&t->first, s) || t->first.length != length);
}

int driven_track_needs_republish(const driven_track *t, const track_setting *s)
{
    return t->state == DRIVEN_HEARD && made_from_other_settings(&t->next, s);
}

int driven_track_now(const driven_track *t, int stopped, uint32_t *pass,
                     uint8_t mask[GENERATOR_MASK_BYTES])
{
    if (stopped && t->first.generator) {
        *pass = 0;
        generators_copy_mask(mask, t->first.steps);
        return 1;
    }
    if (stopped || t->state != DRIVEN_HEARD) {
        generators_all_steps(mask);
        return 0;
    }
    *pass = t->pass;
    generators_copy_mask(mask, t->in_force);
    return 1;
}

uint32_t driven_track_first_pass(const driven_track *t, int stopped)
{
    return !stopped && t->state == DRIVEN_HEARD ? t->pass : 0;
}

void driven_track_preview_mask(const driven_track *t, const track_setting *s, int stopped,
                               uint32_t i, uint32_t length, uint8_t out[GENERATOR_MASK_BYTES])
{
    const uint32_t first = driven_track_first_pass(t, stopped);
    if (i == 0) {
        uint32_t pass;
        (void)driven_track_now(t, stopped, &pass, out);
        return;
    }
    if (i == 1 && t->next.waiting && t->next.pass == first + 1u) {
        generators_copy_mask(out, t->next.steps);
        return;
    }
    generators_mask(s->generator, s->values, first + i, length, t->track, out);
}
