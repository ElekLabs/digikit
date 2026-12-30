/* The one way story lists are joined: the lists of the story files into one array (the contract lists of a section, the host runner's index). */
#include "stories.h"

unsigned dk_stories_gather(const dk_stories_list *lists, unsigned count, dk_story *out,
                           unsigned max)
{
    unsigned n = 0;
    for (unsigned i = 0; i < count; i++) {
        unsigned k;
        const dk_story *s = lists[i](&k);
        for (unsigned j = 0; j < k && n < max; j++)
            out[n++] = s[j];
    }
    return n;
}
