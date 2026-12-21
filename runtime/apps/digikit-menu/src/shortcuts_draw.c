/* The SHORTCUTS page's draw (shortcuts_draw.h). */
#include <stddef.h>
#include <dk/ui/ui.h>
#include "shortcuts_draw.h"

/* what the hint strip says in each state of the page */
#define HINT_LIST "YES RECORD  FUNC+NO RESET"
#define HINT_CAPTURING "PRESS THE NEW KEYS  NO CANCELS"
#define HINT_CONFIRM "YES KEEPS  NO DROPS"

static const char *text_or_null(const char *t)
{
    return t[0] ? t : 0;
}

/* The items of the rows: a header is a row whose first column says MODULE; an action shows its keys, its label and its first mark. */
static uint32_t fill_items(shortcuts_screen *s, const dksp_page *page)
{
    uint32_t n = dksp_page_count(page);
    if (n > SHORTCUTS_ROWS_MAX)
        return 0;
    for (uint32_t i = 0; i < n; i++) {
        dksp_row *r = &s->rows[i];
        dk_browser_item *it = &s->items[i];
        dksp_page_row(page, i, r);
        it->name = r->name;
        it->mark = 0;
        if (r->kind == DKSP_ROW_HEADER) {
            it->left = "MODULE";
            it->right = 0;
            it->tag = 0;
        } else {
            it->left = r->keys;
            it->right = text_or_null(r->marks_text);
            it->tag = text_or_null(r->tag);
        }
    }
    return n;
}

/* "KEYS HELD BY <module>" in `out` (cut to its size): the hint of a row whose keys another module holds. */
static const char *clash_hint(char *out, size_t size, const char *winner)
{
    static const char head[] = "KEYS HELD BY ";
    size_t n = 0;
    for (size_t i = 0; head[i] && n + 1 < size; i++)
        out[n++] = head[i];
    for (size_t i = 0; winner[i] && n + 1 < size; i++)
        out[n++] = winner[i];
    out[n] = 0;
    return out;
}

static void draw_question(const dk_canvas *c, const dksp_prompt *prompt)
{
    const char *line1 = "STOCK COMBINATION";
    const char *line2 = prompt->text;
    int32_t h = (int32_t)c->height;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, h - 1, 0);
    c->text(c, ((int32_t)c->width - c->text_width(c, line1)) / 2, h / 2 - 7, line1);
    c->text(c, ((int32_t)c->width - c->text_width(c, line2)) / 2, h / 2, line2);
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
    char clash[48];
    const dksp_row *at = n ? &s->rows[view.cursor < n ? view.cursor : n - 1] : 0;
    style.block = dk_selection_block_style_scrolling();
    dk_layout_strips(c, &title, &body, &hint);
    dksp_page_prompt(page, &prompt);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_title_bar_draw(&title.canvas, "SHORTCUTS", 0);
    if (prompt.kind == DKSP_PROMPT_CONFIRM) {
        draw_question(&body.canvas, &prompt);
        hint_text = HINT_CONFIRM;
    } else {
        dk_browser_list_advance(&body.canvas, &view, &s->scroll, &style);
        dk_browser_list_draw(&body.canvas, &view, &style);
        if (prompt.kind == DKSP_PROMPT_CAPTURING)
            hint_text = HINT_CAPTURING;
        else if (at && (at->marks & DKSP_MARK_CLASH))
            hint_text = clash_hint(clash, sizeof clash, at->winner);
    }
    dk_hint_strip_draw(&hint.canvas, hint_text, 0);
}
