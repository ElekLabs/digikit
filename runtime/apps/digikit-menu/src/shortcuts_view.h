/* shortcuts_view.h: the SHORTCUTS page as a view of the DIGIKIT menu: DIGIKIT > SHORTCUTS opens it. The model is Rust (`dksp_page.h`: the page over the shortcuts service, which the system package
   defines), the screen is `shortcuts_draw.h`; this view only joins them to the view stack: it draws the page, gives it the keys and the encoder, asks it for the chord the service captured on each
   redraw, opens the stock confirm the page asks for (on its tick, not from the draw), and closes when the page says so. One view at a time. Hand-written. */
#ifndef SHORTCUTS_VIEW_H
#define SHORTCUTS_VIEW_H
#include <dk/platform/ui.h>

/* What shortcuts_view_open answers. */
enum {
    SHORTCUTS_OPENED = 1,   /* it opened, or it is open already (nothing changes) */
    SHORTCUTS_NO_ROOM = -1, /* no memory, no view room, or a list too long for the page */
    SHORTCUTS_TOO_OLD =
        -2, /* the shortcuts service on the card is older than the page needs: it must be updated */
    SHORTCUTS_NO_SERVICE = 0 /* the shortcuts service is not loaded */
};

/* Opens the page on the actions the shortcuts service lists now. The caller says why when it did not open. */
int shortcuts_view_open(dk_ui *ui);

/* Closes the view; nothing when it is not open. */
void shortcuts_view_close(void);

#endif
