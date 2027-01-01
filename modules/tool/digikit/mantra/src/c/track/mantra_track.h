/* mantra_track: the state of one track: its claim, its prepared passes and its current steps. */
#ifndef MANTRA_TRACK_H
#define MANTRA_TRACK_H
#include <dk/core/module.h>

#include "../passes/pass_inputs.h"

/* The two passes that a track prepares: pass 0 and the pass after the current one. */
typedef enum pass_slot { FIRST_PASS, NEXT_PASS } pass_slot;
#define PASS_SLOTS 2u

typedef enum track_state {
    TRACK_OFF,     /* mantra does not control the track */
    TRACK_TAKEN,   /* another module has the track */
    TRACK_REFUSED, /* the sequencer refused the claim for another reason */
    TRACK_READY,   /* claimed, no pass started */
    TRACK_PLAYING  /* claimed, a pass started */
} track_state;

/* The steps of a pass and what made them. */
typedef struct pass_steps {
    uint8_t mask[GENERATOR_MASK_BYTES];
    uint32_t script_hash; /* 0: none */
    uint32_t length;      /* of the track */
} pass_steps;

typedef struct prepared_pass {
    pass_inputs inputs; /* of the last run */
    pass_steps made;    /* by the last run that gave steps */
    pass_steps sent;    /* what the sequencer has */
    uint32_t sent_pass; /* the pass of `sent` */
    int is_current;     /* `inputs` are valid */
    int is_unsent;      /* the sequencer must still take `made` */
    int is_sent;        /* `sent` is valid */
} prepared_pass;

/* Only mantra_track.c changes the fields. */
typedef struct mantra_track {
    uint32_t track;
    track_state state;
    uint32_t pass; /* the last pass that started */
    pass_steps playing;
    prepared_pass next;
    prepared_pass first; /* pass 0: each transport start plays it */
    pass_slot last_run;  /* the other slot is looked at first */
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

/* 1 when the pass of `slot` must be made from `inputs`.
 * The first pass needs a claim. The next pass needs a pass that started. */
int mantra_track_is_outdated(const mantra_track *t, pass_slot slot, const pass_inputs *inputs);

/* The slot to look at in place `place` of PASS_SLOTS. The slots take turns, so that inputs that
 * change all the time do not keep one of them from a run. */
pass_slot mantra_track_slot_in_turn(const mantra_track *t, uint32_t place);

/* A run for `slot` started, or its script did not load. */
void mantra_track_start_run(mantra_track *t, pass_slot slot);

/* `ctx.previous` for the pass of `slot`: the steps that `script_hash` returned for the pass that plays.
 * All 0 for the first pass, and when another script or none made the playing steps. */
void mantra_track_previous(const mantra_track *t, pass_slot slot, uint32_t script_hash,
                           uint8_t out[GENERATOR_MASK_BYTES]);

/* 0, or the current pass plus 1. */
uint32_t mantra_track_pass_number(const mantra_track *t, pass_slot slot);

/* Keeps `steps`, made from `inputs`, and sends them to the sequencer.
 * Pass 0 steps sent during pass 0 play at once. */
void mantra_track_send_steps(mantra_track *t, dk_sequencer *seq, pass_slot slot,
                             const pass_inputs *inputs, const uint8_t steps[GENERATOR_MASK_BYTES]);

/* Sends the steps that the sequencer did not take yet. */
void mantra_track_send_unsent(mantra_track *t, dk_sequencer *seq);

/* Sends nothing, so the current steps go on. Logs the first failure. */
void mantra_track_script_failed(mantra_track *t, pass_slot slot, const pass_inputs *inputs,
                                int32_t status);

/* The steps that play now; a `stopped` transport shows pass 0.
 * Returns 0 and all steps before the first pass, or when stopped with no pass 0 steps. */
int mantra_track_current_steps(const mantra_track *t, int stopped, uint32_t *pass,
                               uint8_t mask[GENERATOR_MASK_BYTES]);

/* The hash of the script that made those steps, or 0. */
uint32_t mantra_track_current_script(const mantra_track *t, int stopped);

#endif
