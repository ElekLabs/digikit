/* pass_preview: the stored steps of the coming passes of one scripted track. */
#ifndef PASS_PREVIEW_H
#define PASS_PREVIEW_H
#include "pass_request.h"

#define PASS_PREVIEW_SIZE 32u

typedef struct pass_preview {
    pass_inputs inputs;
    uint32_t track;
    uint32_t first; /* the requested passes: `first` to `end` - 1 */
    uint32_t end;
    uint32_t stored; /* bit i: slot i has the steps of pass `pass[i]` */
    uint32_t pass[PASS_PREVIEW_SIZE];
    uint8_t steps[PASS_PREVIEW_SIZE][GENERATOR_MASK_BYTES];
} pass_preview;

void pass_preview_init(pass_preview *p);

/* Requests the passes `first` to `end` - 1, at most PASS_PREVIEW_SIZE.
 * Another track or other inputs remove the stored steps. */
void pass_preview_request(pass_preview *p, uint32_t track, const pass_inputs *inputs,
                          uint32_t first, uint32_t end);

/* 1 and the steps of `pass` when they are stored. */
int pass_preview_find(const pass_preview *p, uint32_t pass, uint8_t out[GENERATOR_MASK_BYTES]);

/* 1 and the first requested pass without steps. */
int pass_preview_next_missing(const pass_preview *p, pass_request *out);

/* Stores nothing when another track or other inputs are requested now. */
void pass_preview_store(pass_preview *p, const pass_request *made,
                        const uint8_t steps[GENERATOR_MASK_BYTES]);

#endif
