/* wt_conv.h: a sample into table frames, three ways. Each frame of the table is made from one place of the sample. The caller reads
   what wt_conv_request asks for and gives it to wt_conv_feed, until that leaves the frame's harmonics in the work memory for wt_store.
     WT_CONV_FRAMES    2048 samples are the frame as it is: a standard wavetable file of 2048-sample frames
     WT_CONV_PITCH     the pitch is found (first on every fourth sample of 4096, then on two periods at full rate), one cycle is cut at
                       a rising zero crossing and resampled to 2048 samples
     WT_CONV_SPECTRAL  the magnitudes of the spectrum of 2048 samples (Hann window) become the harmonics, with fixed phases
   Pure integer code on caller memory. */
#ifndef WAVE_WT_CONV_H
#define WAVE_WT_CONV_H
#include "wt.h"

enum { WT_CONV_FRAMES, WT_CONV_PITCH, WT_CONV_SPECTRAL, WT_CONV_MODES };

#define WT_CONV_BUFFER 2080 /* the most samples of one request */
/* FRAMES keeps the file's level times 7 / 8: the lower levels of a full-scale frame overshoot it. */
#define WT_CONV_FRAMES_GAIN 57344u
#define WT_CONV_PERIOD_MIN 32
#define WT_CONV_PERIOD_MAX 1024

typedef struct wt_conv {
    unsigned mode, frames;  /* frames of the table */
    uint32_t first, length; /* the part of the sample the frames are spread over */
    unsigned stage;         /* PITCH: 0 the coarse read, 1 the cycle's read */
    uint32_t place;         /* the first sample of the frame's place */
    uint32_t coarse;        /* PITCH: the period of the coarse read, samples (0: no clear pitch) */
    uint32_t period_q8; /* PITCH: the period of the last frame with a clear pitch (0: none yet) */
    uint32_t
        gain; /* the gain for wt_store of the frame just fed: WT_CONV_FRAMES_GAIN, or 0 (normalise) */
    int16_t cycle[WAVE_FRAME];
} wt_conv;

/* The table's frame count for `want` frames (8, 16, 32 or 64) of the sample part [first, first + length): FRAMES of a part that holds
   fewer whole frames gives that many. 0: the part is too short for one frame. */
unsigned wt_conv_begin(wt_conv *c, unsigned mode, unsigned want, uint32_t first, uint32_t length);
/* What to read next for frame j: `count` values (at most WT_CONV_BUFFER), value k from the `step` samples at first + k * step: the
   sample itself for step 1, else one value that follows their extremes (the sum of their lowest value below 0 and their highest above
   0 does). Samples past the sample's end read as 0. */
void wt_conv_request(wt_conv *c, unsigned j, uint32_t *first, uint32_t *count, uint32_t *step);
/* The values of the last request. 1: the harmonics of the frame are in w (store them with c->gain); 0: ask again. */
int wt_conv_feed(wt_conv *c, wt_work *w, const int16_t *values);
/* PITCH, exposed for the tests: the period in samples of 1024 values four samples apart (a multiple of 4; 0: no clear pitch), and the
   period * 256 of full-rate samples that hold two periods and 16 more, near `coarse`. */
uint32_t wt_conv_coarse_period(const int16_t *values);
uint32_t wt_conv_fine_period(const int16_t *x, uint32_t coarse);
#endif
