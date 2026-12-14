/* <dk/ui/metrics/strips.h>: the heights of the title and hint strips of a screen. The stock title takes 8 rows: 7 rows of title bar plus a 1 row separator (the compact menu
   constructor sets the title height to 7; finding 188 section 3.1, with the addresses). The stock UI has no hint or footer strip (none found; finding 188): the hint strip is a
   digikit choice, not a stock fact, and mirrors the title. The one source of these numbers: the layout (<dk/ui/layout/strips.h>) and the components (title_bar.h, hint_strip.h) read them here. */
#ifndef DK_UI_METRICS_STRIPS_H
#define DK_UI_METRICS_STRIPS_H

enum {
    DK_STRIP_TITLE_H = 8, /* the title strip: 7 rows and the separator row */
    DK_STRIP_HINT_H = 8   /* the hint strip (digikit choice, mirrors the title) */
};

#endif
