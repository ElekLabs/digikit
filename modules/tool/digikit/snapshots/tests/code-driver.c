/* Host driver for the coder of knob lists (knob_code.c) and the list. A failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include "../src/c/knob/knob_code.h"

static knob of(uint32_t module, uint32_t item, uint8_t track, int16_t target)
{
    return (knob){{module, item}, track, target, (int16_t)-target, 0};
}

int main(void)
{
    static knob_list list, back;
    static uint8_t bytes[KNOB_CODE_MAX];
    const knob knobs[] = {of(1, 36, 0, 100), of(2, 0xffffffffu, 0, -5), of(1, 0x2f1c, 0, 7),
                          of(1, 36, 1, 1)};
    for (int i = 0; i < 4; i++)
        assert(knob_list_put(&list, &knobs[i], KNOB_LIST_MAX) == 0);
    /* the group of module 1 on track 0 stays together */
    assert(list.count == 4 && list.knobs[1].id.item == 0x2f1c && list.knobs[2].id.module == 2);
    for (int with_before = 0; with_before < 2; with_before++) {
        const uint32_t n = knob_code_put(&list, with_before, bytes);
        assert(knob_code_get(bytes, n, with_before, &back) == 0 && back.count == 4);
        for (int i = 0; i < 4; i++) {
            const knob *a = &list.knobs[i], *b = &back.knobs[i];
            assert(a->id.module == b->id.module && a->id.item == b->id.item &&
                   a->track == b->track && a->target == b->target &&
                   b->before == (with_before ? a->before : 0));
        }
        /* bytes cut anywhere but between groups are no list: nothing of them is kept */
        assert(knob_code_get(bytes, n - 1, with_before, &back) == -1 && back.count == 0);
        const uint8_t count = bytes[5];
        bytes[5] = 200;
        assert(knob_code_get(bytes, n, with_before, &back) == -1 && back.count == 0);
        bytes[5] = count;
    }
    /* the sizes of the design: a device knob takes 4 bytes, a group 6 */
    knob_list_clear(&list);
    assert(knob_list_put(&list, &knobs[0], KNOB_LIST_MAX) == 0 &&
           knob_code_put(&list, 0, bytes) == 6 + 3);
    for (uint32_t i = 0; i < KNOB_LIST_MAX - 1; i++) {
        const knob k = of(1, 100 + i, 0, 0);
        assert(knob_list_put(&list, &k, KNOB_LIST_MAX) == 0);
    }
    const knob more = of(1, 999, 0, 0);
    assert(knob_list_put(&list, &more, KNOB_LIST_MAX) == -1 && list.count == KNOB_LIST_MAX);
    knob_list_remove(&list, 0);
    assert(list.count == KNOB_LIST_MAX - 1);
    /* the order of a walk: by track, module and item, whatever the order the knobs came in; a group stays together */
    knob_list_clear(&list);
    for (int i = 3; i >= 0; i--)
        assert(knob_list_put(&list, &knobs[i], KNOB_LIST_MAX) == 0);
    knob_list_sort(&list);
    for (int i = 1; i < list.count; i++)
        assert(knob_order(&list.knobs[i - 1], &list.knobs[i]) < 0);
    assert(list.count == 4 && list.knobs[0].id.item == 36 && list.knobs[1].id.item == 0x2f1c &&
           list.knobs[2].id.module == 2 && list.knobs[3].track == 1);
    /* a list in no order still refuses a knob that is there twice */
    knob_list_clear(&list);
    assert(knob_list_append(&list, &knobs[2], KNOB_LIST_MAX) == 0 &&
           knob_list_append(&list, &knobs[0], KNOB_LIST_MAX) == 0 &&
           knob_list_append(&list, &knobs[2], KNOB_LIST_MAX) == 0 &&
           knob_code_get(bytes, knob_code_put(&list, 0, bytes), 0, &back) == -1);
    return 0;
}
