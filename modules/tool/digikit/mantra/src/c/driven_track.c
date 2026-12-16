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
}

int driven_track_is_driven(const driven_track *t)
{
    return t->state == DRIVEN_CLAIMED || t->state == DRIVEN_HEARD;
}

int driven_track_is_blocked(const driven_track *t)
{
    return t->state == DRIVEN_BLOCKED;
}

/* The track plays as programmed until the first pass is heard. */
static void start_over(driven_track *t, driven_state state)
{
    t->state = state;
    t->pass = 0;
    generators_all_steps(t->in_force);
    t->next.waiting = 0;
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
    if (t->next.waiting && t->next.pass == pass)
        generators_copy_mask(t->in_force, t->next.steps);
    t->pass = pass;
    t->state = DRIVEN_HEARD;
}

void driven_track_publish_next(driven_track *t, dk_sequencer *seq, const track_setting *s,
                               uint32_t length)
{
    published_mask *p = &t->next;
    p->pass = t->pass + 1u;
    p->generator = s->generator;
    for (uint32_t i = 0; i < GENERATOR_MAX_PARAMS; ++i)
        p->values[i] = s->values[i];
    generators_mask(s->generator, s->values, p->pass, length, t->track, p->steps);
    p->waiting = dk_sequencer_shape_mask(seq, t->track, p->pass, p->steps) == DK_OK;
    if (!p->waiting)
        p->generator = 0;
}

int driven_track_needs_republish(const driven_track *t, const track_setting *s)
{
    const published_mask *p = &t->next;
    if (t->state != DRIVEN_HEARD)
        return 0;
    if (p->generator != s->generator)
        return 1;
    for (uint32_t i = 0; i < GENERATOR_MAX_PARAMS; ++i) {
        if (p->values[i] != s->values[i])
            return 1;
    }
    return 0;
}

int driven_track_now(const driven_track *t, uint32_t *pass, uint8_t mask[GENERATOR_MASK_BYTES])
{
    if (t->state != DRIVEN_HEARD) {
        generators_all_steps(mask);
        return 0;
    }
    *pass = t->pass;
    generators_copy_mask(mask, t->in_force);
    return 1;
}

void driven_track_mask(const driven_track *t, uint8_t out[GENERATOR_MASK_BYTES])
{
    uint32_t pass;
    (void)driven_track_now(t, &pass, out);
}

uint32_t driven_track_first_pass(const driven_track *t)
{
    return t->state == DRIVEN_HEARD ? t->pass : 0;
}

void driven_track_preview_mask(const driven_track *t, const track_setting *s, uint32_t i,
                               uint32_t length, uint8_t out[GENERATOR_MASK_BYTES])
{
    const uint32_t first = driven_track_first_pass(t);
    if (i == 0) {
        driven_track_mask(t, out);
        return;
    }
    if (i == 1 && t->next.waiting && t->next.pass == first + 1u) {
        generators_copy_mask(out, t->next.steps);
        return;
    }
    generators_mask(s->generator, s->values, first + i, length, t->track, out);
}
