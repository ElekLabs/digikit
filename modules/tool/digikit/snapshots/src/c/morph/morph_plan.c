/* morph_plan: see morph_plan.h. */
#include "morph_plan.h"

#include "morph_blend.h"
#include "morph_choice.h"

typedef struct morph_ends {
    const way_back *now;
    const knob_list *a, *b;
    int32_t position;
    const snapshots_calls *calls;
} morph_ends;

static const knob *in(const knob_list *list, const knob *k)
{
    const int at = knob_list_find(list, k->id, k->track);
    return at < 0 ? 0 : &list->knobs[at];
}

/* One knob of A or B. */
static void move(const morph_ends *m, const knob *k, recall *out)
{
    const knob *held = in(&m->now->knobs, k);
    const int morphing = m->now->slot == WAY_BACK_MORPH;
    if (held && held->left) {
        recall_hold(out, held, m->calls);
        return;
    }
    int16_t current;
    if (recall_look(m->calls, k, &current, out) != RULES_HERE) {
        if (held)
            recall_hold(out, held, m->calls);
        return;
    }
    knob entry = held ? *held : *k;
    if (morphing && held && !rules_ours(current, held)) {
        entry.left = 1;
        recall_hold(out, &entry, m->calls);
        return;
    }
    const int16_t own = rules_before(current, held);
    const knob *a = in(m->a, k), *b = in(m->b, k);
    const int16_t at_a = a ? a->target : own, at_b = b ? b->target : own;
    if (morph_is_choice(m->calls, k->id)) {
        const int was_b = !morphing || !held || at_a == at_b ? -1
                          : current == at_b                  ? 1
                          : current == at_a                  ? 0
                                                             : -1;
        entry.target = morph_choice_is_b(m->position, was_b) ? at_b : at_a;
    } else {
        entry.target = morph_number(at_a, at_b, m->position);
    }
    entry.before = own;
    entry.left = 0;
    recall_hold(out, &entry, m->calls);
    if (current != entry.target)
        recall_write_knob(out, &entry, entry.target, current, 0);
}

/* A knob of the way back that neither A nor B holds: it goes back, as with off. */
static void drop(const morph_ends *m, const knob *k, recall *out)
{
    int16_t current;
    if (k->left)
        return;
    if (recall_look(m->calls, k, &current, out) != RULES_HERE)
        recall_hold(out, k, m->calls);
    else if (rules_ours(current, k) && current != k->before)
        recall_write_knob(out, k, k->before, current, 1);
}

void morph_plan(const way_back *now, const knob_list *a, const knob_list *b, int32_t position,
                const snapshots_calls *calls, recall *out)
{
    const morph_ends m = {now, a, b, position, calls};
    recall_clear(out);
    out->next.slot = WAY_BACK_MORPH;
    for (int i = 0; i < a->count; i++)
        move(&m, &a->knobs[i], out);
    for (int i = 0; i < b->count; i++)
        if (!in(a, &b->knobs[i]))
            move(&m, &b->knobs[i], out);
    for (int i = 0; i < now->knobs.count; i++) {
        const knob *k = &now->knobs.knobs[i];
        if (!in(a, k) && !in(b, k))
            drop(&m, k, out);
    }
}
