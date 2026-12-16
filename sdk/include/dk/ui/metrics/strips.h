/* <dk/ui/metrics/strips.h>: the heights of the title and hint strips of a screen. The stock title takes 8 rows: 7 rows of title bar plus a 1 row separator (the compact menu
   constructor sets the title height to 7; finding 203 section 3 [V], finding 188 section 3.1). The stock UI has no hint or footer strip (none found; finding 188): the hint strip is a
   digikit choice, not a stock fact, and mirrors the title. The stock title is an inverted bar with 1 pixel rounded ends and a centred text; a long title becomes ".." and its last n - 2 characters, other text is cut without an ellipsis (finding 203 section 2 [V]). The hint strip is digikit's own: its style is a digikit choice, documented as such. The one source of these numbers: the layout (<dk/ui/layout/strips.h>) and the components (title_bar.h, hint_strip.h) read them here. */
#ifndef DK_UI_METRICS_STRIPS_H
#define DK_UI_METRICS_STRIPS_H

enum {
    DK_STRIP_TITLE_BAR_H = 7, /* the lit rows of the title bar (finding 203 section 3), rows 0..6 */
    DK_STRIP_TITLE_H = 8,     /* the title strip: the bar and the separator row below it */
    DK_STRIP_HINT_H = 8,      /* the hint strip (digikit choice, mirrors the title) */
    DK_STRIP_TITLE_CENTRED =
        1, /* the stock title is centred (the stock study); `TEXT_X` is the least left column */
    DK_STRIP_TITLE_TEXT_X = 2, /* the title text: left column and top row in the strip */
    DK_STRIP_TITLE_TEXT_Y =
        0, /* capitals on bar rows 1..5 (finding 203 section 3 [V]: the text box starts at the bar's top) */
    DK_STRIP_TITLE_ROUND =
        1, /* the four corner pixels of the bar are not lit (1 pixel rounded ends) */
    DK_STRIP_TITLE_SHORTEN_PX =
        120, /* a longer title becomes ".." and the last n - 2 characters, n the characters of its start that fit this many pixels */
    DK_STRIP_HINT_TEXT_Y =
        1, /* the hint text: top row in the strip (below the dotted rule at row 0) */
    DK_STRIP_HINT_RULE_STEP = 2 /* the dotted rule: every second pixel */
};

#endif
