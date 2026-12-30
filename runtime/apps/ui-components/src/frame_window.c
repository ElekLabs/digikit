/* core/ui-components: the frames and columns of a frame window (<dk/sample/frame_window.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/sample/frame_window.h>

/* Private: floor(value * n / d), exact, in 32 bits, for d >= 1 and any n (the result is taken modulo 2^32; the callers keep it within a frame count or a column count). The quotient
   q = value / d and the remainder r = value % d are taken apart: q * n is one product, and r * n / d is built from the bits of n, top first, doubling a quotient and a remainder that both
   stay below d (a doubling that would pass 2^32 is compared as rem >= d - rem) and adding r for each set bit. There is no 64-bit product and no rounding: this is the algorithm of `fraction`
   in packages/dkcontrols/src/sample_viewport.rs, step for step (one rule in two spellings: the C tests could not link the crate; docs/plans/digikit-menu.md has the follow-up), and both are tested against the 64-bit product. */
static uint32_t scale(uint32_t value, uint32_t n, uint32_t d)
{
    uint32_t q = value / d, r = value % d, hi = 0, rem = 0;
    int bit = 32;
    while (bit > 0 && !((n >> (bit - 1)) & 1u))
        bit--;
    while (bit > 0) {
        uint32_t carry;
        bit--;
        carry = rem >= d - rem;
        rem = carry ? rem - (d - rem) : rem + rem;
        hi = (hi << 1) + carry;
        if ((n >> bit) & 1u) {
            carry = r >= d - rem;
            rem = carry ? r - (d - rem) : rem + r;
            hi += carry;
        }
    }
    return q * n + hi;
}

int32_t dk_frame_window_column(const dk_frame_window *w, uint32_t frame)
{
    uint32_t span = w->span ? w->span : 1;
    if (w->columns < 2 || frame < w->first)
        return 0;
    if (frame - w->first > span)
        return (int32_t)w->columns - 1;
    return (int32_t)scale(frame - w->first, w->columns - 1, span);
}

int32_t dk_frame_window_place(const dk_frame_window *w, uint32_t frame)
{
    uint32_t away = frame < w->first ? w->first - frame : frame - w->first;
    int32_t columns = (int32_t)scale(away, w->columns - 1, w->span ? w->span : 1);
    return frame < w->first ? -columns : columns;
}

uint32_t dk_frame_window_frame(const dk_frame_window *w, uint32_t column)
{
    return w->first + scale(w->span ? w->span : 1, column, w->columns ? w->columns : 1);
}
