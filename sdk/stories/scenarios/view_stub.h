/* view_stub.h: the view pool of the scenario stories that drive a full-screen view: it keeps the one view's callbacks, so a frame is the screen after the keys went through its `input` and one
   `draw`. Included by the story files of such views; the stories are one translation unit, so it is defined once. */
#ifndef DK_STORY_VIEW_STUB_H
#define DK_STORY_VIEW_STUB_H
#include <dk/platform/ui.h>

static dk_ui_view_desc story_view;

dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *desc)
{
    (void)ui;
    story_view = *desc;
    return (dk_ui_view *)&story_view;
}

/* a real pool sweeps the view and tells it (`closed`); here the story that needs it does: the stories share this one view */
void dk_ui_view_close(dk_ui_view *view)
{
    (void)view;
}

#endif
