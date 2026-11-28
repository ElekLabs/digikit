#include "table_view.h"
#include <dk/core/module.h>
#include <dk/platform/samples.h>
#include "wt.h"

typedef struct plot {
    uint32_t slot, token, frame; /* what `col` holds */
    int held;
    dk_sample_peak col[TABLE_VIEW_COLUMNS];
} plot;

static dk_sample_pool *g_pool;
static plot g_plot[2];
static int g_pending = -1; /* the plot whose window is being read, -1: none */
static int g_hold;

void table_view_init(dk_sample_pool *pool)
{
    g_pool = pool;
    g_plot[0].held = g_plot[1].held = 0;
    g_pending = -1;
    g_hold = 0;
}

void table_view_hold(int on)
{
    g_hold = on;
    g_pending = -1;
    if (on)
        g_plot[0].held = g_plot[1].held = 0;
}

unsigned table_view_frames(unsigned slot, uint32_t *token)
{
    dk_sample_info info;
    int mips;
    if (!g_pool || dk_sample_pool_status(g_pool, slot) != DK_SAMPLE_READY ||
        dk_sample_pool_info(g_pool, slot, &info) < 0)
        return 0;
    *token = info.token;
    return wt_shape(info.frames, &mips);
}

const dk_sample_peak *table_view_frame(unsigned which, unsigned slot, uint32_t token,
                                       unsigned frame)
{
    plot *p = &g_plot[which & 1u];
    dk_sample_peak col[TABLE_VIEW_COLUMNS];
    if (p->held && p->slot == slot && p->token == token && p->frame == frame)
        return p->col;
    if (p->held && (p->slot != slot || p->token != token))
        p->held = 0; /* another table: its frame is not this one's */
    if (!g_pool || g_hold)
        return p->held ? p->col : 0;
    /* One window at a time: the other plot waits for its turn, a new frame of this plot replaces its own request. */
    if (g_pending >= 0 && g_pending != (int)(which & 1u))
        return p->held ? p->col : 0;
    g_pending = (int)(which & 1u);
    int32_t n = dk_sample_pool_peaks_window(g_pool, slot, token, frame * WAVE_FRAME, WAVE_FRAME,
                                            TABLE_VIEW_COLUMNS, col, sizeof col);
    if (n == 0)
        return p->held ? p->col : 0; /* computing: asked again at the next draw */
    g_pending = -1;
    if (n != (int32_t)TABLE_VIEW_COLUMNS)
        return p->held ? p->col : 0;
    for (unsigned i = 0; i < TABLE_VIEW_COLUMNS; i++)
        p->col[i] = col[i];
    p->slot = slot;
    p->token = token;
    p->frame = frame;
    p->held = 1;
    return p->col;
}
