/* learn_screen: the header of LEARN drawn over the title rows of the page below it: the icon, the words and the step squares (the plain title bar and the step squares of
 * the catalogue). It only draws: learn_steps fills the struct. */
#ifndef MIDI_LEARN_SCREEN_H
#define MIDI_LEARN_SCREEN_H
#include <dk/ui/ui.h>

#define LEARN_STEPS 3u
#define LEARN_WORDS_BYTES 32

typedef struct learn_screen {
    const dk_glyph *icon; /* before the words, or NULL */
    uint32_t step;        /* 1 to LEARN_STEPS, 0 for no step squares */
    char words[LEARN_WORDS_BYTES];
} learn_screen;

void learn_screen_draw(const dk_canvas *c, const learn_screen *screen);

#endif
