/* speed_sweep.c: the order of SPEED's values (speed_sweep.h). A plain turn sweeps the free words with each bar length placed where its speed falls,
   between the free word below it and the one above, so a slow turn passes ... w, bar, w + 1 ... and no step changes the speed by more than the step. */
#include "speed_sweep.h"

static int32_t bar_word(int code)
{
    return (XFADE_SPEED_SYNC + code) << 8;
}

/* The bar length of a stored value, -1 for a free value. */
static int bar_code(int32_t raw)
{
    int code = (raw >> 8) - XFADE_SPEED_SYNC;
    return raw < XFADE_SPEED_SYNC << 8 ? -1 : code > XFADE_BARS - 1 ? XFADE_BARS - 1 : code;
}

static int in_sweep(int32_t w)
{
    return w >= 0 && w < XFADE_FREE_TOP;
}

int32_t xfade_sweep_plain(int32_t raw, int32_t delta, const int32_t *stops)
{
    int code = bar_code(raw);
    int32_t from = raw;
    if (!delta)
        return raw;
    if (code >= 0) {
        if (!stops)
            return XFADE_FREE_TOP;
        int32_t w = stops[code];
        if (!in_sweep(w))
            return w < 0 ? 0 : XFADE_FREE_TOP;
        from =
            delta > 0 ? w : w + 1; /* the bar length's place: one step up is w + 1, one down is w */
    }
    int32_t to = from + delta;
    if (stops && (delta > 0 ? delta : -delta) <= XFADE_SWEEP_SNAP) {
        int best = -1;
        for (int c = 0; c < XFADE_BARS; c++) {
            int32_t w = stops[c];
            if (c == code || !in_sweep(w) ||
                (delta > 0 ? !(from <= w && w < to) : !(to <= w && w < from)))
                continue;
            if (best < 0 || (delta > 0 ? w < stops[best] : w > stops[best]))
                best = c;
        }
        if (best >= 0)
            return bar_word(best);
    }
    return to < 0 ? 0 : to > XFADE_FREE_TOP ? XFADE_FREE_TOP : to;
}

int32_t xfade_sweep_func(int32_t raw, int32_t delta, const int32_t *stops)
{
    int dir = delta > 0 ? 1 : delta < 0 ? -1 : 0;
    int code = bar_code(raw);
    if (!dir)
        return raw;
    if (!stops) {
        /* no region known: the bar lengths in order, entered at one bar */
        if (code < 0)
            return bar_word(3);
        code += dir;
        return bar_word(code < 0 ? 0 : code > XFADE_BARS - 1 ? XFADE_BARS - 1 : code);
    }
    /* places in half words: a free value w at 2w, a bar length between its word w and w + 1 at 2w + 1, so 0 and a bar length on its word stay
       two stops in speed order */
    int32_t at = code >= 0 ? 2 * stops[code] + 1 : 2 * raw, best = raw, best_at = 0;
    int found = 0;
    for (int c = -1; c < XFADE_BARS; c++) {
        int32_t w = c < 0 ? XFADE_SPEED_ZERO << 8 : stops[c], place = c < 0 ? 2 * w : 2 * w + 1;
        if ((c >= 0 && c == code) || w < XFADE_SYNC_LO - XFADE_SYNC_EDGE ||
            w > XFADE_SYNC_HI + XFADE_SYNC_EDGE)
            continue; /* needs less than 0.125x or more than 8x */
        if ((place - at) * dir > 0 && (!found || (place - best_at) * dir < 0)) {
            best = c < 0 ? w : bar_word(c);
            best_at = place;
            found = 1;
        }
    }
    return best;
}

int32_t xfade_sweep_place(int32_t raw, const int32_t *stops)
{
    int code = bar_code(raw);
    int32_t w = code < 0 ? raw : stops ? stops[code] : XFADE_FREE_TOP;
    return w < 0 ? 0 : w > XFADE_FREE_TOP ? XFADE_FREE_TOP : w;
}
