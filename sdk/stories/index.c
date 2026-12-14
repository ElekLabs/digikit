/* The stories of the build in one list (story.h). Add a file's list here. */
#include "stories.h"

enum { DK_STORY_MAX = 256 };

const dk_story *dk_story_list(unsigned *count)
{
    static dk_story all[DK_STORY_MAX];
    static unsigned n;
    if (!n) {
        const dk_story *(*const lists[])(unsigned *) = {dk_stories_glyphs, dk_stories_text,
                                                        dk_stories_widgets};
        for (unsigned i = 0; i < sizeof lists / sizeof lists[0]; i++) {
            unsigned k;
            const dk_story *s = lists[i](&k);
            for (unsigned j = 0; j < k && n < DK_STORY_MAX; j++)
                all[n++] = s[j];
        }
    }
    *count = n;
    return all;
}

const dk_story *dk_story_contracts(unsigned *count)
{
    static dk_story contracts[DK_STORY_MAX];
    static unsigned n;
    if (!n) {
        unsigned all_count;
        const dk_story *all = dk_story_list(&all_count);
        for (unsigned i = 0; i < all_count; i++)
            if (all[i].contract)
                contracts[n++] = all[i];
    }
    *count = n;
    return contracts;
}
