/* dk_ui_tick: the timers of core/ui (tick.h) on the runtime's per-pass poll (poll.h). */
#ifndef DK_UI_TICK_TIMERS_H
#define DK_UI_TICK_TIMERS_H
#include <stdint.h>

/* The clock of the timers and of the page timers of the views: the reading, and `per_s` units to the second (the runtime's block clock, or the passes of the UI loop when it has none; the passes
   are counted by each reading, so a pass reads it once). */
uint32_t ui_tick_clock(uint32_t *per_s);

/* Runs the timers that are due at the reading `now` of the clock; how many timers are still set. */
uint32_t ui_tick_run(uint32_t now, uint32_t per_s);
void ui_tick_drop_owner(uintptr_t owner);

#endif
