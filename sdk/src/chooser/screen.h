/* The chooser screen of a module (sdk/src/chooser/screen.c): the glue between the module's view and the chooser view component of the system package (<dk/ui/controls/chooser_view.h>). The module owns
   the view and the state of the component (`dk_chooser_screen_state`); the component draws, routes the keys and keeps the cursors, the panel and the INFO page in that state. The flow (chooser.c)
   gives it rows and events and calls the verbs below, which are the component's with the module's state filled in.

   Everything runs in the UI task. One screen exists at a time (statics); `dk_chooser_screen_open` is safe to repeat. Shared SDK source, linked into the module that calls it. */
#ifndef DK_CHOOSER_SCREEN_H
#define DK_CHOOSER_SCREEN_H
#include <stdint.h>
#include <dk/chooser/logic.h>
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/ui/controls/chooser_view.h>

/** The component's state, the module's (statics of screen.c). */
extern dk_chooser_view dk_chooser_screen_state;

/* Opens the view (a second call gives the view that is open) with the title of the slot list, level SLOTS. DK_OK, or a negative DK_E_* code (no view: DK_E_NOMEM). */
int32_t dk_chooser_screen_open(dk_ui *ui, const char *title);
/* Closes the view. Repeatable. Calls no event of the flow. `then` (or 0) is called with `arg` once the view is gone, at once when none is open: the pool closes a view that a key press asked to close
   when the key is released, so the view can outlive this call. The next `open` is safe before that. */
void dk_chooser_screen_close(void (*then)(void *arg), void *arg);
/* 1 while the view is open. */
int32_t dk_chooser_screen_is_open(void);

/* The verbs of the component on the module's state: see <dk/ui/controls/chooser_view.h>. */
static inline void dk_chooser_screen_set_level(int32_t level, const dk_chooser_rows *rows,
                                               const dk_chooser_events *events)
{
    dk_chooser_view_set_level(&dk_chooser_screen_state, level, rows, events);
}
static inline void dk_chooser_screen_show(int32_t level)
{
    dk_chooser_view_show(&dk_chooser_screen_state, level);
}
static inline void dk_chooser_screen_set_folder(const char *text)
{
    dk_chooser_view_set_folder(&dk_chooser_screen_state, text);
}
static inline void dk_chooser_screen_select(int32_t level, uint32_t row)
{
    dk_chooser_view_select(&dk_chooser_screen_state, level, row);
}
static inline uint32_t dk_chooser_screen_selected(int32_t level)
{
    return dk_chooser_view_selected(&dk_chooser_screen_state, level);
}
static inline void dk_chooser_screen_set_panel(const char *const *texts, uint32_t n)
{
    dk_chooser_view_set_panel(&dk_chooser_screen_state, texts, n);
}
static inline void dk_chooser_screen_set_info(const dk_chooser_lines *lines)
{
    dk_chooser_view_set_info(&dk_chooser_screen_state, lines);
}
#endif
