/* contexts.h: the Contexts gallery of the stories runner (contexts.c). Host only: it is not in the device viewer's sources and has no contract story. */
#ifndef DK_STORIES_CONTEXTS_H
#define DK_STORIES_CONTEXTS_H
#include "../story.h"

/* One image of the gallery: a page of a context. The runner draws the stories of the list below through `dk_gallery_run`. */
typedef struct dk_gallery_story {
    const char *name; /* contexts-<context>-<page>, the file name of its images */
    const char
        *desc; /* the caption: what the context is and which samples the page shows, in order */
    unsigned context; /* index into the contexts of contexts.c */
    unsigned page;    /* the page of that context, from 0 */
} dk_gallery_story;

/* The pages of every context for a `width` x `height` screen: the samples that fit a context's slot, `capacity` tiles to a page. Valid until the next call. */
const dk_gallery_story *dk_gallery_list(unsigned width, unsigned height, unsigned *count);

/* Draws `story` on `page` in a counted box (<dk/platform/sub_canvas.h>): what the boxes cut off is added to `cut`. */
void dk_gallery_run(const dk_gallery_story *story, const dk_canvas *page, dk_clip_count *cut);

#endif
