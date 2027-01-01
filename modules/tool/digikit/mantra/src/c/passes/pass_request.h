/* pass_request: one pass of one track to make. */
#ifndef PASS_REQUEST_H
#define PASS_REQUEST_H
#include "pass_inputs.h"

typedef struct pass_request {
    pass_inputs inputs;
    uint32_t track;
    uint32_t pass;
} pass_request;

#endif
