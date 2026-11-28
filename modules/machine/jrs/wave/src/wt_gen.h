/* wt_gen.h: GEN, the random table generator: WT_GEN_KEYS random harmonic spectra from a seed, morphed smoothly from frame to frame.
   The same seed and frame count give the same table, bit for bit. Pure integer code on caller memory. */
#ifndef WAVE_WT_GEN_H
#define WAVE_WT_GEN_H
#include "wt.h"

#define WT_GEN_KEYS 4
#define WT_GEN_HARMONICS 256

typedef struct wt_gen {
    uint16_t amp[WT_GEN_KEYS]
                [WT_GEN_HARMONICS];   /* amplitude of harmonic h + 1 in each key spectrum */
    uint16_t phase[WT_GEN_HARMONICS]; /* its phase, in 1/2048 of a turn, the same in every frame */
    unsigned frames;
} wt_gen;

void wt_gen_begin(wt_gen *g, uint32_t seed, unsigned frames);
/* The harmonics of frame j into w (then wt_store with gain 0 normalises and writes it). */
void wt_gen_frame(const wt_gen *g, wt_work *w, unsigned j);
#endif
