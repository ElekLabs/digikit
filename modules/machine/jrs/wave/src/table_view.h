/* table_view.h: the frames page 2 draws: 32 min/max columns of one 2048-sample frame of a pool entry, fetched in the background with the
   pool's peak window (one window per module, so the two plots take turns). UI task only. */
#ifndef WAVE_TABLE_VIEW_H
#define WAVE_TABLE_VIEW_H
#include <dk/core/module.h>
#include <dk/sample/pool.h>

#define TABLE_VIEW_COLUMNS 32u

void table_view_init(dk_sample_pool *pool); /* 0 (fini): empty */
/* Stops the fetches while the converter reads the pool with the same window (on != 0), and drops what is held. */
void table_view_hold(int on);
/* The table of pool entry `slot`: its frame count (0: no table there) and, when it is one, the token of its load. */
unsigned table_view_frames(unsigned slot, uint32_t *token);
/* The columns of frame `frame` of plot `which` (0 A, 1 B), or 0 while none is held. A frame that is being fetched shows the last one. */
const dk_sample_peak *table_view_frame(unsigned which, unsigned slot, uint32_t token,
                                       unsigned frame);
#endif
