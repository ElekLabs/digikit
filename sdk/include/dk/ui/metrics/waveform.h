/* <dk/ui/metrics/waveform.h>: the measurement of the waveform component (<dk/ui/components/waveform.h>) that is its own: the clear box round the status text. The rest is the measurements of its parts,
   <dk/ui/metrics/peaks.h>, range_markers.h and playhead.h (the stock source of the look is the Digitakt II slice editor, finding 207 section 6 [V]; the Digitone II and the Syntakt have no stock
   waveform view [V] and use it, so the component draws the same on all three devices). */
#ifndef DK_UI_METRICS_WAVEFORM_H
#define DK_UI_METRICS_WAVEFORM_H

enum {
    DK_WAVEFORM_STATUS_PAD = 2 /* clear pixels round the status text */
};

#endif
