/* <dk/ui/metrics/value_bar.h>: the horizontal value bar: 7 rows high with a one-pixel frame (a digikit choice; the stock bars of the firmware draw in their own screens). The one source of
   the value bar component (<dk/ui/components/value_bar.h>); a layout box of DK_VALUE_BAR_HEIGHT rows gives the bar its stock height. */
#ifndef DK_UI_METRICS_VALUE_BAR_H
#define DK_UI_METRICS_VALUE_BAR_H

enum {
    DK_VALUE_BAR_HEIGHT = 7, /* the stock height of the bar */
    DK_VALUE_BAR_INSET = 1   /* the frame: the fill starts this far inside the box */
};

#endif
