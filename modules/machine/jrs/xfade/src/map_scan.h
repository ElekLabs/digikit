/* map_scan.h: the scan of a sample for its onset map (the sorted frames at which a hit or a note starts; the time stretch of
   src/dsp/xfade.s takes its sync points from it). One streaming pass over the PCM, integers only, no import: it runs in a job step.
   tests/xfade_map.py is the model and describes the rules; tests/test_map_scan.py holds this file to it word for word. */
#ifndef XFADE_MAP_SCAN_H
#define XFADE_MAP_SCAN_H
#include <stdint.h>

#define XFADE_SCAN_CAP 256u /* onsets of a list at most */
#define XFADE_SCAN_HIST 40u
#define XFADE_SCAN_RING 4096u
#define XFADE_SCAN_PEND 16u

typedef struct xfade_scan {
    uint32_t n, hops, cap;
    int32_t p1, p2;
    uint32_t sub[3][8];
    uint32_t hist[XFADE_SCAN_HIST][3];
    uint32_t subs[8][3][8];
    int16_t ring[XFADE_SCAN_RING];
    int32_t last, lastpos;
    uint32_t pend[XFADE_SCAN_PEND + 1]; /* frame | strength << 28, ascending */
    uint32_t npend;
    uint32_t out[XFADE_SCAN_CAP];
    uint32_t count;
    uint32_t covered,
        full; /* full: the list is complete, `covered` is the frame of the first onset left out */
    uint32_t sde, sda, se0, sa0, se1, sa1, refr;
    int32_t hard_hops[XFADE_SCAN_HIST];
    uint32_t nhard;
} xfade_scan;

void xfade_scan_init(xfade_scan *s, uint32_t cap);
/* `frames` frames of big-endian PCM16, interleaved (the mean of two channels is scanned). 0 once the list is full: no more frames
   are needed. */
int xfade_scan_feed(xfade_scan *s, const uint8_t *pcm, uint32_t frames, uint32_t channels);
/* The end of the sample: s->out holds s->count words, s->covered the frames they cover. */
void xfade_scan_finish(xfade_scan *s);
#endif
