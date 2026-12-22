/* The SHORTCUTS page's draw (shortcuts_draw.h). */
#include <stddef.h>
#include <dk/ui/ui.h>
#include "shortcuts_draw.h"

/* what the hint strip says in each state of the page */
#define HINT_LIST "YES RECORD  FUNC+NO RESET"
#define HINT_CAPTURING "PRESS THE NEW KEYS  NO CANCELS"

static const char *text_or_null(const char *t)
{
    return t[0] ? t : 0;
}

/* "TAKEN BY <module>" in `out` (cut to its size): the top line of the cursor's block when another module holds the keys of its row. */
static const char *taken_by(char *out, size_t size, const char *winner)
{
    static const char head[] = "TAKEN BY ";
    size_t n = 0;
    for (size_t i = 0; head[i] && n + 1 < size; i++)
        out[n++] = head[i];
    for (size_t i = 0; winner[i] && n + 1 < size; i++)
        out[n++] = winner[i];
    out[n] = 0;
    return out;
}

/* The items of the rows: a header per module; an action shows its label and its keys at the right (the fixed column); in the cursor's block the top line says its keys, or who holds them when it
   clashes, and its marks. */
static uint32_t fill_items(shortcuts_screen *s, const dksp_page *page)
{
    uint32_t n = dksp_page_count(page);
    if (n > SHORTCUTS_ROWS_MAX)
        return 0;
    for (uint32_t i = 0; i < n; i++) {
        dksp_row *r = &s->rows[i];
        dksp_page_row(page, i, r);
        if (r->kind == DKSP_ROW_HEADER) {
            s->items[i] = dk_browser_item_header(r->name);
        } else {
            const char *top = r->keys;
            if ((r->marks & DKSP_MARK_CLASH) && r->winner[0])
                top = taken_by(s->taken[i], sizeof s->taken[i], r->winner);
            s->items[i] = dk_browser_item_make(top, r->name, text_or_null(r->marks_text), 0,
                                               text_or_null(r->keys));
        }
    }
    return n;
}

void shortcuts_screen_init(shortcuts_screen *s)
{
    s->scroll = dk_scroll_text_make();
}

void shortcuts_draw(const dk_canvas *c, shortcuts_screen *s, const dksp_page *page)
{
    dk_browser_list_style style = dk_browser_list_style_stock();
    dk_sub_canvas title, body, hint;
    dksp_prompt prompt;
    uint32_t n = fill_items(s, page);
    dk_browser_view view = {s->items, n, dksp_page_cursor(page), "NO ACTIONS", &s->scroll};
    const char *hint_text = HINT_LIST;
    style.row_left = 0; /* the keys are the right column; the block's top line has them too */
    style.block = dk_selection_block_style_scrolling();
    dk_layout_strips(c, &title, &body, &hint);
    dksp_page_prompt(page, &prompt);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_title_bar_draw(&title.canvas, "SHORTCUTS", 0);
    dk_browser_list_advance(&body.canvas, &view, &s->scroll, &style);
    dk_browser_list_draw(&body.canvas, &view, &style);
    if (prompt.kind == DKSP_PROMPT_CAPTURING)
        hint_text = HINT_CAPTURING;
    dk_hint_strip_draw(&hint.canvas, hint_text, 0);
}
