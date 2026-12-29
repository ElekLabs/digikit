/**
 * @file dk/ui/components/empty_page.h
 * An empty page tells the user that a screen has nothing to show. It has a few words in the large font, and optionally a picture and a hint.
 *
 * Use it in place of a list with no rows. Give `dk_empty_page_draw` the screen, the words and, if a key helps here, the word of the hint.
 * The hint line alone is `dk_empty_page_hint_draw`: an arrow and one word, for the key that points to the right.
 *
 * Limits: the words are one line in the large font, so they use only the characters of that font. The call does not cut words that are wider than the box.
 */
#ifndef DK_UI_COMPONENTS_EMPTY_PAGE_H
#define DK_UI_COMPONENTS_EMPTY_PAGE_H
/* For maintainers: digikit's own (the empty state of the browser list is one small line). The draw is runtime/apps/ui-components/src/empty_page.c, compiled into whoever uses it. */
#include <dk/platform/sub_canvas.h>
#include <dk/ui/metrics/empty_page.h>

/**
 * Draws an arrow that points right and a word, at a fixed column that centres a short word on a screen. It does not clear the box.
 * @param c the box, `DK_EMPTY_PAGE_HINT_H` rows; NULL or a canvas without a `fill_rect` or `text` call draws nothing
 * @param word the word; NULL draws nothing
 */
void dk_empty_page_hint_draw(const dk_canvas *c, const char *word);

/**
 * Clears the box `c` and draws an empty page in it.
 * @param c the box, usually the screen; NULL or a canvas without a `fill_rect`, `text`, `text_in` or `text_width_in` call draws nothing
 * @param picture a glyph above the words, or NULL. With it, the words are lower
 * @param words the words, in the large font; NULL for none
 * @param hint the word of the hint line at the bottom, or NULL for no hint
 */
void dk_empty_page_draw(const dk_canvas *c, const dk_glyph *picture, const char *words,
                        const char *hint);
#endif
