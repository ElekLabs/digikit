/* The waiting message of core/ui (dialog_queue.h). Pure logic: no firmware, no runtime. */
#include "dialog_queue.h"

static void copy(char *to, const char *from)
{
    uint32_t n = 0;
    while (from && from[n] && n + 1 < UI_MSG_TEXT) {
        to[n] = from[n];
        n++;
    }
    to[n] = 0;
}

int ui_dialog_queue_pending(const ui_dialog_queue *q)
{
    return q->used;
}

void ui_dialog_queue_put(ui_dialog_queue *q, const char *line1, const char *line2)
{
    q->used = 1;
    copy(q->line1, line1);
    copy(q->line2, line2);
    q->waited = 0;
}

int ui_dialog_queue_pass(ui_dialog_queue *q, int open)
{
    if (!q->used)
        return 0;
    if (!open)
        return 1;
    if (++q->waited >= DK_UI_MSG_PASSES)
        q->used = 0;
    return 0;
}

const ui_dialog_queue *ui_dialog_queue_take(ui_dialog_queue *q)
{
    if (!q->used)
        return 0;
    q->used = 0;
    return q;
}
