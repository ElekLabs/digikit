/* story.h: a story is a C function that draws one component in one named state on a `const dk_canvas *`. The runner (packages/dkstories) draws every
   story on the host reference canvas, per device, into a 1-bit image and compares it with the committed golden (sdk/stories/README.md).
   A story draws only through the canvas it is given, so its image is a pure function of the component's code. */
#ifndef DK_STORY_H
#define DK_STORY_H
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>

/* A story is declared as `{"name", draw, contract, "desc", canvas}`: tools read the declarations from the sources, so keep each on one statement with plain string literals.
   - `name`: lower-case letters, digits and '-'; the file name of its images. It starts with the component's name (`title-bar-long` belongs to `title_bar`).
   - `<component>-showcase`: the one clean story of the component: typical use, centred through the layout tier, nothing clipped (stories:check fails a showcase with a clipped pixel).
     The preview lists it first; every other story of the component is under "Edge cases".
   - `draw`: draws the story on the canvas it is given (the page of the screen). Geometry comes from the layout tier; a literal number is a value or a text. An edge case that clips
     on purpose may offset a box explicitly and says so in its `desc`.
   - `contract`: the public component this story is the contract story of (for example "encoder"; a `dk/ui/widgets/<name>.h` or `dk/ui/components/<name>.h` component is its base name,
     with underscores: "title_bar"), or 0. Every public component has exactly one: tools/nx/check-stories.mjs derives the components from the headers. Only contract stories run on the
     device.
   - `desc`: one line for the preview's caption: what the image shows.
   - `canvas`: the canvas the story is drawn on, `DK_STORY_PAGE` or `DK_STORY_SCREEN`, the fifth element: `{"name", draw, 0, "desc", DK_STORY_SCREEN}`. A story of a component that places itself on the
     screen, as a side panel at the screen's edge or a search bar on its last rows, is a screen story: the host runner draws it on the whole screen of the device's `[screen]` size and the device viewer opens it on its full-screen canvas,
     so its coordinates are the screen's (finding 207). Every other story draws on the machine page canvas (99 x 53), where its layout fills the box it is given. */
typedef enum dk_story_canvas {
    DK_STORY_PAGE = 0,   /**< the machine page canvas, 99 x 53 */
    DK_STORY_SCREEN = 1, /**< the whole screen of the device */
    /** Or'ed to either: the story cuts a text on purpose (a long name or label); `DK_STORY_PAGE | DK_STORY_CUTS_TEXT`. A story without it fails stories:check when a component or a box
        leaves characters out of a text. */
    DK_STORY_CUTS_TEXT = 2,
    /** Or'ed to a screen story that a device test compares with its screen: the runner writes the box of each text beside the golden (`<name>.boxes.json`, host/boxes.c). */
    DK_STORY_BOXES = 4
} dk_story_canvas;

typedef struct dk_story {
    const char *name;
    void (*draw)(const dk_canvas *canvas);
    const char *contract;
    const char *desc;
    int32_t
        canvas; /**< a `dk_story_canvas`, with `DK_STORY_CUTS_TEXT` for a story that cuts a text on purpose */
} dk_story;

/* Draws `draw` on `page` in a counted box (<dk/platform/sub_canvas.h>): what the page edge and every box inside it cut off is added to `cut`. The runner's one entry into a story: stories/run.c. */
void dk_story_run(void (*draw)(const dk_canvas *), const dk_canvas *page, dk_clip_count *cut);

#ifdef DK_TEXT_CUT_COUNTED
/* Where what the components of the story in hand leave out of a text is counted; NULL: nowhere (stories/run.c). */
void dk_story_count_cuts(dk_clip_count *cut);
#endif

/* The glyph of the default set with this id (for example "widget/knob"), or NULL: the runner builds it from the set. */
const dk_glyph *dk_story_glyph(const char *id);

/* A glyph of the default set with its id: `dk_story_glyph_list` is every glyph the runner draws, sorted by id (the host: the whole set; a viewer module: the rows of its section, section.c). */
typedef struct dk_story_glyph_entry {
    const char *id;
    const dk_glyph *glyph;
} dk_story_glyph_entry;
const dk_story_glyph_entry *dk_story_glyph_list(unsigned *count);

/* The number of the device the story is drawn for, as `dk_module_ctx_device` gives it on the device. The host runner only. */
uint32_t dk_story_device(void);

/* What the firmware of the device the story is drawn for does on `hold` with a press of the `count` keys from `press` (devices/<device>-keys.toml, as the shortcuts service answers
   it on the device): 1 and the name in `name` (`max` bytes, NUL-terminated), or 0 when the keys are free. The host runner only. */
int dk_story_stock_action(uint32_t hold, uint32_t press, uint32_t count, char *name, uint32_t max);

/* Every story of the host runner and its count: written by packages/dkstories/build.rs from the story files. */
const dk_story *dk_story_list(unsigned *count);

/* The contract stories of the section the viewer module is built for (`<tier>/contracts.c`, linked by that module's `section.c`): what the device viewer shows. */
const dk_story *dk_story_section(unsigned *count);

#endif
