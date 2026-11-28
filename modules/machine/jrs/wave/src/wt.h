/* wt.h: the WAVE table format (wave_params.h) and the integer FFT that builds it. A table of n frames holds WAVE_LEVELS band-limited
   copies of every frame; wt_analyse takes one 2048-sample frame to its harmonics and wt_store writes all levels of a frame from them.
   Pure integer code on caller memory (no imports), so the worker task and the host tests run it as it is. */
#ifndef WAVE_WT_H
#define WAVE_WT_H
#include <stdint.h>
#include "wave_params.h"

#define WT_HARMONICS (WAVE_FRAME / 2) /* harmonics 0 .. 1023; 0 (DC) is never stored */
#define WT_PEAK                                                                                    \
    28000 /* the level a normalised frame peaks at: room for the overshoot of the lower levels */

/* Working memory of one frame, about 40 KiB: allocate it for the job, wt_init it once. */
typedef struct wt_work {
    int32_t sn[WAVE_FRAME];                 /* sin(2 pi k / 2048), Q30 */
    int32_t re[WAVE_FRAME], im[WAVE_FRAME]; /* the FFT in place */
    int32_t hre[WT_HARMONICS],
        him[WT_HARMONICS]; /* the frame's harmonics: frame[i] * 256 = sum of 2 (hre cos - him sin)(2 pi h i / 2048) */
} wt_work;

void wt_init(wt_work *w);
/* Frame size and first-frame offset (in units of the table's frame count) of level k. */
uint32_t wt_level_size(unsigned k);
uint32_t wt_level_cum(unsigned k);
/* The harmonics of 2048 samples (DC dropped). */
void wt_analyse(wt_work *w, const int16_t *frame);
/* Level k of the frame in w->re (times 256), from the harmonics; returns its peak (absolute, times 256). */
uint32_t wt_synth(wt_work *w, unsigned k);
/* Writes all levels of frame j of a table of n frames (`table` holds n * WAVE_MIP_FRAME samples) from the harmonics.
   gain_q16: 65536 keeps the level; 0 normalises the frame to WT_PEAK. Samples are clipped to int16. */
void wt_store(wt_work *w, int16_t *table, unsigned n, unsigned j, uint32_t gain_q16);
/* In-place radix-2 FFT of 2^log2n points (log2n at most 11), unscaled both ways: int16 input grows to 27 bits at most. */
void wt_fft(wt_work *w, unsigned log2n, int forward);
/* The frame count of a pool entry of `frames` samples, as the DSP reads it (src/dsp/wave.s): n * WAVE_MIP_FRAME samples (n at most 64)
   are a table with mips (*mips = 1), anything else a raw table of frames / 2048 frames, 64 at most (0: too short for a table). */
unsigned wt_shape(uint32_t frames, int *mips);
/* Integer square root of a 64-bit value. */
uint32_t wt_isqrt(uint64_t v);
#endif
