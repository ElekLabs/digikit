/**
 * @file dk/ui/components/detail_row.h
 * The detail row is the opened row of a detail list. It has rounded corners, corner texts or key caps, a name in the large font and a state line.
 *
 * Use it through the detail list (<dk/ui/components/detail_list.h>), or give `dk_detail_row_draw` a box, what the corners show and the name.
 * A long name shows from its start. It scrolls when you keep a `dk_scroll_text` state and move it with `dk_detail_row_advance`.
 *
 * Limits: the block cuts a long name by whole characters.
 */
#ifndef DK_UI_COMPONENTS_DETAIL_ROW_H
#define DK_UI_COMPONENTS_DETAIL_ROW_H
/* For maintainers: digikit's own. The draw is runtime/apps/ui-components/src/detail_row.c, compiled into whoever uses it. */
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/key_caps.h>
#include <dk/ui/components/scroll_text.h>
#include <dk/ui/metrics/detail_list.h>

/** What the opened row shows around its name. All members zero shows the name only. */
typedef struct dk_detail_row {
    const char
        *left; /**< the text at the top left; NULL for none. When it is NULL, `keys` shows there */
    dk_key_combo keys; /**< the keys at the top left, as small caps; a press count of 0 for none */
    const char *right; /**< the text at the top right; NULL for none */
    const char *
        state; /**< the line below the name; NULL for none. With it, the block needs `DK_DETAIL_BLOCK_STATE_H` rows */
    int32_t signal; /**< not 0: a small square after the top left shows that a message came in */
    uint32_t
        device; /**< the device number, from `dk_module_ctx_device`; the names of the keys depend on it */
} dk_detail_row;

/**
 * Draws an opened row in the box `c`. The box is usually `DK_DETAIL_BLOCK_W` columns and `DK_DETAIL_BLOCK_H` or `DK_DETAIL_BLOCK_STATE_H` rows.
 * @param c the box; NULL or a canvas without the calls that the row needs draws nothing
 * @param row the corner texts and the state line; NULL draws the name only
 * @param name the name, in the large font; NULL for none
 * @param scroll the scroll state of the name, which `dk_detail_row_advance` moves; NULL shows the start of the name
 */
void dk_detail_row_draw(const dk_canvas *c, const dk_detail_row *row, const char *name,
                        const dk_scroll_text *scroll);

/**
 * Moves a long name of an opened row for the time since the last call.
 * @param c the box of the row; NULL does nothing
 * @param name the name; NULL is an empty name
 * @param state the scroll state that you keep; NULL does nothing
 */
void dk_detail_row_advance(const dk_canvas *c, const char *name, dk_scroll_text *state);
#endif
