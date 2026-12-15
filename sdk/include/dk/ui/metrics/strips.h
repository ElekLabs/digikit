/* <dk/ui/metrics/strips.h>: the heights of the title and hint strips of a screen. The stock title takes 8 rows: 7 rows of title bar plus a 1 row separator (the compact menu
   constructor sets the title height to 7; finding 188 section 3.1, with the addresses). The stock UI has no hint or footer strip (none found; finding 188): the hint strip is a
   digikit choice, not a stock fact, and mirrors the title. The stock title is an inverted bar with 1 pixel rounded ends and a centred text; a long title becomes ".." and its tail, other text is cut (stock study; the ends and the shortening are not drawn yet). The hint strip is digikit's own: its style is a digikit choice, documented as such. The one source of these numbers: the layout (<dk/ui/layout/strips.h>) and the components (title_bar.h, hint_strip.h) read them here. */
#ifndef DK_UI_METRICS_STRIPS_H
#define DK_UI_METRICS_STRIPS_H

enum {
    DK_STRIP_TITLE_H = 8, /* the title strip: 7 rows and the separator row */
    DK_STRIP_HINT_H = 8,  /* the hint strip (digikit choice, mirrors the title) */
    DK_STRIP_TITLE_CENTRED = 1, /* the stock title is centred (the stock study); `TEXT_X` is the least left column */
    DK_STRIP_TITLE_TEXT_X = 2, /* the title text: left column and top row in the strip */
    DK_STRIP_TITLE_TEXT_Y = 1,
    DK_STRIP_HINT_TEXT_Y = 1,  /* the hint text: top row in the strip (below the dotted rule at row 0) */
    DK_STRIP_HINT_RULE_STEP = 2 /* the dotted rule: every second pixel */
};

#endif
