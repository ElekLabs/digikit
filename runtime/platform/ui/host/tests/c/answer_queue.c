/* Host test of the answers of the questions that could not be shown (src/answer_queue.h, the same source core/ui links). */
#include <stdint.h>
#include <string.h>
#include "../../../src/answer_queue.h"

uint32_t rt_source(void);

#define TAGS 4
static ui_answers q;
static int calls[TAGS];
static int32_t answer[TAGS];
static uint32_t seen[TAGS];
static int ask_again; /* the callback of tag 0 asks one more question when it runs */

static void done(void *arg, int32_t a)
{
    int tag = (int)(intptr_t)arg;
    calls[tag]++;
    answer[tag] = a;
    seen[tag] = rt_source();
    if (tag == 0 && ask_again) {
        ask_again = 0;
        ui_answers_put(&q, 5, done, (void *)(intptr_t)1, 0);
    }
}

void aq_reset(void)
{
    memset(&q, 0, sizeof q);
    memset(calls, 0, sizeof calls);
    memset(answer, 0, sizeof answer);
    memset(seen, 0, sizeof seen);
    ask_again = 0;
}
int32_t aq_put(uintptr_t owner, int tag, int32_t a)
{
    return ui_answers_put(&q, owner, done, (void *)(intptr_t)tag, a);
}
int32_t aq_put_no_done(void)
{
    return ui_answers_put(&q, 1, 0, 0, 0);
}
void aq_ask_again(void)
{
    ask_again = 1;
}
uint32_t aq_run(void)
{
    return ui_answers_run(&q);
}
uint32_t aq_drop(uintptr_t owner)
{
    return ui_answers_drop_owner(&q, owner);
}
uint32_t aq_pending(void)
{
    return ui_answers_pending(&q);
}
int aq_calls(int tag)
{
    return calls[tag];
}
int32_t aq_answer(int tag)
{
    return answer[tag];
}
uint32_t aq_seen(int tag)
{
    return seen[tag];
}
