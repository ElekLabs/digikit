/**
 * @file dk/platform/samples.h
 *
 * The sample pool is a store of 16 stereo samples that your module loads and its voices play.
 *
 * Use it in a sampler machine. Declare DK_SAMPLE_TRACKS, call `dk_sample_pool_open` in `init`, and give the handle to each `dk_sample_pool_*` call (<dk/sample/gen/imports.h>).
 * <dk/sample/pool.h> has the states of an entry and the paths. <dk/sample/view.h> draws entries, and <dk/sample/picker.h> lets the user select one. */
#ifndef DK_PLATFORM_SAMPLES_H
#define DK_PLATFORM_SAMPLES_H
/* For maintainers: the service is in the runtime image today; it moves to a `samples` service module without a change to the module (docs/plans/runtime-and-services.md). */
#include <dk/core/module.h>
#include <dk/sample/pool.h>
#endif
