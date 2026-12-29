/**
 * @file dk/ui/metrics/peaks.h
 * These are the measurements of the waveform peaks.
 */
#ifndef DK_UI_METRICS_PEAKS_H
#define DK_UI_METRICS_PEAKS_H

enum {
    DK_PEAKS_MARGIN = 2,        /**< the clear rows above and below the highest peak */
    DK_PEAKS_GAIN_MAX_Q8 = 2048 /**< the most gain for a quiet sample, times 256: 8 times */
};

#endif
