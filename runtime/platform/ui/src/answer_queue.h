/* The questions core/ui could not show: a confirm asked while a dialog is open is not shown (it could appear long after its moment and be answered by habit); its `done` is called on the
   next UI pass with the answer "no" instead, so the module never waits for an answer that does not come. A small table with no firmware, so the host can test it
   (runtime/platform/ui/host/tests/answer_queue.rs). dialog_windows.c owns the one table and runs it from `ui_dialog_windows_pass`. Each `done` runs as its owner (owner_call.h), and not at all
   when the owner unloads before the pass (`ui_answers_drop_owner`): the entry points into the module's code, which is freed then. */
#ifndef DK_UI_ANSWER_QUEUE_H
#define DK_UI_ANSWER_QUEUE_H
#include <stdint.h>
#include "dialog_slot.h"

#define UI_ANSWERS 4

typedef struct ui_answers {
    struct {
        ui_dialog_done_fn *done; /* 0: free */
        void *arg;
        uintptr_t owner;
        int32_t answer;
        uint8_t
            due; /* set when a pass begins: an answer queued by a `done` waits for the next pass */
    } entry[UI_ANSWERS];
} ui_answers;

/* Queue `done(arg, answer)` for the next pass. 0, or -1 when the table is full or `done` is 0 (nothing is kept). */
int32_t ui_answers_put(ui_answers *a, uintptr_t owner, ui_dialog_done_fn *done, void *arg,
                       int32_t answer);

/* One UI pass: every answer that was queued before it is given, each entry freed before its `done` runs (a `done` may ask again, and is answered one pass later). Returns how many were given. */
uint32_t ui_answers_run(ui_answers *a);

/* `owner` unloads: its queued answers are dropped, none is given. Returns how many. */
uint32_t ui_answers_drop_owner(ui_answers *a, uintptr_t owner);

/* Answers that wait. */
uint32_t ui_answers_pending(const ui_answers *a);

#endif
