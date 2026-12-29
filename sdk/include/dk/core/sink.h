/**
 * @file dk/core/sink.h
 *
 * A sink is your function that gets each log event or each time measurement of the runtime.
 *
 * Use it in a tool that records or shows them. `dk_sink_set(channel, sink)` sets your sink for a channel, and 0 removes it.
 * The channel `DK_SINK_LOG` calls `void sink(const dk_log_ev *e)` for each event that the runtime logs, before all filters.
 * The channel `DK_SINK_SPAN` calls `void sink(const dk_span *s)` for each measured span.
 *
 * `dk_span_sink_set(emit, clock)` sets the span sink and a clock, `uint32_t clock(void)`, a counter that wraps. The runtime measures only while both are set. `(0, 0)` removes both.
 *
 * A sink runs in the task that made the event, with interrupts masked: keep it short, and do not wait, log or call the runtime.
 * Limits: a channel has one owner. A second module gets `DK_E_BUSY`. The runtime removes your sink after your `fini`.
 */
#ifndef DK_SINK_H
#define DK_SINK_H
#include <dk/core/module.h>

#define DK_SINK_LOG 0u
#define DK_SINK_SPAN 1u
#define DK_SPAN_START_TICK_VERSION 0x000b03u

/** One measured span. */
typedef struct dk_span {
    uint32_t owner;  /**< the owner id of the measured code */
    uint32_t cycles; /**< the time of the span, in clock ticks */
    uint32_t
        start_tick; /**< the clock value at the start; read it only when the runtime is 0.11.3 or later (`DK_SPAN_START_TICK_VERSION`) */
} dk_span;
#endif
