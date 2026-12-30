/**
 * @file dk/platform/debug.h
 *
 * The debug functions read the state of the runtime and the firmware, for debug and profiling modules.
 *
 * Use them to read memory, tracks, clocks and the log, and to set up a test. The calls are the `dk_debug_*` functions of <dk/runtime/gen/imports.h>.
 *
 * Limits: there is one log function for all modules. A second `dk_debug_log_sink_set` replaces the first one without an error. Remove your function in `fini`. */
#ifndef DK_DEBUG_H
#define DK_DEBUG_H
#include <dk/core/module.h>
#endif
