/**
 * @file dk/core/trace.h
 *
 * Trace marks are log lines that exist only in a traced build.
 *
 * Use `DK_TRACE_LOG(message, value)` for a log line that costs nothing in a normal build. In a build with `--trace` it calls `dk_log` with the level `DK_LOG_TRACE`.
 * Without `--trace` it makes no code and does not evaluate its arguments, but the compiler still counts them as used.
 * Give `--trace` to `patchkit pack`, `module:check` or `dk:dev`.
 *
 * The `DK_SPAN_BEGIN` and `DK_SPAN_END` macros are for the runtime services, not for modules. Code that uses them does not link yet.
 *
 * The DSP statistics that `dk_dsp_stats_read` gives are 100 words, then 3 counters of the link. The first 4 words are: blocks counted, the largest stock block time in cycles,
 * blocks over the block time, and a work word. Then 16 rows of 6 words: calls, cycles (low), cycles (high), the largest call, the largest block, and a work word.
 * Rows 0 to 7 are the machines (the last row takes the rest), rows 8 to 15 the effects. The counters wrap at 32 bits, so take differences.
 * On the emulator a cycle is one instruction.
 */
#ifndef DK_TRACE_H
#define DK_TRACE_H
/* For maintainers: `DK_TRACE_LOG` is a macro, not a function, so that the normal build has the same object. `DK_SPAN_BEGIN(owner); ...; DK_SPAN_END(owner);` measures the cycles of the code between them
   and gives (owner, cycles) to the span sink (<dk/core/sink.h>). Only the dispatcher of a kind (a service) uses it, around its per-row call; content modules and apps may not
   (`mise run check:layers`, rule spans). With no sink set each macro costs one load and one branch, and `owner` is not evaluated. BEGIN declares the local `dk_span_t0_`: one pair for each block,
   no nesting. `dk_span_sink`, `dk_span_clock` and `dk_span_emit` are not imports yet. The spans of P8a come from the runtime's own call sites through `dk_span_sink_set`.
   The stats window (P8d, docs/plans/profiling.md 13.1) has the layout of dk_trace.inc: core/dsp-link folds each block and streams it two words a block through the acknowledgement slot, and the
   debug module's PROFILE_DSP reads it. A cycle is a count of EMUCLK. */
#include <dk/core/log.h>

/* The names that the DK_SPAN macros use. Nothing defines them yet, so code that uses the macros does not link. */
extern volatile uint32_t dk_span_sink;
/** Reads the cycle counter. Not defined yet: do not call it. */
uint32_t dk_span_clock(void);
/**
 * Sends one span to the span sink. Not defined yet: do not call it.
 * @param owner the owner id of the measured code
 * @param cycles the clock difference over the span
 */
void dk_span_emit(uint32_t owner, uint32_t cycles);

/** Starts a span. For runtime services only; it does not link yet. */
#define DK_SPAN_BEGIN(owner)                                                                       \
    uint32_t dk_span_t0_ = 0;                                                                      \
    if (dk_span_sink)                                                                              \
        dk_span_t0_ = dk_span_clock();                                                             \
    (void)sizeof(owner)
/** Ends a span. For runtime services only; it does not link yet. */
#define DK_SPAN_END(owner)                                                                         \
    do {                                                                                           \
        if (dk_span_sink)                                                                          \
            dk_span_emit((owner), dk_span_clock() - dk_span_t0_);                                  \
    } while (0)

#define DK_STATS_VERSION 2u
#define DK_STATS_HEAD_WORDS 4u
#define DK_STATS_ROW_WORDS 6u
#define DK_STATS_ROWS 16u
#define DK_STATS_WORDS 100u
#define DK_STATS_PAGES 50u

#ifdef DK_TRACE
/** Logs a message and a number at the trace level, in a traced build only. */
#define DK_TRACE_LOG(msg, value) dk_log(DK_LOG_TRACE, (msg), (uint32_t)(value))
#else
#define DK_TRACE_LOG(msg, value) ((void)(0 && (value)))
#endif

#endif
