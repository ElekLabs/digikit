/* stories.h: the story lists of the files of sdk/stories, gathered by index.c. Layout: glyphs.c and text.c, then widgets/<component>.c and
   components/<component>.c, one file per public component of that tier (the section of the preview is derived from the place). */
#ifndef DK_STORIES_H
#define DK_STORIES_H
#include "story.h"

const dk_story *dk_stories_glyphs(unsigned *count);
const dk_story *dk_stories_text(unsigned *count);
const dk_story *dk_stories_widgets_encoder(unsigned *count);
const dk_story *dk_stories_widgets_level(unsigned *count);
const dk_story *dk_stories_widgets_tune(unsigned *count);
const dk_story *dk_stories_widgets_slot(unsigned *count);
const dk_story *dk_stories_widgets_zoom(unsigned *count);
const dk_story *dk_stories_widgets_value_glyph(unsigned *count);
const dk_story *dk_stories_widgets_all(unsigned *count);
const dk_story *dk_stories_components_title_bar(unsigned *count);
const dk_story *dk_stories_components_selection_row(unsigned *count);
const dk_story *dk_stories_components_hint_strip(unsigned *count);
const dk_story *dk_stories_components_page_dots(unsigned *count);
const dk_story *dk_stories_components_value_bar(unsigned *count);
const dk_story *dk_stories_components_scrollbar(unsigned *count);
const dk_story *dk_stories_components_param_row(unsigned *count);
const dk_story *dk_stories_components_sub_canvas(unsigned *count);

#endif
