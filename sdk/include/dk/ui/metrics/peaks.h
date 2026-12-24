/* <dk/ui/metrics/peaks.h>: the measurements of the peaks widget (<dk/ui/widgets/peaks.h>). The look is the Digitakt II slice editor's (finding 207 section 6 [V], ManualSliceEditorView): one vertical
   line for each column from the minimum to the maximum, no axis or grid, a silent column one pixel. Our additions: the display gain of a quiet sample and the zero line while there is no waveform. */
#ifndef DK_UI_METRICS_PEAKS_H
#define DK_UI_METRICS_PEAKS_H

enum {
    DK_PEAKS_MARGIN = 2,        /* rows kept clear above and below the loudest peak */
    DK_PEAKS_GAIN_MAX_Q8 = 2048 /* the display gain of a quiet sample, up to 8x (256 is off) */
};

#endif
