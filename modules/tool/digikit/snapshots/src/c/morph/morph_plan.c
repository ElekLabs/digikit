/* morph_plan: see morph_plan.h. */
#include "morph_plan.h"

#include "morph_blend.h"
#include "morph_choice.h"

typedef struct morph_ends {
    uint8_t morphing; /* the way back is of MORPH */
    int32_t position;
    const snapshots_calls *calls;
} morph_ends;

/* One knob of A or B, with its entries in them and in the way back; 0: none. */
static void move(const morph_ends *m, const knob *a, const knob *b, const knob *held, recall *out)
{
    const knob *k = a ? a : b;
    if (held && held->left) {
        recall_hold_next(out, held, m->calls);
        return;
    }
    int16_t current;
    if (recall_look(m->calls, k, &current, out) != RULES_HERE) {
        if (held)
            recall_hold_next(out, held, m->calls);
        return;
    }
    knob entry = held ? *held : *k;
    if (m->morphing && held && !rules_ours(current, held)) {
        entry.left = 1;
        recall_hold_next(out, &entry, m->calls);
        return;
    }
    const int16_t own = rules_before(current, held);
    const int16_t at_a = a ? a->target : own, at_b = b ? b->target : own;
    if (morph_is_choice(m->calls, k->id)) {
        const int was_b = !m->morphing || !held || at_a == at_b ? -1
                          : current == at_b                     ? 1
                          : current == at_a                     ? 0
                                                                : -1;
        entry.target = morph_choice_is_b(m->position, was_b) ? at_b : at_a;
    } else {
        entry.target = morph_number(at_a, at_b, m->position);
    }
    entry.before = own;
    entry.left = 0;
    recall_hold_next(out, &entry, m->calls);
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
        recall_hold_next(out, k, m->calls);
    else if (rules_ours(current, k) && current != k->before)
        recall_write_knob(out, k, k->before, current, 1);
}

static const knob *head(const knob_list *list, int at)
{
    return at < list->count ? &list->knobs[at] : 0;
}

/* The first of two knobs in the order of the walk; 0 is after every knob. */
static const knob *first(const knob *x, const knob *y)
{
    return !x || (y && knob_order(y, x) < 0) ? y : x;
}

/* The knob of `list` at `*at` when it is `k`, and then `*at` is past it; else 0. */
static const knob *take(const knob_list *list, int *at, const knob *k)
{
    const knob *here = head(list, *at);
    if (!here || knob_order(here, k) != 0)
        return 0;
    (*at)++;
    return here;
}

void morph_plan(const way_back *now, const knob_list *a, const knob_list *b, int32_t position,
                const snapshots_calls *calls, recall *out)
{
    const morph_ends m = {now->slot == WAY_BACK_MORPH, position, calls};
    int in_a = 0, in_b = 0, in_now = 0;
    const knob *k;
    recall_clear(out);
    out->next.slot = WAY_BACK_MORPH;
    out->next.let_go = now->let_go;
    while ((k = first(first(head(a, in_a), head(b, in_b)), head(&now->knobs, in_now))) != 0) {
        const knob *of_a = take(a, &in_a, k), *of_b = take(b, &in_b, k);
        const knob *held = take(&now->knobs, &in_now, k);
        /* H: MORPH has left that track, with all its knobs */
        if ((now->let_go >> k->track) & 1u)
            continue;
        if (of_a || of_b)
            move(&m, of_a, of_b, held, out);
        else
            drop(&m, held, out);
    }
}
