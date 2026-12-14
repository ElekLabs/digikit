/* story.h: a story is a C function that draws one component in one named state on a `const dk_canvas *`. The runner (packages/dkstories) draws every
   story on the host reference canvas, per device, into a 1-bit image and compares it with the committed golden (sdk/stories/README.md).
   A story draws only through the canvas it is given, so its image is a pure function of the component's code. */
#ifndef DK_STORY_H
#define DK_STORY_H
#include <dk/platform/canvas.h>

typedef struct dk_story {
    const char *
        name; /* lower-case letters, digits and '-': the file name of its images; starts with the component's name */
    void (*draw)(const dk_canvas *canvas);
    /* The public component this story is the contract story of (for example "encoder"; a `dk/ui/widgets/<name>.h` or `dk/ui/components/<name>.h` component is its base name, with underscores: "title_bar"), or 0.
       Every public component has at least one: tools/nx/check-stories.mjs derives the components from the headers and fails one without. Only contract stories run on the device. */
    const char *contract;
} dk_story;

/* The glyph of the default set with this id (for example "widget/knob"), or NULL: the runner builds it from the set. */
const dk_glyph *dk_story_glyph(const char *id);

/* Every story of the build and its count: sdk/stories/index.c. */
const dk_story *dk_story_list(unsigned *count);

/* The contract stories only (those with a `contract`), in the order of the list: what the device viewer shows. */
const dk_story *dk_story_contracts(unsigned *count);

#endif
