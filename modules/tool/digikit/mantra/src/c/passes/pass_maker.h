/* pass_maker: makes the steps of a requested pass, with a C generator or a script. */
#ifndef PASS_MAKER_H
#define PASS_MAKER_H
#include "pass_request.h"

/* The tracks a request can name. */
#define PASS_MAKER_TRACKS 16u

/* A script's result, in the UI task. A negative `status` is its error code: `steps` are not
 * valid. */
typedef void pass_made_fn(const pass_request *request, int32_t status,
                          const uint8_t steps[GENERATOR_MASK_BYTES]);

/* The steps that play on `track` now. A preview shows them for a pass whose script failed. */
typedef void current_steps_fn(uint32_t track, uint8_t out[GENERATOR_MASK_BYTES]);

/* No track waits and no preview is requested. */
void pass_maker_init(pass_made_fn *on_made, current_steps_fn *read_current);

/* A C generator: returns 1 with the steps made.
 * A script: returns 0, and the request replaces the one the track has waiting.
 * A waiting request keeps its inputs; the caller drops a result from old inputs. */
int pass_maker_request(const pass_request *request, uint8_t steps[GENERATOR_MASK_BYTES]);

/* The track waits no more. */
void pass_maker_cancel(uint32_t track);

/* Starts the script of the next waiting track, else of the preview, when none runs.
 * A run also starts the next one when it ends. */
void pass_maker_run_next(void);

/* The pass of `request` for a preview of the passes up to `end` - 1.
 * Returns 1 with the steps, or 0 when a job has to make them first. */
int pass_maker_preview(const pass_request *request, uint32_t end,
                       uint8_t steps[GENERATOR_MASK_BYTES]);

#endif
