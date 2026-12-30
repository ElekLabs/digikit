/* Host test of the waiting message of core/ui (src/dialog_queue.h, the same source core/ui links). */
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "../../../src/dialog_queue.h"

static ui_dialog_queue q;
void dq_reset(void)
{
    memset(&q, 0, sizeof q);
}
void dq_put(const char *l1, const char *l2)
{
    ui_dialog_queue_put(&q, l1, l2);
}
int dq_pending(void)
{
    return ui_dialog_queue_pending(&q);
}
int dq_pass(int open)
{
    return ui_dialog_queue_pass(&q, open);
}
/* The texts of the taken message joined with '|'; 0 when none waits. */
int dq_take(char *out, int size)
{
    const ui_dialog_queue *m = ui_dialog_queue_take(&q);
    if (!m)
        return 0;
    snprintf(out, (size_t)size, "%s|%s", m->line1, m->line2);
    return 1;
}
