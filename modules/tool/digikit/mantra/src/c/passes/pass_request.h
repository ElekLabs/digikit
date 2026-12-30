/* pass_request: one pass of one track to make. */
#ifndef PASS_REQUEST_H
#define PASS_REQUEST_H
#include "pass_inputs.h"

/* The two passes that a track prepares: pass 0 and the pass after the current one. */
typedef enum pass_slot { FIRST_PASS, NEXT_PASS } pass_slot;
#define PASS_SLOTS 2u

typedef struct pass_request {
    pass_inputs inputs;
    uint32_t track;
    uint32_t pass;
    pass_slot slot; /* not used by a preview */
} pass_request;

#endif
