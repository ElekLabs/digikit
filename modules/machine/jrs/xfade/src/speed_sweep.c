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
    for (int i = 0; i < XFADE_BARS; i++) {
        int c = dir > 0 ? i : XFADE_BARS - 1 - i;
        int32_t w = stops[c];
        if (w < 0 || w > 0x8000)
            continue; /* needs less than 0.25x or more than 4x */
        /* from a free value: the bar length past it, its place between w and w + 1 */
        int past = code >= 0 ? (dir > 0 ? c > code : c < code) : (dir > 0 ? w >= raw : w < raw);
        if (past)
            return bar_word(c);
    }
    return raw;
}
