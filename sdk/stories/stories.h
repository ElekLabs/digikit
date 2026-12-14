/* stories.h: the story lists of the files of sdk/stories, gathered by index.c. */
#ifndef DK_STORIES_H
#define DK_STORIES_H
#include "story.h"

const dk_story *dk_stories_glyphs(unsigned *count);
const dk_story *dk_stories_text(unsigned *count);
const dk_story *dk_stories_widgets(unsigned *count);

#endif
