/* <dk/ui/metrics/route.h>: the measurements of the route tags of an effect (<dk/ui/components/route.h>). The stock shows an effect's route only as the text of one row, `GAN  MASTER` or
   `GAN  SEND`, in SETTINGS > FX ROUTING (finding 65): the words are stock, the tags around them are a digikit choice (a compact row of tags, seven rows high like the compact popup
   list's bar, <dk/ui/metrics/list.h>). The one source of the route component. */
#ifndef DK_UI_METRICS_ROUTE_H
#define DK_UI_METRICS_ROUTE_H

enum {
    DK_ROUTE_TAG_H = 7,     /* rows of a tag: the compact list's bar */
    DK_ROUTE_TAG_PAD = 2,   /* columns between a tag's edge and its text */
    DK_ROUTE_TAG_GAP = 2,   /* columns between two tags */
    DK_ROUTE_TAG_TEXT_Y = 0 /* the text's top row in a tag, as in the compact list */
};

#endif
