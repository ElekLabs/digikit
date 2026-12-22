/* <dk/ui/metrics/browser_list.h>: the measurements of the stock preset browser list (finding 210 [D], read from the SoundBrowser paint, DT2 1.17): one tall inverted block that does not move, and compact
   rows at pitch 6 above and below it. Rows are counted from the top of the box under the title bar (screen row 8 of the stock); columns from the left of the list area (the box less the scroll strip). */
#ifndef DK_UI_METRICS_BROWSER_LIST_H
#define DK_UI_METRICS_BROWSER_LIST_H

enum {
    DK_BROWSER_BLOCK_Y = 13, /* the tall block's top row (stock screen row 21) */
    DK_BROWSER_BLOCK_H = 20, /* its rows (21..40) */
    DK_BROWSER_BLOCK_X = 1,  /* its left column; it runs to the list area's right edge */
    DK_BROWSER_BLOCK_TEXT_X =
        2, /* the left column of the top line and of the name, and the margin of the top line's right text */
    DK_BROWSER_BLOCK_TOP_Y =
        1, /* the top line's text box top row in the block: the firmware draws the small font's glyphs one row lower (stock capitals rows 23..27) */
    DK_BROWSER_BLOCK_NAME_Y =
        3, /* the large name's text box top row in the block: the large font's glyphs sit two rows lower (stock capitals rows 30..38) */
    DK_BROWSER_ROW_PITCH =
        6,                /* compact rows: one row to the next; also the rows a compact row draws */
    DK_BROWSER_ROW_X = 2, /* their text column */
    DK_BROWSER_ROW_GAP =
        4, /* between the bank and slot and the name: a space of the small font (2 px and its 1 px spacing) and the 1 px stock keeps after it (stock name column 25 after "A:003" ending at 19; finding 210 section 3) */
    DK_BROWSER_TAG_GAP =
        6, /* digikit's: between a compact row's name and its tag at the right (not stock): one character of the small font and one more, so a cut name does not read as part of the tag */
    DK_BROWSER_BLOCK_TOP_GAP =
        3, /* digikit's: between the block's top line left text and its right text, at least (the left text is cut to keep it); one space of the small font like the rows' */
    DK_BROWSER_HEADER_GAP =
        3, /* digikit's: between a group header's text and the rule that runs on to the row's right margin */
    DK_BROWSER_HEADER_RULE_Y =
        3, /* digikit's: the header rule's row below the row's text box top, the middle of the capitals' five rows (rows 1..5 of the box) */
    DK_BROWSER_ABOVE_Y =
        5, /* the text box top row of the row just above the block (then every pitch up; capitals 14..18 on screen, one below the box top) */
    DK_BROWSER_BELOW_Y =
        34 /* the text box top row of the row just below the block (then every pitch down; capitals 43..47 on screen) */
};

#endif
