/* map.h: the onset maps of the stock sample slots (src/map.c): scanned in the background, cached in the digikit store, written into
   the DSP's `_xfade_map`. */
#ifndef XFADE_MAP_H
#define XFADE_MAP_H
#include <dk/core/module.h>

void xfade_map_open(
    dk_module_ctx
        *ctx); /* init: optional (without the device-test imports the stretch runs its detector) */
void xfade_map_close(void);
void xfade_map_tick(void);          /* the module's tick */
void xfade_map_hint(unsigned slot); /* UI task: a page shows this slot: its map comes first */
#endif
