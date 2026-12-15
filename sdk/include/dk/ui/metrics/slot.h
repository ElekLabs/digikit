/* <dk/ui/metrics/slot.h>: the sample slot cell (the SMP cell of the stock knob page, finding 188): a 22x17 cell with the 9x9 slot icon 4 rows down and the number 6 rows down, 2 pixels
   right of the icon. The one source of the slot widget (<dk/ui/widgets/slot.h>). */
#ifndef DK_UI_METRICS_SLOT_H
#define DK_UI_METRICS_SLOT_H

enum {
    DK_SLOT_WIDTH = 22,  /* the cell */
    DK_SLOT_HEIGHT = 17,
    DK_SLOT_GAP = 2,     /* between the icon and the number */
    DK_SLOT_ICON_Y = 4,  /* the icon's top row in the cell */
    DK_SLOT_TEXT_Y = 6   /* the number's top row in the cell */
};

#endif
