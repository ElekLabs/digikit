/* driven_track: one track that mantra drives, and everything mantra knows about it: whether the service
 * lets it have the track, the pass last heard, the mask in force, and the mask published for the next pass.
 * mantra.c holds one per track and joins them to the service and the settings; the verbs here are the only
 * code that changes a track. The fields are private to driven_track.c (the struct is public only so that
 * mantra.c can hold an array of it). */
#ifndef DRIVEN_TRACK_H
#define DRIVEN_TRACK_H
#include <dk/core/module.h>

#include "generator.h"
#include "track_settings.h"

typedef enum driven_state {
    DRIVEN_OFF,     /* not driven; the last claim, if any, was not refused */
    DRIVEN_BLOCKED, /* wanted, but another module owns the track: tried again at each sync */
    DRIVEN_REFUSED, /* wanted, but the service refused for another reason: logged once, tried again */
    DRIVEN_CLAIMED, /* ours; no pass heard since the claim */
    DRIVEN_HEARD    /* ours; a pass was heard since the claim */
} driven_state;

/* A mask published for the track, the pass it is for, and the settings and the track length it was made from. */
typedef struct published_mask {
    uint8_t steps[GENERATOR_MASK_BYTES];
    uint32_t pass;
    uint32_t length;
    const dk_generator_info
        *generator; /* 0 for a mask the service refused: made again at the next sync */
    int32_t values[GENERATOR_MAX_PARAMS];
    int waiting; /* the service holds it and has not yet put it in force */
} published_mask;

typedef struct driven_track {
    uint32_t track;
    driven_state state;
    uint32_t pass;                          /* the pass last heard */
    uint8_t in_force[GENERATOR_MASK_BYTES]; /* the mask playing in that pass */
    published_mask next;
    published_mask
        first; /* the mask of pass 0, which every start of the transport plays; the service keeps it */
} driven_track;

/* A track that is off. `track` is its number. */
void driven_track_init(driven_track *t, uint32_t track);

/* Claims the track from the service. DK_OK when it is driven now; DK_E_CLAIMED when another module owns it
 * (state BLOCKED); any other refusal is logged once (state REFUSED). A claim starts over: every step in
 * force, no pass heard, nothing published. */
int32_t driven_track_claim(driven_track *t, dk_sequencer *seq);

/* Stops driving the track: releases it if it was ours, so its trigs play as programmed; forgets a refusal. */
void driven_track_stop(driven_track *t, dk_sequencer *seq);

int driven_track_is_driven(const driven_track *t);
int driven_track_is_blocked(const driven_track *t);

/* The pass `pass` began. The mask published for it comes in force; pass 0 takes the first mask (the pass
 * counter starts over at each start, and the service plays the first mask then); with none the mask in force
 * stays. */
void driven_track_hear(driven_track *t, uint32_t pass);

/* Publishes the mask of the pass after the one heard, made from `s` for a track of `length` steps (1 to
 * GENERATOR_MAX_STEPS), replacing the one the service still holds. A mask the service refuses counts as made
 * from no settings, so `driven_track_needs_republish` asks for it again. */
void driven_track_publish_next(driven_track *t, dk_sequencer *seq, const track_setting *s,
                               uint32_t length);

/* Publishes the mask of pass 0 from `s` for a track of `length` steps: the service plays it as the first pass
 * of each start of the transport and keeps it until it is replaced or the track is released, so it is
 * published when the track is claimed and again when the settings or the length change, playing or not. A
 * mask the service refuses counts as made from no settings, so `driven_track_needs_first` asks for it again. */
void driven_track_publish_first(driven_track *t, dk_sequencer *seq, const track_setting *s,
                                uint32_t length);

/* 1 when the track is driven and the first mask was not made from the settings `s` and the length `length`
 * (never published, refused, or either changed since). */
int driven_track_needs_first(const driven_track *t, const track_setting *s, uint32_t length);

/* 1 when a pass was heard and the mask published for the next one was made from other settings than `s`. */
int driven_track_needs_republish(const driven_track *t, const track_setting *s);

/* What plays now: 1, the pass and the mask in force in it. While the transport is `stopped` the next start plays the first pass, so that is the answer: pass 0 and the first mask (published when the track was
 * claimed). 0 and all steps when no pass was heard yet (a track claimed while the transport runs), or when stopped with no first mask published yet. The one place that decides what plays now: the page,
 * the queries and the previews all ask here. */
int driven_track_now(const driven_track *t, int stopped, uint32_t *pass,
                     uint8_t mask[GENERATOR_MASK_BYTES]);

/* The pass the preview starts at: the one last heard, 0 before the first and while stopped (the first pass of a start is pass 0). */
uint32_t driven_track_first_pass(const driven_track *t, int stopped);

/* The mask of pass `first_pass + i` as it will play, for a track of `length` steps and the settings `s`: the
 * one that plays now for i = 0, the published one for i = 1 when the service holds it, else made from `s`. */
void driven_track_preview_mask(const driven_track *t, const track_setting *s, int stopped,
                               uint32_t i, uint32_t length, uint8_t out[GENERATOR_MASK_BYTES]);

#endif
