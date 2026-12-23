/* The answers of the questions that could not be shown (answer_queue.h). Pure logic: the runtime call is the owner pair of owner_call.h. */
#include "answer_queue.h"
#include "owner_call.h"

int32_t ui_answers_put(ui_answers *a, uintptr_t owner, ui_dialog_done_fn *done, void *arg,
                       int32_t answer)
{
    if (!done)
        return -1;
    for (uint32_t i = 0; i < UI_ANSWERS; i++) {
        if (a->entry[i].done)
            continue;
        a->entry[i].done = done;
        a->entry[i].arg = arg;
        a->entry[i].owner = owner;
        a->entry[i].answer = answer;
        a->entry[i].due = 0;
        return 0;
    }
    return -1;
}

uint32_t ui_answers_run(ui_answers *a)
{
    uint32_t given = 0;
    for (uint32_t i = 0; i < UI_ANSWERS; i++)
        if (a->entry[i].done)
            a->entry[i].due = 1;
    for (uint32_t i = 0; i < UI_ANSWERS; i++) {
        ui_dialog_done_fn *done = a->entry[i].done;
        void *arg = a->entry[i].arg;
        uintptr_t owner = a->entry[i].owner;
        int32_t answer = a->entry[i].answer;
        uint32_t as;
        if (!done || !a->entry[i].due)
            continue;
        a->entry[i].done = 0;
        as = ui_owner_enter(owner);
        done(arg, answer);
        ui_owner_leave(as);
        given++;
    }
    return given;
}

uint32_t ui_answers_drop_owner(ui_answers *a, uintptr_t owner)
{
    uint32_t n = 0;
    for (uint32_t i = 0; i < UI_ANSWERS; i++)
        if (a->entry[i].done && a->entry[i].owner == owner) {
            a->entry[i].done = 0;
            n++;
        }
    return n;
}

uint32_t ui_answers_pending(const ui_answers *a)
{
    uint32_t n = 0;
    for (uint32_t i = 0; i < UI_ANSWERS; i++)
        if (a->entry[i].done)
            n++;
    return n;
}
