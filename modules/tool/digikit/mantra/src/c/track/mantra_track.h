/* mantra_track: the state of one track: its claim, its prepared passes and its current steps. */
#ifndef MANTRA_TRACK_H
#define MANTRA_TRACK_H
#include <dk/core/module.h>

#include "../passes/pass_request.h"

typedef enum track_state {
    TRACK_OFF,     /* mantra does not control the track */
    TRACK_TAKEN,   /* another module has the track */
    TRACK_REFUSED, /* the sequencer refused the claim for another reason */
    TRACK_READY,   /* claimed, no pass started */
    TRACK_PLAYING  /* claimed, a pass started */
} track_state;

typedef struct prepared_pass {
    uint8_t steps[GENERATOR_MASK_BYTES]; /* the steps that the sequencer has */
    uint32_t pass;                       /* the pass of `steps` */
    pass_inputs inputs;                  /* of the last try */
    int is_current;                      /* `inputs` are valid */
    int is_sent;                         /* the sequencer has `steps` */
} prepared_pass;

/* Only mantra_track.c changes the fields. */
typedef struct mantra_track {
    uint32_t track;
    track_state state;
    uint32_t pass; /* the last pass that started */
    uint8_t playing_steps[GENERATOR_MASK_BYTES];
    prepared_pass next;
    prepared_pass first; /* pass 0: each transport start plays it */
    int has_failed;      /* the last script run failed, and the log has a line for it */
} mantra_track;

void mantra_track_init(mantra_track *t, uint32_t track);

/* Claims the track from the sequencer. A new claim plays all steps.
 * Returns DK_OK, DK_E_CLAIMED, or another error, which is logged once. */
int32_t mantra_track_claim(mantra_track *t, dk_sequencer *seq);

/* Releases the track if it is claimed, so that all its trigs play. */
void mantra_track_stop(mantra_track *t, dk_sequencer *seq);

int mantra_track_is_active(const mantra_track *t);
int mantra_track_is_taken(const mantra_track *t);

/* The steps sent for `pass` play now. With none, the current steps go on. */
void mantra_track_start_pass(mantra_track *t, uint32_t pass);

/* The passes to make from `inputs`, the first pass before the next one. Returns their number.
 * The first pass needs a claim. The next pass needs a pass that started. */
uint32_t mantra_track_outdated_slots(const mantra_track *t, const pass_inputs *inputs,
                                     pass_slot out[PASS_SLOTS]);

/* 0, or the current pass plus 1. */
uint32_t mantra_track_pass_number(const mantra_track *t, pass_slot slot);

/* Sends `steps`, made from `inputs`, to the sequencer. Refused steps stay outdated.
 * Pass 0 steps sent during pass 0 play at once. */
void mantra_track_send_steps(mantra_track *t, dk_sequencer *seq, pass_slot slot,
                             const pass_inputs *inputs, const uint8_t steps[GENERATOR_MASK_BYTES]);

/* Sends nothing, so the current steps go on. Logs the first failure. */
void mantra_track_script_failed(mantra_track *t, pass_slot slot, const pass_inputs *inputs,
                                int32_t status);

/* The steps that play now; a `stopped` transport shows pass 0.
 * Returns 0 and all steps before the first pass, or when stopped with no pass 0 steps. */
int mantra_track_current_steps(const mantra_track *t, int stopped, uint32_t *pass,
                               uint8_t mask[GENERATOR_MASK_BYTES]);

/* The first pass of a preview: the current pass, or 0 before the first pass and when stopped. */
uint32_t mantra_track_current_pass(const mantra_track *t, int stopped);

/* The steps of preview pass `i` (0: the current one) when they need no generator run.
 * Returns 1 for the current steps, and for sent steps of the next pass made from `inputs`. */
int mantra_track_ready_steps(const mantra_track *t, const pass_inputs *inputs, int stopped,
                             uint32_t i, uint8_t out[GENERATOR_MASK_BYTES]);

#endif
