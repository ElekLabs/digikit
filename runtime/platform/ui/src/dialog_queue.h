/* The one waiting message of core/ui (dk_ui_message): a message that cannot open because another dialog is open waits here and opens on a later UI pass, instead of being dropped. One
   message waits at most (a newer one replaces it), for DK_UI_MSG_PASSES passes. A small piece with no firmware and no runtime call, so the host can test it
   (runtime/platform/ui/host/tests/dialog_queue.rs). The texts are copied: the asker's buffers may go away. A message has no callback, so an unload of its asker needs no
   cleanup: nothing in the queue points into a module's code. */
#ifndef DK_UI_DIALOG_QUEUE_H
#define DK_UI_DIALOG_QUEUE_H
#include <stdint.h>

#define UI_MSG_TEXT 33 /* a line of a message, with its end */
#define DK_UI_MSG_PASSES 3000

typedef struct ui_dialog_queue {
    uint8_t used;
    char line1[UI_MSG_TEXT], line2[UI_MSG_TEXT];
    uint32_t waited; /* passes spent while a dialog was open */
} ui_dialog_queue;

/* Is a message waiting? */
int ui_dialog_queue_pending(const ui_dialog_queue *q);

/* Keeps a message (a line is cut to UI_MSG_TEXT - 1 characters); an earlier waiting one is replaced. */
void ui_dialog_queue_put(ui_dialog_queue *q, const char *line1, const char *line2);

/* One UI pass. `open`: a dialog is open. Returns 1 when the waiting message is due now (no dialog is open): the caller shows it and calls `ui_dialog_queue_take`. While a dialog
   is open it counts the pass and drops the message after DK_UI_MSG_PASSES. */
int ui_dialog_queue_pass(ui_dialog_queue *q, int open);

/* Takes the waiting message out (the queue is empty after); the texts stay valid until the next put. 0 when none waits. */
const ui_dialog_queue *ui_dialog_queue_take(ui_dialog_queue *q);

#endif
